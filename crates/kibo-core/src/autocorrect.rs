//! Optional autocorrect for words typed with Kibo (ADR-0018).
//!
//! Off by default (`keyboard.autocorrect`). When enabled, a word from the
//! curated typo table is corrected as the user types a separator (space or
//! punctuation). Only listed typos of three or more letters are changed, so
//! real words and names (`dog`, `red`, `car`, `علي`, `كاتب`, `حالكم`) are
//! never rewritten. Latin case is kept: `Teh` → `The`, `TEH` → `THE`.
//!
//! The tables are small and project-owned; no network is used.

use std::time::Duration;

use crate::suggest::{is_arabic_mark, normalize_arabic};
use crate::translate::is_arabic_letter;

/// Shortest listed typo that can be corrected.
pub const MIN_AUTOCORRECT_CHARS: usize = 3;
/// How long one immediate Backspace can undo an autocorrect.
pub const UNDO_TIMEOUT: Duration = Duration::from_secs(5);

/// Common English typos (lowercase keys) and their corrections.
const EN_TYPOS: &[(&str, &str)] = &[
    ("adn", "and"),
    ("becuase", "because"),
    ("beleive", "believe"),
    ("definately", "definitely"),
    ("freind", "friend"),
    ("hte", "the"),
    ("jsut", "just"),
    ("occured", "occurred"),
    ("recieve", "receive"),
    ("seperate", "separate"),
    ("taht", "that"),
    ("teh", "the"),
    ("thier", "their"),
    ("untill", "until"),
    ("waht", "what"),
    ("wich", "which"),
];

/// Common Arabic typos and misspellings (normalized keys) and corrections.
const AR_TYPOS: &[(&str, &str)] = &[
    ("انا", "أنا"),
    ("جديده", "جديدة"),
    ("جميله", "جميلة"),
    ("ساعه", "ساعة"),
    ("صغيره", "صغيرة"),
    ("صفحه", "صفحة"),
    ("طويله", "طويلة"),
    ("قديمه", "قديمة"),
    ("قصيره", "قصيرة"),
    ("كبيره", "كبيرة"),
    ("كلمه", "كلمة"),
    ("لاكن", "لكن"),
    ("مدرسه", "مدرسة"),
    ("هاذا", "هذا"),
    ("هاذه", "هذه"),
];

/// The correction for `word` when it is in the curated typo table, else
/// `None`. Arabic words with diacritics are left alone; English case is kept.
pub fn correction_for(word: &str) -> Option<String> {
    let word = word.trim();
    if word.chars().count() < MIN_AUTOCORRECT_CHARS {
        return None;
    }
    if word.chars().any(is_arabic_letter) {
        if word.chars().any(is_arabic_mark) {
            return None;
        }
        let key = normalize_arabic(word);
        AR_TYPOS
            .iter()
            .find(|(typo, _)| *typo == key)
            .map(|(_, fix)| (*fix).to_string())
    } else if word.chars().all(|ch| ch.is_ascii_alphabetic()) {
        let key = word.to_ascii_lowercase();
        EN_TYPOS
            .iter()
            .find(|(typo, _)| *typo == key)
            .map(|(_, fix)| match_case(word, fix))
    } else {
        None
    }
}

/// Keep the typed case: all uppercase gives an uppercase fix, an initial
/// uppercase gives a capitalized fix, everything else stays lowercase.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_typos_are_corrected_and_case_is_kept() {
        assert_eq!(correction_for("teh").as_deref(), Some("the"));
        assert_eq!(correction_for("adn").as_deref(), Some("and"));
        assert_eq!(correction_for("thier").as_deref(), Some("their"));
        assert_eq!(correction_for("Teh").as_deref(), Some("The"));
        assert_eq!(correction_for("TEH").as_deref(), Some("THE"));
        assert_eq!(correction_for("tEh").as_deref(), Some("the"));
        assert_eq!(correction_for("recieve").as_deref(), Some("receive"));
    }

    #[test]
    fn ordinary_words_and_unlisted_input_are_never_changed() {
        for word in [
            "the",
            "hello",
            "dog",
            "bed",
            "red",
            "car",
            "pen",
            "ten",
            "walk",
            "tree",
            "bad",
            "keys",
            "code",
            "play",
            "hel",
            "waht",
            "te",
            "123",
            "two words",
        ] {
            // `waht` is in the table; every other word here must stay as typed.
            let expected = if word == "waht" { Some("what") } else { None };
            assert_eq!(correction_for(word).as_deref(), expected, "{word}");
        }
    }

    #[test]
    fn arabic_typos_are_corrected_and_other_words_stay() {
        assert_eq!(correction_for("هاذا").as_deref(), Some("هذا"));
        assert_eq!(correction_for("هاذه").as_deref(), Some("هذه"));
        assert_eq!(correction_for("مدرسه").as_deref(), Some("مدرسة"));
        assert_eq!(correction_for("كلمه").as_deref(), Some("كلمة"));
        assert_eq!(correction_for("انا").as_deref(), Some("أنا"));
        // Names, real words and words with diacritics are left alone.
        for word in [
            "علي",
            "كاتب",
            "حالكم",
            "أمس",
            "جملة",
            "كتاب",
            "مرحبا",
            "مَدْرَسَة",
            "هاذا.",
        ] {
            assert_eq!(correction_for(word), None, "{word}");
        }
    }
}
