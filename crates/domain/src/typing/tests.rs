//! Unit tests for `domain::typing`.

use super::*;

#[test]
fn punctuation_spacing_tidies_a_space_before_marks() {
    let mut en = TypingAid::new();
    en.on_text("hello ");
    assert_eq!(punctuation_spacing(&en, ".").as_deref(), Some(". "));
    assert_eq!(punctuation_spacing(&en, ",").as_deref(), Some(", "));
    assert_eq!(punctuation_spacing(&en, "!").as_deref(), Some("! "));
    assert_eq!(punctuation_spacing(&en, "a"), None);
    // Two spaces or a sentence start do not trigger the change.
    let mut two = TypingAid::new();
    two.on_text("hello  ");
    assert_eq!(punctuation_spacing(&two, "."), None);
    let mut start = TypingAid::new();
    assert_eq!(punctuation_spacing(&start, "."), None);
    start.on_text(" ");
    assert_eq!(punctuation_spacing(&start, "."), None);
    // Arabic marks work after an Arabic word and a space.
    let mut ar = TypingAid::new();
    ar.on_text("مرحبا ");
    assert_eq!(punctuation_spacing(&ar, "،").as_deref(), Some("، "));
    assert_eq!(punctuation_spacing(&ar, "؟").as_deref(), Some("؟ "));
    // An automatic space left by double-space period also tidies the next mark.
    let mut auto = TypingAid::new();
    auto.on_text("hi ");
    auto.on_backspace();
    auto.on_text(DOUBLE_SPACE_TEXT);
    auto.mark_auto_space();
    assert!(auto.auto_space());
    assert_eq!(punctuation_spacing(&auto, "!").as_deref(), Some("! "));
    // Typing a normal character clears the automatic-space flag.
    auto.on_text("word");
    assert!(!auto.auto_space());
}

#[test]
fn double_space_period_only_after_a_space() {
    let mut aid = TypingAid::new();
    assert!(!is_double_space(&aid, " "));
    aid.on_text("hello");
    assert!(!is_double_space(&aid, " "));
    aid.on_text(" ");
    assert!(aid.trailing_space());
    assert!(is_double_space(&aid, " "));
    assert!(!is_double_space(&aid, "a"));
    aid.on_text(DOUBLE_SPACE_TEXT);
    assert!(!aid.trailing_space());
    assert!(aid.sentence_start());
}

#[test]
fn double_space_requires_a_single_space_after_a_word() {
    let mut aid = TypingAid::new();
    // Leading spaces and spaces after punctuation do not arm a period.
    aid.on_text("  ");
    assert!(!aid.trailing_space());
    aid.on_text(", ");
    assert!(!aid.trailing_space());
    aid.on_text("hello ");
    assert!(aid.trailing_space());
    // A second space replaces the first; a third space is a plain space.
    aid.on_backspace();
    aid.on_text(" ");
    assert!(aid.trailing_space());
    aid.on_text(DOUBLE_SPACE_TEXT);
    assert!(!aid.trailing_space());
    // Space, Backspace, Space is a plain space again, not a period.
    let mut aid = TypingAid::new();
    aid.on_text("hi ");
    assert!(aid.trailing_space());
    aid.on_backspace();
    assert!(!aid.trailing_space());
    assert!(!is_double_space(&aid, " "));
    aid.on_text(" ");
    assert!(aid.trailing_space());
    assert!(is_double_space(&aid, " "));
    // Replacement helper keeps history in sync.
    aid.remove_chars(3);
    aid.on_text("hello ");
    assert!(aid.trailing_space());
    aid.reset_sentence();
    assert!(aid.sentence_start());
    assert!(!aid.trailing_space());
    assert!(!is_double_space(&aid, " "));
}

#[test]
fn sentence_start_tracks_end_punctuation() {
    let mut aid = TypingAid::new();
    assert!(aid.sentence_start());
    assert_eq!(apply_sentence_case(&aid, true, "h"), "H");
    assert_eq!(apply_sentence_case(&aid, false, "h"), "h");
    assert_eq!(apply_sentence_case(&aid, true, "hello"), "hello");
    aid.on_text("hello. ");
    assert!(aid.sentence_start());
    assert_eq!(apply_sentence_case(&aid, true, "w"), "W");
    aid.on_text("w");
    assert!(!aid.sentence_start());
    aid.on_text("؟ ");
    assert!(aid.sentence_start());
    aid.on_text("مرحبا");
    assert!(!aid.sentence_start());
    aid.reset_sentence();
    assert!(aid.sentence_start());
}

#[test]
fn shortcuts_expand_english_and_arabic_with_case() {
    assert_eq!(shortcut_for("omw").as_deref(), Some("On my way!"));
    assert_eq!(shortcut_for("Omw").as_deref(), Some("On my way!"));
    assert_eq!(shortcut_for("OMW").as_deref(), Some("ON MY WAY!"));
    assert_eq!(shortcut_for("انشاءالله").as_deref(), Some("إن شاء الله"));
    assert_eq!(shortcut_for("hello"), None);
    assert_eq!(shortcut_for("ا"), None);
    assert_eq!(shortcut_for("انشاءاللهَ"), None);
}

#[test]
fn nearby_correction_fixes_english_and_arabic_typos() {
    assert_eq!(nearby_correction("teh").as_deref(), Some("the"));
    assert!(matches!(
        nearby_correction("helo").as_deref(),
        Some("hello" | "help" | "hero")
    ));
    assert_eq!(nearby_correction("wrold").as_deref(), Some("world"));
    assert_eq!(nearby_correction("the"), None);
    assert_eq!(nearby_correction("ab"), None);
    assert_eq!(nearby_correction("1234"), None);
    assert!(nearby_correction("zzzznotaword").is_none());
    assert_eq!(nearby_correction("مدرسه").as_deref(), Some("مدرسة"));
    assert_eq!(nearby_correction("مرحبا"), None);
    // Arabic frequency ranking picks a common word for a transposition.
    assert_eq!(nearby_correction("السلما").as_deref(), Some("السلام"));
}

#[test]
fn nearby_candidates_include_neighbors_and_transpositions() {
    let cands = nearby_candidates("cat");
    assert!(cands.contains(&"vat".to_string()));
    assert!(cands.contains(&"act".to_string()));
    assert!(cands.iter().all(|c| c.chars().count() == 3));
    assert!(nearby_candidates("ab").is_empty());
}

#[test]
fn word_separator_matches_single_space_or_punctuation() {
    for sep in [" ", ".", ",", "!", "?", "،", "؛", ":", ";"] {
        assert!(is_word_separator(sep), "{sep:?}");
    }
    for other in ["", "a", "  ", "!!", "؟", "\n"] {
        assert!(!is_word_separator(other), "{other:?}");
    }
}
