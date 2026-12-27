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

/// Normalize Arabic letters for matching: drop harakat and tatweel, fold
/// hamza forms so `ان` matches `أنا`, `إلى` matches `الى`, fold alef maqsura
/// into yeh (`علي` matches `على`) and teh marbuta into heh (`مدرسه` matches
/// `مدرسة`). The original spelling is still used for display and insertion.
pub(crate) fn normalize_arabic(text: &str) -> String {
    text.chars()
        .filter(|ch| !is_arabic_mark(*ch))
        .map(|ch| match ch {
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ؤ' => 'و',
            'ئ' | 'ى' => 'ي',
            'ة' => 'ه',
            _ => ch,
        })
        .collect()
}
