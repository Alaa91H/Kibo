use super::*;

#[test]
fn summarize_stops_at_the_limit_on_huge_text() {
    let huge = format!("{} tail", "word ".repeat(200_000));
    assert_eq!(summarize(&huge, 6), "word …");
    assert_eq!(summarize("a  b\nc", 10), "a b c");
    assert_eq!(summarize("abcdef", 4), "abc…");
    assert_eq!(summarize("abcde", 5), "abcde");
    assert_eq!(summarize("abcdef", 5), "abcd…");
    let sixty_one = "a".repeat(61);
    let cut = summarize(&sixty_one, 60);
    assert_eq!(cut.chars().count(), 60);
    assert!(cut.ends_with('…'));
}

#[test]
fn new_text_goes_to_the_front_and_old_copy_is_removed() {
    let mut history = Vec::new();
    assert!(push_history(&mut history, "first", 8));
    assert!(push_history(&mut history, "second", 8));
    assert_eq!(history, vec!["second", "first"]);
    assert!(push_history(&mut history, "first", 8));
    assert_eq!(history, vec!["first", "second"]);
}

#[test]
fn history_saves_latin_digits_only() {
    let mut history = Vec::new();
    assert!(push_history(&mut history, "رقم ١٢٣ و ۴۵۶", 8));
    assert_eq!(history, vec!["رقم 123 و 456"]);
    // The same text with Latin digits is the same entry (no duplicate).
    assert!(!push_history(&mut history, "رقم 123 و 456", 8));
    assert_eq!(history, vec!["رقم 123 و 456"]);
    assert!(!crate::digits::has_forbidden_digit(&history[0]));
    // An older entry copied again with Arabic digits moves to the front.
    assert!(push_history(&mut history, "أول ١", 8));
    assert!(push_history(&mut history, "رقم ١٢٣ و ٤٥٦", 8));
    assert_eq!(history, vec!["رقم 123 و 456", "أول 1"]);
}

#[test]
fn repeating_the_newest_entry_is_not_a_change() {
    let mut history = vec!["same".to_string()];
    assert!(!push_history(&mut history, "same", 8));
    assert_eq!(history, vec!["same"]);
}

#[test]
fn history_keeps_only_the_limit_and_ignores_blank_text() {
    let mut history = Vec::new();
    for value in ["a", "b", "c", "d"] {
        assert!(push_history(&mut history, value, 2));
    }
    assert_eq!(history, vec!["d", "c"]);
    assert!(!push_history(&mut history, "", 2));
    assert!(!push_history(&mut history, "   \n", 2));
    assert_eq!(history, vec!["d", "c"]);
}

#[test]
fn summarize_collapses_whitespace_and_truncates() {
    assert_eq!(summarize("  hello\n\tworld  ", 28), "hello world");
    assert_eq!(summarize("مرحبا بالعالم", 28), "مرحبا بالعالم");
    let long = "abcdefghijklmnopqrstuvwxyz0123456789";
    let short = summarize(long, 10);
    assert_eq!(short, "abcdefghi…");
    assert_eq!(short.chars().count(), 10);
}
