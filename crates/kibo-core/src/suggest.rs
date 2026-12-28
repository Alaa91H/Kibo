//! Local word-completion suggestions for the keyboard (WA-01, WA-03 partial).
//!
//! Built-in word lists live in `data/` files (see `kibo_core::worddata`), with a
//! copy built into the binary as fallback, and the English and Arabic frequency
//! lists (`kibo_core::freq`) add common completions: no network, no telemetry,
//! no keystroke log. Candidates are 2 to [`MAX_WORD_CHARS`] characters long, so
//! a suggestion always fits the tracker cap, and only complete the word that
//! the user is typing with Kibo. This is not a spell checker and not a grammar
//! checker.

use std::cmp::Reverse;
use std::time::{Duration, Instant};

pub(crate) use crate::arabic::{is_arabic_mark, normalize_arabic};
use crate::profanity::is_blocked;
use crate::translate::{is_arabic_letter, is_latin_letter};
use crate::usage::Usage;
use crate::worddata::{arabic_words, english_words};

/// Longest word kept in the current-word buffer.
pub const MAX_WORD_CHARS: usize = 40;
/// Shortest prefix that can produce suggestions.
pub const MIN_PREFIX_CHARS: usize = 2;
/// A tracked word is cancelled when no key changes it for this long.
pub const WORD_TIMEOUT: Duration = Duration::from_secs(5);

fn is_word_char(ch: char) -> bool {
    is_arabic_letter(ch) || is_latin_letter(ch) || ch.is_ascii_digit() || ch == '\'' || ch == '-'
}

/// Ranked group ordering: accepted usage count first, then corpus frequency,
/// then shortest completion, then alphabetical. `words` is consumed so each
/// candidate string is moved once instead of cloned for the sort key.
fn sort_ranked(words: Vec<String>, usage: &Usage, arabic: bool) -> Vec<String> {
    let mut keyed: Vec<(Reverse<u32>, Reverse<u64>, usize, String)> = words
        .into_iter()
        .map(|word| {
            let frequency = if arabic {
                crate::freq::arabic_frequency(&word)
            } else {
                crate::freq::english_frequency(&word)
            };
            (
                Reverse(usage.count(&word)),
                Reverse(frequency),
                word.chars().count(),
                word,
            )
        })
        .collect();
    keyed
        .sort_unstable_by(|a, b| (a.0, a.1, a.2, a.3.as_str()).cmp(&(b.0, b.1, b.2, b.3.as_str())));
    keyed.into_iter().map(|(_, _, _, word)| word).collect()
}

/// Completions for `prefix`, best first: personal dictionary words that are
/// not in the built-in word list come first, then the built-in and frequency
/// list words; each group is ordered by accepted usage count first, then
/// corpus frequency, then shortest completion, then alphabetical.
///
/// Candidates come from the built-in word list, the English or Arabic
/// frequency list (`en.freq` / `ar.freq`, so common words outside the small
/// built-in list are completed too), learned usage words and the personal
/// dictionary. Latin prefixes are matched case-insensitively and suggestions
/// are returned in lowercase; Arabic prefixes and words are matched while
/// ignoring harakat, tatweel, hamza forms, alef maqsura and teh marbuta, and
/// suggestions keep the corpus spelling. A full-length Arabic word with
/// another spelling that folds to the typed letters is offered as a correction
/// (`علي` → `على`, `مدرسه` → `مدرسة`). Same-length corrections cover words of
/// three or more letters, including hamza spellings (`انا` → `أنا`,
/// `اخر` → `آخر`), while two-letter variants (`ان` → `إن`) are left out so
/// `ان` still suggests `أنا` first. Words made of other scripts, invalid
/// candidate words, a prefix shorter than [`MIN_PREFIX_CHARS`], or the exact
/// word already typed yield no suggestion for that word (longer words with the
/// typed prefix and same-length Arabic spelling corrections can still appear).
/// Usage counts are not applied here; see [`suggestions_ranked`].
pub fn suggestions_for(prefix: &str, max: usize) -> Vec<String> {
    suggestions_with(prefix, max, &[])
}

/// Like [`suggestions_for`], but also considers personal dictionary words
/// (`extra`, normalized by `kibo_core::dictionary`) under the same matching
/// and ordering rules. Duplicates between the built-in lists and the personal
/// dictionary are returned once. Usage counts are not applied.
pub fn suggestions_with(prefix: &str, max: usize, extra: &[String]) -> Vec<String> {
    suggestions_ranked(prefix, max, extra, &Usage::default())
}

/// Like [`suggestions_with`], and ranks each group (personal words that are
/// not in the built-in word list first, then built-in and frequency words) by
/// accepted usage count first, then corpus frequency, then shortest
/// completion, then alphabetical.
pub fn suggestions_ranked(
    prefix: &str,
    max: usize,
    extra: &[String],
    usage: &Usage,
) -> Vec<String> {
    let prefix = prefix.trim();
    if max == 0 {
        return Vec::new();
    }
    let (words, wanted, arabic): (&'static [String], String, bool) =
        if prefix.chars().any(is_arabic_letter) {
            (arabic_words(), normalize_arabic(prefix), true)
        } else if !prefix.is_empty() && prefix.chars().all(|ch| ch.is_ascii_alphabetic()) {
            (english_words(), prefix.to_ascii_lowercase(), false)
        } else {
            return Vec::new();
        };
    let count = wanted.chars().count();
    if count < MIN_PREFIX_CHARS {
        return Vec::new();
    }
    let matches = |word: &str| {
        if arabic {
            crate::arabic::starts_with_normalized(word, &wanted)
        } else {
            word.starts_with(&wanted)
        }
    };
    let eligible = |word: &str| {
        let len = word.chars().count();
        let mixed = word.chars().any(is_arabic_letter) && word.chars().any(is_latin_letter);
        if !(MIN_PREFIX_CHARS..=MAX_WORD_CHARS).contains(&len)
            || mixed
            || !word.chars().all(is_word_char)
        {
            return false;
        }
        if len > count {
            return matches(word);
        }
        // Same length: an Arabic word of three or more letters with another
        // spelling that folds to the typed letters is a useful correction.
        // Two-letter hamza variants (ان -> إن) are left out so `ان` still
        // suggests `أنا` first.
        arabic
            && len == count
            && len >= 3
            && crate::arabic::equals_normalized(word, &wanted)
            && word != prefix
    };
    // Profanity filter (ADR-0018): filtered words are never suggested.
    let curated: Vec<String> = words
        .iter()
        .filter(|word| eligible(word) && !is_blocked(word))
        .cloned()
        .collect();
    let mut general = curated.clone();
    // Frequency words add common completions outside the small built-in list.
    // Top list is already frequency-ordered, so a bounded scan is enough.
    let freq_limit = max.saturating_mul(16).clamp(32, 256);
    let freq_candidates = if arabic {
        crate::freq::arabic_prefix_words(&wanted, freq_limit)
    } else {
        crate::freq::english_prefix_words(&wanted, freq_limit)
    };
    for word in freq_candidates {
        if eligible(&word) && !is_blocked(&word) && !general.contains(&word) {
            general.push(word);
        }
    }
    // Learned words remain candidates even when they are not in the bounded
    // frequency scan, so a high usage count still ranks them first.
    for (word, _) in usage.iter() {
        let word = word.to_string();
        if eligible(&word)
            && !is_blocked(&word)
            && !curated.contains(&word)
            && !general.contains(&word)
        {
            general.push(word);
        }
    }
    // Personal words that are not in the built-in word list come first.
    let mut personal: Vec<String> = extra
        .iter()
        .filter(|word| eligible(word) && !is_blocked(word) && !curated.contains(word))
        .cloned()
        .collect();
    personal.sort_unstable();
    personal.dedup();
    let personal = sort_ranked(personal, usage, arabic);
    let personal_words: std::collections::HashSet<&str> =
        personal.iter().map(String::as_str).collect();
    general.retain(|word| !personal_words.contains(word.as_str()));
    let general = sort_ranked(general, usage, arabic);
    let mut out = personal;
    out.extend(general);
    out.truncate(max);
    out
}

/// True when `typed` matches `suggestion` only after normalizing Arabic
/// letters (hamza forms, alef maqsura, teh marbuta), so accepting must erase
/// the typed prefix and type the whole word (`ان` + `أنا` → `أنا`, `علي` +
/// `على` → `على`). Plain case differences stay append-only.
pub fn requires_replacement(typed: &str, suggestion: &str) -> bool {
    let typed_len = typed.chars().count();
    if typed_len == 0 || suggestion.chars().count() < typed_len {
        return false;
    }
    if !typed.chars().any(is_arabic_letter) {
        return false;
    }
    let prefix: String = suggestion.chars().take(typed_len).collect();
    normalize_arabic(typed) == normalize_arabic(&prefix) && typed != prefix
}

/// Letters to type when accepting `suggestion` after `typed` was entered.
///
/// The suggestion list is lowercase, so the suffix follows the typed case:
/// `hel` + `hello` → `lo`, `Hel` + `hello` → `lo` (gives `Hello`) and
/// `HEL` + `hello` → `LO` (gives `HELLO`). Only a prefix whose letters are all
/// uppercase uppercases the suffix; mixed case (`hEL`) keeps the lowercase
/// suffix (`hELlo`). An empty or equal-length result means there is nothing
/// to add, and a prefix without letters leaves the suffix lowercase.
pub fn completion_suffix(typed: &str, suggestion: &str) -> String {
    let typed_len = typed.chars().count();
    if typed_len == 0 || suggestion.chars().count() <= typed_len {
        return String::new();
    }
    let rest: String = suggestion.chars().skip(typed_len).collect();
    let letters: Vec<char> = typed.chars().filter(|ch| ch.is_alphabetic()).collect();
    if !letters.is_empty() && letters.iter().all(|ch| ch.is_ascii_uppercase()) {
        rest.to_ascii_uppercase()
    } else {
        rest
    }
}

/// Tracks the word currently being typed through Kibo clicks.
///
/// Kibo cannot read the focused field, so the word is rebuilt from the keys
/// the user clicked: letters append, Backspace removes, and any other text
/// (space, punctuation, emoji) or control key (Enter, Tab, arrows) ends it.
/// Arabic diacritics are kept in `raw` only, so a Backspace over a diacritic
/// removes just the mark and the tracked word stays in sync with the field.
#[derive(Debug, Default, Clone)]
pub struct WordTracker {
    /// Base letters of the current word (diacritics stripped).
    word: String,
    /// What was actually typed for the current word, including diacritics.
    raw: String,
    /// When the word last changed; used to cancel stale words after a pause.
    last_input: Option<Instant>,
    /// Set after a timeout dropped a word: the user may still be typing that
    /// word, so no new suggestions are made until the nearest separator.
    stale: bool,
}

impl WordTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// The word typed so far (empty when no word is in progress).
    pub fn word(&self) -> &str {
        &self.word
    }

    /// True after a timeout dropped a word and before the next separator.
    pub fn stale(&self) -> bool {
        self.stale
    }

    /// Number of characters actually typed for the current word, including
    /// Arabic diacritics: what a replacement must erase from the field.
    pub fn raw_len(&self) -> usize {
        self.raw.chars().count()
    }

    /// Feed text that was typed into the app. Non-word characters end the
    /// current word; very long runs are dropped instead of growing forever.
    pub fn on_text(&mut self, text: &str) {
        for ch in text.chars() {
            if is_arabic_mark(ch) {
                if !self.raw.is_empty() {
                    self.raw.push(ch);
                }
                continue;
            }
            if !is_word_char(ch) {
                self.on_break();
                continue;
            }
            if self.stale {
                // Mid-word after a timeout: wait for a separator instead of
                // tracking only the tail of the word (the `somethe` bug).
                continue;
            }
            if self.word.chars().count() >= MAX_WORD_CHARS {
                self.on_break();
            }
            self.raw.push(ch);
            self.word.push(ch);
        }
        self.touch();
    }

    fn touch(&mut self) {
        self.last_input = if self.word.is_empty() {
            None
        } else {
            Some(Instant::now())
        };
    }

    /// Cancel the tracked word when it has not changed for [`WORD_TIMEOUT`].
    /// Returns true when a word was dropped.
    pub fn expire(&mut self, now: Instant) -> bool {
        if self.word.is_empty() {
            return false;
        }
        let Some(last) = self.last_input else {
            return false;
        };
        if now.saturating_duration_since(last) >= WORD_TIMEOUT {
            // Drop the word but stay silent until the next separator, so a
            // suffix is never built from part of a word.
            self.word.clear();
            self.raw.clear();
            self.last_input = None;
            self.stale = true;
            true
        } else {
            false
        }
    }

    /// Remove the last character (a full Unicode scalar) after Backspace.
    /// Removing a diacritic leaves the base word unchanged.
    pub fn on_backspace(&mut self) {
        match self.raw.pop() {
            Some(ch) if is_arabic_mark(ch) => {}
            Some(_) => {
                self.word.pop();
            }
            None => {}
        }
        self.touch();
    }

    /// End the current word (Enter, Tab, arrows, Delete, separator, page
    /// switch...). Also ends the silent period after a timeout.
    pub fn on_break(&mut self) {
        self.word.clear();
        self.raw.clear();
        self.last_input = None;
        self.stale = false;
    }

    /// Accept the completion `suggestion` for the current word.
    ///
    /// The missing letters are appended to both the base word and the raw text
    /// (so diacritics already typed stay in the raw text and remain in sync
    /// with the field: `مَر` + `مرحبا` → raw `مَرحبا`, word `مرحبا`). Returns
    /// the letters to type; empty when there is nothing to add.
    pub fn accept_suggestion(&mut self, suggestion: &str) -> String {
        if self.stale {
            return String::new();
        }
        // `suggestion` comes from the word data (data file or embedded copy,
        // words of at most `MAX_WORD_CHARS`) and is longer than the tracked
        // word, so the word cannot pass the cap and the raw text stays in sync
        // with what is injected.
        let rest = completion_suffix(&self.word, suggestion);
        self.word.push_str(&rest);
        self.raw.push_str(&rest);
        self.touch();
        rest
    }

    /// Replace the tracked word with `suggestion` when accepting by
    /// replacement (the typed prefix differs in Arabic hamza forms).
    pub fn replace_with(&mut self, suggestion: &str) {
        if self.stale {
            return;
        }
        self.word = suggestion.to_string();
        self.raw = suggestion.to_string();
        self.touch();
    }

    /// Up to `max` suggestions for the current word.
    pub fn suggestions(&self, max: usize) -> Vec<String> {
        if self.stale {
            return Vec::new();
        }
        suggestions_for(&self.word, max)
    }

    /// Up to `max` suggestions for the current word, including personal
    /// dictionary words.
    pub fn suggestions_with(&self, max: usize, extra: &[String]) -> Vec<String> {
        if self.stale {
            return Vec::new();
        }
        suggestions_with(&self.word, max, extra)
    }

    /// Up to `max` suggestions ranked with learned usage counts.
    pub fn suggestions_ranked(&self, max: usize, extra: &[String], usage: &Usage) -> Vec<String> {
        if self.stale {
            return Vec::new();
        }
        suggestions_ranked(&self.word, max, extra, usage)
    }
}

#[cfg(test)]
#[path = "suggest_tests.rs"]
mod tests;
