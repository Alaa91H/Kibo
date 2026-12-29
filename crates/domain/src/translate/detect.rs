use super::*;

pub(crate) fn is_arabic_letter(ch: char) -> bool {
    ch.is_alphabetic()
        && matches!(
            ch as u32,
            0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
        )
}

pub(crate) fn is_latin_letter(ch: char) -> bool {
    ch.is_alphabetic() && matches!(ch as u32, 0x0041..=0x005A | 0x0061..=0x007A | 0x00C0..=0x024F)
}

/// Scripts counted by the local detector (TL-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Script {
    Latin,
    Arabic,
    Cyrillic,
    Greek,
    Hebrew,
    Devanagari,
    Bengali,
    Gurmukhi,
    Gujarati,
    Tamil,
    Telugu,
    Kannada,
    Malayalam,
    Sinhala,
    Thai,
    Lao,
    Myanmar,
    Khmer,
    Georgian,
    Armenian,
    Ethiopic,
    Han,
    Kana,
    Hangul,
}

pub(crate) fn script_of(ch: char) -> Option<Script> {
    if is_latin_letter(ch) {
        return Some(Script::Latin);
    }
    if is_arabic_letter(ch) {
        return Some(Script::Arabic);
    }
    let code = ch as u32;
    let script = match code {
        0x0370..=0x03FF | 0x1F00..=0x1FFF => Script::Greek,
        0x0400..=0x052F => Script::Cyrillic,
        0x0590..=0x05FF => Script::Hebrew,
        0x0900..=0x097F => Script::Devanagari,
        0x0980..=0x09FF => Script::Bengali,
        0x0A00..=0x0A7F => Script::Gurmukhi,
        0x0A80..=0x0AFF => Script::Gujarati,
        0x0B80..=0x0BFF => Script::Tamil,
        0x0C00..=0x0C7F => Script::Telugu,
        0x0C80..=0x0CFF => Script::Kannada,
        0x0D00..=0x0D7F => Script::Malayalam,
        0x0D80..=0x0DFF => Script::Sinhala,
        0x0E00..=0x0E7F => Script::Thai,
        0x0E80..=0x0EFF => Script::Lao,
        0x1000..=0x109F => Script::Myanmar,
        0x1780..=0x17FF => Script::Khmer,
        0x10A0..=0x10FF => Script::Georgian,
        0x0530..=0x058F => Script::Armenian,
        0x1200..=0x137F => Script::Ethiopic,
        0x3040..=0x30FF | 0x31F0..=0x31FF => Script::Kana,
        0xAC00..=0xD7AF | 0x1100..=0x11FF => Script::Hangul,
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0xF900..=0xFAFF => Script::Han,
        _ => return None,
    };
    Some(script)
}

pub(crate) fn arabic_script_language(text: &str) -> &'static str {
    let mut persian = 0usize;
    let mut urdu = 0usize;
    let mut pashto = 0usize;
    let mut sindhi = 0usize;
    for ch in text.chars() {
        match ch {
            'ٺ' | 'ٿ' | 'ڀ' | 'ٻ' | 'ڄ' | 'ڃ' | 'ڇ' | 'ڌ' | 'ڙ' | 'ڦ' => sindhi += 2,
            'ټ' | 'ډ' | 'ړ' | 'ږ' | 'ښ' | 'ګ' | 'ڼ' | 'ۍ' => pashto += 2,
            'ٹ' | 'ڈ' | 'ڑ' | 'ں' | 'ھ' | 'ہ' | 'ے' | 'ۓ' | 'ۃ' | 'ۂ' => urdu += 2,
            'پ' | 'چ' | 'ژ' | 'گ' | 'ک' | 'ی' => persian += 1,
            _ => {}
        }
    }
    if sindhi >= 2 && sindhi >= pashto && sindhi >= urdu && sindhi >= persian {
        "sd"
    } else if pashto >= 2 && pashto >= urdu && pashto >= persian {
        "ps"
    } else if urdu >= 2 && urdu >= persian {
        "ur"
    } else if persian >= 1 {
        "fa"
    } else {
        "ar"
    }
}

pub(crate) fn cyrillic_language(text: &str) -> &'static str {
    let has = |chars: &[char]| text.chars().any(|ch| chars.contains(&ch));
    if has(&['ә', 'ғ', 'қ', 'ң', 'ұ', 'һ', 'Ә', 'Ғ', 'Қ', 'Ң', 'Ұ', 'Һ']) {
        "kk"
    } else if has(&['ө', 'ү', 'Ө', 'Ү']) && has(&['ң', 'Ң']) {
        "ky"
    } else if has(&['ө', 'ү', 'Ө', 'Ү']) {
        "mn"
    } else if has(&['ғ', 'қ', 'ҳ', 'ҷ', 'Ғ', 'Қ', 'Ҳ', 'Ҷ']) {
        "tg"
    } else if has(&['і', 'ї', 'є', 'ґ', 'І', 'Ї', 'Є', 'Ґ']) {
        "uk"
    } else if has(&['ђ', 'ј', 'љ', 'њ', 'ћ', 'џ', 'Ђ', 'Ј', 'Љ', 'Њ', 'Ћ', 'Џ']) {
        "sr"
    } else if has(&['ѓ', 'ќ', 'ѕ', 'Ѓ', 'Ќ', 'Ѕ']) {
        "mk"
    } else {
        "ru"
    }
}

/// Local script detection used for the "auto" source (TL-09).
///
/// The dominant script picks the language: Latin goes to English, Arabic
/// script uses Persian/Urdu/Pashto/Sindhi letter hints and otherwise Arabic,
/// Cyrillic uses Ukrainian/Serbian/Macedonian/Kazakh/Kyrgyz/Mongolian/Tajik
/// hints and otherwise Russian, and each other supported script maps to its
/// language. Text without letters yields `None`, so the caller can ask for
/// `--from`.
pub fn detect(text: &str) -> Option<&'static Language> {
    use std::collections::HashMap;
    let mut counts: HashMap<u8, usize> = HashMap::new();
    for ch in text.chars() {
        if let Some(script) = script_of(ch) {
            *counts.entry(script as u8).or_insert(0) += 1;
        }
    }
    // Majority script; on a tie Arabic wins over Latin so mixed Arabic/Latin
    // input keeps working as before, and kana wins over Han for Japanese.
    let priority = |script: u8| match script {
        1 => 100, // Arabic
        0 => 90,  // Latin
        22 => 20, // Kana
        21 => 10, // Han
        _ => 5,
    };
    let (best, _) = counts
        .iter()
        .max_by_key(|(script, count)| (**count, priority(**script)))?;
    let script = match *best {
        0 => Script::Latin,
        1 => Script::Arabic,
        2 => Script::Cyrillic,
        3 => Script::Greek,
        4 => Script::Hebrew,
        5 => Script::Devanagari,
        6 => Script::Bengali,
        7 => Script::Gurmukhi,
        8 => Script::Gujarati,
        9 => Script::Tamil,
        10 => Script::Telugu,
        11 => Script::Kannada,
        12 => Script::Malayalam,
        13 => Script::Sinhala,
        14 => Script::Thai,
        15 => Script::Lao,
        16 => Script::Myanmar,
        17 => Script::Khmer,
        18 => Script::Georgian,
        19 => Script::Armenian,
        20 => Script::Ethiopic,
        21 => Script::Han,
        22 => Script::Kana,
        23 => Script::Hangul,
        _ => return None,
    };
    let code = match script {
        Script::Latin => crate::translate_detect::detect_latin(text),
        Script::Arabic => arabic_script_language(text),
        Script::Cyrillic => cyrillic_language(text),
        Script::Greek => "el",
        Script::Hebrew => "he",
        Script::Devanagari => "hi",
        Script::Bengali => "bn",
        Script::Gurmukhi => "pa",
        Script::Gujarati => "gu",
        Script::Tamil => "ta",
        Script::Telugu => "te",
        Script::Kannada => "kn",
        Script::Malayalam => "ml",
        Script::Sinhala => "si",
        Script::Thai => "th",
        Script::Lao => "lo",
        Script::Myanmar => "my",
        Script::Khmer => "km",
        Script::Georgian => "ka",
        Script::Armenian => "hy",
        Script::Ethiopic => "am",
        Script::Kana => "ja",
        Script::Han => {
            // Japanese text usually mixes kanji with kana; pure Han is Chinese.
            if text.chars().any(|ch| script_of(ch) == Some(Script::Kana)) {
                "ja"
            } else {
                crate::translate_detect::detect_han(text)
            }
        }
        Script::Hangul => "ko",
    };
    language(code)
}
