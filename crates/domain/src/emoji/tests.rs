use super::*;

fn temp_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vk-emoji-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir.join("emoji-user.json")
}

#[test]
fn data_has_full_emoji_set_and_categories() {
    assert!(len() >= 1900, "only {} emoji", len());
    assert!(groups().len() >= 9);
    let smileys = by_group("smileys");
    assert!(smileys.iter().any(|e| e.glyph == "😀"));
    let thumbs = all().iter().find(|e| e.glyph == "👍").expect("thumbs up");
    assert_eq!(thumbs.skins.len(), 5);
    assert!(thumbs.keywords.iter().any(|k| k == "like"));
}

#[test]
fn skin_variants_are_grouped_under_their_base_emoji() {
    let people = by_group("people");
    assert!(people.iter().any(|entry| entry.glyph == "👍"));
    assert!(!people.iter().any(|entry| entry.glyph == "👍🏽"));
    assert!(all().iter().any(|entry| entry.glyph == "👍🏽"));
    assert_eq!(base_glyph("👍🏽"), "👍");
    assert_eq!(base_glyph("👋🏿"), "👋");
    assert!(base_entry("👍🏽").is_some_and(|entry| entry.glyph == "👍"));
    assert!(skins("👍🏽").len() == 5);
    let thumbs = search("thumbs up", 20);
    assert!(thumbs.iter().any(|entry| entry.glyph == "👍"));
    assert!(thumbs.iter().all(|entry| !is_skin_variant(&entry.glyph)));
    assert!(
        popular(60)
            .iter()
            .all(|entry| !is_skin_variant(&entry.glyph))
    );
}

#[test]
fn pinned_skin_can_be_changed_and_accepts_variant_input() {
    let mut prefs = EmojiPrefs::default();
    assert_eq!(prefs.skin_index("👍"), 0);
    assert!(prefs.set_skin("👍", 3));
    assert_eq!(prefs.resolve("👍"), "👍🏽");
    assert_eq!(prefs.skin_index("👍"), 3);
    assert_eq!(prefs.skin_index("👍🏽"), 3);
    // Choosing another tone replaces the pinned tone for that emoji.
    assert!(prefs.set_skin("👍", 1));
    assert_eq!(prefs.resolve("👍"), "👍🏻");
    assert_eq!(prefs.skin_index("👍"), 1);
    assert!(prefs.set_skin("👋", 2));
    assert_eq!(prefs.resolve("👋"), "👋🏼");
    assert!(prefs.set_skin("👍🏽", 5));
    assert_eq!(prefs.resolve("👍"), "👍🏿");
    assert_eq!(prefs.skin_index("👍"), 5);
    assert!(prefs.set_skin("👍", 0));
    assert_eq!(prefs.resolve("👍"), "👍");
    assert_eq!(prefs.skin_index("👍"), 0);
    assert_eq!(prefs.resolve("👍🏽"), "👍");
}

#[test]
fn emoji_data_matches_emoji_test_exactly() {
    // Every fully-qualified entry of Unicode emoji-test.txt must be in
    // the data file, and nothing else.
    let test = include_str!("../../../../data/emoji-test.txt");
    let mut expected = std::collections::BTreeSet::new();
    for line in test.lines() {
        if !line.contains("; fully-qualified") {
            continue;
        }
        let codes = line.split(';').next().unwrap_or("").trim();
        let Some(tail) = line.split_once('#').map(|(_, t)| t.trim()) else {
            continue;
        };
        let glyph = tail.split_whitespace().next().unwrap_or("");
        if codes.is_empty() || glyph.is_empty() {
            continue;
        }
        expected.insert(glyph.to_string());
    }
    let actual: std::collections::BTreeSet<String> =
        all().iter().map(|e| e.glyph.clone()).collect();
    assert_eq!(actual.len(), all().len(), "duplicate glyphs in emoji.json");
    let missing: Vec<&String> = expected.difference(&actual).take(8).collect();
    let extra: Vec<&String> = actual.difference(&expected).take(8).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "emoji.json differs from emoji-test.txt: {} expected, {} present, missing={missing:?}, extra={extra:?}",
        expected.len(),
        actual.len()
    );
    assert!(groups().len() >= 9);
    for entry in all() {
        assert!(!entry.name.is_empty(), "emoji {} has no name", entry.glyph);
        assert!(
            !entry.group.is_empty(),
            "emoji {} has no group",
            entry.glyph
        );
    }
}

#[test]
fn skins_lookup_returns_variants_or_empty() {
    let thumbs = skins("👍");
    assert_eq!(thumbs, &["👍🏻", "👍🏼", "👍🏽", "👍🏾", "👍🏿"]);
    assert!(skins("😀").is_empty());
    assert!(skins("not-an-emoji").is_empty());
    // Every saved variant resolves back to the base emoji's skin list.
    let mut prefs = EmojiPrefs::default();
    assert!(prefs.set_skin("👋", 3));
    assert!(skins("👋").contains(&prefs.resolve("👋")));
}

#[test]
fn popular_order_covers_every_base_emoji_once() {
    let all_first = popular(usize::MAX);
    let bases = all()
        .iter()
        .filter(|entry| !is_skin_variant(&entry.glyph))
        .count();
    assert_eq!(all_first.len(), bases);
    assert_eq!(all_first.first().map(|e| e.glyph.as_str()), Some("😂"));
    let unique: std::collections::BTreeSet<&str> =
        all_first.iter().map(|e| e.glyph.as_str()).collect();
    assert_eq!(unique.len(), bases);
    assert!(all_first.iter().all(|entry| !is_skin_variant(&entry.glyph)));
}

#[test]
fn paste_fallback_selects_zwj_flags_and_keycaps() {
    assert!(needs_paste_fallback("👨‍👩‍👧"));
    assert!(needs_paste_fallback("👩🏽‍💻"));
    assert!(needs_paste_fallback("🏴󠁧󠁢󠁥󠁮󠁧󠁿"));
    assert!(needs_paste_fallback("1️⃣"));
    assert!(!needs_paste_fallback("😀"));
    assert!(!needs_paste_fallback("👍🏽"));
    assert!(!needs_paste_fallback("❤️"));
    assert!(!needs_paste_fallback("(ツ)"));
}

#[test]
fn search_works_in_english_and_arabic() {
    let en = search("joy", 20);
    assert!(en.iter().any(|e| e.glyph == "😂"));
    let exact = search("red heart", 5);
    assert_eq!(exact.first().map(|e| e.glyph.as_str()), Some("❤️"));
    let ar = search("قلب", 20);
    assert!(ar.iter().any(|e| e.glyph == "❤️"));
    let ar = search("ضحك", 20);
    assert!(ar.iter().any(|e| e.glyph == "😂"));
    let groups_ar = search("الطعام", 60);
    assert!(groups_ar.iter().any(|e| e.group == "food"));
    assert!(search("zzzznotanemoji", 10).is_empty());
    assert!(search("heart", 0).is_empty());
    assert!(!popular(12).is_empty());
}

#[test]
fn kaomoji_search_finds_items() {
    let shrug = search_kaomoji("shrug", 10);
    assert!(shrug.iter().any(|(text, _)| text.contains("ツ")));
    let all_cats = kaomoji_categories();
    assert!(all_cats.len() >= 5);
    let total: usize = all_cats.iter().map(|c| c.items.len()).sum();
    assert!(total >= 200, "only {total} kaomoji");
    assert!(search_kaomoji("zzzznot", 5).is_empty());
    assert!(search_kaomoji("shrug", 0).is_empty());
}

#[test]
fn prefs_roundtrip_favorites_recents_and_skins() {
    let path = temp_path("prefs");
    let mut prefs = EmojiPrefs::default();
    assert!(prefs.toggle_favorite("😀"));
    assert!(prefs.is_favorite("😀"));
    assert!(!prefs.toggle_favorite("😀"));
    prefs.add_recent("😂");
    prefs.add_recent("👍");
    prefs.add_recent("😂");
    assert_eq!(prefs.recent, vec!["😂", "👍"]);
    for i in 0..30 {
        prefs.add_recent(&format!("x{i}"));
    }
    assert_eq!(prefs.recent.len(), RECENT_LIMIT);
    assert!(prefs.set_skin("👍", 2));
    assert_eq!(prefs.resolve("👍"), "👍🏼");
    assert!(!prefs.set_skin("👍", 9));
    assert!(prefs.set_skin("👍", 0));
    assert_eq!(prefs.resolve("👍"), "👍");
    assert!(prefs.set_skin("👍", 5));
    prefs.save_to(&path).expect("save");
    let loaded = EmojiPrefs::load_from(&path);
    assert_eq!(loaded.resolve("👍"), "👍🏿");
    assert_eq!(loaded.recent.len(), RECENT_LIMIT);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    let _ = fs::remove_dir_all(path.parent().expect("dir"));
}
