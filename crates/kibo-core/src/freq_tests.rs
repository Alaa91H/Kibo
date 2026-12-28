//! Unit tests for `kibo_core::freq`.

use super::*;

fn count_of(data: &FreqData, key: &str) -> Option<u64> {
    data.entries.get(key).map(|entry| entry.count)
}

fn shown_of<'a>(data: &'a FreqData, key: &str) -> Option<&'a str> {
    data.entries.get(key).map(|entry| entry.shown.as_ref())
}

fn top_word(data: &FreqData, index: usize) -> &str {
    data.top
        .get(index)
        .map(|entry| entry.shown.as_ref())
        .unwrap_or("")
}

#[test]
fn frequency_lookup_is_case_insensitive_and_keeps_spelling() {
    assert!(english_frequency("the") > 100_000);
    assert_eq!(english_frequency("THE"), english_frequency("the"));
    assert_eq!(english_frequency("zzzznotaword"), 0);
    assert!(is_known_english("Hello"));
    assert!(!is_known_english("zzzznotaword"));
    let shown = preferred_case("i").expect("i is listed");
    assert_eq!(shown, "I");
    let shown = preferred_case("english").expect("english is listed");
    assert_eq!(shown, "English");
}

#[test]
fn top_words_are_sorted_and_filtered() {
    let top = top_english(50);
    assert_eq!(top.len(), 50);
    assert!(top.iter().any(|w| w == "the"));
    for word in &top {
        assert!(!crate::profanity::is_blocked(word));
    }
    assert!(top_english(0).is_empty());
}

#[test]
fn ngram_prediction_uses_trigram_then_bigram() {
    let next = next_english_words(&["thank"], 3);
    assert!(next.iter().any(|w| w == "you"), "{next:?}");
    let next = next_english_words(&["I", "would"], 5);
    assert!(!next.is_empty());
    let start = next_english_words(&[], 5);
    assert!(!start.is_empty());
    for word in &start {
        assert!(!crate::profanity::is_blocked(word));
    }
    assert!(next_english_words(&["thank"], 0).is_empty());
    let _ = next_english_words(&["zzzznotaword"], 3);
}

#[test]
fn parse_freq_skips_bad_lines_and_sums_duplicates() {
    let data = parse_freq("#c\nhello\t5\nHello\t3\nbad\nx\t0\nworld\t2\n");
    assert_eq!(count_of(&data, "hello"), Some(8));
    assert_eq!(shown_of(&data, "hello"), Some("hello"));
    assert_eq!(data.top.len(), 2);
    assert_eq!(top_word(&data, 0), "hello");
}

#[test]
fn arabic_frequency_folds_spelling_and_prefers_corpus_form() {
    assert!(arabic_frequency("أن") > 100_000);
    assert_eq!(arabic_frequency("انا"), arabic_frequency("أَنَا"));
    assert!(is_known_arabic("مرحبا"));
    assert!(!is_known_arabic("ززززنوتورد"));
    assert_eq!(preferred_arabic("انا").as_deref(), Some("أنا"));
    assert_eq!(preferred_arabic("علي").as_deref(), Some("على"));
    assert_eq!(preferred_arabic("مدرسه").as_deref(), Some("مدرسة"));
    assert_eq!(preferred_arabic("ززززنوتورد"), None);
    assert!(is_arabic_word("مرحبا"));
    assert!(is_arabic_word("مَرْحَبًا"));
    assert!(!is_arabic_word("hello"));
    assert!(!is_arabic_word(""));
    assert!(!is_arabic_word("\u{064e}"));
    assert!(!is_arabic_word("\u{0640}"));
}

#[test]
fn top_arabic_words_are_sorted_and_filtered() {
    let top = top_arabic(50);
    assert_eq!(top.len(), 50);
    assert!(top.iter().any(|w| w == "في"));
    for word in &top {
        assert!(!crate::profanity::is_blocked(word));
    }
    assert!(top_arabic(0).is_empty());
}

#[test]
fn arabic_ngram_prediction_uses_context_and_folds() {
    let next = next_arabic_words(&["شكرا"], 3);
    assert!(next.iter().any(|w| w == "على" || w == "لك"), "{next:?}");
    let next = next_arabic_words(&["السلام"], 3);
    assert!(next.iter().any(|w| w == "عليكم"), "{next:?}");
    let next = next_arabic_words(&["كيف"], 3);
    assert!(next.iter().any(|w| w == "حالك"), "{next:?}");
    let start = next_arabic_words(&[], 5);
    assert!(start.iter().any(|w| w == "هل"), "{start:?}");
    // Hamza/marks in the previous word fold to the stored context key.
    let folded = next_arabic_words(&["كَيفَ"], 3);
    assert!(folded.iter().any(|w| w == "حالك"), "{folded:?}");
    assert!(next_arabic_words(&["شكرا"], 0).is_empty());
    // Tatoeba stock character names are excluded from the n-gram data.
    for context in ["كان", "قال"] {
        let next = next_arabic_words(&[context], 8);
        for name in ["سامي", "توم", "ليلى", "ماري", "زيري", "ياني"] {
            assert!(!next.iter().any(|w| w == name), "{context} -> {next:?}");
        }
    }
}

#[test]
fn parse_arabic_freq_and_ngrams_fold_keys() {
    let data = parse_arabic_freq("#c\nمدرسة\t5\nمدرسه\t3\nسيء\t0\n");
    assert_eq!(count_of(&data, "مدرسه"), Some(8));
    assert_eq!(shown_of(&data, "مدرسه"), Some("مدرسة"));
    assert_eq!(data.top.len(), 1);
    let grams = parse_arabic_ngrams("#c\nشُكْرًا\tعلى 4\tلك 2\n");
    assert_eq!(grams.get("شكرا").map(Vec::len), Some(2));
}

#[test]
fn parsers_handle_unsorted_overrides_duplicates_and_spelling_choice() {
    let data = parse_arabic_freq("#kboard-freq 1 ar\nمدرسه\t3\nمدرسة\t5\nمدرسه\t2\n");
    assert_eq!(count_of(&data, "مدرسه"), Some(10));
    assert_eq!(shown_of(&data, "مدرسه"), Some("مدرسة"));
    assert_eq!(data.top.len(), 1);
    assert_eq!(top_word(&data, 0), "مدرسة");
    let grams = parse_arabic_ngrams("#kboard-ngram 1 ar\nشُكْرًا\tلك 2\tعلى 1\nشكرا\tعلى 4\n");
    let list = grams.get("شكرا").expect("folded context");
    let pairs: Vec<(&str, u64)> = list.iter().map(|(w, c)| (w.as_ref(), *c)).collect();
    assert_eq!(pairs, vec![("على", 5), ("لك", 2)]);
}

#[test]
fn prefix_queries_are_frequency_ordered_and_fold_arabic() {
    let en = english_prefix_words("th", 5);
    assert_eq!(en.first().map(String::as_str), Some("the"));
    assert!(en.iter().all(|word| word.starts_with("th")));
    assert_eq!(english_prefix_words("TH", 5), en);
    assert!(english_prefix_words("", 3).is_empty());
    assert!(english_prefix_words("th", 0).is_empty());
    let ar = arabic_prefix_words("انا", 5);
    assert_eq!(ar.first().map(String::as_str), Some("أنا"), "{ar:?}");
    assert!(
        ar.iter()
            .all(|word| crate::arabic::normalize_arabic(word).starts_with("انا"))
    );
    assert_eq!(
        arabic_prefix_words("مرح", 3).first().map(String::as_str),
        Some("مرحبا")
    );
    assert!(arabic_prefix_words("", 3).is_empty());
    assert!(arabic_prefix_words("مرح", 0).is_empty());
}
