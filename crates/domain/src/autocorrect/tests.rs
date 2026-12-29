use super::*;

#[test]
fn english_typos_are_corrected_and_case_is_kept() {
    assert_eq!(correction_for("teh").as_deref(), Some("the"));
    assert_eq!(correction_for("adn").as_deref(), Some("and"));
    assert_eq!(correction_for("thier").as_deref(), Some("their"));
    assert_eq!(correction_for("Teh").as_deref(), Some("The"));
    assert_eq!(correction_for("TEH").as_deref(), Some("THE"));
    assert_eq!(correction_for("tEh").as_deref(), Some("the"));
    assert_eq!(correction_for("recieve").as_deref(), Some("receive"));
}

#[test]
fn ordinary_words_and_unlisted_input_are_never_changed() {
    for word in [
        "the",
        "hello",
        "dog",
        "bed",
        "red",
        "car",
        "pen",
        "ten",
        "walk",
        "tree",
        "bad",
        "keys",
        "code",
        "play",
        "hel",
        "waht",
        "te",
        "123",
        "two words",
    ] {
        // `waht` is in the table; every other word here must stay as typed.
        let expected = if word == "waht" { Some("what") } else { None };
        assert_eq!(correction_for(word).as_deref(), expected, "{word}");
    }
}

#[test]
fn arabic_typos_are_corrected_and_other_words_stay() {
    assert_eq!(correction_for("هاذا").as_deref(), Some("هذا"));
    assert_eq!(correction_for("هاذه").as_deref(), Some("هذه"));
    assert_eq!(correction_for("مدرسه").as_deref(), Some("مدرسة"));
    assert_eq!(correction_for("كلمه").as_deref(), Some("كلمة"));
    assert_eq!(correction_for("انا").as_deref(), Some("أنا"));
    // Names, real words and words with diacritics are left alone.
    for word in [
        "علي",
        "كاتب",
        "حالكم",
        "أمس",
        "جملة",
        "كتاب",
        "مرحبا",
        "مَدْرَسَة",
        "هاذا.",
    ] {
        assert_eq!(correction_for(word), None, "{word}");
    }
}
