//! Arabic writing styles applied to typed text.
//!
//! Character styles transform each key as it is typed (tashkeel variants,
//! Arabizi and tatweel elongation). Word styles transform a completed word
//! when a separator is typed (ornate frames and three dialect vocabularies),
//! so the text stays readable while typing and becomes styled on space.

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
/// Distinctive dialect word choices (Egyptian, Gulf, Levantine).
pub const STYLE_DIALECT_EGYPTIAN: &str = "dialect_egyptian";
pub const STYLE_DIALECT_GULF: &str = "dialect_gulf";
pub const STYLE_DIALECT_LEVANTINE: &str = "dialect_levantine";

/// Every accepted `keyboard.arabic_style` value, in cycle order.
pub const STYLES: [&str; 13] = [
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
            | STYLE_DIALECT_EGYPTIAN
            | STYLE_DIALECT_GULF
            | STYLE_DIALECT_LEVANTINE
    )
}

/// Human-readable style name for tooltips and logs.
pub fn style_name(style: &str) -> &'static str {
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
        STYLE_DIALECT_EGYPTIAN => "لهجة مصرية",
        STYLE_DIALECT_GULF => "لهجة خليجية",
        STYLE_DIALECT_LEVANTINE => "لهجة شامية",
        _ => "كتابة عادية",
    }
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
        STYLE_DIALECT_EGYPTIAN => "مص",
        STYLE_DIALECT_GULF => "خج",
        STYLE_DIALECT_LEVANTINE => "شا",
        _ => "أبج",
    }
}

/// Next style in [`STYLES`], wrapping around.
pub fn next_style(style: &str) -> &'static str {
    let index = STYLES.iter().position(|value| *value == style).unwrap_or(0);
    STYLES[(index + 1) % STYLES.len()]
}

fn is_arabic_letter(ch: char) -> bool {
    matches!(ch as u32, 0x0621..=0x064A | 0x066E..=0x06D3 | 0x06FA..=0x06FF)
}

/// True for a combining Arabic mark (haraka or Quranic decoration) that
/// belongs to the letter before it.
pub fn is_combining_mark(ch: char) -> bool {
    matches!(ch as u32, 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED)
}

fn is_arabic_haraka(ch: char) -> bool {
    matches!(ch as u32, 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED | 0x0640)
}

fn is_arabic_text(text: &str) -> bool {
    text.chars().any(is_arabic_letter)
}

/// Vowel cycle used by dense tashkeel. Vowels alternate so words look fully
/// vocalised; letters that do not take a following vowel keep a sukun.
fn dense_mark(ch: char, index: usize) -> &'static str {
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

fn quranic_mark(index: usize) -> &'static str {
    ["\u{06E1}", "\u{06E2}", "\u{06D6}", "\u{06E5}"][index % 4]
}

/// Apply a character style to one typed character or short string. Word
/// styles leave the text unchanged here; they run in [`transform_word`] when
/// a word is completed.
pub fn transform(style: &str, text: &str) -> String {
    if style == STYLE_OFF || style.is_empty() || is_word_style(style) || !is_arabic_text(text) {
        return text.to_string();
    }
    match style {
        STYLE_TASHKEEL_DENSE => {
            let mut out = String::new();
            let mut index = 0usize;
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
            let mut index = 0usize;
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
            let mut index = 0usize;
            for ch in text.chars() {
                if is_arabic_haraka(ch) {
                    continue;
                }
                out.push(ch);
                if is_arabic_letter(ch) && index % 2 == 0 {
                    out.push_str(["\u{064E}", "\u{0650}", "\u{064F}"][index % 3]);
                    index += 1;
                } else if is_arabic_letter(ch) {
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

/// Apply a word style to a completed word. Ornate styles wrap the word in
/// decorative frames; dialect styles replace common standard words with their
/// Egyptian, Gulf or Levantine equivalent.
pub fn transform_word(style: &str, word: &str) -> String {
    if word.is_empty() || !is_arabic_text(word) {
        return word.to_string();
    }
    match style {
        STYLE_ORNATE_ROSES => format!("✿{word}✿"),
        STYLE_ORNATE_STARS => format!("✦{word}✦"),
        STYLE_ORNATE_QURAN => format!("﴿{word}﴾"),
        STYLE_DIALECT_EGYPTIAN => dialect_word(EGYPTIAN_WORDS, word),
        STYLE_DIALECT_GULF => dialect_word(GULF_WORDS, word),
        STYLE_DIALECT_LEVANTINE => dialect_word(LEVANTINE_WORDS, word),
        _ => word.to_string(),
    }
}

fn dialect_word(table: &[(&str, &str)], word: &str) -> String {
    let trimmed: String = word
        .chars()
        .filter(|ch| !is_arabic_haraka(*ch) && !matches!(ch, '،' | '؟' | '!' | '.'))
        .collect();
    table
        .iter()
        .find(|(standard, _)| *standard == trimmed)
        .map(|(_, dialect)| (*dialect).to_string())
        .unwrap_or_else(|| word.to_string())
}

const EGYPTIAN_WORDS: &[(&str, &str)] = &[
    ("ماذا", "إيه"),
    ("لماذا", "ليه"),
    ("كيف", "إزاي"),
    ("نعم", "أيوه"),
    ("الآن", "دلوقتي"),
    ("اليوم", "النهاردة"),
    ("غدا", "بكرة"),
    ("أريد", "عايز"),
    ("نريد", "عايزين"),
    ("جيد", "كويس"),
    ("كثير", "كتير"),
    ("قليل", "شوية"),
    ("هذا", "ده"),
    ("هذه", "دي"),
    ("صديق", "صاحبي"),
    ("طعام", "أكل"),
    ("ماء", "مية"),
    ("جميل", "جميل"),
    ("أحبك", "بحبك"),
    ("شكرا", "متشكر"),
    ("أين", "فين"),
    ("متى", "إمتى"),
    ("من", "مين"),
    ("ما", "إيه"),
    ("أنت", "إنت"),
    ("أنتِ", "إنتي"),
    ("نحن", "إحنا"),
    ("هم", "هما"),
    ("جدا", "أوي"),
    ("قليلا", "شوية"),
    ("آسف", "معلش"),
    ("حسنا", "طيب"),
    ("بالطبع", "أكيد"),
    ("ربما", "يمكن"),
    ("أمس", "إمبارح"),
    ("الرجاء", "لو سمحت"),
    ("جميلة", "جميلة"),
];

const GULF_WORDS: &[(&str, &str)] = &[
    ("ماذا", "وش"),
    ("لماذا", "ليش"),
    ("كيف", "شلون"),
    ("نعم", "إيه"),
    ("الآن", "الحين"),
    ("غدا", "باجر"),
    ("أريد", "أبي"),
    ("نريد", "نبغي"),
    ("جيد", "زين"),
    ("كثير", "وايد"),
    ("قليل", "شوي"),
    ("هذه", "هذي"),
    ("صديق", "ربعي"),
    ("طعام", "أكل"),
    ("ماء", "ماي"),
    ("جميل", "حلو"),
    ("أحبك", "أحبك"),
    ("شكرا", "مشكور"),
    ("أين", "وين"),
    ("من", "منو"),
    ("ما", "وش"),
    ("أنت", "إنت"),
    ("نحن", "إحنا"),
    ("حسنا", "زين"),
    ("بالطبع", "أكيد"),
    ("ربما", "يمكن"),
    ("جدا", "وايد"),
    ("قليلا", "شوي"),
    ("آسف", "سوري"),
    ("الرجاء", "لو سمحت"),
    ("أذهب", "أروح"),
    ("نذهب", "نروح"),
    ("عمل", "شغل"),
    ("تعال", "تعال"),
];

const LEVANTINE_WORDS: &[(&str, &str)] = &[
    ("ماذا", "شو"),
    ("لماذا", "ليش"),
    ("نعم", "إي"),
    ("الآن", "هلأ"),
    ("غدا", "بكرا"),
    ("أريد", "بدي"),
    ("نريد", "بدنا"),
    ("جيد", "منيح"),
    ("كثير", "كتير"),
    ("قليل", "شوي"),
    ("هذا", "هيدا"),
    ("هذه", "هيدي"),
    ("صديق", "صاحبي"),
    ("طعام", "أكل"),
    ("جميل", "حلو"),
    ("أحبك", "بحبك"),
    ("شكرا", "ميرسي"),
    ("أين", "وين"),
    ("متى", "إيمتى"),
    ("من", "مين"),
    ("ما", "شو"),
    ("أنت", "إنت"),
    ("أنتِ", "إنتي"),
    ("نحن", "نحنا"),
    ("هم", "هنن"),
    ("حسنا", "طيب"),
    ("بالطبع", "أكيد"),
    ("ربما", "يمكن"),
    ("أمس", "مبارح"),
    ("جدا", "كتير"),
    ("قليلا", "شوي"),
    ("آسف", "آسف"),
    ("الرجاء", "لو سمحت"),
    ("أذهب", "بروح"),
    ("نذهب", "منروح"),
    ("انتظر", "استنى"),
    ("عمل", "شغل"),
    ("جميلة", "حلوة"),
    ("صديقة", "صاحبتي"),
];

fn arabizi_digit(ch: char) -> char {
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
        'ص' => '9',
        'ض' => '9',
        'ط' => '6',
        'ظ' => '6',
        'ث' => '8',
        'ق' => '8',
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

fn arabizi_letter(ch: char) -> char {
    match ch {
        'ا' | 'أ' | 'إ' | 'آ' => 'a',
        'ب' => 'b',
        'ت' => 't',
        'ث' => 's',
        'ج' => 'j',
        'ح' => 'h',
        'خ' => 'k',
        'د' => 'd',
        'ذ' => 'z',
        'ر' => 'r',
        'ز' => 'z',
        'س' => 's',
        'ش' => 'c',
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
        'ه' => 'h',
        'ة' => 'a',
        'و' | 'ؤ' => 'w',
        'ي' | 'ى' | 'ئ' => 'y',
        'ء' => 'e',
        'پ' => 'p',
        'چ' => 'c',
        'ژ' => 'j',
        'گ' => 'g',
        _ => ch,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_keeps_text() {
        assert_eq!(transform(STYLE_OFF, "سلام"), "سلام");
    }

    #[test]
    fn dense_tashkeel_adds_marks() {
        let out = transform(STYLE_TASHKEEL_DENSE, "سلام");
        assert!(out.chars().any(is_arabic_haraka));
        assert!(out.contains('س'));
    }

    #[test]
    fn arabizi_maps_arabic_letters() {
        assert_eq!(transform(STYLE_ARABIZI_DIGITS, "عرب"), "3rb");
        assert_eq!(transform(STYLE_ARABIZI_LETTERS, "حب"), "hb");
    }

    #[test]
    fn latin_text_is_untouched() {
        assert_eq!(transform(STYLE_TASHKEEL_DENSE, "hello 123"), "hello 123");
    }

    #[test]
    fn ornate_frames_wrap_words() {
        assert_eq!(transform_word(STYLE_ORNATE_ROSES, "سلام"), "✿سلام✿");
        assert_eq!(transform_word(STYLE_ORNATE_STARS, "سلام"), "✦سلام✦");
        assert_eq!(transform_word(STYLE_ORNATE_QURAN, "سلام"), "﴿سلام﴾");
        // Character transform leaves word styles untouched.
        assert_eq!(transform(STYLE_ORNATE_ROSES, "سلام"), "سلام");
    }

    #[test]
    fn dialect_swaps_common_words() {
        assert_eq!(transform_word(STYLE_DIALECT_EGYPTIAN, "كيف"), "إزاي");
        assert_eq!(transform_word(STYLE_DIALECT_GULF, "الآن"), "الحين");
        assert_eq!(transform_word(STYLE_DIALECT_LEVANTINE, "أريد"), "بدي");
        assert_eq!(transform_word(STYLE_DIALECT_GULF, "كتاب"), "كتاب");
    }

    #[test]
    fn cycle_wraps() {
        assert_eq!(next_style(STYLE_DIALECT_LEVANTINE), STYLE_OFF);
        assert_eq!(next_style(STYLE_OFF), STYLE_TASHKEEL_DENSE);
        assert_eq!(STYLES.len(), 13);
    }
}
