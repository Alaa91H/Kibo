//! Unit tests for `kibo_core::suggest`.

use super::*;
use crate::usage::Usage;

#[test]
fn english_completions_prefer_frequency_then_length() {
    let got = suggestions_for("hel", 3);
    assert_eq!(got, vec!["help", "hello", "hell"]);
    let got = suggestions_for("he", 3);
    assert_eq!(got, vec!["here", "her", "hey"]);
    assert!(got.iter().all(|word| word.starts_with("he")));
    let got = suggestions_for("th", 3);
    assert_eq!(got, vec!["the", "that", "this"]);
    assert!(got.iter().all(|word| word.starts_with("th")));
}

#[test]
fn personal_words_are_merged_with_builtin_words() {
    let extra = vec![
        "kibology".to_string(),
        "hello".to_string(),
        "مرحبا".to_string(),
    ];
    assert_eq!(
        suggestions_with("kib", 3, &extra),
        vec!["kibology", "kibbutz", "kibble"]
    );
    // A duplicate personal word appears once, in its ranked position.
    assert_eq!(
        suggestions_with("hel", 3, &extra),
        vec!["help", "hello", "hell"]
    );
    assert_eq!(
        suggestions_with("مرح", 3, &extra),
        vec!["مرحبا", "مرحلة", "مرحى"]
    );
    // Exact prefix words are not suggested, and other scripts are ignored.
    assert!(suggestions_with("kibology", 3, &extra).is_empty());
    assert!(suggestions_with("пр", 3, &["привет".to_string()]).is_empty());
}

#[test]
fn arabic_matching_ignores_hamza_forms_and_keeps_the_word_spelling() {
    let got = suggestions_for("ان", 3);
    assert_eq!(got.first().map(String::as_str), Some("أنا"), "{got:?}");
    assert!(got.iter().all(|word| word != "ان"));
    assert!(suggestions_for("أنا", 3).iter().all(|word| word != "أنا"));
    assert!(suggestions_for("ان", 3).contains(&"أنا".to_string()));
    // Personal words are matched the same way and rank first.
    let extra = vec!["إسلام".to_string()];
    let got = suggestions_with("اسل", 3, &extra);
    assert_eq!(got.first().map(String::as_str), Some("إسلام"), "{got:?}");
    assert!(requires_replacement("ان", "أنا"));
    assert!(requires_replacement("اسل", "إسلام"));
    assert!(!requires_replacement("مرح", "مرحبا"));
    assert!(!requires_replacement("Hel", "hello"));
}

#[test]
fn latin_prefix_is_case_insensitive_and_lowercase() {
    let got = suggestions_for("Hel", 2);
    assert_eq!(got, vec!["help", "hello"]);
    assert_eq!(suggestions_for("HELL", 2), vec!["hello", "heller"]);
}

#[test]
fn arabic_completions_match_exact_prefix() {
    assert_eq!(suggestions_for("مرح", 3), vec!["مرحبا", "مرحلة", "مرحى"]);
    let got = suggestions_for("كت", 3);
    assert_eq!(got, vec!["كتاب", "كتب", "كتبت"]);
    assert!(got.iter().all(|word| word.starts_with("كت")));
    assert!(got.iter().all(|word| word.chars().count() > 2));
}

#[test]
fn invalid_candidates_are_never_suggested() {
    let extra = vec![
        format!("hel{}", "o".repeat(MAX_WORD_CHARS)),
        "hel lo".to_string(),
        "hel!".to_string(),
        "helكتاب".to_string(),
    ];
    let got = suggestions_with("hel", 5, &extra);
    assert_eq!(got, suggestions_with("hel", 5, &[]));
    for word in &extra {
        assert!(!got.contains(word), "{word}");
    }
}

#[test]
fn short_unknown_and_other_script_prefixes_yield_nothing() {
    assert!(suggestions_for("h", 3).is_empty());
    assert!(suggestions_for("مر", 0).is_empty());
    assert!(suggestions_for("", 3).is_empty());
    assert!(suggestions_for("xyz", 3).is_empty());
    assert!(suggestions_for("Привет", 3).is_empty());
    assert!(suggestions_for("😀", 3).is_empty());
    // The limit is respected.
    assert_eq!(suggestions_for("he", 1).len(), 1);
    assert_eq!(suggestions_for("co", 2).len(), 2);
}

#[test]
fn completion_suffix_follows_the_typed_case() {
    assert_eq!(completion_suffix("hel", "hello"), "lo");
    assert_eq!(completion_suffix("Hel", "hello"), "lo");
    assert_eq!(completion_suffix("HEL", "hello"), "LO");
    assert_eq!(completion_suffix("hEL", "hello"), "lo");
    assert_eq!(completion_suffix("مرح", "مرحبا"), "با");
    assert_eq!(completion_suffix("help", "help"), "");
    assert_eq!(completion_suffix("", "hello"), "");
    assert_eq!(completion_suffix("he", "helpful"), "lpful");
    // Digits are not letters: they never uppercase the suffix.
    assert_eq!(completion_suffix("12", "12ab"), "ab");
}

#[test]
fn tracker_follows_typed_word_and_breaks() {
    let mut tracker = WordTracker::new();
    tracker.on_text("h");
    tracker.on_text("e");
    tracker.on_text("l");
    assert_eq!(tracker.word(), "hel");
    assert_eq!(tracker.suggestions(1), vec!["help"]);
    tracker.on_text(" ");
    assert_eq!(tracker.word(), "");
    assert!(tracker.suggestions(3).is_empty());

    tracker.on_text("مرحبا");
    assert_eq!(tracker.word(), "مرحبا");
    tracker.on_backspace();
    assert_eq!(tracker.word(), "مرحب");
    tracker.on_break();
    assert_eq!(tracker.word(), "");

    tracker.on_text("hello!");
    assert_eq!(tracker.word(), "");

    // Arabic diacritics are ignored: the word stays the same.
    tracker.on_text("مَر");
    assert_eq!(tracker.word(), "مر");
    assert_eq!(tracker.suggestions(1), vec!["مرحبا"]);
    tracker.on_text("ْحَبًا");
    assert_eq!(tracker.word(), "مرحبا");
    tracker.on_break();

    // Backspace over a diacritic removes only the mark: the base word
    // stays in sync with the field ('مَ' -> 'م', then 'ر' -> 'مر').
    tracker.on_text("مَ");
    assert_eq!(tracker.word(), "م");
    tracker.on_backspace();
    assert_eq!(tracker.word(), "م");
    tracker.on_text("ر");
    assert_eq!(tracker.word(), "مر");
    assert_eq!(tracker.suggestions(1), vec!["مرحبا"]);
    tracker.on_backspace();
    tracker.on_backspace();
    assert_eq!(tracker.word(), "");
    // An accepted word can still be extended by a longer completion.
    tracker.on_text("help");
    assert_eq!(tracker.accept_suggestion("help"), "");
    assert_eq!(tracker.word(), "help");
    assert_eq!(tracker.suggestions(1), vec!["helping"]);
    assert_eq!(tracker.accept_suggestion("helpful"), "ful");
    assert_eq!(tracker.word(), "helpful");
    tracker.on_break();

    // Replacing a hamza-variant prefix updates both tracked views, and
    // the raw length includes typed diacritics so replacement erases the
    // full field prefix: 'انَ' + 'أنا' needs 3 Backspaces, not 2.
    tracker.on_text("ان");
    assert_eq!(tracker.raw_len(), 2);
    assert!(requires_replacement(tracker.word(), "أنا"));
    tracker.replace_with("أنا");
    assert_eq!(tracker.word(), "أنا");
    tracker.on_break();
    tracker.on_text("انَ");
    assert_eq!(tracker.word(), "ان");
    assert_eq!(tracker.raw_len(), 3);
    assert!(requires_replacement(tracker.word(), "أنا"));
    tracker.replace_with("أنا");
    assert_eq!(tracker.raw_len(), 3);
    tracker.on_break();

    // Accepting a completion keeps typed diacritics in the raw text, so
    // the tracker stays in sync with the field: 'مَر' + 'مرحبا' writes
    // 'حبا' (field 'مَرحبا', 6 chars); five Backspaces leave 'م'.
    tracker.on_text("مَر");
    assert_eq!(tracker.word(), "مر");
    assert_eq!(tracker.accept_suggestion("مرحبا"), "حبا");
    assert_eq!(tracker.word(), "مرحبا");
    for _ in 0..5 {
        tracker.on_backspace();
    }
    assert_eq!(tracker.word(), "م");
    tracker.on_text("ر");
    assert_eq!(tracker.word(), "مر");
    assert_eq!(tracker.suggestions(1), vec!["مرحبا"]);
    tracker.on_break();
    tracker.on_text("help");
    assert_eq!(tracker.accept_suggestion("helpful"), "ful");
    assert_eq!(tracker.word(), "helpful");
}

#[test]
fn tracker_caps_word_length() {
    let mut tracker = WordTracker::new();
    tracker.on_text(&"a".repeat(MAX_WORD_CHARS + 5));
    assert_eq!(tracker.word().chars().count(), 5);
    tracker.on_break();
    tracker.on_text(&"a".repeat(MAX_WORD_CHARS));
    assert_eq!(tracker.word().chars().count(), MAX_WORD_CHARS);
    tracker.on_text("b");
    assert_eq!(tracker.word(), "b");
}

#[test]
fn arabic_matching_folds_alef_maqsura_and_teh_marbuta() {
    let got = suggestions_for("علي", 3);
    assert_eq!(got.first().map(String::as_str), Some("على"), "{got:?}");
    assert!(requires_replacement("علي", "على"));
    let got = suggestions_for("مدرسه", 3);
    assert_eq!(got.first().map(String::as_str), Some("مدرسة"), "{got:?}");
    assert!(requires_replacement("مدرسه", "مدرسة"));
    // Same-length hamza spelling is corrected as well.
    let got = suggestions_for("انا", 3);
    assert_eq!(got.first().map(String::as_str), Some("أنا"), "{got:?}");
    assert!(requires_replacement("انا", "أنا"));
    let got = suggestions_for("اخر", 3);
    assert_eq!(got.first().map(String::as_str), Some("آخر"), "{got:?}");
    assert!(requires_replacement("اخر", "آخر"));
    // A two-letter hamza variant is not a correction: `ان` keeps `أنا` first.
    let got = suggestions_for("ان", 3);
    assert_eq!(got.first().map(String::as_str), Some("أنا"), "{got:?}");
    // The exact spelling of a word is not offered again.
    assert!(suggestions_for("على", 3).iter().all(|w| w != "على"));
    assert!(suggestions_for("مدرسة", 3).iter().all(|w| w != "مدرسة"));
    // The tracker replacement path erases the typed letters and writes
    // the correct spelling.
    let mut tracker = WordTracker::new();
    tracker.on_text("علي");
    assert!(requires_replacement(tracker.word(), "على"));
    tracker.replace_with("على");
    assert_eq!(tracker.word(), "على");
    assert_eq!(tracker.raw_len(), 3);
    tracker.on_break();
}

#[test]
fn personal_words_rank_before_builtin_words() {
    let extra = vec!["helicopter".to_string(), "help".to_string()];
    assert_eq!(
        suggestions_with("hel", 3, &extra),
        vec!["helicopter", "help", "hello"]
    );
    // A duplicate personal word stays once in its built-in position.
    assert_eq!(
        suggestions_with("hel", 3, &["hello".to_string()]),
        vec!["help", "hello", "hell"]
    );
}

#[test]
fn usage_ranks_words_before_length() {
    let mut usage = Usage::default();
    assert!(usage.record("hello"));
    assert!(usage.record("hello"));
    assert_eq!(
        suggestions_ranked("hel", 3, &[], &usage),
        vec!["hello", "help", "hell"]
    );
    assert_eq!(
        suggestions_with("hel", 3, &[]),
        vec!["help", "hello", "hell"]
    );
    // Personal words that are not built in stay first; usage orders them.
    let extra = vec!["helicopter".to_string(), "helping".to_string()];
    assert_eq!(
        suggestions_ranked("hel", 3, &extra, &usage),
        vec!["helping", "helicopter", "hello"]
    );
    assert!(usage.record("helicopter"));
    assert_eq!(
        suggestions_ranked("hel", 3, &extra, &usage),
        vec!["helicopter", "helping", "hello"]
    );
    // Arabic counts match the suggestion spelling after normalization.
    let mut arabic = Usage::default();
    assert!(arabic.record("أَنَا"));
    assert_eq!(arabic.count("أنا"), 1);
    assert_eq!(suggestions_ranked("ان", 3, &[], &arabic)[0], "أنا");
    let mut tracker = WordTracker::new();
    tracker.on_text("hel");
    assert_eq!(tracker.suggestions_ranked(3, &[], &usage)[0], "hello");
}

#[test]
fn tracker_expires_stale_word_after_timeout() {
    let mut tracker = WordTracker::new();
    tracker.on_text("hel");
    let now = Instant::now();
    assert!(!tracker.expire(now + Duration::from_secs(1)));
    assert_eq!(tracker.word(), "hel");
    assert!(tracker.expire(now + WORD_TIMEOUT + Duration::from_secs(1)));
    assert_eq!(tracker.word(), "");
    assert!(!tracker.expire(now + WORD_TIMEOUT + Duration::from_secs(2)));
    // After a timeout, letters stay ignored until a separator (somethe bug).
    tracker.on_text("مر");
    assert_eq!(tracker.word(), "");
    // A separator ends the silence and new input restarts the timeout.
    tracker.on_text(" ");
    tracker.on_text("مر");
    let start = Instant::now();
    tracker.on_text("ح");
    assert!(!tracker.expire(start + Duration::from_secs(1)));
    assert_eq!(tracker.word(), "مرح");
    assert!(tracker.expire(Instant::now() + WORD_TIMEOUT + Duration::from_secs(1)));
    assert_eq!(tracker.word(), "");
}

#[test]
fn expired_word_stays_silent_until_a_separator() {
    // `somethe`: a pause in the middle of a word must not let the tail `the`
    // start its own suggestions or accept a suffix built on part of a word.
    let mut tracker = WordTracker::new();
    tracker.on_text("somethe");
    assert!(tracker.expire(Instant::now() + WORD_TIMEOUT + Duration::from_secs(1)));
    assert_eq!(tracker.word(), "");
    tracker.on_text("the");
    assert_eq!(tracker.word(), "");
    assert!(tracker.suggestions(3).is_empty());
    assert!(
        tracker
            .suggestions_with(3, &["theme".to_string()])
            .is_empty()
    );
    assert_eq!(tracker.accept_suggestion("theme"), "");
    // Arabic behaves the same.
    tracker.on_text("مرح");
    assert!(tracker.suggestions(3).is_empty());
    // The nearest separator ends the silent period.
    tracker.on_text(" ");
    tracker.on_text("the");
    assert_eq!(tracker.word(), "the");
    assert!(!tracker.suggestions(3).is_empty());
    assert!(!tracker.accept_suggestion("theme").is_empty());
}

#[test]
fn filtered_words_are_not_suggested() {
    let blocked = vec!["fuck".to_string(), "fucking".to_string()];
    let got = suggestions_with("fuc", 3, &blocked);
    assert!(
        !got.is_empty(),
        "frequency completions remain after filtering"
    );
    for word in &got {
        assert!(!is_blocked(word), "{word}");
        assert!(!blocked.contains(word), "{word}");
    }
    let mixed = vec![
        "fuck".to_string(),
        "fucking".to_string(),
        "kibology".to_string(),
    ];
    let got = suggestions_with("kib", 3, &mixed);
    assert_eq!(got.first().map(String::as_str), Some("kibology"), "{got:?}");
    assert!(got.iter().all(|word| word != "fuck" && word != "fucking"));
    let arabic = vec!["شرموطة".to_string(), "شركة".to_string()];
    assert_eq!(
        suggestions_with("شر", 3, &arabic),
        vec!["شركة", "شرطة", "شرطي"]
    );
    assert!(suggestions_with("شرمو", 3, &arabic).is_empty());
}
