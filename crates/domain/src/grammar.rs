//! Curated non-blocking writing hints (completion plan Phase 5).
//!
//! Kibo shows short, optional hints for a small list of common mistakes and
//! offers diacritics (tashkeel) for common Arabic words. This is **not** a
//! full grammar checker: every entry is a project-owned curated pair, so a
//! hint is only returned when the typed word or phrase matches a table entry
//! exactly (case-insensitive for Latin, folded for Arabic). Nothing is typed
//! automatically; the caller decides how to show or accept a hint.

use crate::arabic::normalize_arabic;

/// Longest text tail inspected by [`hint_for`] (characters).
pub const MAX_TAIL_CHARS: usize = 120;

/// What kind of hint a [`Hint`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintKind {
    /// A common misspelling (`recieve`).
    Spelling,
    /// A common wording/phrase mistake (`could of`).
    Grammar,
    /// Diacritics (tashkeel) offered for an undiacritized Arabic word.
    Tashkeel,
}

impl HintKind {
    /// Stable name used in logs.
    pub fn label(self) -> &'static str {
        match self {
            HintKind::Spelling => "spelling",
            HintKind::Grammar => "grammar",
            HintKind::Tashkeel => "tashkeel",
        }
    }
}

/// One curated hint: what was matched and the suggested replacement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hint {
    /// Canonical table entry that matched (`could of`, `ان شاء الله`, `كلمه`).
    pub found: &'static str,
    /// Suggested replacement (`could have`, `إن شاء الله`, `كَلِمَة`).
    pub suggestion: &'static str,
    /// Kind of hint.
    pub kind: HintKind,
}

/// Curated common-mistake pairs: `(typed, suggestion)`.
///
/// Entries without a space are matched against one completed word; entries
/// with spaces are matched against the end of the recent text at a word
/// boundary. This list is intentionally small and project-owned.
pub const GRAMMAR_HINTS: &[(&str, &str)] = &[
    // English phrases.
    ("could of", "could have"),
    ("would of", "would have"),
    ("should of", "should have"),
    ("must of", "must have"),
    // English words.
    ("alot", "a lot"),
    ("recieve", "receive"),
    ("seperate", "separate"),
    ("definately", "definitely"),
    ("occured", "occurred"),
    ("untill", "until"),
    ("dont", "don't"),
    ("doesnt", "doesn't"),
    ("cant", "can't"),
    ("im", "I'm"),
    ("thier", "their"),
    // Arabic phrases.
    ("انشاء الله", "إن شاء الله"),
    ("ان شاء الله", "إن شاء الله"),
    // Arabic words.
    ("بأذن الله", "بإذن الله"),
    ("لاكن", "لكن"),
    ("ولاكن", "ولكن"),
    ("أنشاء", "إنشاء"),
    ("الذى", "الذي"),
    ("التى", "التي"),
    ("هاذا", "هذا"),
    ("هاذه", "هذه"),
    ("مسؤل", "مسؤول"),
    ("شئ", "شيء"),
];

/// Curated tashkeel (diacritics) for common Arabic words: `(plain, diacritized)`.
///
/// Only words written without any diacritics are matched. Lookup tries the
/// exact spelling first and then the folded form, so `كلمه` also finds
/// `كَلِمَة`. Words outside this table are never guessed.
pub const TASHKEEL_HINTS: &[(&str, &str)] = &[
    ("كلمة", "كَلِمَة"),
    ("كلمه", "كَلِمَة"),
    ("مدرسة", "مَدْرَسَة"),
    ("مدرسه", "مَدْرَسَة"),
    ("كتاب", "كِتَاب"),
    ("شكرا", "شُكْرًا"),
    ("مرحبا", "مَرْحَبًا"),
    ("السلام", "السَّلَام"),
    ("عليكم", "عَلَيْكُمْ"),
    ("لغة", "لُغَة"),
    ("لغه", "لُغَة"),
    ("العربية", "العَرَبِيَّة"),
    ("جميلة", "جَمِيلَة"),
    ("جميله", "جَمِيلَة"),
    ("بيت", "بَيْت"),
    ("قلم", "قَلَم"),
    ("طعام", "طَعَام"),
    ("ماء", "مَاء"),
    ("صباح", "صَبَاح"),
    ("مساء", "مَسَاء"),
    ("لغتنا", "لُغَتُنَا"),
    ("العالم", "العَالَم"),
];

/// True when `word` already contains at least one Arabic diacritic.
pub fn has_tashkeel(word: &str) -> bool {
    word.chars().any(|ch| {
        matches!(
            ch as u32,
            0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED
        )
    })
}

fn is_arabic(text: &str) -> bool {
    text.chars().any(|ch| {
        matches!(
            ch as u32,
            0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
        )
    })
}

/// Collapse runs of whitespace into single spaces and trim.
fn squeeze(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for ch in text.trim().chars() {
        if ch.is_whitespace() {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            space = false;
            out.push(ch);
        }
    }
    out
}

/// Keep at most the last [`MAX_TAIL_CHARS`] characters of `text`.
fn tail_window(text: &str) -> String {
    let count = text.chars().count();
    if count <= MAX_TAIL_CHARS {
        return text.to_string();
    }
    text.chars().skip(count - MAX_TAIL_CHARS).collect()
}

fn compare_key(text: &str) -> String {
    if is_arabic(text) {
        normalize_arabic(text)
    } else {
        text.to_lowercase()
    }
}

/// True when `haystack` ends with `needle` and the character before the match
/// is a word boundary (start of text or not a letter/digit).
fn ends_at_boundary(haystack: &str, needle: &str) -> bool {
    let Some(start) = haystack.len().checked_sub(needle.len()) else {
        return false;
    };
    if !haystack.is_char_boundary(start) || !haystack.ends_with(needle) {
        return false;
    }
    match haystack[..start].chars().next_back() {
        None => true,
        Some(ch) => !ch.is_alphanumeric() && ch != '_',
    }
}

/// Match a multi-word curated phrase at the end of `tail`.
pub fn phrase_hint(tail: &str) -> Option<Hint> {
    if tail.trim().is_empty() {
        return None;
    }
    let window = squeeze(&tail_window(tail));
    let haystack = compare_key(&window);
    let mut best: Option<(&'static str, &'static str)> = None;
    for (found, suggestion) in GRAMMAR_HINTS {
        if !found.contains(' ') {
            continue;
        }
        let needle = compare_key(found);
        if ends_at_boundary(&haystack, &needle)
            && best.is_none_or(|(_, prev)| needle.len() > compare_key(prev).len())
        {
            best = Some((found, suggestion));
        }
    }
    best.map(|(found, suggestion)| Hint {
        found,
        suggestion,
        kind: HintKind::Grammar,
    })
}

/// Match one completed word against the single-word curated pairs.
impl Hint {
    fn grammar(found: &'static str, suggestion: &'static str) -> Self {
        Self {
            found,
            suggestion,
            kind: if found.contains(' ') {
                HintKind::Grammar
            } else {
                HintKind::Spelling
            },
        }
    }
}

/// Match one completed word against the single-word curated entries.
pub fn word_hint(word: &str) -> Option<Hint> {
    let word = squeeze(word);
    if word.is_empty() || word.contains(' ') {
        return None;
    }
    let key = compare_key(&word);
    for (found, suggestion) in GRAMMAR_HINTS {
        if found.contains(' ') {
            continue;
        }
        if compare_key(found) == key {
            return Some(Hint::grammar(found, suggestion));
        }
    }
    None
}

/// Offer the tashkeel form of an undiacritized Arabic word.
///
/// Lookup tries the exact spelling first, then the folded spelling. Words
/// that already carry diacritics, or that are not in [`TASHKEEL_HINTS`],
/// return `None`.
pub fn tashkeel_for(word: &str) -> Option<&'static str> {
    let word = word.trim();
    if word.is_empty() || word.contains(' ') || has_tashkeel(word) || !is_arabic(word) {
        return None;
    }
    if let Some((_, diacritized)) = TASHKEEL_HINTS.iter().find(|(plain, _)| *plain == word) {
        return Some(diacritized);
    }
    let folded = normalize_arabic(word);
    TASHKEEL_HINTS
        .iter()
        .find(|(plain, _)| normalize_arabic(plain) == folded)
        .map(|(_, diacritized)| *diacritized)
}

/// Match the recent typed text (or its last word) against all curated hints:
/// phrases first, then words, then tashkeel for undiacritized Arabic words.
pub fn hint_for(tail: &str) -> Option<Hint> {
    if tail.trim().is_empty() {
        return None;
    }
    if let Some(hint) = phrase_hint(tail) {
        return Some(hint);
    }
    let window = squeeze(&tail_window(tail));
    let word = window.rsplit(' ').next().unwrap_or("");
    if word.is_empty() {
        return None;
    }
    if let Some(hint) = word_hint(word) {
        return Some(hint);
    }
    tashkeel_for(word).map(|suggestion| Hint {
        found: word_hint_placeholder(word),
        suggestion,
        kind: HintKind::Tashkeel,
    })
}

/// Return the matching table entry for a tashkeel hint so `found` stays
/// `&'static str` (the canonical plain spelling from the table).
fn word_hint_placeholder(word: &str) -> &'static str {
    let folded = normalize_arabic(word);
    TASHKEEL_HINTS
        .iter()
        .find(|(plain, _)| *plain == word)
        .or_else(|| {
            TASHKEEL_HINTS
                .iter()
                .find(|(plain, _)| normalize_arabic(plain) == folded)
        })
        .map(|(plain, _)| *plain)
        .unwrap_or("")
}

/// Keep the capitalization of `typed` in `suggestion` (Latin only).
///
/// An all-uppercase typed word of at least two letters gives an uppercase
/// suggestion (`ALOT` -> `A LOT`); a capitalized typed word capitalizes the
/// first letter of the suggestion (`Recieve` -> `Receive`); otherwise the
/// suggestion is returned unchanged. Arabic text is never case-changed.
pub fn apply_hint_case(typed: &str, suggestion: &str) -> String {
    let latin: Vec<char> = typed
        .chars()
        .filter(|ch| ch.is_ascii_alphabetic())
        .collect();
    if latin.is_empty() {
        return suggestion.to_string();
    }
    if latin.len() >= 2 && latin.iter().all(|ch| ch.is_ascii_uppercase()) {
        return suggestion.to_uppercase();
    }
    let starts_upper = typed
        .chars()
        .find(|ch| ch.is_ascii_alphabetic())
        .is_some_and(|ch| ch.is_ascii_uppercase());
    if starts_upper {
        let mut chars = suggestion.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().chain(chars).collect(),
            None => String::new(),
        }
    } else {
        suggestion.to_string()
    }
}

#[cfg(test)]
mod tests;
