use super::*;

#[test]
fn suggestion_words_convert_arabic_digits() {
    assert_eq!(clean_word("سنة٢٠٢٦"), "سنة2026");
    assert_eq!(clean_word("٩٩"), "99");
    assert_eq!(clean_word("hello"), "hello");
}
