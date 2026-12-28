//! Tests for `emoji_ext`.

use super::*;

fn temp_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kibo-kaomoji-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir.join("kaomoji-user.json")
}

#[test]
fn add_edit_remove_and_search_user_kaomoji() {
    let mut store = UserKaomojiStore::default();
    assert!(store.add("  (｡•̀ᴗ-)✧  ", " Happy  Wink ").expect("add"));
    assert_eq!(store.items[0].text, "(｡•̀ᴗ-)✧");
    assert_eq!(store.items[0].keys, "happy wink");
    assert!(!store.add("(｡•̀ᴗ-)✧", "other").expect("dedupe"));
    assert!(store.add("¯\\_(ツ)_/¯", "shrug").expect("add shrug"));
    assert_eq!(
        store.get("¯\\_(ツ)_/¯").map(|k| k.keys.as_str()),
        Some("shrug")
    );
    assert_eq!(search_user_kaomoji(&store, "SHRUG", 10).len(), 1);
    assert_eq!(search_user_kaomoji(&store, "wink", 10)[0].text, "(｡•̀ᴗ-)✧");
    assert_eq!(search_user_kaomoji(&store, "", 10).len(), 2);
    assert!(search_user_kaomoji(&store, "", 0).is_empty());
    assert!(search_user_kaomoji(&store, "zzz", 10).is_empty());

    assert!(
        store
            .edit("¯\\_(ツ)_/¯", "¯\\_(ツ)_/¯!", "shrug sigh")
            .expect("edit")
    );
    assert_eq!(
        store.get("¯\\_(ツ)_/¯!").map(|k| k.keys.as_str()),
        Some("shrug sigh")
    );
    assert!(!store.edit("missing", "x", "").expect("missing"));
    assert!(
        !store
            .edit("¯\\_(ツ)_/¯!", "¯\\_(ツ)_/¯!", "shrug sigh")
            .expect("no change")
    );
    let duplicate = store
        .edit("¯\\_(ツ)_/¯!", "(｡•̀ᴗ-)✧", "x")
        .expect_err("duplicate text");
    assert!(duplicate.contains("already exists"), "{duplicate}");
    assert!(store.remove("¯\\_(ツ)_/¯!"));
    assert!(!store.remove("¯\\_(ツ)_/¯!"));
    assert_eq!(store.items.len(), 1);
}

#[test]
fn user_kaomoji_validation_converts_digits_and_limits() {
    let mut store = UserKaomojiStore::default();
    assert!(store.add("   ", "x").is_err());
    assert!(store.add("a\nb", "x").is_err());
    assert!(store.add(&"x".repeat(MAX_KAOMOJI_CHARS + 1), "x").is_err());
    assert!(
        store
            .add("ok", &"k".repeat(MAX_KAOMOJI_KEYS_CHARS + 1))
            .is_err()
    );
    assert!(store.add("رقم ٢٣", "رقم").expect("digits"));
    assert_eq!(store.items[0].text, "رقم 23");
    assert!(!kibo_core_digits_forbidden(&store.items[0].text));
    let mut full = UserKaomojiStore::default();
    for i in 0..MAX_USER_KAOMOJI {
        assert!(full.add(&format!("k{i}"), "").expect("add within cap"));
    }
    assert!(full.add("one-more", "").is_err());
}

fn kibo_core_digits_forbidden(text: &str) -> bool {
    text.chars().any(crate::digits::is_forbidden_digit)
}

#[test]
fn user_kaomoji_roundtrip_with_owner_only_permissions() {
    let path = temp_path("roundtrip");
    let mut store = UserKaomojiStore::default();
    store.add("(╯°□°）╯︵ ┻━┻", "table flip").expect("add");
    store.save_to(&path).expect("save");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    let loaded = UserKaomojiStore::load_from(&path);
    assert_eq!(loaded, store);
    let _ = fs::remove_dir_all(path.parent().expect("dir"));
    assert!(UserKaomojiStore::load_from(&path).items.is_empty());
}

#[test]
fn invalid_or_huge_store_files_read_as_empty() {
    let path = temp_path("invalid");
    fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    fs::write(&path, "{not json").expect("write");
    assert!(UserKaomojiStore::load_from(&path).items.is_empty());
    fs::write(&path, "[]").expect("write");
    assert!(UserKaomojiStore::load_from(&path).items.is_empty());
    let _ = fs::remove_dir_all(path.parent().expect("dir"));
}

#[test]
fn emoji_suggestions_match_english_and_arabic_words() {
    let heart = suggest_for_word("heart", 10);
    assert!(
        heart.iter().any(|entry| entry.glyph == "❤️"),
        "heart gives {:?}",
        heart.iter().map(|e| e.glyph.as_str()).collect::<Vec<_>>()
    );
    assert_eq!(suggest_for_word("heart", 1).len(), 1);
    assert!(suggest_for_word("heart", 0).is_empty());
    assert!(!suggest_for_word("joy", 5).is_empty());
    let ar = suggest_for_word("قلب", 10);
    assert!(ar.iter().any(|entry| entry.glyph == "❤️"));
    assert!(suggest_for_word("he", 10).is_empty());
    assert!(suggest_for_word("he11o", 10).is_empty());
    assert!(suggest_for_word("!!!", 10).is_empty());
    assert!(suggest_for_word("zzzznotanemoji", 10).is_empty());
    // No duplicate glyphs in one answer.
    let many = suggest_for_word("heart", 50);
    for (i, entry) in many.iter().enumerate() {
        assert!(!many[..i].iter().any(|other| other.glyph == entry.glyph));
    }
}

#[test]
fn glyph_support_ignores_joiners_and_variation_selectors() {
    assert!(is_variation_or_joiner('\u{FE0F}'));
    assert!(is_variation_or_joiner('\u{200D}'));
    assert!(is_variation_or_joiner('🏽'));
    assert!(is_variation_or_joiner('\u{E0067}'));
    assert!(!is_variation_or_joiner('😀'));
    assert!(!glyph_supported_text("", |_| true));
    assert!(glyph_supported_text("❤️", |ch| ch == '❤'));
    assert!(glyph_supported_text("👍🏽", |ch| ch == '👍'));
    assert!(!glyph_supported_text("😀", |_| false));
    // ZWJ family: the joiner is never asked of the font.
    let asked = std::cell::RefCell::new(Vec::new());
    let ok = glyph_supported_text("👨‍👩‍👧", |ch| {
        asked.borrow_mut().push(ch);
        matches!(ch, '👨' | '👩' | '👧')
    });
    assert!(ok);
    assert_eq!(asked.borrow().len(), 3);
}

#[test]
fn filter_supported_drops_emoji_the_font_cannot_draw() {
    let entries: Vec<&EmojiEntry> = all()
        .iter()
        .filter(|e| e.glyph == "😀" || e.glyph == "❤️")
        .collect();
    assert_eq!(entries.len(), 2);
    let kept = filter_supported(entries.clone(), |ch| ch == '❤');
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].glyph, "❤️");
    assert!(filter_supported(entries.clone(), |_| true).len() == 2);
    assert!(filter_supported(entries, |_| false).is_empty());
}
