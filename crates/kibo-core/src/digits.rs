//! Fixed digits rule (ADR-0015): Kibo types and displays only the Latin digits
//! `0123456789`. Arabic-Indic (U+0660–U+0669) and Extended Arabic-Indic /
//! Persian (U+06F0–U+06F9) digits are converted at every entry point. There is
//! no toggle.
//!
//! Text typed through the keys, suggestions, translation, the panel, the
//! clipboard (on save and on paste) and user-added text must pass through
//! [`latin_digits`] before Kibo stores, displays or types it.

/// First code point of the Arabic-Indic digit block (`٠`).
const ARABIC_INDIC_ZERO: u32 = 0x0660;
/// First code point of the Extended Arabic-Indic digit block (`۰`).
const EXTENDED_ARABIC_INDIC_ZERO: u32 = 0x06F0;

/// True for an Arabic-Indic (U+0660–U+0669) or Extended Arabic-Indic
/// (U+06F0–U+06F9) digit, which Kibo must never type or show.
pub fn is_forbidden_digit(ch: char) -> bool {
    let code = ch as u32;
    (ARABIC_INDIC_ZERO..=ARABIC_INDIC_ZERO + 9).contains(&code)
        || (EXTENDED_ARABIC_INDIC_ZERO..=EXTENDED_ARABIC_INDIC_ZERO + 9).contains(&code)
}

/// True when `text` contains an Arabic-Indic or Extended Arabic-Indic digit.
pub fn has_forbidden_digit(text: &str) -> bool {
    text.chars().any(is_forbidden_digit)
}

/// Convert every Arabic-Indic and Extended Arabic-Indic digit in `text` to the
/// matching Latin digit `0`–`9`. Other characters are unchanged, so calling
/// this more than once gives the same result.
pub fn latin_digits(text: &str) -> String {
    text.chars().map(latin_digit_char).collect()
}

fn latin_digit_char(ch: char) -> char {
    let code = ch as u32;
    let offset = if (ARABIC_INDIC_ZERO..=ARABIC_INDIC_ZERO + 9).contains(&code) {
        code - ARABIC_INDIC_ZERO
    } else if (EXTENDED_ARABIC_INDIC_ZERO..=EXTENDED_ARABIC_INDIC_ZERO + 9).contains(&code) {
        code - EXTENDED_ARABIC_INDIC_ZERO
    } else {
        return ch;
    };
    (b'0' + offset as u8) as char
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_twenty_forbidden_digits_map_to_latin_digits() {
        let arabic_indic =
            "\u{0660}\u{0661}\u{0662}\u{0663}\u{0664}\u{0665}\u{0666}\u{0667}\u{0668}\u{0669}";
        let extended =
            "\u{06F0}\u{06F1}\u{06F2}\u{06F3}\u{06F4}\u{06F5}\u{06F6}\u{06F7}\u{06F8}\u{06F9}";
        assert_eq!(latin_digits(arabic_indic), "0123456789");
        assert_eq!(latin_digits(extended), "0123456789");
        for ch in arabic_indic.chars().chain(extended.chars()) {
            assert!(is_forbidden_digit(ch), "U+{:04X}", ch as u32);
            assert!(has_forbidden_digit(&ch.to_string()));
        }
        assert_eq!(latin_digits("0123456789"), "0123456789");
    }

    #[test]
    fn conversion_is_idempotent_and_keeps_other_characters() {
        let mixed = "العدد ١٢٣ والعدد ۴۵۶ ثم abc 789، علامة ٠٩.";
        let once = latin_digits(mixed);
        assert_eq!(once, "العدد 123 والعدد 456 ثم abc 789، علامة 09.");
        assert_eq!(latin_digits(&once), once);
        assert!(!has_forbidden_digit(&once));
        assert!(has_forbidden_digit(mixed));
        assert_eq!(latin_digits(""), "");
        // Adjacent code points just outside the two blocks stay untouched.
        assert_eq!(
            latin_digits("\u{065F}\u{066A}\u{06EF}\u{06FA}"),
            "\u{065F}\u{066A}\u{06EF}\u{06FA}"
        );
    }
}
