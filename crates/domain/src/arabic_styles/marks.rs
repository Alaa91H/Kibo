//! Tashkeel marks, Arabizi maps and shared character helpers.

use super::*;

pub(super) fn is_arabic_letter(ch: char) -> bool {
    matches!(ch as u32, 0x0621..=0x064A | 0x066E..=0x06D3 | 0x06FA..=0x06FF)
}

pub(super) fn is_arabic_haraka(ch: char) -> bool {
    matches!(ch as u32, 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED | 0x0640)
}

pub(super) fn is_arabic_text(text: &str) -> bool {
    text.chars().any(is_arabic_letter)
}

/// Vowel cycle used by dense tashkeel. Vowels alternate so words look fully
/// vocalised; letters that do not take a following vowel keep a sukun.
pub(super) fn dense_mark(ch: char, index: usize) -> &'static str {
    match ch {
        'ا' | 'أ' | 'إ' | 'آ' | 'و' | 'ؤ' | 'ي' | 'ئ' | 'ى' | 'ة' => {
            if index % 3 == 0 {
                "\u{0652}"
            } else {
                ""
            }
        }
        _ => ["\u{064E}", "\u{0650}", "\u{064F}", "\u{0651}\u{064E}"][index % 4],
    }
}

pub(super) fn quranic_mark(index: usize) -> &'static str {
    ["\u{06E1}", "\u{06E2}", "\u{06D6}", "\u{06E5}"][index % 4]
}

/// Ornate word frame, or `None` for other styles.
pub(super) fn frame_word(style: &str, word: &str) -> Option<String> {
    match style {
        STYLE_ORNATE_ROSES => Some(format!("✿{word}✿")),
        STYLE_ORNATE_STARS => Some(format!("✦{word}✦")),
        STYLE_ORNATE_QURAN => Some(format!("﴿{word}﴾")),
        _ => None,
    }
}

/// Arabic sample shown instead of a localized name that has no Arabic letters,
/// so every picker row still shows the writing of its style.
pub(super) fn preview_sample(style: &str) -> &'static str {
    match style {
        STYLE_TASHKEEL_DENSE => "تشكيل كثيف",
        STYLE_TASHKEEL_QURANIC => "تشكيل قرآني",
        STYLE_TASHKEEL_LIGHT => "تشكيل خفيف",
        STYLE_ARABIZI_DIGITS => "عربيزي بالأرقام",
        STYLE_ARABIZI_LETTERS => "عربيزي بالحروف",
        STYLE_ELONGATED => "تمديد الكلمات",
        STYLE_ORNATE_ROSES => "كلمات مزخرفة بالزهور",
        STYLE_ORNATE_STARS => "كلمات مزخرفة بالنجوم",
        STYLE_ORNATE_QURAN => "كلمات بين أقواس قرآنية",
        STYLE_DIALECT_EGYPTIAN | STYLE_DIALECT_GULF | STYLE_DIALECT_LEVANTINE => "ماذا تريد الآن",
        _ => "",
    }
}

pub(super) fn arabizi_digit(ch: char) -> char {
    match ch {
        'ء' | 'أ' | 'إ' | 'آ' => '2',
        'ؤ' | 'و' => 'w',
        'ع' => '3',
        'غ' => '4',
        'ح' | 'ه' | 'ة' => '7',
        'خ' => '5',
        'ج' => 'j',
        'د' => 'd',
        'ذ' => '4',
        'ر' => 'r',
        'ز' => 'z',
        'س' => 's',
        'ش' => '4',
        'ص' | 'ض' => '9',
        'ط' | 'ظ' => '6',
        'ث' | 'ق' => '8',
        'ف' => 'f',
        'ك' => 'k',
        'ل' => 'l',
        'م' => 'm',
        'ن' => 'n',
        'ى' | 'ي' | 'ئ' => 'y',
        'ب' => 'b',
        'ت' => 't',
        'ا' => 'a',
        'پ' => 'p',
        'چ' => 'c',
        'ژ' => 'j',
        'گ' => 'g',
        _ => ch,
    }
}

pub(super) fn arabizi_letter(ch: char) -> char {
    match ch {
        'ا' | 'أ' | 'إ' | 'آ' => 'a',
        'ب' => 'b',
        'ت' => 't',
        'ث' => 's',
        'ج' => 'j',
        'ح' | 'ه' => 'h',
        'خ' => 'k',
        'د' => 'd',
        'ذ' => 'z',
        'ر' => 'r',
        'ز' => 'z',
        'س' => 's',
        'ش' | 'چ' => 'c',
        'ص' => 's',
        'ض' => 'd',
        'ط' => 't',
        'ظ' => 'z',
        'ع' => 'a',
        'غ' => 'g',
        'ف' => 'f',
        'ق' => 'q',
        'ك' => 'k',
        'ل' => 'l',
        'م' => 'm',
        'ن' => 'n',
        'ة' => 'a',
        'و' | 'ؤ' => 'w',
        'ي' | 'ى' | 'ئ' => 'y',
        'ء' => 'e',
        'پ' => 'p',
        'ژ' => 'j',
        'گ' => 'g',
        _ => ch,
    }
}
