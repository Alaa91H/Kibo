use super::*;

#[test]
fn sym_codepoint_converts_unicode_and_legacy_keysyms() {
    assert_eq!(sym_codepoint(0x61), 0x61);
    assert_eq!(sym_codepoint(0x0100_0627), 0x0627);
    assert_eq!(sym_codepoint(0x0101_F600), 0x1F600);
    // Arabic layouts use the legacy keysym range: Arabic_meem is U+0645.
    assert_eq!(sym_codepoint(0x05e5), 0x0645);
    assert_eq!(sym_codepoint(0x05d3), 0x0633);
    // Shift_L and dead keys produce no character.
    assert_eq!(sym_codepoint(XK_SHIFT_L), 0);
    assert_eq!(sym_codepoint(0), 0);
}

#[test]
fn group_levels_read_the_active_group() {
    // XKB key symbol map: width 4, group 0 = us (a, A), group 1 = ara (ش, fatha).
    let syms = [0x61, 0x41, 0, 0, 0x5d4, 0x5f0, 0, 0];
    assert_eq!(group_levels(&syms, 4, 0), (0x61, 0x41));
    assert_eq!(group_levels(&syms, 4, 1), (0x5d4, 0x5f0));
    // A 2-level key: width 2, group 0 only.
    assert_eq!(group_levels(&[0x71, 0x51], 2, 0), (0x71, 0x51));
    // Missing groups and missing levels read as NoSymbol (0).
    assert_eq!(group_levels(&[0x71, 0x51], 2, 1), (0, 0));
    assert_eq!(group_levels(&[0x71], 2, 0), (0x71, 0));
    assert_eq!(group_levels(&[], 0, 0), (0, 0));
}
