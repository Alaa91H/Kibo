use super::*;

fn record(event_type: u16, code: u16, value: i32) -> [u8; EVENT_BYTES] {
    let mut out = [0u8; EVENT_BYTES];
    out[16..18].copy_from_slice(&event_type.to_le_bytes());
    out[18..20].copy_from_slice(&code.to_le_bytes());
    out[20..24].copy_from_slice(&value.to_le_bytes());
    out
}

#[test]
fn dpad_face_buttons_and_keyboard_codes_map_to_actions() {
    let mut stream = Vec::new();
    stream.extend_from_slice(&record(EV_KEY, 0x220, 1));
    stream.extend_from_slice(&record(EV_KEY, 0x223, 1));
    stream.extend_from_slice(&record(EV_KEY, 0x130, 1));
    stream.extend_from_slice(&record(EV_KEY, 0x131, 1));
    stream.extend_from_slice(&record(EV_KEY, 57, 1));
    stream.extend_from_slice(&record(EV_KEY, 14, 1));
    let actions = parse_events(&stream);
    assert_eq!(
        actions,
        vec![
            GamepadAction::Up,
            GamepadAction::Right,
            GamepadAction::Confirm,
            GamepadAction::Back,
            GamepadAction::Space,
            GamepadAction::Backspace,
        ]
    );
    assert_eq!(GamepadAction::Up.label(), "↑");
    assert_eq!(GamepadAction::Confirm.name(), "confirm");
}

#[test]
fn releases_repeats_syn_and_unknown_codes_are_ignored() {
    let mut stream = Vec::new();
    stream.extend_from_slice(&record(EV_KEY, 0x220, 0)); // release
    stream.extend_from_slice(&record(EV_KEY, 0x220, 2)); // auto-repeat
    stream.extend_from_slice(&record(0, 0, 0)); // EV_SYN
    stream.extend_from_slice(&record(3, 0x220, 1)); // EV_ABS
    stream.extend_from_slice(&record(EV_KEY, 999, 1)); // unknown key
    stream.extend_from_slice(&record(EV_KEY, 0x130, 1)); // the only press
    assert_eq!(parse_events(&stream), vec![GamepadAction::Confirm]);
    // A truncated record is ignored and the complete length is a multiple.
    let mut truncated = record(EV_KEY, 0x220, 1).to_vec();
    truncated.extend_from_slice(&[1, 2, 3]);
    assert_eq!(parse_events(&truncated).len(), 1);
    assert_eq!(complete_len(27), 24);
    assert_eq!(complete_len(24), 24);
    assert_eq!(complete_len(10), 0);
}

#[test]
fn every_action_roundtrips_its_name_and_label() {
    for action in [
        GamepadAction::Up,
        GamepadAction::Down,
        GamepadAction::Left,
        GamepadAction::Right,
        GamepadAction::Confirm,
        GamepadAction::Back,
        GamepadAction::Space,
        GamepadAction::Backspace,
    ] {
        assert!(!action.name().is_empty());
        assert!(!action.label().is_empty());
    }
}

#[test]
fn arbitrary_and_mutated_streams_never_panic_and_keep_length_invariants() {
    let mut state = 0x0bad_f00du64;
    for len in 0..160usize {
        let mut bytes = vec![0u8; len];
        for byte in &mut bytes {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            *byte = (state >> 24) as u8;
        }
        let actions = parse_events(&bytes);
        assert!(actions.len() <= len / EVENT_BYTES);
        let complete = complete_len(len);
        assert!(complete <= len && complete.is_multiple_of(EVENT_BYTES));
        assert_eq!(parse_events(&bytes[..complete]).len(), actions.len());
    }
    let mut valid = Vec::new();
    for code in [0x220u16, 0x130, 0x131, 57, 14] {
        valid.extend_from_slice(&record(EV_KEY, code, 1));
    }
    for cut in 0..valid.len() {
        let _ = parse_events(&valid[..cut]);
    }
    assert_eq!(parse_events(&valid).len(), 5);
}
