use super::*;

#[test]
fn text_keymap_has_one_slot_per_character() {
    let chars: Vec<char> = "aب👩".chars().collect();
    let km = build_text_keymap(&chars).expect("keymap compiles");
    assert_eq!(km.slots.len(), 3);
    assert_eq!(km.slots[0], ('a', 2));
    assert_eq!(km.slots[2], ('👩', 4));
    assert!(km.text.contains("key_text"));
    assert!(km.text.to_lowercase().contains("1f469"));
}

#[test]
fn text_keymap_rejects_control_characters() {
    let err = build_text_keymap(&['a', '\n']).unwrap_err().to_string();
    assert!(err.contains("control character"));
}

#[test]
fn us_layout_keymap_compiles() {
    let text = layout_keymap_text("us", "").expect("us keymap");
    assert!(text.contains("xkb_keymap"));
}

#[test]
fn us_layout_keymap_modifier_keys_update_state() {
    let text = layout_keymap_text("us", "").expect("us keymap");
    let context = XkbContext::new(xkb::CONTEXT_NO_FLAGS);
    let keymap = Keymap::new_from_string(
        &context,
        text,
        xkb::KEYMAP_FORMAT_TEXT_V1,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
    .expect("keymap parses");
    for (evdev, name) in [
        (29u16, "Control"),
        (56, "Mod1"),
        (42, "Shift"),
        (125, "Mod4"),
    ] {
        let mut state = xkb::State::new(&keymap);
        let code = xkb::Keycode::new(u32::from(evdev) + XKB_EVDEV_OFFSET);
        let _ = state.update_key(code, xkb::KeyDirection::Down);
        assert!(
            state.mod_name_is_active(name, xkb::STATE_MODS_EFFECTIVE),
            "evdev {evdev} must set modifier {name}"
        );
    }
}

#[test]
fn us_layout_keymap_produces_control_keysyms() {
    let text = layout_keymap_text("us", "").expect("us keymap");
    let context = XkbContext::new(xkb::CONTEXT_NO_FLAGS);
    let keymap = Keymap::new_from_string(
        &context,
        text,
        xkb::KEYMAP_FORMAT_TEXT_V1,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
    .expect("keymap parses");
    let state = xkb::State::new(&keymap);
    for (evdev, name) in [
        (14u16, "BackSpace"),
        (15, "Tab"),
        (28, "Return"),
        (105, "Left"),
        (106, "Right"),
        (111, "Delete"),
        (103, "Up"),
        (108, "Down"),
        (102, "Home"),
        (107, "End"),
        (104, "Prior"),
        (109, "Next"),
        (1, "Escape"),
        (59, "F1"),
        (68, "F10"),
        (87, "F11"),
        (88, "F12"),
        (30, "a"),
        (46, "c"),
        (47, "v"),
        (45, "x"),
        (21, "y"),
        (44, "z"),
        (29, "Control_L"),
        (56, "Alt_L"),
        (42, "Shift_L"),
        (125, "Super_L"),
    ] {
        let code = xkb::Keycode::new(u32::from(evdev) + XKB_EVDEV_OFFSET);
        let sym = state.key_get_one_sym(code);
        let want = xkb::keysym_from_name(name, xkb::KEYSYM_NO_FLAGS);
        assert_eq!(sym, want, "evdev {evdev} must produce keysym {name}");
    }
}
