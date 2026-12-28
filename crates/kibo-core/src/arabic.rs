//! Arabic text folding shared by suggestions, the personal dictionary,
//! autocorrect and the profanity filter. This is a leaf module (no crate
//! dependencies) so filters can use it without a circular dependency.

/// Arabic diacritics (harakat), Quranic marks and tatweel are part of the
/// word visually but are not letters for matching: they are ignored.
pub(crate) fn is_arabic_mark(ch: char) -> bool {
    matches!(
        ch as u32,
        0x0640 | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED
    )
}

/// Fold one Arabic letter for matching (hamza forms, alef maqsura, teh
/// marbuta); other characters stay as they are.
fn fold_arabic_letter(ch: char) -> char {
    match ch {
        'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
        'ؤ' => 'و',
        'ئ' | 'ى' => 'ي',
        'ة' => 'ه',
        _ => ch,
    }
}

/// Normalize Arabic letters for matching: drop harakat and tatweel, fold
/// hamza forms so `ان` matches `أنا`, `إلى` matches `الى`, fold alef maqsura
/// into yeh (`علي` matches `على`) and teh marbuta into heh (`مدرسه` matches
/// `مدرسة`). The original spelling is still used for display and insertion.
pub(crate) fn normalize_arabic(text: &str) -> String {
    text.chars()
        .filter(|ch| !is_arabic_mark(*ch))
        .map(fold_arabic_letter)
        .collect()
}

/// True when the folded form of `text` starts with the already-folded
/// `wanted` prefix. Compares in one pass without allocating a `String`, which
/// matters when scanning hundreds of suggestion candidates per keystroke.
pub(crate) fn starts_with_normalized(text: &str, wanted: &str) -> bool {
    let mut want = wanted.chars();
    let mut next = want.next();
    for ch in text.chars().filter(|ch| !is_arabic_mark(*ch)) {
        let Some(expected) = next else {
            return true;
        };
        if expected != fold_arabic_letter(ch) {
            return false;
        }
        next = want.next();
    }
    next.is_none()
}

/// True when the folded form of `text` equals the already-folded `wanted`.
pub(crate) fn equals_normalized(text: &str, wanted: &str) -> bool {
    let mut want = wanted.chars();
    for ch in text.chars().filter(|ch| !is_arabic_mark(*ch)) {
        if want.next() != Some(fold_arabic_letter(ch)) {
            return false;
        }
    }
    want.next().is_none()
}

#[cfg(test)]
mod tests {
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
}
