// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
// SPDX-FileCopyrightText: KBoard contributors (https://github.com/DevL0rd/KBoard)
// Source: KBoard typing behavior (text shortcuts, nearby-key corrections and
// double-space period), commit 5988781c8ad207cbcb4b1868e92897cb771ff18c
// (GPL-3.0-only). Rust implementation written for Kibo; no KBoard code copied.
//! Typing aids for the KBoard port (Phase K2): sentence state, double-space
//! period, capitalization, text shortcuts and nearby-key corrections.
//!
//! The logic is pure and lives here without GTK. The app calls it from
//! `press_text` and from the suggestion bar.

use crate::arabic::normalize_arabic;
use crate::profanity::is_blocked;
use crate::suggest::is_arabic_mark;
use crate::translate::{is_arabic_letter, is_latin_letter};

/// Text that replaces the first space when a second space follows a word.
pub const DOUBLE_SPACE_TEXT: &str = ". ";

/// Punctuation marks tidied by [`punctuation_spacing`].
const PUNCTUATION_SPACING_MARKS: &[char] = &['.', ',', '!', '?', ';', ':', '،', '؛', '؟'];

/// True for the single characters that end a tracked word: a space or a
/// sentence separator.
pub fn is_word_separator(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(
        (chars.next(), chars.next()),
        (Some(ch), None) if matches!(ch, ' ' | '.' | ',' | '!' | '?' | '،' | '؛' | ':' | ';')
    )
}

/// Default text shortcuts: typed word (without separator) and expansion.
const SHORTCUTS: &[(&str, &str)] = &[
    ("brb", "Be right back"),
    ("idk", "I don't know"),
    ("omw", "On my way!"),
    ("pls", "Please"),
    ("thx", "Thanks"),
    ("ty", "Thank you"),
    ("انشاءالله", "إن شاء الله"),
    ("الحمدلله", "الحمد لله"),
    ("ماشاءالله", "ما شاء الله"),
];

/// One previous typing state used by Backspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AidState {
    trailing_space: bool,
    auto_space: bool,
    sentence_start: bool,
    last_word_char: bool,
}

const AID_HISTORY_LIMIT: usize = 128;

/// Sentence state rebuilt from typed text only (no access to the field).
/// It keeps a short history of states so Backspace and word replacement keep
/// the double-space and sentence-start state in sync with the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypingAid {
    trailing_space: bool,
    /// True after an automatic replacement ended with `mark + " "` (double
    /// space period or smart punctuation), so the next mark can tidy it too.
    auto_space: bool,
    sentence_start: bool,
    last_word_char: bool,
    history: Vec<AidState>,
}

impl Default for TypingAid {
    fn default() -> Self {
        Self {
            trailing_space: false,
            auto_space: false,
            sentence_start: true,
            last_word_char: false,
            history: Vec::new(),
        }
    }
}

impl TypingAid {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn trailing_space(&self) -> bool {
        self.trailing_space
    }

    pub fn sentence_start(&self) -> bool {
        self.sentence_start
    }

    /// True after double-space or punctuation spacing left `mark + " "`.
    pub fn auto_space(&self) -> bool {
        self.auto_space
    }

    /// Mark that the latest replacement ended with an automatic space.
    pub fn mark_auto_space(&mut self) {
        self.auto_space = true;
    }

    fn record(&mut self) {
        if self.history.len() >= AID_HISTORY_LIMIT {
            self.history.remove(0);
        }
        self.history.push(AidState {
            trailing_space: self.trailing_space,
            auto_space: self.auto_space,
            sentence_start: self.sentence_start,
            last_word_char: self.last_word_char,
        });
    }

    /// Feed text that reached the field. Sentence enders set sentence start;
    /// a single space after a word arms the double-space period; letters and
    /// digits clear it.
    pub fn on_text(&mut self, text: &str) {
        for ch in text.chars() {
            self.record();
            self.auto_space = false;
            match ch {
                ' ' | '\t' => {
                    self.trailing_space = self.last_word_char;
                    self.last_word_char = false;
                }
                '.' | '!' | '?' | '؟' => {
                    self.sentence_start = true;
                    self.trailing_space = false;
                    self.last_word_char = false;
                }
                ch if is_latin_letter(ch) || is_arabic_letter(ch) || ch.is_ascii_digit() => {
                    self.trailing_space = false;
                    self.sentence_start = false;
                    self.last_word_char = true;
                }
                _ => {
                    self.trailing_space = false;
                    self.last_word_char = false;
                }
            }
        }
    }

    /// Undo one character in the typing state (Backspace or Replace).
    pub fn on_backspace(&mut self) {
        if let Some(prev) = self.history.pop() {
            self.trailing_space = prev.trailing_space;
            self.auto_space = prev.auto_space;
            self.sentence_start = prev.sentence_start;
            self.last_word_char = prev.last_word_char;
        } else {
            self.trailing_space = false;
            self.auto_space = false;
            self.last_word_char = false;
            self.sentence_start = true;
        }
    }

    /// Undo `count` characters in the typing state.
    pub fn remove_chars(&mut self, count: usize) {
        for _ in 0..count {
            self.on_backspace();
        }
    }

    /// Clear the sentence-start state and history (page change, hide,
    /// explicit break).
    pub fn reset_sentence(&mut self) {
        self.sentence_start = true;
        self.trailing_space = false;
        self.auto_space = false;
        self.last_word_char = false;
        self.history.clear();
    }
}

/// True when typing a single space should replace the previous space with a
/// period and a space (KBoard double-space period).
/// Smart punctuation spacing: when a single punctuation mark is typed right
/// after one trailing space (`hello .`), return the replacement `mark + " "`
/// so the stray space before the mark is removed and the next word still has
/// a space after the mark. Returns `None` for other input, at sentence start
/// and after two or more spaces. Matches KBoard's smart punctuation behavior
/// for the marks below, extended with Arabic punctuation.
pub fn punctuation_spacing(aid: &TypingAid, text: &str) -> Option<String> {
    let mut chars = text.chars();
    let mark = chars.next()?;
    if chars.next().is_some() || !PUNCTUATION_SPACING_MARKS.contains(&mark) {
        return None;
    }
    if !aid.trailing_space() && !aid.auto_space() {
        return None;
    }
    Some(format!("{mark} "))
}

pub fn is_double_space(aid: &TypingAid, text: &str) -> bool {
    aid.trailing_space() && text == " "
}

/// First Latin lowercase letter made uppercase when sentence capitalization
/// applies; any other single-key text is unchanged.
pub fn apply_sentence_case(aid: &TypingAid, enabled: bool, text: &str) -> String {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) if enabled && aid.sentence_start() && ch.is_ascii_lowercase() => {
            ch.to_ascii_uppercase().to_string()
        }
        _ => text.to_string(),
    }
}

/// Expansion for `word` when it is a text shortcut, keeping the typed case
/// for Latin shortcuts.
pub fn shortcut_for(word: &str) -> Option<String> {
    let trimmed = word.trim();
    if trimmed.chars().count() < 2 {
        return None;
    }
    if trimmed.chars().any(is_arabic_letter) {
        if trimmed.chars().any(is_arabic_mark) {
            return None;
        }
        let key = normalize_arabic(trimmed);
        return SHORTCUTS
            .iter()
            .find(|(short, _)| *short == key)
            .map(|(_, long)| (*long).to_string());
    }
    if !trimmed.chars().all(|ch| ch.is_ascii_alphabetic()) {
        return None;
    }
    let key = trimmed.to_ascii_lowercase();
    SHORTCUTS
        .iter()
        .find(|(short, _)| *short == key)
        .map(|(_, long)| match_case(trimmed, long))
}

fn match_case(typed: &str, fix: &str) -> String {
    let letters: Vec<char> = typed.chars().filter(|ch| ch.is_alphabetic()).collect();
    if !letters.is_empty() && letters.iter().all(|ch| ch.is_ascii_uppercase()) {
        return fix.to_ascii_uppercase();
    }
    let mut chars = typed.chars();
    if matches!(chars.next(), Some(first) if first.is_ascii_uppercase()) {
        let mut fix_chars = fix.chars();
        return match fix_chars.next() {
            Some(first) => first.to_ascii_uppercase().to_string() + fix_chars.as_str(),
            None => String::new(),
        };
    }
    fix.to_string()
}

const QWERTY: &[&str] = &["qwertyuiop", "asdfghjkl", "zxcvbnm"];
const ARABIC_ROWS: &[&str] = &["ضصثقفغعهخحج", "شسيبلاتنمكط", "ئءؤرلاىةوزظ"];

fn neighbors(rows: &[&str], ch: char) -> Vec<char> {
    let mut out = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        let chars: Vec<char> = row.chars().collect();
        if let Some(c) = chars.iter().position(|&x| x == ch) {
            if c > 0 {
                out.push(chars[c - 1]);
            }
            if c + 1 < chars.len() {
                out.push(chars[c + 1]);
            }
            for dr in [-1isize, 1] {
                let nr = r as isize + dr;
                if nr >= 0 && (nr as usize) < rows.len() {
                    let other: Vec<char> = rows[nr as usize].chars().collect();
                    if !other.is_empty() {
                        out.push(other[c.min(other.len() - 1)]);
                        if dr < 0 && c > 0 && c - 1 < other.len() {
                            out.push(other[c - 1]);
                        }
                    }
                }
            }
        }
    }
    out.retain(|&x| x != ch);
    out.sort_unstable();
    out.dedup();
    out
}

/// All one-key edits (neighbor substitution and adjacent transposition) of
/// `word`, lowercased for Latin and unchanged for Arabic.
pub fn nearby_candidates(word: &str) -> Vec<String> {
    let chars: Vec<char> = word.chars().collect();
    if chars.len() < 3 {
        return Vec::new();
    }
    let arabic = chars.iter().any(|&c| is_arabic_letter(c));
    let (rows, lower): (&[&str], Vec<char>) = if arabic {
        (ARABIC_ROWS, chars.clone())
    } else if chars.iter().all(|c| c.is_ascii_alphabetic()) {
        (
            QWERTY,
            chars.iter().map(|c| c.to_ascii_lowercase()).collect(),
        )
    } else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for i in 0..lower.len() {
        for alt in neighbors(rows, lower[i]) {
            let mut cand = lower.clone();
            cand[i] = alt;
            out.push(cand.iter().collect::<String>());
        }
        if i + 1 < lower.len() {
            let mut cand = lower.clone();
            cand.swap(i, i + 1);
            out.push(cand.iter().collect::<String>());
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Best nearby-key correction for a misspelled word, or `None` when the word
/// is already known or no valid neighbor exists. English uses the frequency
/// list; Arabic uses the Arabic frequency list (ranking candidates by count
/// and preferring the corpus spelling) with the built-in word list as a
/// fallback.
pub fn nearby_correction(word: &str) -> Option<String> {
    let trimmed = word.trim();
    if trimmed.chars().count() < 3 {
        return None;
    }
    if trimmed.chars().any(is_arabic_letter) {
        if trimmed.chars().any(is_arabic_mark) {
            return None;
        }
        // A correctly spelled word in the Hunspell dictionary is never
        // corrected (`data/hunspell/ar.aff`/`ar.dic`).
        if crate::hunspell::is_known_word(trimmed) {
            return None;
        }
        let words = crate::worddata::arabic_words();
        let wanted = normalize_arabic(trimmed);
        if let Some(preferred) = crate::freq::preferred_arabic(trimmed) {
            if preferred == trimmed {
                return None;
            }
            if !is_blocked(&preferred) {
                return Some(preferred);
            }
        }
        if let Some(folded) = words.iter().find(|w| {
            crate::arabic::equals_normalized(w, &wanted)
                && w.as_str() != trimmed
                && !is_blocked(w.as_str())
        }) {
            return Some(folded.clone());
        }
        if words
            .iter()
            .any(|w| crate::arabic::equals_normalized(w, &wanted))
        {
            return None;
        }
        // Prefer the most frequent single transposition or substitution in
        // the Arabic frequency list, then fall back to the built-in list.
        let mut best: Option<(String, u64)> = None;
        let mut fallback: Option<String> = None;
        for cand in nearby_candidates(trimmed) {
            if is_blocked(&cand) || cand.is_empty() {
                continue;
            }
            let count = crate::freq::arabic_frequency(&cand);
            if count > 0 {
                let shown = crate::freq::preferred_arabic(&cand).unwrap_or_else(|| cand.clone());
                if !is_blocked(&shown) && best.as_ref().is_none_or(|(_, top)| count > *top) {
                    best = Some((shown, count));
                }
            } else if fallback.is_none()
                && words
                    .iter()
                    .any(|w| normalize_arabic(w) == normalize_arabic(&cand))
            {
                fallback = Some(cand);
            }
        }
        return best.map(|(word, _)| word).or(fallback);
    }
    if !trimmed.chars().all(|ch| ch.is_ascii_alphabetic()) {
        return None;
    }
    if crate::hunspell::is_known_word(trimmed) || crate::freq::is_known_english(trimmed) {
        return None;
    }
    let mut best: Option<(String, u64)> = None;
    for cand in nearby_candidates(trimmed) {
        if is_blocked(&cand) {
            continue;
        }
        let count = crate::freq::english_frequency(&cand);
        if count > 0 && best.as_ref().is_none_or(|(_, top)| count > *top) {
            best = Some((cand, count));
        }
    }
    best.map(|(word, _)| match_case(trimmed, &word))
}

#[cfg(test)]
mod tests;
