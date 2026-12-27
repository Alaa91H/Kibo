// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
// SPDX-FileCopyrightText: KBoard contributors (https://github.com/DevL0rd/KBoard)
// Source: KBoard data/dictionaries/en.freq and data/dictionaries/en.ngram and
// its prediction behavior, commit 5988781c8ad207cbcb4b1868e92897cb771ff18c
// (GPL-3.0-only; data licenses in THIRD_PARTY_NOTICES.md).
//! English frequency and n-gram data (KBoard port Phase K2).
//!
//! Reads `data/dictionaries/en.freq` and `en.ngram` when present (see
//! `data/dictionaries/SOURCES.md`), with an embedded copy as fallback.
//! `en.freq` is derived from FrequencyWords (CC-BY-SA-4.0); `en.ngram` uses
//! Tatoeba counts (CC-BY 2.0 FR). See `THIRD_PARTY_NOTICES.md`.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

const EN_FREQ_EMBEDDED: &str = include_str!("../../../data/dictionaries/en.freq");
const EN_NGRAM_EMBEDDED: &str = include_str!("../../../data/dictionaries/en.ngram");
const MAX_DATA_BYTES: u64 = 8 * 1024 * 1024;

struct FreqData {
    counts: HashMap<String, u64>,
    shown: HashMap<String, String>,
    top: Vec<(String, u64)>,
}

fn data_file(name: &str, embedded: &str) -> String {
    let dirs: Vec<PathBuf> = crate::worddata::candidate_dirs()
        .into_iter()
        .map(|dir| dir.join("dictionaries"))
        .collect();
    for dir in dirs {
        let path = dir.join(name);
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_DATA_BYTES {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&path) {
            return text;
        }
    }
    embedded.to_string()
}

type ParsedFreq = (
    HashMap<String, u64>,
    HashMap<String, String>,
    Vec<(String, u64)>,
);

fn parse_freq(text: &str) -> ParsedFreq {
    let mut counts = HashMap::new();
    let mut shown = HashMap::new();
    let mut top = Vec::new();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split('\t');
        let (Some(word), Some(count)) = (parts.next(), parts.next()) else {
            continue;
        };
        let Ok(count) = count.trim().parse::<u64>() else {
            continue;
        };
        if word.is_empty() || count == 0 {
            continue;
        }
        let key = word.to_lowercase();
        let entry = counts.entry(key.clone()).or_insert(0);
        *entry += count;
        shown.entry(key.clone()).or_insert_with(|| word.to_string());
        top.push((word.to_string(), count));
    }
    top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut seen = std::collections::HashSet::new();
    top.retain(|(word, _)| seen.insert(word.to_lowercase()));
    (counts, shown, top)
}

fn freq() -> &'static FreqData {
    static CELL: OnceLock<FreqData> = OnceLock::new();
    CELL.get_or_init(|| {
        let text = data_file("en.freq", EN_FREQ_EMBEDDED);
        let (counts, shown, top) = parse_freq(&text);
        FreqData { counts, shown, top }
    })
}

/// Frequency count of an English word (case-insensitive), 0 when unknown.
pub fn english_frequency(word: &str) -> u64 {
    freq()
        .counts
        .get(&word.to_lowercase())
        .copied()
        .unwrap_or(0)
}

/// True when `word` is in the English frequency list.
pub fn is_known_english(word: &str) -> bool {
    freq().counts.contains_key(&word.to_lowercase())
}

/// Preferred spelling from the data (for example `I`, `English`).
pub fn preferred_case(word: &str) -> Option<String> {
    freq().shown.get(&word.to_lowercase()).cloned()
}

/// Most frequent English words, highest count first.
pub fn top_english(limit: usize) -> Vec<String> {
    freq()
        .top
        .iter()
        .filter(|(word, _)| !crate::profanity::is_blocked(word))
        .take(limit)
        .map(|(word, _)| word.clone())
        .collect()
}

fn ngrams() -> &'static HashMap<String, Vec<(String, u64)>> {
    static NGRAMS: OnceLock<HashMap<String, Vec<(String, u64)>>> = OnceLock::new();
    NGRAMS.get_or_init(|| {
        let text = data_file("en.ngram", EN_NGRAM_EMBEDDED);
        parse_ngrams(&text)
    })
}

/// Load the English frequency list and n-gram table now. Call once at app
/// start so the first keystroke that needs a correction or prediction does
/// not block the UI thread while the data files are parsed.
pub fn warm() {
    let _ = freq();
    let _ = ngrams();
}

/// Next-word predictions from `en.ngram`: a trigram (two-word context) is
/// tried first, then a bigram (one word), then sentence-start `<s>`.
pub fn next_english_words(previous: &[&str], limit: usize) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    let grams = ngrams();
    let clean: Vec<String> = previous
        .iter()
        .map(|w| w.trim().to_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    let mut keys = Vec::new();
    if clean.len() >= 2 {
        keys.push(format!(
            "{} {}",
            clean[clean.len() - 2],
            clean[clean.len() - 1]
        ));
    }
    if let Some(last) = clean.last() {
        keys.push(last.clone());
    } else {
        keys.push("<s>".to_string());
    }
    for key in keys {
        if let Some(list) = grams.get(&key) {
            let out: Vec<String> = list
                .iter()
                .filter(|(word, _)| !crate::profanity::is_blocked(word))
                .take(limit)
                .map(|(word, _)| word.clone())
                .collect();
            if !out.is_empty() {
                return out;
            }
        }
    }
    Vec::new()
}

fn parse_ngrams(text: &str) -> HashMap<String, Vec<(String, u64)>> {
    let mut map = HashMap::new();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut cols = line.split('\t');
        let Some(context) = cols.next() else {
            continue;
        };
        let mut list = Vec::new();
        for col in cols {
            let mut parts = col.rsplitn(2, ' ');
            let (Some(count), Some(word)) = (parts.next(), parts.next()) else {
                continue;
            };
            if let Ok(count) = count.parse::<u64>()
                && count > 0
                && !word.is_empty()
            {
                list.push((word.to_string(), count));
            }
        }
        if !list.is_empty() {
            list.sort_by_key(|a| std::cmp::Reverse(a.1));
            map.insert(context.to_lowercase(), list);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let (counts, shown, top) = parse_freq("#c\nhello\t5\nHello\t3\nbad\nx\t0\nworld\t2\n");
        assert_eq!(counts.get("hello"), Some(&8));
        assert_eq!(shown.get("hello").map(String::as_str), Some("hello"));
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].0, "hello");
    }
}
