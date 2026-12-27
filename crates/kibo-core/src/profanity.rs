//! Local profanity filter (ADR-0018).
//!
//! The filter is a small project-owned list of stems. A word is filtered
//! when its normalized form (Latin lowercase; Arabic harakat, hamza forms,
//! `ى`/`ي` and `ة`/`ه` folded, as in suggestions) equals a stem or is a stem
//! plus a short common suffix (`fuck` also filters `fucking`, `قحب` also
//! filters `قحبة`). Only listed suffixes count, so unrelated words that
//! merely start with a stem (`pissarro`, `class`, `assassin`, `كتاب`,
//! `زبون`) stay allowed.
//!
//! Filtered words are never shown as suggestions and cannot be added to the
//! personal dictionary. No network is used.

use crate::suggest::normalize_arabic;
use crate::translate::is_arabic_letter;

/// English stems (already lowercase).
const EN_STEMS: &[&str] = &[
    "asshole",
    "bastard",
    "bitch",
    "bullshit",
    "cunt",
    "dick",
    "faggot",
    "fuck",
    "motherfuck",
    "nigger",
    "piss",
    "porn",
    "pussi",
    "pussy",
    "shit",
    "slut",
    "whore",
];

/// Arabic stems (already in normalized form: no harakat, `ة` written as `ه`).
const AR_STEMS: &[&str] = &["شرموط", "قحب", "عاهر", "زاني", "خرا", "خراء", "طيز", "نيك"];
/// English suffixes that may follow a stem.
const EN_SUFFIXES: &[&str] = &[
    "", "s", "es", "ed", "er", "ers", "ing", "in", "y", "ty", "ies", "ier", "iest", "ting",
];
/// Arabic suffixes that may follow a stem (normalized, `ة` written as `ه`).
const AR_SUFFIXES: &[&str] = &["", "ه", "ات", "ين", "ون", "ان", "تين", "هات"];

/// True when `word` is on the profanity filter list (a stem, optionally with
/// one of the listed suffixes).
pub fn is_blocked(word: &str) -> bool {
    let word = word.trim();
    if word.is_empty() {
        return false;
    }
    let (normalized, stems, suffixes) = if word.chars().any(is_arabic_letter) {
        (normalize_arabic(word), AR_STEMS, AR_SUFFIXES)
    } else {
        (word.to_ascii_lowercase(), EN_STEMS, EN_SUFFIXES)
    };
    stems.iter().any(|stem| {
        normalized
            .strip_prefix(stem)
            .is_some_and(|rest| suffixes.contains(&rest))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worddata::{arabic_words, english_words};

    #[test]
    fn blocks_english_and_arabic_variants() {
        for word in [
            "fuck",
            "FUCK",
            "fucking",
            "Fucker",
            "motherfucker",
            "shit",
            "shitty",
            "shitting",
            "bitch",
            "bitches",
            "asshole",
            "assholes",
            "cunt",
            "whore",
            "whores",
            "bastard",
            "porn",
            "pussy",
            "pussies",
            "slut",
        ] {
            assert!(is_blocked(word), "{word}");
        }
        for word in [
            "شرموطة",
            "شرموط",
            "قحبة",
            "قحبه",
            "قَحْبَة",
            "قحبات",
            "عاهرة",
            "زانية",
            "خراء",
            "طيز",
            "نيك",
        ] {
            assert!(is_blocked(word), "{word}");
        }
    }

    #[test]
    fn ordinary_words_stay_allowed() {
        for word in [
            "class",
            "assassin",
            "hello",
            "the",
            "dictionary",
            "kitchen",
            "pissar",
            "pissarro",
            "puss",
            "slumber",
        ] {
            assert!(!is_blocked(word), "{word}");
        }
        for word in [
            "كتاب",
            "زبون",
            "مرحبا",
            "جملة",
            "ديك",
            "دولة",
            "شركة",
            "علي",
            "خارج",
        ] {
            assert!(!is_blocked(word), "{word}");
        }
    }

    #[test]
    fn built_in_lists_pass_the_filter() {
        for word in english_words().iter().chain(arabic_words().iter()) {
            assert!(!is_blocked(word), "built-in word filtered: {word}");
        }
    }
}
