//! Local language hints for Latin and Han text.
//!
//! Script detection cannot tell Latin languages apart or Simplified from
//! Traditional Chinese, so this module scores common words and distinctive
//! letters for the main Latin-script languages and counts Traditional versus
//! Simplified-only Han characters. It is a heuristic for the `Auto` source
//! picker, not a full language identifier; unknown text falls back to English
//! (Latin) or Simplified Chinese (Han).

use std::sync::OnceLock;

/// Common words per Latin-script language, loaded from the data file.
const LATIN_WORDS_TSV: &str = include_str!("../../../data/translate/latin_words.tsv");

type WordTable = [(&'static str, Vec<&'static str>)];

fn latin_words() -> &'static WordTable {
    static TABLE: OnceLock<Vec<(&'static str, Vec<&'static str>)>> = OnceLock::new();
    TABLE.get_or_init(|| {
        LATIN_WORDS_TSV
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .filter_map(|line| {
                let (code, words) = line.split_once('\t')?;
                Some((code, words.split_whitespace().collect()))
            })
            .collect()
    })
}

fn char_bonus(code: &str, ch: char) -> i32 {
    match (code, ch) {
        ("fr", 'œ') => 8,
        ("es", 'ñ' | '¿' | '¡') => 8,
        ("pt", 'ã' | 'õ') => 8,
        ("de", 'ß') => 8,
        ("tr", 'ğ' | 'ı' | 'ş') => 5,
        ("az", 'ə') => 8,
        ("az", 'ğ' | 'ı' | 'ş') => 2,
        (
            "vi",
            'đ' | 'ơ' | 'ư' | 'ạ' | 'ả' | 'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ'
            | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ớ' | 'ờ' | 'ở' | 'ỡ'
            | 'ợ' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự',
        ) => 6,
        ("pl", 'ł' | 'ń' | 'ś' | 'ź' | 'ż') => 6,
        ("pl", 'ą' | 'ć' | 'ę') => 4,
        ("cs", 'ř' | 'ě' | 'ů') => 8,
        ("sk", 'ľ' | 'ĺ' | 'ŕ' | 'ô' | 'ď' | 'ť' | 'ň') => 8,
        ("hu", 'ő' | 'ű') => 8,
        ("ro", 'ș' | 'ț' | 'ş' | 'ţ') => 8,
        ("da" | "no", 'æ' | 'ø' | 'å') => 4,
        ("et", 'õ') => 8,
        ("lv", 'ā' | 'ē' | 'ī' | 'ū' | 'ķ' | 'ļ' | 'ņ' | 'ģ') => 5,
        ("lt", 'ė' | 'į' | 'ų') => 6,
        ("is", 'þ' | 'ð') => 10,
        ("is", 'æ' | 'ö') => 2,
        _ => 0,
    }
}

/// Best Latin-script language guess; falls back to English when no word or
/// letter hints are found.
pub(crate) fn detect_latin(text: &str) -> &'static str {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .collect();
    let mut best = ("en", 0);
    for (code, stopwords) in latin_words() {
        let mut score = 0;
        for word in &words {
            if stopwords.iter().any(|stop| stop == word) {
                score += 2;
            }
        }
        for ch in lower.chars() {
            score += char_bonus(code, ch);
        }
        if score > best.1 {
            best = (code, score);
        }
    }
    best.0
}

/// Common Traditional-only Han characters (their Simplified forms differ).
const TRADITIONAL_HAN: &str = "體臺灣門車書國語這說對時間開關學點麼樣來會個為與從後進過還讓請鍵盤設輸寫選擇顯隱轉換電腦網頁資訊應用謝嗎們麼";
/// Common Simplified-only Han characters (their Traditional forms differ).
const SIMPLIFIED_HAN: &str = "体台湾门车书国语这说对时间开关学点么样来会个为与从后进过还让请键盘设输写选择显隐转换电脑网页资讯应用谢吗们";

/// Simplified vs Traditional Chinese guess from Han characters; defaults to
/// Simplified (`zh`) when neither set appears.
pub(crate) fn detect_han(text: &str) -> &'static str {
    let mut traditional = 0i32;
    let mut simplified = 0i32;
    for ch in text.chars() {
        if TRADITIONAL_HAN.contains(ch) {
            traditional += 1;
        }
        if SIMPLIFIED_HAN.contains(ch) {
            simplified += 1;
        }
    }
    if traditional > simplified {
        "zh-tw"
    } else {
        "zh"
    }
}

#[cfg(test)]
#[path = "translate_detect_tests.rs"]
mod tests;
