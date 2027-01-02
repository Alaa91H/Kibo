//! Phase 0 injection spike library.

pub mod keymap;
pub mod protocol;
pub mod vkbd;
pub mod vptr;
pub mod xtest;

use xkbcommon::xkb::{self, Keysym};

/// Keysym value of the Arabic lam-alef presentation-form ligature (U+FEFB).
pub const ARABIC_LAM_ALEF: u32 = 0x0100_FEFB;

/// Product rule (KB-02): a key produces text, not just a keysym.
///
/// The `ara` XKB layout maps its lam-alef key to the presentation form
/// U+FEFB. Typing that keysym literally makes some toolkits insert the
/// ligature code point U+FEFB instead of the two letters lam + alef
/// (U+0644 U+0627). The keyboard resolves such keys to decomposed text (S3).
pub fn text_for_keysym(keysym: Keysym) -> Option<String> {
    if keysym.raw() == ARABIC_LAM_ALEF {
        return Some("\u{0644}\u{0627}".to_string());
    }
    let text = xkb::keysym_to_utf8(keysym);
    if text.is_empty() || text.chars().any(|ch| ch.is_control()) {
        None
    } else {
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lam_alef_keysym_produces_two_letters_not_ligature() {
        let sym = xkb::keysym_from_name("UFEFB", xkb::KEYSYM_NO_FLAGS);
        assert_eq!(sym.raw(), ARABIC_LAM_ALEF);
        let text = text_for_keysym(sym).expect("lam-alef has text");
        assert_eq!(text, "\u{0644}\u{0627}");
        assert!(!text.contains('\u{FEFB}'));
    }

    #[test]
    fn plain_letters_and_emoji_keep_their_text() {
        let a = xkb::keysym_from_name("a", xkb::KEYSYM_NO_FLAGS);
        assert_eq!(text_for_keysym(a).as_deref(), Some("a"));
        let emoji = xkb::utf32_to_keysym(0x1F469);
        assert_eq!(text_for_keysym(emoji).as_deref(), Some("\u{1F469}"));
    }
}
