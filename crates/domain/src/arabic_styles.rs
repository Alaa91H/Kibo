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

/// Ornate word frame, or `None` for other styles.
fn frame_word(style: &str, word: &str) -> Option<String> {
    match style {
        STYLE_ORNATE_ROSES => Some(format!("✿{word}✿")),
        STYLE_ORNATE_STARS => Some(format!("✦{word}✦")),
        STYLE_ORNATE_QURAN => Some(format!("﴿{word}﴾")),
        _ => None,
    }
}

/// Arabic sample shown instead of a localized name that has no Arabic letters,
/// so every picker row still shows the writing of its style.
fn preview_sample(style: &str) -> &'static str {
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

/// Dialect row: the localized name (when it has Arabic letters) followed by a
/// sample phrase whose words the dialect map rewrites, so the row shows the
/// dialect vocabulary instead of the plain standard name.
fn dialect_preview(style: &str, name: &str) -> String {
    let sample = preview_sample(style);
    let source = if is_arabic_text(name) {
        format!("{name}: {sample}")
    } else {
        sample.to_string()
    };
    let table: &[(&str, &str)] = match style {
        STYLE_DIALECT_EGYPTIAN => EGYPTIAN_WORDS,
        STYLE_DIALECT_GULF => GULF_WORDS,
        STYLE_DIALECT_LEVANTINE => LEVANTINE_WORDS,
        _ => return source,
    };
    source
        .split_whitespace()
        .map(|word| dialect_word(table, word))
        .collect::<Vec<_>>()
        .join(" ")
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
    ("تريد", "عايز"),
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
    ("تريد", "تبي"),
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
    ("تريد", "بدك"),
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

fn arabizi_letter(ch: char) -> char {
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

/// Common English words and their established Arabic-script spelling. The
/// table is scanned linearly: it is only used once per completed word, so the
/// lookup cost is negligible and unsorted additions stay safe.
const ARABIZED_ENGLISH_WORDS: &[(&str, &str)] = &[
    ("a", "أ"),
    ("about", "أباوت"),
    ("account", "أكاونت"),
    ("add", "أد"),
    ("address", "أدريس"),
    ("admin", "أدمن"),
    ("after", "أفتر"),
    ("again", "أجين"),
    ("age", "إيج"),
    ("airport", "إيربورت"),
    ("all", "أول"),
    ("also", "ألسو"),
    ("always", "أولويز"),
    ("am", "أم"),
    ("amazing", "أميزينج"),
    ("and", "آند"),
    ("animal", "أنيمال"),
    ("another", "أناذر"),
    ("answer", "أنسر"),
    ("any", "إني"),
    ("apartment", "أبارتمنت"),
    ("app", "أب"),
    ("apple", "أبل"),
    ("application", "أبليكيشن"),
    ("arabic", "أرابيك"),
    ("arabized", "أرابايزد"),
    ("are", "آر"),
    ("art", "آرت"),
    ("article", "آرتيكل"),
    ("ask", "أسك"),
    ("at", "آت"),
    ("audio", "أوديو"),
    ("autumn", "أوتم"),
    ("available", "أفيلابل"),
    ("baby", "بيبي"),
    ("back", "باك"),
    ("bad", "باد"),
    ("bag", "باج"),
    ("ball", "بول"),
    ("banana", "بانانا"),
    ("bank", "بنك"),
    ("bar", "بار"),
    ("base", "بيس"),
    ("battery", "باتري"),
    ("be", "بي"),
    ("beach", "بيتش"),
    ("beautiful", "بيوتيفل"),
    ("because", "بيكوز"),
    ("bed", "بد"),
    ("beef", "بيف"),
    ("been", "بين"),
    ("before", "بيفور"),
    ("begin", "بجين"),
    ("behind", "بهايند"),
    ("believe", "بيليف"),
    ("bell", "بل"),
    ("below", "بيلو"),
    ("best", "بيست"),
    ("better", "بيتر"),
    ("between", "بتوين"),
    ("bicycle", "بايسيكل"),
    ("big", "بيج"),
    ("bike", "بايك"),
    ("bill", "بيل"),
    ("bird", "بيرد"),
    ("birthday", "بيرثداي"),
    ("bit", "بت"),
    ("black", "بلاك"),
    ("blood", "بلود"),
    ("blue", "بلو"),
    ("board", "بورد"),
    ("boat", "بوت"),
    ("body", "بودي"),
    ("bone", "بون"),
    ("book", "بوك"),
    ("books", "بوكس"),
    ("boss", "بوس"),
    ("both", "بوث"),
    ("bottle", "بوتل"),
    ("bottom", "بوتم"),
    ("box", "بوكس"),
    ("boxes", "بوكسز"),
    ("boy", "بوي"),
    ("brain", "برين"),
    ("brand", "براند"),
    ("bread", "بريد"),
    ("break", "بريك"),
    ("breakfast", "بريكفاست"),
    ("bridge", "بريدج"),
    ("bright", "برايت"),
    ("bring", "برينج"),
    ("bro", "برو"),
    ("brother", "برذر"),
    ("brown", "براون"),
    ("budget", "بادجت"),
    ("build", "بيلد"),
    ("building", "بيلدينج"),
    ("burger", "برجر"),
    ("bus", "باص"),
    ("business", "بيزنس"),
    ("busy", "بيزي"),
    ("but", "بت"),
    ("butter", "بتر"),
    ("buy", "باي"),
    ("by", "باي"),
    ("bye", "باي"),
    ("cafe", "كافيه"),
    ("cake", "كيك"),
    ("call", "كول"),
    ("camera", "كاميرا"),
    ("can", "كان"),
    ("cant", "كانت"),
    ("car", "كار"),
    ("card", "كارد"),
    ("care", "كير"),
    ("cat", "كات"),
    ("change", "تشينج"),
    ("chat", "تشات"),
    ("cheap", "تشيب"),
    ("check", "تشيك"),
    ("cheese", "تشيز"),
    ("chicken", "تشيكن"),
    ("child", "تشايلد"),
    ("chocolate", "شوكولاتة"),
    ("city", "سيتي"),
    ("class", "كلاس"),
    ("clean", "كلين"),
    ("click", "كليك"),
    ("clock", "كلوك"),
    ("close", "كلوز"),
    ("clothes", "كلودز"),
    ("cloud", "كلاود"),
    ("coffee", "كوفي"),
    ("cold", "كولد"),
    ("color", "كولور"),
    ("come", "كم"),
    ("comment", "كومنت"),
    ("company", "كومباني"),
    ("computer", "كمبيوتر"),
    ("congratulations", "كونجراتس"),
    ("cool", "كول"),
    ("copy", "كوبي"),
    ("could", "كود"),
    ("couldnt", "كودنت"),
    ("country", "كانتري"),
    ("course", "كورس"),
    ("cousin", "كازن"),
    ("cow", "كاو"),
    ("crazy", "كريزي"),
    ("credit", "كريدت"),
    ("cut", "كت"),
    ("dad", "داد"),
    ("data", "داتا"),
    ("date", "دايت"),
    ("day", "داي"),
    ("dear", "دير"),
    ("delete", "ديليت"),
    ("design", "ديزاين"),
    ("desk", "ديسك"),
    ("dessert", "ديزرت"),
    ("did", "ديد"),
    ("didnt", "ديدنت"),
    ("different", "ديفرنت"),
    ("dinner", "دينر"),
    ("discount", "ديسكاونت"),
    ("do", "دو"),
    ("doctor", "دكتور"),
    ("does", "داز"),
    ("doesnt", "دازنت"),
    ("dog", "دوج"),
    ("dollar", "دولار"),
    ("done", "دن"),
    ("dont", "دونت"),
    ("door", "دور"),
    ("download", "داونلود"),
    ("dream", "دريم"),
    ("drink", "درينك"),
    ("drive", "درايف"),
    ("driver", "درايفر"),
    ("early", "إيرلي"),
    ("easy", "إيزي"),
    ("eat", "إيت"),
    ("egg", "إج"),
    ("eight", "ايت"),
    ("email", "إيميل"),
    ("employee", "إمبلويي"),
    ("english", "إنجلش"),
    ("enjoy", "إنجوي"),
    ("enough", "إناف"),
    ("evening", "إيفنينج"),
    ("every", "إفري"),
    ("everything", "إفريثينج"),
    ("exam", "إكسام"),
    ("example", "إكزامبل"),
    ("excellent", "إكسيلنت"),
    ("excuse", "إكسكيوز"),
    ("expensive", "إكسبنسيف"),
    ("extra", "إكسترا"),
    ("eye", "آي"),
    ("face", "فيس"),
    ("facebook", "فيسبوك"),
    ("family", "فاميلي"),
    ("famous", "فيموس"),
    ("fan", "فان"),
    ("fantastic", "فانتاستيك"),
    ("fast", "فاست"),
    ("father", "فاذر"),
    ("favorite", "فيفوريت"),
    ("favourite", "فيفوريت"),
    ("file", "فايل"),
    ("find", "فايند"),
    ("fine", "فاين"),
    ("finish", "فينش"),
    ("fire", "فاير"),
    ("first", "فيرست"),
    ("fish", "فيش"),
    ("five", "فايف"),
    ("floor", "فلور"),
    ("flower", "فلاور"),
    ("follow", "فولو"),
    ("food", "فود"),
    ("football", "فوتبول"),
    ("for", "فور"),
    ("free", "فري"),
    ("friday", "فرايدي"),
    ("friend", "فريند"),
    ("friends", "فريندز"),
    ("from", "فروم"),
    ("front", "فرونت"),
    ("fruit", "فروت"),
    ("full", "فول"),
    ("fun", "فن"),
    ("future", "فيوتشر"),
    ("game", "جيم"),
    ("get", "جيت"),
    ("girl", "جيرل"),
    ("give", "جيف"),
    ("glad", "جلاد"),
    ("glass", "جلاس"),
    ("go", "جو"),
    ("goal", "جول"),
    ("god", "جود"),
    ("gold", "جولد"),
    ("good", "جود"),
    ("goodbye", "جودباي"),
    ("google", "جوجل"),
    ("gram", "جرام"),
    ("grand", "جراند"),
    ("great", "جريت"),
    ("green", "جرين"),
    ("group", "جروب"),
    ("guy", "جاي"),
    ("gym", "جيم"),
    ("had", "هاد"),
    ("hair", "هير"),
    ("half", "هاف"),
    ("happy", "هابي"),
    ("has", "هاز"),
    ("hate", "هيت"),
    ("have", "هاف"),
    ("he", "هي"),
    ("head", "هيد"),
    ("health", "هيلث"),
    ("hello", "هيلو"),
    ("help", "هيلب"),
    ("her", "هير"),
    ("here", "هير"),
    ("hes", "هيز"),
    ("hey", "هي"),
    ("hi", "هاي"),
    ("high", "هاي"),
    ("him", "هيم"),
    ("his", "هيز"),
    ("holiday", "هوليداي"),
    ("home", "هوم"),
    ("hope", "هوب"),
    ("hospital", "هوسبيتل"),
    ("hot", "هوت"),
    ("hotel", "هوتيل"),
    ("hour", "آور"),
    ("house", "هاوس"),
    ("how", "هاو"),
    ("hungry", "هنقري"),
    ("i", "آي"),
    ("ice", "آيس"),
    ("idea", "آيديا"),
    ("if", "إف"),
    ("im", "آيم"),
    ("important", "إمبورتنت"),
    ("in", "إن"),
    ("information", "إنفورميشين"),
    ("instagram", "إنستجرام"),
    ("internet", "إنترنت"),
    ("invite", "إنفايت"),
    ("iphone", "آيفون"),
    ("is", "إز"),
    ("isnt", "إزنت"),
    ("it", "إت"),
    ("its", "إتس"),
    ("job", "جوب"),
    ("join", "جوين"),
    ("juice", "جوس"),
    ("just", "جست"),
    ("keep", "كيب"),
    ("key", "كي"),
    ("keyboard", "كيبورد"),
    ("kid", "كيد"),
    ("kids", "كيدز"),
    ("kill", "كيل"),
    ("kind", "كايند"),
    ("king", "كينج"),
    ("kitchen", "كيتشن"),
    ("know", "نو"),
    ("language", "لانجويدج"),
    ("large", "لارج"),
    ("last", "لاست"),
    ("late", "ليت"),
    ("later", "ليتر"),
    ("laugh", "لاف"),
    ("learn", "ليرن"),
    ("leave", "ليف"),
    ("left", "ليفت"),
    ("lesson", "ليسن"),
    ("let", "ليت"),
    ("letter", "ليتر"),
    ("life", "لايف"),
    ("light", "لايت"),
    ("like", "لايك"),
    ("liked", "لايكد"),
    ("line", "لاين"),
    ("link", "لينك"),
    ("listen", "ليسن"),
    ("little", "ليتل"),
    ("live", "لايف"),
    ("long", "لونج"),
    ("look", "لوك"),
    ("love", "لاف"),
    ("lunch", "لانش"),
    ("machine", "ماشين"),
    ("make", "ميك"),
    ("man", "مان"),
    ("manager", "مانجر"),
    ("many", "ماني"),
    ("market", "ماركت"),
    ("marketing", "ماركتينج"),
    ("maybe", "ميب"),
    ("me", "مي"),
    ("meat", "ميت"),
    ("media", "ميديا"),
    ("meeting", "ميتينج"),
    ("menu", "مينو"),
    ("message", "ميسج"),
    ("messages", "ميسجز"),
    ("microsoft", "مايكروسوفت"),
    ("milk", "ميلك"),
    ("mind", "مايند"),
    ("mine", "ماين"),
    ("minute", "مينيت"),
    ("miss", "ميس"),
    ("mobile", "موبايل"),
    ("mom", "مام"),
    ("money", "ماني"),
    ("month", "مانث"),
    ("morning", "مورنينج"),
    ("mother", "مذر"),
    ("movie", "موفي"),
    ("much", "متش"),
    ("music", "ميوزك"),
    ("must", "مست"),
    ("my", "ماي"),
    ("name", "نيم"),
    ("need", "نيد"),
    ("never", "نيفر"),
    ("new", "نيو"),
    ("news", "نيوز"),
    ("next", "نيكست"),
    ("nice", "نايس"),
    ("night", "نايت"),
    ("nine", "ناين"),
    ("no", "نو"),
    ("nobody", "نوبادي"),
    ("noon", "نون"),
    ("normal", "نورمال"),
    ("nose", "نوز"),
    ("not", "نوت"),
    ("note", "نوت"),
    ("notebook", "نوتبوك"),
    ("nothing", "ناثينج"),
    ("now", "ناو"),
    ("number", "نمبر"),
    ("of", "أوف"),
    ("off", "أوف"),
    ("office", "أوفيس"),
    ("oh", "أوه"),
    ("ok", "أوكي"),
    ("okay", "أوكي"),
    ("old", "أولد"),
    ("on", "أون"),
    ("once", "وانس"),
    ("one", "وان"),
    ("online", "أونلاين"),
    ("only", "أونلي"),
    ("open", "أوبن"),
    ("or", "أور"),
    ("orange", "أورانج"),
    ("order", "أوردر"),
    ("other", "أذر"),
    ("our", "أور"),
    ("out", "أوت"),
    ("over", "أوفر"),
    ("page", "بيج"),
    ("paid", "بيد"),
    ("paper", "بيبر"),
    ("parent", "بيرنت"),
    ("parents", "بيرنتس"),
    ("park", "بارك"),
    ("party", "بارتي"),
    ("password", "باسورد"),
    ("pay", "باي"),
    ("payment", "بيمنت"),
    ("people", "بيبول"),
    ("perfect", "بيرفكت"),
    ("phone", "فون"),
    ("photo", "فوتو"),
    ("picture", "بيكتشر"),
    ("piece", "بيس"),
    ("pizza", "بيتزا"),
    ("place", "بليس"),
    ("plan", "بلان"),
    ("please", "بليز"),
    ("plus", "بلس"),
    ("point", "بوينت"),
    ("police", "بوليس"),
    ("poor", "بور"),
    ("possible", "بوسيبل"),
    ("post", "بوست"),
    ("pretty", "بريتي"),
    ("price", "برايس"),
    ("print", "برينت"),
    ("private", "برايفت"),
    ("probably", "بروبابلي"),
    ("problem", "بروبلم"),
    ("product", "برودكت"),
    ("profile", "بروفايل"),
    ("project", "بروجكت"),
    ("purple", "بيربل"),
    ("put", "بوت"),
    ("question", "كويستشن"),
    ("quick", "كويك"),
    ("quickly", "كويكلي"),
    ("quiet", "كوايت"),
    ("quite", "كوايت"),
    ("rain", "راين"),
    ("read", "ريد"),
    ("ready", "ريدي"),
    ("real", "ريل"),
    ("really", "ريلي"),
    ("red", "ريد"),
    ("remember", "ريمنبر"),
    ("reply", "ريبلاي"),
    ("restaurant", "ريستورانت"),
    ("review", "ريفيو"),
    ("rice", "رايس"),
    ("rich", "ريتش"),
    ("right", "رايت"),
    ("road", "رود"),
    ("room", "روم"),
    ("run", "ران"),
    ("sad", "ساد"),
    ("salad", "سلاد"),
    ("sale", "سيل"),
    ("same", "سيم"),
    ("sandwich", "ساندويتش"),
    ("school", "سكول"),
    ("sea", "سي"),
    ("second", "سيكند"),
    ("see", "سي"),
    ("send", "سند"),
    ("sentence", "سينتنس"),
    ("service", "سيرفيس"),
    ("seven", "سيفن"),
    ("share", "شير"),
    ("she", "شي"),
    ("shes", "شيز"),
    ("ship", "شيب"),
    ("shop", "شوب"),
    ("shopping", "شوبينج"),
    ("short", "شورت"),
    ("should", "شود"),
    ("shouldnt", "شودنت"),
    ("show", "شو"),
    ("sick", "سيك"),
    ("side", "سايد"),
    ("sign", "ساين"),
    ("simple", "سيمبل"),
    ("since", "سنس"),
    ("sister", "سيستر"),
    ("sit", "سيت"),
    ("site", "سايت"),
    ("six", "سيكس"),
    ("size", "سايز"),
    ("ski", "سكي"),
    ("sleep", "سليب"),
    ("slow", "سلو"),
    ("small", "سمول"),
    ("smart", "سمارت"),
    ("smile", "سمايل"),
    ("snow", "سنو"),
    ("so", "سو"),
    ("soda", "سودا"),
    ("some", "سم"),
    ("someone", "سموان"),
    ("something", "سمثينج"),
    ("sometimes", "سمتايمز"),
    ("son", "سن"),
    ("song", "سونج"),
    ("soon", "سون"),
    ("sorry", "سوري"),
    ("sound", "ساوند"),
    ("soup", "سوب"),
    ("speak", "سبيك"),
    ("special", "سبيشل"),
    ("spoon", "سبون"),
    ("sport", "سبورت"),
    ("spring", "سبرينج"),
    ("stand", "ستاند"),
    ("start", "ستارت"),
    ("station", "ستيشن"),
    ("stay", "ستاي"),
    ("stop", "ستوب"),
    ("store", "ستور"),
    ("story", "ستوري"),
    ("street", "ستريت"),
    ("strong", "سترونج"),
    ("student", "ستيودنت"),
    ("study", "ستدي"),
    ("style", "ستايل"),
    ("success", "ساكسس"),
    ("sugar", "شوجر"),
    ("summer", "سمر"),
    ("sun", "سن"),
    ("sunday", "سنداي"),
    ("super", "سوبر"),
    ("sure", "شور"),
    ("sweet", "سويت"),
    ("table", "تيبل"),
    ("take", "تيك"),
    ("talk", "توك"),
    ("taxi", "تاكسي"),
    ("tea", "تي"),
    ("teacher", "تيتشر"),
    ("team", "تيم"),
    ("telegram", "تيليجرام"),
    ("television", "تلفزيون"),
    ("tell", "تل"),
    ("ten", "تن"),
    ("test", "تست"),
    ("text", "تيكست"),
    ("thank", "ثانك"),
    ("thanks", "ثانكس"),
    ("that", "ذات"),
    ("thats", "ذاتس"),
    ("the", "ذا"),
    ("their", "ذير"),
    ("them", "ذم"),
    ("then", "ذن"),
    ("there", "ذير"),
    ("these", "ذيز"),
    ("they", "ذي"),
    ("theyre", "ذير"),
    ("thing", "ثينج"),
    ("think", "ثينك"),
    ("this", "ذس"),
    ("those", "ذوز"),
    ("three", "ثري"),
    ("thursday", "ثيرزداي"),
    ("ticket", "تيكت"),
    ("time", "تايم"),
    ("tired", "تايرد"),
    ("to", "تو"),
    ("today", "توداي"),
    ("together", "توجذر"),
    ("toilet", "تويلت"),
    ("tomorrow", "تومورو"),
    ("tonight", "تونات"),
    ("too", "تو"),
    ("tooth", "توث"),
    ("top", "توب"),
    ("total", "توتال"),
    ("traffic", "ترافيك"),
    ("train", "ترين"),
    ("travel", "ترافل"),
    ("tree", "تري"),
    ("trip", "تريب"),
    ("trouble", "ترابل"),
    ("true", "ترو"),
    ("try", "تراي"),
    ("tuesday", "تيوزداي"),
    ("tv", "تيفي"),
    ("two", "تو"),
    ("twitter", "تويتر"),
    ("type", "تايب"),
    ("umbrella", "أمبرلا"),
    ("uncle", "أنكل"),
    ("under", "أندر"),
    ("university", "يونيفرستي"),
    ("up", "أب"),
    ("update", "أبديت"),
    ("upload", "أبلود"),
    ("us", "أس"),
    ("use", "يوز"),
    ("user", "يوزر"),
    ("username", "يوزرنيم"),
    ("usually", "يوجواللي"),
    ("very", "فيري"),
    ("video", "فيديو"),
    ("view", "فيو"),
    ("village", "فيليدج"),
    ("visit", "فيزيت"),
    ("voice", "فويس"),
    ("wait", "ويت"),
    ("waiter", "ويتر"),
    ("wake", "ويك"),
    ("walk", "ووك"),
    ("wall", "وول"),
    ("want", "وانت"),
    ("war", "وار"),
    ("warm", "وورم"),
    ("was", "واز"),
    ("wash", "واش"),
    ("wasnt", "وازنت"),
    ("watch", "واتش"),
    ("water", "ووتر"),
    ("way", "واي"),
    ("we", "وي"),
    ("weather", "ويذر"),
    ("web", "ويب"),
    ("website", "ويبسايت"),
    ("wedding", "ويدينج"),
    ("wednesday", "وينزداي"),
    ("week", "ويك"),
    ("weekend", "ويكند"),
    ("welcome", "ولكم"),
    ("well", "ويل"),
    ("went", "وينت"),
    ("were", "وير"),
    ("werent", "ويرنت"),
    ("what", "وات"),
    ("whats", "واتس"),
    ("whatsapp", "واتساب"),
    ("when", "وين"),
    ("where", "وير"),
    ("which", "ويتش"),
    ("white", "وايت"),
    ("who", "هو"),
    ("why", "واي"),
    ("wife", "وايف"),
    ("wifi", "واي فاي"),
    ("will", "ويل"),
    ("win", "وين"),
    ("window", "ويندو"),
    ("wine", "واين"),
    ("winter", "وينتر"),
    ("wish", "ويش"),
    ("with", "ويث"),
    ("without", "ويثاوت"),
    ("woman", "وومان"),
    ("wonderful", "وندرفل"),
    ("wont", "ونت"),
    ("word", "وورد"),
    ("work", "وورك"),
    ("world", "وورلد"),
    ("would", "وود"),
    ("wouldnt", "وودنت"),
    ("wow", "واو"),
    ("write", "رايت"),
    ("wrong", "رونج"),
    ("yeah", "يا"),
    ("year", "يير"),
    ("yellow", "يلو"),
    ("yes", "يس"),
    ("yesterday", "يسترداي"),
    ("yet", "يت"),
    ("you", "يو"),
    ("young", "يونج"),
    ("your", "يور"),
    ("youre", "يور"),
    ("youtube", "يوتيوب"),
    ("zero", "زيرو"),
    ("zoo", "زو"),
];

fn lookup_arabized_word(word: &str) -> Option<&'static str> {
    ARABIZED_ENGLISH_WORDS
        .iter()
        .find(|(english, _)| *english == word)
        .map(|(_, arabic)| *arabic)
}

/// Write English text in Arabic letters: dictionary words use their
/// established spelling and other words follow English pronunciation rules.
/// Text without Latin letters (Arabic words, digits, punctuation) is returned
/// unchanged.
pub fn arabize_english(text: &str) -> String {
    let mut out = String::new();
    let mut token = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphabetic() || matches!(ch, '\'' | '’' | '-') {
            token.push(ch);
        } else {
            if !token.is_empty() {
                out.push_str(&arabize_token(&token));
                token.clear();
            }
            out.push(ch);
        }
    }
    if !token.is_empty() {
        out.push_str(&arabize_token(&token));
    }
    out
}

fn arabize_token(token: &str) -> String {
    let letters: String = token
        .chars()
        .filter(|ch| ch.is_ascii_alphabetic() || *ch == '-')
        .map(|ch| ch.to_ascii_lowercase())
        .collect();
    let core = letters.trim_matches('-');
    if core.is_empty() {
        return token.to_string();
    }
    let leading = "-".repeat(letters.len() - letters.trim_start_matches('-').len());
    let trailing = "-".repeat(letters.len() - letters.trim_end_matches('-').len());
    let body = if core.contains('-') {
        match lookup_arabized_word(core) {
            Some(hit) => hit.to_string(),
            None => core
                .split('-')
                .filter(|part| !part.is_empty())
                .map(arabize_word)
                .collect::<Vec<_>>()
                .join("-"),
        }
    } else {
        arabize_word(core)
    };
    format!("{leading}{body}{trailing}")
}

fn arabize_word(word: &str) -> String {
    if let Some(hit) = lookup_arabized_word(word) {
        return hit.to_string();
    }
    // Regular English endings reuse a dictionary base: phones, watched,
    // meetings, quickly, cities, using, updated.
    if word.len() > 4 && word.ends_with("ies") {
        let stem = &word[..word.len() - 3];
        let singular = format!("{stem}y");
        if let Some(hit) = lookup_arabized_word(&singular) {
            return format!("{hit}ز");
        }
        if let Some(hit) = lookup_arabized_word(stem) {
            return format!("{hit}يز");
        }
        return format!("{}يز", transliterate_english_word(stem));
    }
    // -es: uses and cakes end in a silent e (word minus s), phones and boxes
    // lose the whole -es.
    if word.len() > 3 && word.ends_with("es") && !word.ends_with("ees") {
        let base_s = &word[..word.len() - 1];
        if let Some(hit) = lookup_arabized_word(base_s) {
            return format!("{hit}{}", plural_suffix(base_s));
        }
        let base = &word[..word.len() - 2];
        if let Some(hit) = lookup_arabized_word(base) {
            return format!("{hit}{}", plural_suffix(base));
        }
    }
    if word.len() > 3
        && word.ends_with('s')
        && !word.ends_with("ss")
        && !word.ends_with("us")
        && !word.ends_with("is")
    {
        let base = &word[..word.len() - 1];
        if let Some(hit) = lookup_arabized_word(base) {
            return format!("{hit}{}", plural_suffix(base));
        }
    }
    // -ed: used and updated keep the silent e (base + e), watched drops -ed.
    if word.len() > 3 && word.ends_with("ed") && !word.ends_with("eed") {
        let base = &word[..word.len() - 2];
        if let Some(hit) = lookup_arabized_word(&format!("{base}e")) {
            return format!("{hit}د");
        }
        if let Some(hit) = lookup_arabized_word(base) {
            return format!("{hit}د");
        }
    }
    // -ing: using, making and having keep the silent e.
    if word.len() > 4 && word.ends_with("ing") {
        let base = &word[..word.len() - 3];
        if let Some(hit) = lookup_arabized_word(&format!("{base}e")) {
            return format!("{hit}ينج");
        }
        if let Some(hit) = lookup_arabized_word(base) {
            return format!("{hit}ينج");
        }
    }
    if word.len() > 4 && word.ends_with("ly") {
        let base = &word[..word.len() - 2];
        if let Some(hit) = lookup_arabized_word(base) {
            return format!("{hit}لي");
        }
    }
    transliterate_english_word(word)
}

/// English plural suffix: ز after a vowel or voiced sound (and after the
/// sibilants س، ش، تش، ز، كس), س after a voiceless sound (p, t, k, f, th).
fn plural_suffix(base: &str) -> &'static str {
    let stem = base.strip_suffix('e').unwrap_or(base);
    if stem.ends_with("th")
        || stem.ends_with('s')
        || stem.ends_with('x')
        || stem.ends_with('z')
        || stem.ends_with("ch")
        || stem.ends_with("sh")
    {
        return "ز";
    }
    match stem.as_bytes().last() {
        Some(b'p' | b't' | b'k' | b'f') => "س",
        _ => "ز",
    }
}

fn transliterate_english_word(word: &str) -> String {
    // English letter groups in pronunciation order; longer groups first so
    // "igh" wins over "gh" and "tch" wins over "ch".
    const GROUPS: &[(&str, &str)] = &[
        ("eigh", "اي"),
        ("ough", "و"),
        ("augh", "و"),
        ("ture", "تشر"),
        ("tion", "شن"),
        ("sion", "جن"),
        ("tch", "تش"),
        ("dge", "ج"),
        ("igh", "اي"),
        ("sch", "سك"),
        ("air", "ير"),
        ("ear", "ير"),
        ("eer", "ير"),
        ("oor", "ور"),
        ("our", "ور"),
        ("qu", "كو"),
        ("wh", "و"),
        ("ph", "ف"),
        ("sh", "ش"),
        ("ch", "تش"),
        ("th", "ث"),
        ("ck", "ك"),
        ("ng", "نج"),
        ("gh", "غ"),
        ("ee", "ي"),
        ("ea", "ي"),
        ("oa", "و"),
        ("oe", "و"),
        ("oo", "و"),
        ("ou", "او"),
        ("ow", "او"),
        ("oi", "وي"),
        ("oy", "وي"),
        ("au", "و"),
        ("aw", "و"),
        ("ew", "يو"),
        ("ie", "اي"),
        ("ei", "اي"),
        ("ai", "اي"),
        ("ay", "اي"),
        ("ey", "ي"),
        ("ue", "و"),
        ("ui", "و"),
    ];
    let chars: Vec<char> = word.chars().collect();
    let n = chars.len();
    let mut out = String::new();
    let mut i = 0;
    while i < n {
        let rest = &word[i..];
        let at_start = i == 0;
        // Silent final "e": name, like, home, apple.
        if rest == "e"
            && i >= 2
            && !matches!(chars[i - 1], 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
            && chars[..i]
                .iter()
                .any(|ch| matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u'))
        {
            break;
        }
        // Final "er" is written with a bare ر: teacher -> تيتشر.
        if rest == "er" && i >= 2 {
            out.push('ر');
            break;
        }
        // Final "ed": watched -> واتشد.
        if rest == "ed" && i >= 2 && !word.ends_with("eed") {
            out.push('د');
            break;
        }
        // Silent final consonants: comb, autumn.
        if rest == "mb" || rest == "mn" {
            out.push('م');
            break;
        }
        if at_start && (rest.starts_with("kn") || rest.starts_with("gn")) {
            out.push('ن');
            i += 2;
            continue;
        }
        if at_start && rest.starts_with("wr") {
            out.push('ر');
            i += 2;
            continue;
        }
        if at_start && rest.starts_with("ps") {
            out.push('س');
            i += 2;
            continue;
        }
        if let Some((group, arabic)) = GROUPS.iter().find(|(group, _)| rest.starts_with(group)) {
            out.push_str(arabic);
            i += group.chars().count();
            continue;
        }
        let ch = chars[i];
        // Double consonants are written once: hello -> هيلو.
        if !matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u') && chars.get(i + 1) == Some(&ch) {
            out.push_str(letter_arabic(ch, at_start, chars.get(i + 2).copied()));
            i += 2;
            continue;
        }
        out.push_str(letter_arabic(ch, at_start, chars.get(i + 1).copied()));
        i += 1;
    }
    out
}

fn letter_arabic(ch: char, at_start: bool, next: Option<char>) -> &'static str {
    match ch {
        'a' => {
            if at_start {
                "أ"
            } else {
                "ا"
            }
        }
        'b' => "ب",
        'c' => match next {
            Some('e' | 'i' | 'y') => "س",
            _ => "ك",
        },
        'd' => "د",
        'e' => {
            if at_start {
                "إ"
            } else {
                "ي"
            }
        }
        'f' => "ف",
        'g' => "ج",
        'h' => "ه",
        'i' => {
            if at_start {
                "إ"
            } else {
                "ي"
            }
        }
        'j' => "ج",
        'k' => "ك",
        'l' => "ل",
        'm' => "م",
        'n' => "ن",
        'o' => {
            if at_start {
                "أو"
            } else {
                "و"
            }
        }
        'p' => "ب",
        'q' => "ك",
        'r' => "ر",
        's' => "س",
        't' => "ت",
        'u' => {
            if at_start {
                "أ"
            } else {
                "و"
            }
        }
        'v' => "ف",
        'w' => "و",
        'x' => "كس",
        'y' => "ي",
        'z' => "ز",
        _ => "",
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
    fn tashkeel_pattern_continues_across_keys() {
        for style in [
            STYLE_TASHKEEL_DENSE,
            STYLE_TASHKEEL_QURANIC,
            STYLE_TASHKEEL_LIGHT,
        ] {
            let whole = transform(style, "سلام");
            let mut typed = String::new();
            for (index, ch) in "سلام".chars().enumerate() {
                typed.push_str(&transform_at(style, &ch.to_string(), index));
            }
            assert_eq!(typed, whole, "{style} differs when typed key by key");
        }
        // Light tashkeel marks every second letter, not every key.
        let light = transform(STYLE_TASHKEEL_LIGHT, "سلام");
        assert_eq!(light.matches('\u{064E}').count(), 1);
        assert_eq!(light.matches('\u{064F}').count(), 1);
        assert!(!light.starts_with("سَ لَ"));
        // Dense tashkeel cycles its vowels instead of repeating fatha.
        let dense = transform(STYLE_TASHKEEL_DENSE, "سلام");
        assert!(dense.contains('\u{064E}') && dense.contains('\u{0650}'));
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
    fn arabized_english_uses_known_spellings() {
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "hello"), "هيلو");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "Hello"), "هيلو");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "how"), "هاو");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "are"), "آر");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "you"), "يو");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "thank"), "ثانك");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "thanks"), "ثانكس");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "school"), "سكول");
        assert_eq!(
            transform_word(STYLE_ARABIZED_ENGLISH, "computer"),
            "كمبيوتر"
        );
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "whatsapp"), "واتساب");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "wifi"), "واي فاي");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "pizza"), "بيتزا");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "don't"), "دونت");
        assert_eq!(
            transform_word(STYLE_ARABIZED_ENGLISH, "How are you"),
            "هاو آر يو"
        );
    }

    #[test]
    fn arabized_english_plural_and_ing_forms() {
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "phones"), "فونز");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "cakes"), "كيكس");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "watched"), "واتشد");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "talking"), "توكينج");
    }

    #[test]
    fn arabized_english_rules_for_unknown_words() {
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "cat"), "كات");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "dog"), "دوج");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "book"), "بوك");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "apple"), "أبل");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "zebra"), "زيبرا");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "moon"), "مون");
        // Arabic words and style transform stay unchanged.
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "سلام"), "سلام");
        assert_eq!(transform(STYLE_ARABIZED_ENGLISH, "hello"), "hello");
        assert!(applies_to_latin(STYLE_ARABIZED_ENGLISH));
        assert!(!applies_to_latin(STYLE_TASHKEEL_DENSE));
    }

    #[test]
    fn arabized_dictionary_has_no_duplicate_keys() {
        for (index, (word, _)) in ARABIZED_ENGLISH_WORDS.iter().enumerate() {
            assert!(
                ARABIZED_ENGLISH_WORDS[index + 1..]
                    .iter()
                    .all(|(other, _)| other != word),
                "duplicate dictionary word {word}"
            );
            assert!(
                word.chars().all(|ch| ch.is_ascii_lowercase()),
                "dictionary key {word} must be lowercase ASCII"
            );
            assert!(!word.is_empty());
        }
    }

    #[test]
    fn preview_names_use_each_style_writing() {
        assert_eq!(preview_name(STYLE_OFF, "كتابة عادية"), "كتابة عادية");
        let dense = preview_name(STYLE_TASHKEEL_DENSE, "تشكيل كثيف");
        assert!(dense.chars().any(is_arabic_haraka));
        let light = preview_name(STYLE_TASHKEEL_LIGHT, "تشكيل خفيف");
        assert!(light.chars().any(is_arabic_haraka));
        assert_eq!(preview_name(STYLE_ORNATE_ROSES, "ورد"), "✿ورد✿");
        assert_eq!(preview_name(STYLE_ORNATE_STARS, "نجوم"), "✦نجوم✦");
        assert_eq!(preview_name(STYLE_ORNATE_QURAN, "آيات"), "﴿آيات﴾");
        let digits = preview_name(STYLE_ARABIZI_DIGITS, "عربيزي");
        assert!(digits.chars().any(|ch| ch.is_ascii_digit()));
        let letters = preview_name(STYLE_ARABIZI_LETTERS, "عربيزي");
        assert!(letters.chars().all(|ch| ch.is_ascii_alphabetic()));
        let elongated = preview_name(STYLE_ELONGATED, "تمديد");
        assert!(elongated.contains('\u{0640}'));
        let arabized = preview_name(STYLE_ARABIZED_ENGLISH, "الإنجليزي المعرب");
        assert_eq!(arabized, "أرابايزد إنجلش");
        let arabized_en = preview_name(STYLE_ARABIZED_ENGLISH, "Arabized English");
        assert_eq!(arabized_en, "أرابايزد إنجلش");
        // Non-Arabic names use a short Arabic sample in the style's writing.
        let dense_en = preview_name(STYLE_TASHKEEL_DENSE, "Dense tashkeel");
        assert_eq!(dense_en, dense);
        let digits_en = preview_name(STYLE_ARABIZI_DIGITS, "Arabizi digits");
        assert!(digits_en.chars().any(|ch| ch.is_ascii_digit()));
        let letters_en = preview_name(STYLE_ARABIZI_LETTERS, "Arabizi letters");
        assert!(letters_en.contains("arbyzy") || letters_en.contains("3rbyzy"));
        let elongated_en = preview_name(STYLE_ELONGATED, "Elongated");
        assert!(elongated_en.contains('\u{0640}'));
        // Ornate frames wrap any localized name, including English names.
        assert_eq!(
            preview_name(STYLE_ORNATE_ROSES, "Rose word frames"),
            "✿Rose word frames✿"
        );
        // Dialect rows show the localized name and dialect words.
        assert_eq!(
            preview_name(STYLE_DIALECT_EGYPTIAN, "لهجة مصرية"),
            "لهجة مصرية: إيه عايز دلوقتي"
        );
        assert_eq!(
            preview_name(STYLE_DIALECT_GULF, "Gulf dialect"),
            "وش تبي الحين"
        );
        assert_eq!(
            preview_name(STYLE_DIALECT_LEVANTINE, "لهجة شامية"),
            "لهجة شامية: شو بدك هلأ"
        );
        assert_eq!(STYLES.len(), 14);
    }

    #[test]
    fn arabized_english_handles_common_endings() {
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "used"), "يوزد");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "uses"), "يوزز");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "using"), "يوزينج");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "cities"), "سيتيز");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "parties"), "بارتيز");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "stories"), "ستوريز");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "studies"), "ستديز");
        assert_eq!(
            transform_word(STYLE_ARABIZED_ENGLISH, "countries"),
            "كانتريز"
        );
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "babies"), "بيبيز");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "find"), "فايند");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "mind"), "مايند");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "site"), "سايت");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "side"), "سايد");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "line"), "لاين");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "nine"), "ناين");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "mine"), "ماين");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "update"), "أبديت");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "updated"), "أبديتد");
        assert_eq!(
            transform_word(STYLE_ARABIZED_ENGLISH, "keyboards"),
            "كيبوردز"
        );
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "lines"), "لاينز");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "watches"), "واتشز");
        assert_eq!(transform_word(STYLE_ARABIZED_ENGLISH, "boxes"), "بوكسز");
    }
}
