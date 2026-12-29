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
