//! Physical key rows and keysym -> text resolution.

#[cfg(target_os = "linux")]
use xkbcommon::xkb::{self, Keysym};

/// Keysym of the Arabic lam-alef ligature U+FEFB (`UFEFB`).
pub const ARABIC_LAM_ALEF_KEYSYM: u32 = 0x0100_FEFB;

/// Physical row AD01..AD12: evdev codes 16..=27 (KEY_Q..KEY_RIGHTBRACE).
pub const ROW_AD: &[u32] = &[16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27];
/// Physical row AC01..AC11: evdev codes 30..=40 (KEY_A..KEY_APOSTROPHE).
pub const ROW_AC: &[u32] = &[30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40];
/// Physical row TLDE + AB01..AB10: evdev 41 (KEY_GRAVE) then 44..=53 (KEY_Z..KEY_SLASH).
pub const ROW_AB: &[u32] = &[41, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53];

/// Linux evdev key code -> XKB key code offset.
pub const XKB_EVDEV_OFFSET: u32 = 8;

/// Resolve a keysym to the text a key must insert (KB-02).
///
/// Arabic presentation-form ligatures are decomposed so that toolkits receive
/// real letters instead of the Unicode presentation form:
/// `UFEFB` (and `UFEFC`) -> U+0644 U+0627 (lam + alef).
/// Other Arabic ligatures map to their letter sequences likewise.
#[cfg(target_os = "linux")]
pub fn text_for_keysym(keysym: Keysym) -> Option<String> {
    let ligature = match keysym.raw() {
        0x0100_FEF5 | 0x0100_FEF6 => Some("\u{0644}\u{0622}"), // lam + alef with madda
        0x0100_FEF7 | 0x0100_FEF8 => Some("\u{0644}\u{0623}"), // lam + alef with hamza above
        0x0100_FEF9 | 0x0100_FEFA => Some("\u{0644}\u{0625}"), // lam + alef with hamza below
        0x0100_FEFB | 0x0100_FEFC => Some("\u{0644}\u{0627}"), // lam + alef
        _ => None,
    };
    if let Some(text) = ligature {
        return Some(text.to_string());
    }
    let text = xkb::keysym_to_utf8(keysym);
    if text.is_empty() || text.chars().any(|ch| ch.is_control()) {
        None
    } else {
        Some(text)
    }
}

/// Label to show on a key button for `text`.
///
/// Combining marks (Arabic harakat) are shown after a dotted circle so they
/// stay visible on their own.
pub fn display_label(text: &str) -> String {
    let is_mark = |ch: char| {
        let cp = ch as u32;
        (0x064B..=0x065F).contains(&cp) || (0x0610..=0x061A).contains(&cp) || cp == 0x0670
    };
    if !text.is_empty() && text.chars().all(is_mark) {
        format!("\u{25CC}{text}")
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn lam_alef_ligature_resolves_to_two_letters() {
        let sym = xkb::keysym_from_name("UFEFB", xkb::KEYSYM_NO_FLAGS);
        assert_eq!(sym.raw(), ARABIC_LAM_ALEF_KEYSYM);
        let text = text_for_keysym(sym).expect("lam-alef resolves to text");
        assert_eq!(
            text.chars().map(|c| c as u32).collect::<Vec<_>>(),
            vec![0x0644, 0x0627]
        );
        assert!(!text.contains('\u{FEFB}'));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn other_ligatures_decompose() {
        let sym = xkb::keysym_from_name("UFEF5", xkb::KEYSYM_NO_FLAGS);
        assert_eq!(text_for_keysym(sym).as_deref(), Some("\u{0644}\u{0622}"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn plain_letters_and_emoji_keep_text() {
        let a = xkb::keysym_from_name("a", xkb::KEYSYM_NO_FLAGS);
        assert_eq!(text_for_keysym(a).as_deref(), Some("a"));
        let emoji = xkb::utf32_to_keysym(0x1F469);
        assert_eq!(text_for_keysym(emoji).as_deref(), Some("\u{1F469}"));
    }

    #[test]
    fn combining_marks_get_a_dotted_circle_only_for_display() {
        assert_eq!(display_label("\u{064E}"), "\u{25CC}\u{064E}");
        assert_eq!(display_label("ض"), "ض");
        assert_eq!(display_label("لا"), "لا");
    }
}
