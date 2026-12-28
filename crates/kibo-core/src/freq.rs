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
//!
//! Each language is loaded lazily on its own (the app warms only the active
//! layout's language) and kept compact: one shared `Arc<str>` per folded key,
//! a preferred spelling only when it differs, and one shared `Arc<str>` per
//! n-gram candidate instead of hundreds of thousands of short `String`s.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

const EN_FREQ_EMBEDDED: &str = include_str!("../../../data/dictionaries/en.freq");
const EN_NGRAM_EMBEDDED: &str = include_str!("../../../data/dictionaries/en.ngram");
const AR_FREQ_EMBEDDED: &str = include_str!("../../../data/dictionaries/ar.freq");
const AR_NGRAM_EMBEDDED: &str = include_str!("../../../data/dictionaries/ar.ngram");
const MAX_DATA_BYTES: u64 = 8 * 1024 * 1024;

struct FreqEntry {
    count: u64,
    shown: Arc<str>,
    shown_count: u64,
}

struct TopWord {
    key: Arc<str>,
    shown: Arc<str>,
    count: u64,
}

struct FreqData {
    entries: HashMap<Arc<str>, FreqEntry>,
    top: Vec<TopWord>,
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

fn parse_freq_with(text: &str, key_of: fn(&str) -> String) -> FreqData {
    let mut entries: HashMap<Arc<str>, FreqEntry> = HashMap::with_capacity(text.len() / 12);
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
        if let Some(entry) = entries.get_mut(key.as_str()) {
            entry.count += count;
            let better = count > entry.shown_count
                || (count == entry.shown_count && word < entry.shown.as_ref());
            if better {
                entry.shown = Arc::from(word);
                entry.shown_count = count;
            }
        } else {
            let key_arc: Arc<str> = Arc::from(key.as_str());
            let shown: Arc<str> = Arc::from(word);
            entries.insert(
                key_arc,
                FreqEntry {
                    count,
                    shown,
                    shown_count: count,
                },
            );
        }
    }
    let mut top: Vec<TopWord> = entries
        .iter()
        .map(|(key, entry)| TopWord {
            key: Arc::clone(key),
            shown: Arc::clone(&entry.shown),
            count: entry.count,
        })
        .collect();
    top.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.shown.as_ref().cmp(b.shown.as_ref()))
    });
    FreqData { entries, top }
}

fn parse_freq(text: &str) -> FreqData {
    parse_freq_with(text, |word| word.to_lowercase())
}

fn parse_arabic_freq(text: &str) -> FreqData {
    parse_freq_with(text, crate::arabic::normalize_arabic)
}

fn freq() -> &'static FreqData {
    static CELL: OnceLock<FreqData> = OnceLock::new();
    CELL.get_or_init(|| {
        let text = data_file("en.freq", EN_FREQ_EMBEDDED);
        parse_freq(&text)
    })
}

fn arabic_freq() -> &'static FreqData {
    static CELL: OnceLock<FreqData> = OnceLock::new();
    CELL.get_or_init(|| {
        let text = data_file("ar.freq", AR_FREQ_EMBEDDED);
        parse_arabic_freq(&text)
    })
}

/// Load the English frequency list and n-grams now.
pub fn warm_english() {
    let _ = freq();
    let _ = ngrams();
}

/// Load the Arabic frequency list and n-grams now.
pub fn warm_arabic() {
    let _ = arabic_freq();
    let _ = arabic_ngrams();
}

/// Run `f` with the lowercase lookup key of `word`; already-lowercase input
/// (the common case while typing) borrows without allocating.
fn with_lower_key<T>(word: &str, f: impl FnOnce(&str) -> T) -> T {
    if word.chars().all(|ch| !ch.is_uppercase()) {
        f(word)
    } else {
        f(&word.to_lowercase())
    }
}

/// Frequency count of an English word (case-insensitive), 0 when unknown.
pub fn english_frequency(word: &str) -> u64 {
    let data = freq();
    with_lower_key(word, |key| {
        data.entries.get(key).map(|entry| entry.count).unwrap_or(0)
    })
}

/// True when `word` is in the English frequency list.
pub fn is_known_english(word: &str) -> bool {
    let data = freq();
    with_lower_key(word, |key| data.entries.contains_key(key))
}

/// Preferred spelling from the data (for example `I`, `English`).
pub fn preferred_case(word: &str) -> Option<String> {
    let data = freq();
    with_lower_key(word, |key| {
        data.entries.get(key).map(|entry| entry.shown.to_string())
    })
}

/// Most frequent English words, highest count first.
pub fn top_english(limit: usize) -> Vec<String> {
    freq()
        .top
        .iter()
        .map(|entry| entry.shown.as_ref())
        .filter(|word| !crate::profanity::is_blocked(word))
        .take(limit)
        .map(str::to_string)
        .collect()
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
        .entries
        .get(crate::arabic::normalize_arabic(word).as_str())
        .map(|entry| entry.count)
        .unwrap_or(0)
}

/// True when the folded form of `word` is in the Arabic frequency list.
pub fn is_known_arabic(word: &str) -> bool {
    arabic_freq()
        .entries
        .contains_key(crate::arabic::normalize_arabic(word).as_str())
}

/// Preferred spelling of an Arabic word's folded form (for example `أنا`
/// for `انا`), from the frequency data.
pub fn preferred_arabic(word: &str) -> Option<String> {
    arabic_freq()
        .entries
        .get(crate::arabic::normalize_arabic(word).as_str())
        .map(|entry| entry.shown.to_string())
}

/// Most frequent Arabic words, highest count first, profanity filtered.
pub fn top_arabic(limit: usize) -> Vec<String> {
    arabic_freq()
        .top
        .iter()
        .map(|entry| entry.shown.as_ref())
        .filter(|word| !crate::profanity::is_blocked(word))
        .take(limit)
        .map(str::to_string)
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
        .filter(|entry| entry.key.starts_with(&wanted))
        .take(limit)
        .map(|entry| entry.key.to_string())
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
        .filter(|entry| entry.key.starts_with(&wanted))
        .take(limit)
        .map(|entry| entry.shown.to_string())
        .collect()
}

type Grams = HashMap<String, Vec<(Arc<str>, u64)>>;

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

fn predict(grams: &Grams, clean: &[String], limit: usize) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    let mut trigram = String::new();
    if clean.len() >= 2 {
        trigram.push_str(&clean[clean.len() - 2]);
        trigram.push(' ');
        trigram.push_str(&clean[clean.len() - 1]);
    }
    let last = clean.last().map(String::as_str);
    let keys = [
        (!trigram.is_empty()).then_some(trigram.as_str()),
        last,
        Some("<s>"),
    ];
    for key in keys.into_iter().flatten() {
        if let Some(list) = grams.get(key) {
            let out: Vec<String> = list
                .iter()
                .filter(|(word, _)| !crate::profanity::is_blocked(word))
                .take(limit)
                .map(|(word, _)| word.to_string())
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
    let mut clean: Vec<String> = Vec::with_capacity(2);
    let start = previous.len().saturating_sub(2);
    for word in &previous[start..] {
        let lower = word.trim().to_lowercase();
        if !lower.is_empty() {
            clean.push(lower);
        }
    }
    predict(ngrams(), &clean, limit)
}

/// Next-word predictions from `ar.ngram`, using Kibo Arabic folding for
/// context matching and returning the corpus spelling of each candidate.
/// A trigram (two-word context) is tried first, then a bigram, then `<s>`.
pub fn next_arabic_words(previous: &[&str], limit: usize) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    let mut clean: Vec<String> = Vec::with_capacity(2);
    let start = previous.len().saturating_sub(2);
    for word in &previous[start..] {
        let folded = crate::arabic::normalize_arabic(word.trim());
        if is_arabic_word(&folded) {
            clean.push(folded);
        }
    }
    predict(arabic_ngrams(), &clean, limit)
}

fn intern(interner: &mut HashSet<Arc<str>>, word: &str) -> Arc<str> {
    if let Some(existing) = interner.get(word) {
        return Arc::clone(existing);
    }
    let shared: Arc<str> = Arc::from(word);
    interner.insert(Arc::clone(&shared));
    shared
}

fn add_candidate(list: &mut Vec<(Arc<str>, u64)>, word: Arc<str>, count: u64) {
    if let Some((_, existing)) = list.iter_mut().find(|(candidate, _)| *candidate == word) {
        *existing += count;
    } else {
        list.push((word, count));
    }
}

fn parse_ngrams_with(text: &str, context_key: fn(&str) -> String) -> Grams {
    let mut map: Grams = HashMap::with_capacity(text.len() / 48);
    let mut interner: HashSet<Arc<str>> = HashSet::with_capacity(text.len() / 24);
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut cols = line.split('\t');
        let Some(context) = cols.next() else {
            continue;
        };
        let mut parsed: Vec<(Arc<str>, u64)> = Vec::with_capacity(8);
        for col in cols {
            let mut parts = col.rsplitn(2, ' ');
            let (Some(count), Some(word)) = (parts.next(), parts.next()) else {
                continue;
            };
            if let Ok(count) = count.parse::<u64>()
                && count > 0
                && !word.is_empty()
            {
                let shared = intern(&mut interner, word);
                add_candidate(&mut parsed, shared, count);
            }
        }
        if parsed.is_empty() {
            continue;
        }
        let entry = map.entry(context_key(context)).or_default();
        for (word, count) in parsed {
            add_candidate(entry, word, count);
        }
    }
    for list in map.values_mut() {
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.as_ref().cmp(b.0.as_ref())));
        list.shrink_to_fit();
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
