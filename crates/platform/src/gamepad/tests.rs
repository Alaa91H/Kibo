use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("vk-gamepad-{}-{name}-{nanos}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    dir
}

#[test]
fn joystick_links_are_sorted_and_filtered() {
    let dir = temp_dir("links");
    fs::write(dir.join("usb-Keyboard-event-kbd"), b"").expect("write");
    fs::write(dir.join("usb-PadB-event-joystick"), b"").expect("write");
    fs::write(dir.join("usb-PadA-event-joystick"), b"").expect("write");
    let found = first_joystick_in(&dir).expect("joystick");
    assert_eq!(
        found.file_name().and_then(|n| n.to_str()),
        Some("usb-PadA-event-joystick")
    );
    let empty = temp_dir("empty");
    assert!(first_joystick_in(&empty).is_none());
    assert!(first_joystick_in(&empty.join("missing")).is_none());
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&empty);
}

#[test]
fn reader_decodes_records_from_a_file_and_stops_on_disconnect() {
    let dir = temp_dir("read");
    let path = dir.join("event-joystick");
    let mut bytes = vec![0u8; RECORD_BYTES * 2];
    // Up press (EV_KEY=1, BTN_DPAD_UP=0x220, value 1) in the first record.
    bytes[16..18].copy_from_slice(&1u16.to_le_bytes());
    bytes[18..20].copy_from_slice(&0x220u16.to_le_bytes());
    bytes[20..24].copy_from_slice(&1i32.to_le_bytes());
    // Confirm press in the second record.
    bytes[RECORD_BYTES + 16..RECORD_BYTES + 18].copy_from_slice(&1u16.to_le_bytes());
    bytes[RECORD_BYTES + 18..RECORD_BYTES + 20].copy_from_slice(&0x130u16.to_le_bytes());
    bytes[RECORD_BYTES + 20..RECORD_BYTES + 24].copy_from_slice(&1i32.to_le_bytes());
    fs::write(&path, &bytes).expect("write");
    let (tx, rx) = channel();
    let err = read_device(&path, &tx).expect_err("EOF is reported");
    assert!(err.contains("closed"), "{err}");
    let actions: Vec<GamepadAction> = rx.try_iter().collect();
    assert_eq!(actions, vec![GamepadAction::Up, GamepadAction::Confirm]);
    let missing = read_device(&dir.join("nope"), &tx);
    assert!(missing.is_err());
    let _ = fs::remove_dir_all(&dir);
}
