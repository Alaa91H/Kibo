use super::*;

#[test]
fn clear_drops_all_session_text_fields() {
    let mut text = SessionText::default();
    text.translator_text.push_str("hello");
    text.translator_cache
        .insert("mozhi", "en", "ar", "hello", "مرحبا");
    text.translator_preview.set("hello", "مرحبا");
    text.translator_preview_at = Some(Instant::now());
    text.emoji_query_active = true;
    text.emoji_query.push_str("smile");
    text.clipboard_raw = Some("secret".to_string());

    text.clear();

    assert!(text.translator_text.is_empty());
    assert!(
        text.translator_cache
            .get("mozhi", "en", "ar", "hello")
            .is_none()
    );
    assert!(!text.translator_preview.is_visible());
    assert!(text.translator_preview_at.is_none());
    assert!(!text.emoji_query_active);
    assert!(text.emoji_query.is_empty());
    assert!(text.clipboard_raw.is_none());
}

#[test]
fn partial_clears_keep_other_text_untouched() {
    let mut text = SessionText::default();
    text.set_translator_input("hello".to_string());
    text.record_translator_preview("hello", "مرحبا");
    text.start_emoji_query();
    text.push_emoji_query("smi");
    text.set_clipboard_raw(Some("raw".to_string()));

    text.clear_translator_preview();
    assert!(!text.translator_preview.is_visible());
    assert!(text.translator_preview_at.is_none());
    assert_eq!(text.translator_text, "hello");

    text.pop_emoji_query();
    text.pop_emoji_query();
    text.pop_emoji_query();
    assert_eq!(text.emoji_query(), "");
    assert!(text.emoji_query_active());
    text.clear_emoji_query();
    assert!(!text.emoji_query_active());
    assert_eq!(text.clipboard_raw().as_deref(), Some("raw"));

    text.clear_translator_input();
    assert!(text.translator_text.is_empty());
    assert_eq!(text.clipboard_raw().as_deref(), Some("raw"));
    text.set_clipboard_raw(None);
    assert!(text.clipboard_raw().is_none());
}

#[test]
fn translator_text_cache_and_undo_methods() {
    let mut text = SessionText::default();
    text.append_translator_text("hello");
    assert_eq!(text.translator_text(), "hello");
    text.backspace_translator_text();
    assert_eq!(text.translator_text(), "hell");

    text.record_translator_cache("mozhi", "en", "ar", "hello", "مرحبا");
    assert_eq!(
        text.cached_translation("mozhi", "en", "ar", "hello"),
        Some("مرحبا")
    );
    assert_eq!(
        text.cached_translation("mozhi", "en", "ar", "missing"),
        None
    );

    text.record_translator_preview("hello", "مرحبا");
    assert!(!text.translator_undo_expired(Duration::from_secs(30)));
    text.translator_preview_at = Some(Instant::now() - Duration::from_secs(60));
    assert!(text.translator_undo_expired(Duration::from_secs(30)));
    text.clear_translator_preview();
    assert!(!text.translator_undo_expired(Duration::from_secs(30)));
}
