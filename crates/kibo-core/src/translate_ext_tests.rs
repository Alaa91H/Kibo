//! Tests for `translate_ext`.

use super::*;

fn temp_path(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("kibo-translate-ext-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir.join("kibo").join("languages.json")
}

#[test]
fn cache_hits_are_keyed_and_lru() {
    let mut cache = TranslationCache::new(2);
    assert!(cache.is_empty());
    cache.insert("MyMemory", "AR", "en", " مرحبا ", "Hello");
    assert_eq!(cache.get("mymemory", "ar", "EN", "مرحبا"), Some("Hello"));
    assert_eq!(cache.get("lingva", "ar", "en", "مرحبا"), None);
    assert_eq!(cache.get("mymemory", "ar", "fr", "مرحبا"), None);
    cache.insert("mymemory", "ar", "en", "كتاب", "Book");
    // "مرحبا" was used most recently, so "كتاب" is the second entry and
    // stays until it becomes the least recently used one.
    assert_eq!(cache.get("mymemory", "ar", "en", "مرحبا"), Some("Hello"));
    cache.insert("mymemory", "ar", "en", "قلم", "Pen");
    assert_eq!(cache.len(), 2);
    assert_eq!(cache.get("mymemory", "ar", "en", "كتاب"), None);
    assert_eq!(cache.get("mymemory", "ar", "en", "قلم"), Some("Pen"));
    assert_eq!(cache.get("mymemory", "ar", "en", "مرحبا"), Some("Hello"));
}

#[test]
fn cache_ignores_empty_values_and_converts_digits() {
    let mut cache = TranslationCache::with_default_capacity();
    cache.insert("p", "en", "ar", "  ", "x");
    cache.insert("p", "en", "ar", "x", " ");
    assert!(cache.is_empty());
    cache.insert("p", "en", "ar", "number 12", "رقم ١٢");
    assert_eq!(cache.get("p", "en", "ar", "number 12"), Some("رقم 12"));
    cache.insert("p", "en", "ar", "number 12", "رقم 34");
    assert_eq!(cache.len(), 1);
    assert_eq!(cache.get("p", "en", "ar", "number 12"), Some("رقم 34"));
    cache.clear();
    assert!(cache.is_empty());
    let mut zero = TranslationCache::new(0);
    zero.insert("p", "en", "ar", "x", "y");
    assert!(zero.is_empty());
    assert_eq!(zero.get("p", "en", "ar", "x"), None);
}

#[test]
fn rate_limit_backoff_doubles_and_resets() {
    let mut rl = RateLimit::default();
    assert!(!rl.is_blocked(100));
    assert_eq!(rl.on_rate_limited(None, 100), 15);
    assert!(rl.is_blocked(100));
    assert_eq!(rl.remaining(100), 15);
    assert_eq!(rl.remaining(110), 5);
    assert!(!rl.is_blocked(115));
    assert_eq!(rl.on_rate_limited(None, 115), 30);
    assert_eq!(rl.on_rate_limited(None, 145), 60);
    assert_eq!(rl.on_rate_limited(None, 205), 120);
    assert_eq!(rl.on_rate_limited(None, 325), 240);
    assert_eq!(rl.on_rate_limited(None, 565), 300);
    assert_eq!(rl.on_rate_limited(None, 865), 300);
    assert_eq!(rl.failures(), 7);
    rl.on_success();
    assert_eq!(rl.failures(), 0);
    assert_eq!(rl.remaining(865), 0);
    assert_eq!(rl.on_rate_limited(None, 1000), 15);
}

#[test]
fn rate_limit_honours_server_hint_and_caps_it() {
    let mut rl = RateLimit::default();
    assert_eq!(rl.on_rate_limited(Some(0), 10), 1);
    assert_eq!(rl.remaining(10), 1);
    assert_eq!(rl.on_rate_limited(Some(999), 20), RATE_LIMIT_MAX_SECS);
    assert_eq!(rl.remaining(20), RATE_LIMIT_MAX_SECS);
    assert_eq!(rl.on_rate_limited(Some(42), 400), 42);
    assert!(rl.is_blocked(441));
    assert!(!rl.is_blocked(442));
}

#[test]
fn retry_after_is_parsed_from_messages() {
    assert_eq!(parse_retry_after("retry after 30 seconds"), Some(30));
    assert_eq!(parse_retry_after("Retry-After: 45"), Some(45));
    assert_eq!(parse_retry_after("please wait 12 sec"), Some(12));
    assert_eq!(parse_retry_after("try in 7s"), Some(7));
    assert_eq!(parse_retry_after("HTTP 429 too many requests"), None);
    assert_eq!(parse_retry_after("error 500 on line 3"), None);
    assert_eq!(parse_retry_after("retry after 0 seconds"), None);
    assert_eq!(parse_retry_after("retry after 4000 seconds"), None);
    assert_eq!(parse_retry_after(""), None);
}

#[test]
fn favorites_toggle_validate_and_order() {
    let mut fav = LanguageFavorites::default();
    assert_eq!(fav.toggle("xx"), None);
    assert_eq!(fav.toggle("FR"), Some(true));
    assert_eq!(fav.toggle("ar"), Some(true));
    assert!(fav.is_favorite("fr"));
    assert!(!fav.is_favorite("en"));
    assert!(!fav.is_favorite("xx"));
    let ordered: Vec<&str> = fav.ordered().iter().map(|l| l.code).collect();
    assert_eq!(&ordered[..2], &["fr", "ar"]);
    assert_eq!(ordered.len(), LANGUAGES.len());
    assert_eq!(fav.toggle("fr"), Some(false));
    assert_eq!(fav.favorites, vec!["ar".to_string()]);
}

#[test]
fn favorites_roundtrip_with_owner_only_permissions() {
    let path = temp_path("prefs");
    let mut fav = LanguageFavorites::default();
    fav.toggle("de");
    fav.toggle("ar");
    fav.favorites.push("not-a-code".into());
    fav.favorites.push("de".into());
    fav.save_to(&path).expect("save");
    let loaded = LanguageFavorites::load_from(&path);
    assert_eq!(loaded.favorites, vec!["de".to_string(), "ar".to_string()]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    fs::write(&path, "not json").expect("write");
    assert!(LanguageFavorites::load_from(&path).favorites.is_empty());
    let _ = fs::remove_dir_all(path.parent().and_then(Path::parent).expect("dir"));
}

#[test]
fn language_search_matches_code_english_and_arabic() {
    assert_eq!(search_languages("").len(), LANGUAGES.len());
    assert_eq!(search_languages("FR").first().map(|l| l.code), Some("fr"));
    let fr = search_languages("french");
    assert!(fr.iter().any(|l| l.code == "fr"));
    let ar = search_languages("العربية");
    assert!(ar.iter().any(|l| l.code == "ar"));
    let folded = search_languages("الانجليزيه");
    assert!(folded.iter().any(|l| l.code == "en"));
    let partial = search_languages("ger");
    assert!(partial.iter().any(|l| l.code == "de"));
    assert!(search_languages("zzzz").is_empty());
}

#[test]
fn preview_sets_converts_and_takes_one_undo() {
    let mut preview = TranslationPreview::default();
    assert!(!preview.is_visible());
    assert_eq!(preview.take_undo(), None);
    preview.set(" hello ", "مرحبا ١٢");
    assert!(preview.is_visible());
    assert_eq!(preview.input(), Some("hello"));
    assert_eq!(preview.result(), Some("مرحبا 12"));
    let undo = preview.take_undo().expect("undo pair");
    assert_eq!(undo, ("hello".to_string(), "مرحبا 12".to_string()));
    assert!(!preview.is_visible());
    assert_eq!(preview.take_undo(), None);
    preview.set("x", "y");
    preview.set("", "z");
    assert!(!preview.is_visible());
    preview.set("a", "b");
    preview.clear();
    assert!(!preview.is_visible());
}
