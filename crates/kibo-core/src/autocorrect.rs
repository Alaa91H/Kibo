//! Optional autocorrect for words typed with Kibo (ADR-0018).
//!
//! Off by default (`keyboard.autocorrect`). When enabled, a word of three or
//! more letters is corrected as the user types a separator (space or
//! punctuation) only when the built-in lists give exactly one candidate:
//!
//! * the word is not itself in the list;
//! * Arabic: if another spelling of the same word exists after the suggestion
//!   folds (hamza forms, `ى`/`ي`, `ة`/`ه`), that single spelling is used
//!   (`انا` → `أنا`, `علي` → `على`);
//! * otherwise a single list word one edit away is used (one insertion,
//!   deletion, substitution or adjacent swap: `teh` → `the`, `كاتب` →
//!   `كتاب`).
//!
//! Two or more candidates mean no correction, so ambiguous words are left
//! alone. The lists come from `kibo_core::worddata`; no network is used.

use crate::suggest::normalize_arabic;
use crate::translate::is_arabic_letter;
use crate::worddata::{arabic_words, english_words};

/// Shortest word that can be autocorrected.
pub const MIN_AUTOCORRECT_CHARS: usize = 3;

/// The single correction for `word`, or `None` when the word is already in
/// a list, has no candidate, or has more than one.
pub fn correction_for(word: &str) -> Option<String> {
    let word = word.trim();
    if word.chars().count() < MIN_AUTOCORRECT_CHARS {
        return None;
    }
    if word.chars().any(is_arabic_letter) {
        let words = arabic_words();
        if words.iter().any(|candidate| candidate == word) {
            return None;
        }
        let typed = normalize_arabic(word);
        let folded: Vec<&String> = words
            .iter()
            .filter(|candidate| normalize_arabic(candidate) == typed)
            .collect();
        if !folded.is_empty() {
            return match folded.as_slice() {
                [only] => Some((*only).clone()),
                _ => None,
            };
        }
        let candidates: Vec<&String> = words
            .iter()
            .filter(|candidate| osa_distance(&typed, &normalize_arabic(candidate)) == 1)
            .collect();
        match candidates.as_slice() {
            [only] => Some((*only).clone()),
            _ => None,
        }
    } else {
        if !word.chars().all(|ch| ch.is_ascii_alphabetic()) {
            return None;
        }
        let typed = word.to_ascii_lowercase();
        let words = english_words();
        if words.iter().any(|candidate| candidate == &typed) {
            return None;
        }
        let candidates: Vec<&String> = words
            .iter()
            .filter(|candidate| osa_distance(&typed, candidate) == 1)
            .collect();
        match candidates.as_slice() {
            [only] => Some((*only).clone()),
            _ => None,
        }
    }
}

/// Optimal string alignment distance (insert, delete, substitute or swap two
/// adjacent characters each count as one edit).
pub(crate) fn osa_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (rows, cols) = (a.len() + 1, b.len() + 1);
    let mut table = vec![vec![0usize; cols]; rows];
    for (i, row) in table.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in table[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..rows {
        for j in 1..cols {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (table[i - 1][j] + 1)
                .min(table[i][j - 1] + 1)
                .min(table[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(table[i - 2][j - 2] + 1);
            }
            table[i][j] = best;
        }
    }
    table[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_typos_are_corrected_only_when_unique() {
        assert_eq!(correction_for("teh").as_deref(), Some("the"));
        assert_eq!(correction_for("adn").as_deref(), Some("and"));
        assert_eq!(correction_for("thier").as_deref(), Some("their"));
        assert_eq!(correction_for("taht").as_deref(), Some("that"));
        assert_eq!(correction_for("Teh").as_deref(), Some("the"));
        // Real words, short words and ambiguous typos stay as typed.
        assert_eq!(correction_for("the"), None);
        assert_eq!(correction_for("hello"), None);
        assert_eq!(correction_for("hel"), None);
        assert_eq!(correction_for("hte"), None);
        assert_eq!(correction_for("waht"), None);
        assert_eq!(correction_for("te"), None);
        assert_eq!(correction_for("123"), None);
    }

    #[test]
    fn arabic_typos_and_spelling_are_corrected_only_when_unique() {
        assert_eq!(correction_for("كاتب").as_deref(), Some("كتاب"));
        assert_eq!(correction_for("مدرست").as_deref(), Some("مدرسة"));
        assert_eq!(correction_for("علي").as_deref(), Some("على"));
        assert_eq!(correction_for("انا").as_deref(), Some("أنا"));
        assert_eq!(correction_for("اخر").as_deref(), Some("آخر"));
        assert_eq!(correction_for("كلمه").as_deref(), Some("كلمة"));
        // A word already in the list is never changed, and one ambiguous
        // typo is left alone.
        assert_eq!(correction_for("كتاب"), None);
        assert_eq!(correction_for("مرحبا"), None);
        assert_eq!(correction_for("على"), None);
        assert_eq!(correction_for("هاذا"), None);
    }

    #[test]
    fn osa_distance_counts_adjacent_swaps_as_one_edit() {
        assert_eq!(osa_distance("teh", "the"), 1);
        assert_eq!(osa_distance("adn", "and"), 1);
        assert_eq!(osa_distance("كتاب", "كاتب"), 1);
        assert_eq!(osa_distance("hello", "hello"), 0);
        assert_eq!(osa_distance("hel", "help"), 1);
        assert_eq!(osa_distance("hel", "hello"), 2);
    }
}
