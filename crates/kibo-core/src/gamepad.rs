// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
//! Gamepad event decoding (completion plan Phase 9, KBoard port K8).
//!
//! Linux joysticks and gamepads appear as `evdev` character devices that
//! stream `struct input_event` records. On 64-bit Linux each record is 24
//! bytes: a 16-byte `timeval` timestamp, then `type: u16`, `code: u16` and
//! `value: i32` (little-endian). Kibo maps only key/button presses
//! (`EV_KEY`, `value == 1`) to navigation and editing actions; releases and
//! auto-repeats are ignored so holding a button does not flood the field.
//!
//! The platform reader opens the device and sends actions to the UI; the
//! parser here is pure and covered by unit tests.

/// Size of one `input_event` record on 64-bit Linux.
pub const EVENT_BYTES: usize = 24;
/// `EV_KEY` event type.
const EV_KEY: u16 = 1;

/// Action produced by a gamepad button press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamepadAction {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    Space,
    Backspace,
}

impl GamepadAction {
    /// Stable log name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
            Self::Confirm => "confirm",
            Self::Back => "back",
            Self::Space => "space",
            Self::Backspace => "backspace",
        }
    }

    /// Human-readable label for status messages.
    pub fn label(self) -> &'static str {
        match self {
            Self::Up => "↑",
            Self::Down => "↓",
            Self::Left => "←",
            Self::Right => "→",
            Self::Confirm => "⏎",
            Self::Back => "Esc",
            Self::Space => "␣",
            Self::Backspace => "⌫",
        }
    }
}

/// Map an evdev `(type, code, value)` triple to an action. Only key presses
/// (`EV_KEY` with `value == 1`) produce actions.
pub fn action_for_event(event_type: u16, code: u16, value: i32) -> Option<GamepadAction> {
    if event_type != EV_KEY || value != 1 {
        return None;
    }
    match code {
        // Linux input-event-codes.h BTN_* and KEY_* values.
        0x220 | 103 => Some(GamepadAction::Up), // BTN_DPAD_UP, KEY_UP
        0x221 | 108 => Some(GamepadAction::Down), // BTN_DPAD_DOWN, KEY_DOWN
        0x222 | 105 => Some(GamepadAction::Left), // BTN_DPAD_LEFT, KEY_LEFT
        0x223 | 106 => Some(GamepadAction::Right), // BTN_DPAD_RIGHT, KEY_RIGHT
        0x130 | 28 | 0x133 => Some(GamepadAction::Confirm), // BTN_SOUTH (A), KEY_ENTER, BTN_START
        0x131 | 1 | 0x13a => Some(GamepadAction::Back), // BTN_EAST (B), KEY_ESC, BTN_SELECT
        0x132 | 57 => Some(GamepadAction::Space), // BTN_WEST (X), KEY_SPACE
        0x134 | 14 => Some(GamepadAction::Backspace), // BTN_NORTH (Y), KEY_BACKSPACE
        _ => None,
    }
}

/// Decode a stream of `input_event` records, returning the actions in order.
/// Trailing bytes that do not form a complete record are ignored.
pub fn parse_events(bytes: &[u8]) -> Vec<GamepadAction> {
    let mut out = Vec::new();
    for record in bytes.as_chunks::<EVENT_BYTES>().0 {
        let event_type = u16::from_le_bytes([record[16], record[17]]);
        let code = u16::from_le_bytes([record[18], record[19]]);
        let value = i32::from_le_bytes([record[20], record[21], record[22], record[23]]);
        if let Some(action) = action_for_event(event_type, code, value) {
            out.push(action);
        }
    }
    out
}

/// Byte length of a complete event stream (for buffered reads).
pub fn complete_len(bytes: usize) -> usize {
    bytes / EVENT_BYTES * EVENT_BYTES
}

#[cfg(test)]
mod tests {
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
}
