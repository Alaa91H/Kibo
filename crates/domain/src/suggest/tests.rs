//! Unit tests for `domain::suggest`.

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
