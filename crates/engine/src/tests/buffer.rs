//! Deterministic word-buffer scenario tests (host-supplied time).

use domain::suggest::{MAX_WORD_CHARS, WORD_TIMEOUT, requires_replacement};
use domain::usage::Usage;

use crate::WordBuffer;

fn timeout_ms() -> u64 {
    WORD_TIMEOUT.as_millis() as u64
}

#[test]
fn buffer_follows_typed_word_and_breaks() {
    let mut buffer = WordBuffer::new();
    buffer.on_text("h", 0);
    buffer.on_text("e", 0);
    buffer.on_text("l", 0);
    assert_eq!(buffer.word(), "hel");
    assert_eq!(buffer.suggestions(1), vec!["help"]);
    buffer.on_text(" ", 0);
    assert_eq!(buffer.word(), "");
    assert!(buffer.suggestions(3).is_empty());

    buffer.on_text("مرحبا", 0);
    assert_eq!(buffer.word(), "مرحبا");
    buffer.on_backspace(0);
    assert_eq!(buffer.word(), "مرحب");
    buffer.on_break();
    assert_eq!(buffer.word(), "");

    buffer.on_text("hello!", 0);
    assert_eq!(buffer.word(), "");

    // Arabic diacritics are ignored: the word stays the same.
    buffer.on_text("مَر", 0);
    assert_eq!(buffer.word(), "مر");
    assert_eq!(buffer.suggestions(1), vec!["مرحبا"]);
    buffer.on_text("ْحَبًا", 0);
    assert_eq!(buffer.word(), "مرحبا");
    buffer.on_break();

    // Backspace over a diacritic removes only the mark: the base word
    // stays in sync with the field ('مَ' -> 'م', then 'ر' -> 'مر').
    buffer.on_text("مَ", 0);
    assert_eq!(buffer.word(), "م");
    buffer.on_backspace(0);
    assert_eq!(buffer.word(), "م");
    buffer.on_text("ر", 0);
    assert_eq!(buffer.word(), "مر");
    assert_eq!(buffer.suggestions(1), vec!["مرحبا"]);
    buffer.on_backspace(0);
    buffer.on_backspace(0);
    assert_eq!(buffer.word(), "");
    // An accepted word can still be extended by a longer completion.
    buffer.on_text("help", 0);
    assert_eq!(buffer.accept_suggestion("help", 0), "");
    assert_eq!(buffer.word(), "help");
    assert_eq!(buffer.suggestions(1), vec!["helping"]);
    assert_eq!(buffer.accept_suggestion("helpful", 0), "ful");
    assert_eq!(buffer.word(), "helpful");
    buffer.on_break();

    // Replacing a hamza-variant prefix updates both views, and the raw
    // length includes typed diacritics so replacement erases the full
    // field prefix: 'انَ' + 'أنا' needs 3 Backspaces, not 2.
    buffer.on_text("ان", 0);
    assert_eq!(buffer.raw_len(), 2);
    assert!(requires_replacement(buffer.word(), "أنا"));
    buffer.replace_with("أنا", 0);
    assert_eq!(buffer.word(), "أنا");
    buffer.on_break();
    buffer.on_text("انَ", 0);
    assert_eq!(buffer.word(), "ان");
    assert_eq!(buffer.raw_len(), 3);
    assert!(requires_replacement(buffer.word(), "أنا"));
    buffer.replace_with("أنا", 0);
    assert_eq!(buffer.raw_len(), 3);
    buffer.on_break();

    // Accepting a completion keeps typed diacritics in the raw text, so
    // the buffer stays in sync with the field: 'مَر' + 'مرحبا' writes
    // 'حبا' (field 'مَرحبا', 6 chars); five Backspaces leave 'م'.
    buffer.on_text("مَر", 0);
    assert_eq!(buffer.word(), "مر");
    assert_eq!(buffer.accept_suggestion("مرحبا", 0), "حبا");
    assert_eq!(buffer.word(), "مرحبا");
    for _ in 0..5 {
        buffer.on_backspace(0);
    }
    assert_eq!(buffer.word(), "م");
    buffer.on_text("ر", 0);
    assert_eq!(buffer.word(), "مر");
    assert_eq!(buffer.suggestions(1), vec!["مرحبا"]);
    buffer.on_break();
    buffer.on_text("help", 0);
    assert_eq!(buffer.accept_suggestion("helpful", 0), "ful");
    assert_eq!(buffer.word(), "helpful");
}

#[test]
fn buffer_caps_word_length() {
    let mut buffer = WordBuffer::new();
    buffer.on_text(&"a".repeat(MAX_WORD_CHARS + 5), 0);
    assert_eq!(buffer.word().chars().count(), 5);
    buffer.on_break();
    buffer.on_text(&"a".repeat(MAX_WORD_CHARS), 0);
    assert_eq!(buffer.word().chars().count(), MAX_WORD_CHARS);
    buffer.on_text("b", 0);
    assert_eq!(buffer.word(), "b");
}

#[test]
fn buffer_expires_stale_word_after_timeout() {
    let mut buffer = WordBuffer::new();
    buffer.on_text("hel", 1_000);
    assert!(!buffer.expire(2_000));
    assert_eq!(buffer.word(), "hel");
    assert!(buffer.expire(1_000 + timeout_ms() + 1_001));
    assert_eq!(buffer.word(), "");
    assert!(!buffer.expire(1_000 + timeout_ms() + 2_000));
    // After a timeout, letters stay ignored until a separator (somethe bug).
    buffer.on_text("مر", 20_000);
    assert_eq!(buffer.word(), "");
    // A separator ends the silence and new input restarts the timeout.
    buffer.on_text(" ", 20_001);
    buffer.on_text("مر", 20_002);
    buffer.on_text("ح", 20_003);
    assert!(!buffer.expire(21_003));
    assert_eq!(buffer.word(), "مرح");
    assert!(buffer.expire(20_003 + timeout_ms() + 1_000));
    assert_eq!(buffer.word(), "");
}

#[test]
fn buffer_expired_word_stays_silent_until_a_separator() {
    // `somethe`: a pause in the middle of a word must not let the tail `the`
    // start its own suggestions or accept a suffix built on part of a word.
    let mut buffer = WordBuffer::new();
    buffer.on_text("somethe", 1_000);
    assert!(buffer.expire(1_000 + timeout_ms() + 1_000));
    assert_eq!(buffer.word(), "");
    buffer.on_text("the", 2_000);
    assert_eq!(buffer.word(), "");
    assert!(buffer.suggestions(3).is_empty());
    assert!(
        buffer
            .suggestions_with(3, &["theme".to_string()])
            .is_empty()
    );
    assert_eq!(buffer.accept_suggestion("theme", 2_000), "");
    // Arabic behaves the same.
    buffer.on_text("مرح", 2_000);
    assert!(buffer.suggestions(3).is_empty());
    // The nearest separator ends the silent period.
    buffer.on_text(" ", 2_001);
    buffer.on_text("the", 2_002);
    assert_eq!(buffer.word(), "the");
    assert!(!buffer.suggestions(3).is_empty());
    assert!(!buffer.accept_suggestion("theme", 2_002).is_empty());
}

#[test]
fn buffer_ranks_suggestions_with_usage() {
    let mut usage = Usage::default();
    assert!(usage.record("hello"));
    assert!(usage.record("hello"));
    let mut buffer = WordBuffer::new();
    buffer.on_text("hel", 0);
    assert_eq!(buffer.suggestions_ranked(3, &[], &usage)[0], "hello");
}
