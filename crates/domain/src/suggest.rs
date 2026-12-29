//! Local word-completion suggestions for the keyboard (WA-01, WA-03 partial).
//!
//! Built-in word lists live in `data/` files (see `domain::worddata`), with a
//! copy built into the binary as fallback, and the English and Arabic frequency
//! lists (`domain::freq`) add common completions: no network, no telemetry,
//! no keystroke log. Candidates are 2 to [`MAX_WORD_CHARS`] characters long, so
//! a suggestion always fits the tracker cap, and only complete the word that
//! the user is typing with Kibo. This is not a spell checker and not a grammar
//! checker.

use std::cmp::Reverse;
use std::time::Duration;

pub use crate::arabic::is_arabic_mark;
pub(crate) use crate::arabic::normalize_arabic;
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

/// True for characters that belong to the tracked word buffer.
pub fn is_word_char(ch: char) -> bool {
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
/// (`extra`, normalized by `domain::dictionary`) under the same matching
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

#[cfg(test)]
mod tests;
