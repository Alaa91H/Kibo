// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
// SPDX-FileCopyrightText: KBoard contributors (https://github.com/DevL0rd/KBoard)
// Source: KBoard data/dictionaries/en.freq and data/dictionaries/en.ngram and
// its prediction behavior, commit 5988781c8ad207cbcb4b1868e92897cb771ff18c
// (GPL-3.0-only; data licenses in THIRD_PARTY_NOTICES.md). Arabic ar.freq and
// ar.ngram are built from FrequencyWords / OpenSubtitles 2018 and Tatoeba
// Arabic sentences, with the same licenses as the English data.
//! English and Arabic frequency and n-gram data (KBoard port Phase K2).
//!
//! Reads `data/dictionaries/en.freq`, `en.ngram`, `ar.freq` and `ar.ngram`
//! when present (see `data/dictionaries/SOURCES.md`), with an embedded copy as
//! fallback. `en.freq` and `ar.freq` are derived from FrequencyWords
//! (CC-BY-SA-4.0); `en.ngram` and `ar.ngram` use Tatoeba counts
//! (CC-BY 2.0 FR). See `THIRD_PARTY_NOTICES.md`.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

const EN_FREQ_EMBEDDED: &str = include_str!("../../../data/dictionaries/en.freq");
const EN_NGRAM_EMBEDDED: &str = include_str!("../../../data/dictionaries/en.ngram");
const AR_FREQ_EMBEDDED: &str = include_str!("../../../data/dictionaries/ar.freq");
const AR_NGRAM_EMBEDDED: &str = include_str!("../../../data/dictionaries/ar.ngram");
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

fn parse_freq_with(text: &str, key_of: fn(&str) -> String) -> ParsedFreq {
    let mut counts: HashMap<String, u64> = HashMap::new();
    let mut best: HashMap<String, (String, u64)> = HashMap::new();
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
        let key = key_of(word);
        *counts.entry(key.clone()).or_insert(0) += count;
        let replace = match best.get(&key) {
            Some((shown, shown_count)) => {
                count > *shown_count || (count == *shown_count && word < shown.as_str())
            }
            None => true,
        };
        if replace {
            best.insert(key, (word.to_string(), count));
        }
        top.push((word.to_string(), count));
    }
    top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut seen = std::collections::HashSet::new();
    top.retain(|(word, _)| seen.insert(key_of(word)));
    let shown = best
        .into_iter()
        .map(|(key, (word, _))| (key, word))
        .collect();
    (counts, shown, top)
}

fn parse_freq(text: &str) -> ParsedFreq {
    parse_freq_with(text, |word| word.to_lowercase())
}

fn parse_arabic_freq(text: &str) -> ParsedFreq {
    parse_freq_with(text, crate::arabic::normalize_arabic)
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

fn arabic_freq() -> &'static FreqData {
    static CELL: OnceLock<FreqData> = OnceLock::new();
    CELL.get_or_init(|| {
        let text = data_file("ar.freq", AR_FREQ_EMBEDDED);
        let (counts, shown, top) = parse_arabic_freq(&text);
        FreqData { counts, shown, top }
    })
}

/// True when `word` is an Arabic word: Arabic letters with optional harakat
/// or tatweel, and at least one real Arabic letter (mark-only text is not a word).
pub fn is_arabic_word(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .all(|ch| crate::translate::is_arabic_letter(ch) || crate::arabic::is_arabic_mark(ch))
        && word
            .chars()
            .any(|ch| crate::translate::is_arabic_letter(ch) && !crate::arabic::is_arabic_mark(ch))
}

/// Frequency count of an Arabic word with Kibo Arabic folding (hamza forms,
/// alef maqsura, teh marbuta and harakat ignored), 0 when unknown.
pub fn arabic_frequency(word: &str) -> u64 {
    arabic_freq()
        .counts
        .get(&crate::arabic::normalize_arabic(word))
        .copied()
        .unwrap_or(0)
}

/// True when the folded form of `word` is in the Arabic frequency list.
pub fn is_known_arabic(word: &str) -> bool {
    arabic_freq()
        .counts
        .contains_key(&crate::arabic::normalize_arabic(word))
}

/// Preferred spelling of an Arabic word's folded form (for example `أنا`
/// for `انا`), from the frequency data.
pub fn preferred_arabic(word: &str) -> Option<String> {
    arabic_freq()
        .shown
        .get(&crate::arabic::normalize_arabic(word))
        .cloned()
}

/// Most frequent Arabic words, highest count first, profanity filtered.
pub fn top_arabic(limit: usize) -> Vec<String> {
    arabic_freq()
        .top
        .iter()
        .filter(|(word, _)| !crate::profanity::is_blocked(word))
        .take(limit)
        .map(|(word, _)| word.clone())
        .collect()
}

/// Up to `limit` English words from the frequency list that start with
/// `prefix` (case-insensitive), highest frequency first, in lowercase.
pub fn english_prefix_words(prefix: &str, limit: usize) -> Vec<String> {
    if limit == 0 || prefix.is_empty() {
        return Vec::new();
    }
    let wanted = prefix.to_lowercase();
    freq()
        .top
        .iter()
        .filter_map(|(word, _)| {
            let lower = word.to_lowercase();
            lower.starts_with(&wanted).then_some(lower)
        })
        .take(limit)
        .collect()
}

/// Up to `limit` Arabic words from the frequency list whose folded form starts
/// with the folded `prefix`, highest frequency first, in corpus spelling.
pub fn arabic_prefix_words(prefix: &str, limit: usize) -> Vec<String> {
    if limit == 0 || prefix.is_empty() {
        return Vec::new();
    }
    let wanted = crate::arabic::normalize_arabic(prefix);
    if wanted.is_empty() {
        return Vec::new();
    }
    arabic_freq()
        .top
        .iter()
        .filter(|(word, _)| crate::arabic::normalize_arabic(word).starts_with(&wanted))
        .take(limit)
        .map(|(word, _)| word.clone())
        .collect()
}

type Grams = HashMap<String, Vec<(String, u64)>>;

fn ngrams() -> &'static Grams {
    static NGRAMS: OnceLock<Grams> = OnceLock::new();
    NGRAMS.get_or_init(|| {
        let text = data_file("en.ngram", EN_NGRAM_EMBEDDED);
        parse_ngrams(&text)
    })
}

fn arabic_ngrams() -> &'static Grams {
    static NGRAMS: OnceLock<Grams> = OnceLock::new();
    NGRAMS.get_or_init(|| {
        let text = data_file("ar.ngram", AR_NGRAM_EMBEDDED);
        parse_arabic_ngrams(&text)
    })
}

/// Load the English and Arabic frequency lists and n-gram tables now. Call
/// once at app start so the first keystroke that needs a correction or
/// prediction does not block the UI thread while the data files are parsed.
pub fn warm() {
    let _ = freq();
    let _ = ngrams();
    let _ = arabic_freq();
    let _ = arabic_ngrams();
}

fn predict(grams: &Grams, clean: &[String], limit: usize) -> Vec<String> {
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

/// Next-word predictions from `en.ngram`: a trigram (two-word context) is
/// tried first, then a bigram (one word), then sentence-start `<s>`.
pub fn next_english_words(previous: &[&str], limit: usize) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    let clean: Vec<String> = previous
        .iter()
        .map(|w| w.trim().to_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    predict(ngrams(), &clean, limit)
}

/// Next-word predictions from `ar.ngram`, using Kibo Arabic folding for
/// context matching and returning the corpus spelling of each candidate.
/// A trigram (two-word context) is tried first, then a bigram, then `<s>`.
pub fn next_arabic_words(previous: &[&str], limit: usize) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    let clean: Vec<String> = previous
        .iter()
        .map(|w| crate::arabic::normalize_arabic(w.trim()))
        .filter(|w| is_arabic_word(w))
        .collect();
    predict(arabic_ngrams(), &clean, limit)
}

fn parse_ngrams_with(text: &str, context_key: fn(&str) -> String) -> Grams {
    let mut map: Grams = HashMap::new();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut cols = line.split('\t');
        let Some(context) = cols.next() else {
            continue;
        };
        let mut parsed = Vec::new();
        for col in cols {
            let mut parts = col.rsplitn(2, ' ');
            let (Some(count), Some(word)) = (parts.next(), parts.next()) else {
                continue;
            };
            if let Ok(count) = count.parse::<u64>()
                && count > 0
                && !word.is_empty()
            {
                if let Some(existing) = parsed.iter_mut().find(|(w, _)| w == word) {
                    existing.1 += count;
                } else {
                    parsed.push((word.to_string(), count));
                }
            }
        }
        if parsed.is_empty() {
            continue;
        }
        let entry = map.entry(context_key(context)).or_default();
        for (word, count) in parsed {
            if let Some(existing) = entry.iter_mut().find(|(w, _)| w == &word) {
                existing.1 += count;
            } else {
                entry.push((word, count));
            }
        }
    }
    for list in map.values_mut() {
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    }
    map
}

fn parse_ngrams(text: &str) -> Grams {
    parse_ngrams_with(text, |context| context.to_lowercase())
}

fn parse_arabic_ngrams(text: &str) -> Grams {
    parse_ngrams_with(text, |context| {
        context
            .split_whitespace()
            .map(crate::arabic::normalize_arabic)
            .collect::<Vec<_>>()
            .join(" ")
    })
}

#[cfg(test)]
#[path = "freq_tests.rs"]
mod tests;
