use super::*;

#[test]
fn normalized_prefix_and_equality_match_normalized_strings() {
    for (text, wanted) in [
        ("مدرسة", "مدرسه"),
        ("مَرْحَبًا", "مرحبا"),
        ("أَنَا", "انا"),
        ("عَلَى", "علي"),
        ("", ""),
    ] {
        assert!(equals_normalized(text, wanted), "{text} == {wanted}");
        assert!(
            starts_with_normalized(text, wanted),
            "{text} starts {wanted}"
        );
    }
    assert!(!equals_normalized("مدرسة", "مدرس"));
    assert!(!starts_with_normalized("مدرسة", "مدرك"));
    assert!(starts_with_normalized("مدرسة", "مدر"));
    assert!(!starts_with_normalized("مدرسة", "مدرسةة"));
}
