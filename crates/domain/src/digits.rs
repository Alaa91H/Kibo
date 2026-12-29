//! Digits rules (ADR-0015; keyboard display/injection part superseded by
//! ADR-0027).
//!
//! Western digits `0123456789` are the default (`keyboard.digit_style =
//! "latin"`). `keyboard.digit_style = "arabic"` is an explicit opt-in that
//! lets pure keyboard digit keys show and type Arabic-Indic digits (U+0660–
//! U+0669) when the active layout uses Arabic script; [`styled_digits`],
//! [`arabic_indic_digits`] and [`is_digit_text`] support that path.
//!
//! Internal text — suggestions, translation, the panel, the clipboard (on save
//! and on paste), dictionary input, voice input, emoji/kaomoji text and
//! user-added text — still passes through [`latin_digits`] before Kibo stores,
//! displays or types it, so Arabic-Indic (U+0660–U+0669) and Extended
//! Arabic-Indic/Persian (U+06F0–U+06F9) digits are converted there.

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

/// Convert every Latin digit `0`–`9` in `text` to the matching Arabic-Indic
/// digit `٠`–`٩`. Other characters are unchanged. Used only for keyboard
/// digit keys when the user picks Arabic-Indic digits for an Arabic-script
/// layout; internal storage, clipboard, translation and suggestions stay Latin.
pub fn arabic_indic_digits(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '0'..='9' => char::from_u32(ARABIC_INDIC_ZERO + (ch as u32 - '0' as u32)).unwrap_or(ch),
            _ => ch,
        })
        .collect()
}

/// Style digit text for the keyboard: Latin digits when `arabic` is false,
/// Arabic-Indic digits when it is true. Non-digit characters are unchanged and
/// existing Arabic-Indic digits are normalized first so the result is stable.
pub fn styled_digits(text: &str, arabic: bool) -> String {
    let latin = latin_digits(text);
    if arabic {
        arabic_indic_digits(&latin)
    } else {
        latin
    }
}

/// True when `text` has at least one digit and every character is an ASCII
/// digit or an Arabic-Indic digit (U+0660–U+0669). Keyboard digit keys use
/// this to keep Arabic-Indic digits when that style is active.
pub fn is_digit_text(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|ch| {
            ch.is_ascii_digit()
                || (ARABIC_INDIC_ZERO..=ARABIC_INDIC_ZERO + 9).contains(&(ch as u32))
        })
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
mod tests;
