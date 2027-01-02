//! Arabic writing styles applied to typed text.
//!
//! Character styles transform each key as it is typed (tashkeel variants,
//! Arabizi and tatweel elongation). Word styles transform a completed word
//! when a separator is typed (ornate frames, three dialect vocabularies and
//! the Arabized English transliteration), so the text stays readable while
//! typing and becomes styled on space.

/// Config value for the unmodified Arabic keyboard.
pub const STYLE_OFF: &str = "off";
/// Dense tashkeel: every Arabic letter receives a haraka.
pub const STYLE_TASHKEEL_DENSE: &str = "tashkeel_dense";
/// Quranic-style marks: dense tashkeel with small high decoration marks.
pub const STYLE_TASHKEEL_QURANIC: &str = "tashkeel_quranic";
/// Light tashkeel: a mark on every second letter.
pub const STYLE_TASHKEEL_LIGHT: &str = "tashkeel_light";
/// Arabizi with chat digits (2, 3, 5, 6, 7, 9).
pub const STYLE_ARABIZI_DIGITS: &str = "arabizi_digits";
/// Arabizi with Latin letters (kh, gh, sh, th, dh, aa).
pub const STYLE_ARABIZI_LETTERS: &str = "arabizi_letters";
/// Stretched words using tatweel (ـ).
pub const STYLE_ELONGATED: &str = "elongated";
/// Ornate word frames (flower, star, Quranic brackets).
pub const STYLE_ORNATE_ROSES: &str = "ornate_roses";
pub const STYLE_ORNATE_STARS: &str = "ornate_stars";
pub const STYLE_ORNATE_QURAN: &str = "ornate_quran";
/// Arabized English: English words written in Arabic letters.
pub const STYLE_ARABIZED_ENGLISH: &str = "arabized_english";
/// Distinctive dialect word choices (Egyptian, Gulf, Levantine).
pub const STYLE_DIALECT_EGYPTIAN: &str = "dialect_egyptian";
pub const STYLE_DIALECT_GULF: &str = "dialect_gulf";
pub const STYLE_DIALECT_LEVANTINE: &str = "dialect_levantine";

/// Every accepted `keyboard.arabic_style` value, in list order.
pub const STYLES: [&str; 14] = [
    STYLE_OFF,
    STYLE_TASHKEEL_DENSE,
    STYLE_TASHKEEL_QURANIC,
    STYLE_TASHKEEL_LIGHT,
    STYLE_ARABIZI_DIGITS,
    STYLE_ARABIZI_LETTERS,
    STYLE_ELONGATED,
    STYLE_ORNATE_ROSES,
    STYLE_ORNATE_STARS,
    STYLE_ORNATE_QURAN,
    STYLE_ARABIZED_ENGLISH,
    STYLE_DIALECT_EGYPTIAN,
    STYLE_DIALECT_GULF,
    STYLE_DIALECT_LEVANTINE,
];

/// True for styles that decorate or replace a whole word on a separator.
pub fn is_word_style(style: &str) -> bool {
    matches!(
        style,
        STYLE_ORNATE_ROSES
            | STYLE_ORNATE_STARS
            | STYLE_ORNATE_QURAN
            | STYLE_ARABIZED_ENGLISH
            | STYLE_DIALECT_EGYPTIAN
            | STYLE_DIALECT_GULF
            | STYLE_DIALECT_LEVANTINE
    )
}

/// True for styles that transliterate Latin (English) words, so they apply on
/// Latin layouts as well instead of only on Arabic-script layouts.
pub fn applies_to_latin(style: &str) -> bool {
    style == STYLE_ARABIZED_ENGLISH
}

/// Compact label shown on the keyboard style button.
pub fn style_badge(style: &str) -> &'static str {
    match style {
        STYLE_TASHKEEL_DENSE => "تَشْ",
        STYLE_TASHKEEL_QURANIC => "قُرْ",
        STYLE_TASHKEEL_LIGHT => "تـ",
        STYLE_ARABIZI_DIGITS => "3r",
        STYLE_ARABIZI_LETTERS => "Ar",
        STYLE_ELONGATED => "ـ",
        STYLE_ORNATE_ROSES => "✿",
        STYLE_ORNATE_STARS => "✦",
        STYLE_ORNATE_QURAN => "﴿",
        STYLE_ARABIZED_ENGLISH => "En",
        STYLE_DIALECT_EGYPTIAN => "مص",
        STYLE_DIALECT_GULF => "خج",
        STYLE_DIALECT_LEVANTINE => "شا",
        _ => "أبج",
    }
}

/// True for a combining Arabic mark (haraka or Quranic decoration) that
/// belongs to the letter before it.
pub fn is_combining_mark(ch: char) -> bool {
    matches!(ch as u32, 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED)
}

mod arabized;
mod dialects;
mod marks;
mod tables;

pub use arabized::arabize_english;
use dialects::{EGYPTIAN_WORDS, GULF_WORDS, LEVANTINE_WORDS, dialect_preview, dialect_word};
use marks::{
    arabizi_digit, arabizi_letter, dense_mark, frame_word, is_arabic_haraka, is_arabic_letter,
    is_arabic_text, preview_sample, quranic_mark,
};

/// Apply a character style to one typed character or short string. `start` is
/// the number of letters already typed in the current word, so mark patterns
/// continue across keys instead of restarting on every key press. Word styles
/// leave the text unchanged here; they run in [`transform_word`] when a word
/// is completed.
pub fn transform_at(style: &str, text: &str, start: usize) -> String {
    if style == STYLE_OFF || style.is_empty() || is_word_style(style) || !is_arabic_text(text) {
        return text.to_string();
    }
    match style {
        STYLE_TASHKEEL_DENSE => {
            let mut out = String::new();
            let mut index = start;
            for ch in text.chars() {
                if is_arabic_haraka(ch) {
                    continue;
                }
                out.push(ch);
                if is_arabic_letter(ch) {
                    out.push_str(dense_mark(ch, index));
                    index += 1;
                }
            }
            out
        }
        STYLE_TASHKEEL_QURANIC => {
            let mut out = String::new();
            let mut index = start;
            for ch in text.chars() {
                if is_arabic_haraka(ch) {
                    continue;
                }
                out.push(ch);
                if is_arabic_letter(ch) {
                    out.push_str(dense_mark(ch, index));
                    if index % 2 == 0 {
                        out.push_str(quranic_mark(index));
                    }
                    index += 1;
                }
            }
            out
        }
        STYLE_TASHKEEL_LIGHT => {
            let mut out = String::new();
            let mut index = start;
            for ch in text.chars() {
                if is_arabic_haraka(ch) {
                    continue;
                }
                out.push(ch);
                if is_arabic_letter(ch) {
                    if index % 2 == 0 {
                        out.push_str(["\u{064E}", "\u{0650}", "\u{064F}"][index % 3]);
                    }
                    index += 1;
                }
            }
            out
        }
        STYLE_ARABIZI_DIGITS => text.chars().map(arabizi_digit).collect::<String>(),
        STYLE_ARABIZI_LETTERS => text.chars().map(arabizi_letter).collect::<String>(),
        STYLE_ELONGATED => {
            let mut out = String::new();
            let chars: Vec<char> = text.chars().collect();
            for (index, ch) in chars.iter().copied().enumerate() {
                out.push(ch);
                let connects_next = is_arabic_letter(ch)
                    && chars.get(index + 1).is_some_and(|n| is_arabic_letter(*n));
                if connects_next {
                    out.push('\u{0640}');
                }
            }
            out
        }
        _ => text.to_string(),
    }
}

/// Apply a character style to a standalone sample such as a style name in the
/// picker, starting the mark pattern at the first letter.
pub fn transform(style: &str, text: &str) -> String {
    transform_at(style, text, 0)
}

/// Apply a word style to a completed word. Ornate styles wrap the word in
/// decorative frames; dialect styles replace common standard words with their
/// Egyptian, Gulf or Levantine equivalent; the Arabized English style writes
/// English words in Arabic letters.
pub fn transform_word(style: &str, word: &str) -> String {
    if word.is_empty() {
        return word.to_string();
    }
    if style == STYLE_ARABIZED_ENGLISH {
        return arabize_english(word);
    }
    if let Some(framed) = frame_word(style, word) {
        return framed;
    }
    if !is_arabic_text(word) {
        return word.to_string();
    }
    match style {
        STYLE_DIALECT_EGYPTIAN => dialect_word(EGYPTIAN_WORDS, word),
        STYLE_DIALECT_GULF => dialect_word(GULF_WORDS, word),
        STYLE_DIALECT_LEVANTINE => dialect_word(LEVANTINE_WORDS, word),
        _ => word.to_string(),
    }
}

/// Localized style name written in the style itself, for the floating style
/// picker. Names without Arabic letters (English and other non-Arabic
/// locales) use a short Arabic sample so the row still shows the style's
/// writing; ornate frames wrap the localized name itself, and the Arabized
/// English row shows the English style name in Arabic script whichever
/// interface language is active.
pub fn preview_name(style: &str, name: &str) -> String {
    if style == STYLE_OFF || style.is_empty() {
        return name.to_string();
    }
    if style == STYLE_ARABIZED_ENGLISH {
        return if name.chars().any(|ch| ch.is_ascii_alphabetic()) {
            arabize_english(name)
        } else {
            arabize_english("Arabized English")
        };
    }
    if let Some(framed) = frame_word(style, name) {
        return framed;
    }
    if matches!(
        style,
        STYLE_DIALECT_EGYPTIAN | STYLE_DIALECT_GULF | STYLE_DIALECT_LEVANTINE
    ) {
        return dialect_preview(style, name);
    }
    if is_word_style(style) {
        return name.to_string();
    }
    let source = if is_arabic_text(name) {
        name
    } else {
        preview_sample(style)
    };
    transform(style, source)
}

#[cfg(test)]
mod tests;
