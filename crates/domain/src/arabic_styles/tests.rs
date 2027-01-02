//! Unit tests for Arabic writing styles.

use super::tables::ARABIZED_ENGLISH_WORDS;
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
