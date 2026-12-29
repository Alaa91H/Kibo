use super::*;

#[test]
fn append_translator_text_caps_length() {
    let mut text = crate::app::SessionText::default();
    text.append_translator_text("مرحبا");
    text.append_translator_text(" hello");
    assert_eq!(text.translator_text(), "مرحبا hello");

    let mut full = crate::app::SessionText::default();
    let max = crate::app::SessionText::MAX_INPUT_CHARS;
    full.append_translator_text(&"x".repeat(max + 50));
    assert_eq!(full.translator_text().chars().count(), max);
    full.append_translator_text("more");
    assert_eq!(full.translator_text().chars().count(), max);
}

#[test]
fn append_translator_text_converts_arabic_digits() {
    let mut text = crate::app::SessionText::default();
    text.append_translator_text("رقم ١٢٣ و ۴۵");
    assert_eq!(text.translator_text(), "رقم 123 و 45");
    text.append_translator_text("٦");
    assert_eq!(text.translator_text(), "رقم 123 و 456");
    assert!(!domain::digits::has_forbidden_digit(text.translator_text()));
}

#[test]
fn bar_position_centers_above_the_keyboard_and_keeps_the_monitor_top() {
    assert_eq!(bar_position(158, 408, 784, 784, 100, 0), (158, 302));
    // Narrower bars stay centered over the keyboard.
    assert_eq!(bar_position(100, 500, 800, 400, 90, 0), (300, 404));
    // Never above the monitor top.
    assert_eq!(bar_position(0, 40, 800, 800, 120, 0), (0, 0));
}

#[test]
fn concise_error_is_single_line_and_bounded() {
    assert_eq!(
        concise_error("  HTTP 429\n too   many requests "),
        "HTTP 429 too many requests"
    );
    assert_eq!(
        concise_error(
            "provider error (HTTP 429): Too many requests. Please slow down and try again."
        ),
        "HTTP 429: Too many requests."
    );
    assert_eq!(
        concise_error("provider error (HTTP 403): HTML error page: Just a moment..."),
        "HTTP 403: HTML error page: Just a moment..."
    );
    let long = "x".repeat(100);
    let short = concise_error(&long);
    assert_eq!(short.chars().count(), 64);
    assert!(short.ends_with('…'));
}

#[test]
fn provider_button_label_uses_builtin_names_and_disabled_dash() {
    assert_eq!(provider_button_label(Some("mymemory")), "MyMemory ▾");
    assert_eq!(provider_button_label(Some("google")), "Google ▾");
    assert_eq!(
        provider_button_label(Some("libretranslate")),
        "LibreTranslate ▾"
    );
    assert_eq!(provider_button_label(Some("unknown")), "— ▾");
    assert_eq!(provider_button_label(None), "— ▾");
    for info in PROVIDERS {
        assert!(provider_info(info.id).is_some(), "{}", info.id);
    }
}

#[test]
fn provider_scope_includes_configured_server_urls() {
    let default = TranslationConfig::default();
    let custom = TranslationConfig {
        lingva_url: Some("http://127.0.0.1:7000/".into()),
        mozhi_url: Some("http://127.0.0.1:8080/".into()),
        libretranslate_url: Some("http://127.0.0.1:5000".into()),
        ..TranslationConfig::default()
    };
    assert_eq!(provider_scope("google", &default), "google");
    assert_eq!(provider_scope("google", &custom), "google");
    assert_eq!(provider_scope("lingva", &default), "lingva");
    assert_eq!(
        provider_scope("lingva", &custom),
        "lingva@http://127.0.0.1:7000"
    );
    assert_eq!(
        provider_scope("mozhi", &custom),
        "mozhi@http://127.0.0.1:8080"
    );
    assert_eq!(
        provider_scope("yandex", &custom),
        "yandex@http://127.0.0.1:8080"
    );
    assert_eq!(
        provider_scope("libre", &custom),
        "libre@http://127.0.0.1:8080"
    );
    assert_eq!(
        provider_scope("libretranslate", &custom),
        "libretranslate@http://127.0.0.1:5000"
    );
}

#[test]
fn provider_cache_and_rate_limit_are_isolated_by_scope() {
    use domain::translate_ext::{RateLimit, TranslationCache};
    let mut cache = TranslationCache::with_default_capacity();
    cache.insert("google", "en", "ar", "hello", "مرحبا");
    assert_eq!(cache.get("google", "en", "ar", "hello"), Some("مرحبا"));
    // Another provider never sees Google's cached translation.
    assert_eq!(cache.get("microsoft", "en", "ar", "hello"), None);
    // The same Mozhi provider on a different server URL is a new scope.
    cache.insert("mozhi@http://a", "en", "ar", "hello", "أهلا");
    assert_eq!(
        cache.get("mozhi@http://a", "en", "ar", "hello"),
        Some("أهلا")
    );
    assert_eq!(cache.get("mozhi@http://b", "en", "ar", "hello"), None);

    let mut rates: std::collections::HashMap<String, RateLimit> = std::collections::HashMap::new();
    let wait = rates
        .entry("deepl".to_string())
        .or_default()
        .on_rate_limited(None, 1_000);
    assert!(wait > 0);
    assert!(rates.get("deepl").is_some_and(|r| r.is_blocked(1_000)));
    // A 429 on DeepL leaves every other provider and URL usable.
    assert!(!rates.get("google").is_some_and(|r| r.is_blocked(1_000)));
    assert!(
        !rates
            .get("deepl@http://other")
            .is_some_and(|r| r.is_blocked(1_000))
    );
}

#[test]
fn backspace_translator_text_removes_one_unicode_scalar() {
    let mut text = crate::app::SessionText::default();
    text.set_translator_input("مرحبا".to_string());
    text.backspace_translator_text();
    assert_eq!(text.translator_text(), "مرحب");
    text.clear_translator_input();
    text.backspace_translator_text();
    assert!(text.translator_text().is_empty());
}

#[test]
fn translation_events_are_dropped_when_stale_closed_or_private() {
    assert!(translation_event_current(4, 4, true, false));
    assert!(!translation_event_current(3, 4, true, false));
    assert!(!translation_event_current(4, 4, false, false));
    assert!(!translation_event_current(4, 4, true, true));
}

#[test]
fn translator_cursor_edits_in_the_middle_of_the_buffer() {
    let mut text = crate::app::SessionText::default();
    text.set_translator_input("abcd".to_string());
    assert_eq!(text.translator_cursor(), 4);
    text.move_translator_cursor_left();
    text.move_translator_cursor_left();
    assert_eq!(text.translator_cursor(), 2);
    text.append_translator_text("XY");
    assert_eq!(text.translator_text(), "abXYcd");
    assert_eq!(text.translator_cursor(), 4);
    text.backspace_translator_text();
    assert_eq!(text.translator_text(), "abXcd");
    assert_eq!(text.translator_cursor(), 3);
    text.delete_translator_text();
    assert_eq!(text.translator_text(), "abXd");
    text.move_translator_cursor_home();
    text.delete_translator_text();
    assert_eq!(text.translator_text(), "bXd");
    text.move_translator_cursor_end();
    text.append_translator_text("!");
    assert_eq!(text.translator_text(), "bXd!");
    // A multi-byte character must be inserted and removed as one scalar.
    text.move_translator_cursor_home();
    text.append_translator_text("مر");
    assert_eq!(text.translator_text(), "مرbXd!");
    text.move_translator_cursor_end();
    text.move_translator_cursor_left();
    text.move_translator_cursor_left();
    text.backspace_translator_text();
    assert_eq!(text.translator_text(), "مرbd!");
}
