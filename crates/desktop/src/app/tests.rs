use super::*;

#[test]
fn scripts_in_texts_distinguishes_arabic_latin_and_mixed() {
    assert_eq!(scripts_in_texts(["ض", "س"].into_iter()), (true, false));
    assert_eq!(scripts_in_texts(["a", "b"].into_iter()), (false, true));
    assert_eq!(scripts_in_texts(["a", "ب"].into_iter()), (true, true));
    assert_eq!(scripts_in_texts(["1", "?"].into_iter()), (false, false));
}
