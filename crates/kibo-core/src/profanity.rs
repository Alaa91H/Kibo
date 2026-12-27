//! Local profanity filter (ADR-0018).
//!
//! The filter is a small project-owned list of stems. A word is filtered
//! when a script projection of it (Latin lowercase; Arabic harakat, hamza
//! forms, `ى`/`ي` and `ة`/`ه` folded, as in suggestions) equals a stem or is
//! a stem plus a short common suffix (`fuck` also filters `fucking`, `قحب`
//! also filters `قحبة`). Only listed suffixes count, so unrelated words
//! (`class`, `assassin`, `pissarro`, `dicker`, `كتاب`, `زبون`, `ديك`) stay
//! allowed. The list is illustrative: compounds and forms that are neither a
//! stem nor a stem plus a listed suffix are not covered.
//!
//! Filtered words are never shown as suggestions and cannot be added to the
//! personal dictionary. No network is used.

use crate::arabic::normalize_arabic;
use crate::translate::is_arabic_letter;

/// English stems (already lowercase).
const EN_STEMS: &[&str] = &[
    "asshole",
    "bastard",
    "bitch",
    "bullshit",
    "bullshitter",
    "cunt",
    "dickhead",
    "faggot",
    "fuck",
    "fuckhead",
    "motherfuck",
    "nigger",
    "piss",
    "porn",
    "pussi",
    "pussy",
    "shit",
    "shithead",
    "slut",
    "whore",
];

/// Arabic stems (already in normalized form: no harakat, `ة` written as `ه`).
const AR_STEMS: &[&str] = &[
    "شرموط",
    "شراميط",
    "عرص",
    "قحب",
    "عاهر",
    "زاني",
    "خرا",
    "خراء",
    "طيز",
    "نيك",
];

/// English suffixes that may follow a stem.
const EN_SUFFIXES: &[&str] = &[
    "", "s", "es", "ed", "er", "ers", "ing", "in", "y", "ty", "ies", "ier", "iest", "ting",
];

/// Arabic suffixes that may follow a stem (normalized, `ة` written as `ه`).
const AR_SUFFIXES: &[&str] = &["", "ه", "ات", "ين", "ون", "ان", "تين", "هات"];

fn matches(normalized: &str, stems: &[&str], suffixes: &[&str]) -> bool {
    stems.iter().any(|stem| {
        normalized
            .strip_prefix(stem)
            .is_some_and(|rest| suffixes.contains(&rest))
    })
}

/// True when `word` is on the profanity filter list (a stem, optionally with
/// one of the listed suffixes). Latin and Arabic letter runs are checked
/// separately, so a mixed-script word such as `fuckش` is still filtered even
/// though the personal dictionary refuses such words.
pub fn is_blocked(word: &str) -> bool {
    let word = word.trim();
    if word.is_empty() {
        return false;
    }
    let latin: String = word
        .chars()
        .filter(|ch| ch.is_ascii_alphabetic())
        .map(|ch| ch.to_ascii_lowercase())
        .collect();
    let arabic: String = normalize_arabic(
        &word
            .chars()
            .filter(|ch| is_arabic_letter(*ch) || crate::arabic::is_arabic_mark(*ch))
            .collect::<String>(),
    );
    (!latin.is_empty() && matches(&latin, EN_STEMS, EN_SUFFIXES))
        || (!arabic.is_empty() && matches(&arabic, AR_STEMS, AR_SUFFIXES))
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
            "fuckhead",
            "fuckheads",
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
            "dickhead",
            "shithead",
            "bullshitter",
            "fuckش",
            "شرموطa",
        ] {
            assert!(is_blocked(word), "{word}");
        }
        for word in [
            "شرموطة",
            "شرموط",
            "شراميط",
            "عرص",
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
            "dicker",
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
