// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
//! Gamepad device discovery and reader (completion plan Phase 9, KBoard K8).
//!
//! The device path comes from `KIBO_GAMEPAD_DEVICE` when set, otherwise the
//! first `/dev/input/by-id/*-event-joystick` link is used. A background
//! thread reads 24-byte `input_event` records and sends decoded
//! [`GamepadAction`]s through a channel; the UI polls the receiver on the
//! GTK main loop. A missing or unreadable device yields an error status
//! (`KIBO gamepad status=unavailable`), never a pretend success.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use kibo_core::gamepad::{EVENT_BYTES, GamepadAction, complete_len, parse_events};

/// Where Kibo looks for a gamepad device.
pub fn device_path() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("KIBO_GAMEPAD_DEVICE")
        && !explicit.is_empty()
    {
        let path = PathBuf::from(explicit);
        return path.is_file().then_some(path);
    }
    first_joystick_in(Path::new("/dev/input/by-id"))
}

/// First `*-event-joystick` entry in `dir` (sorted for determinism).
pub fn first_joystick_in(dir: &Path) -> Option<PathBuf> {
    let mut names: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with("-event-joystick"))
        })
        .collect();
    names.sort();
    names.into_iter().next()
}

/// Decode a plain byte buffer (exposed for tests and diagnostics).
pub fn actions_from_bytes(bytes: &[u8]) -> Vec<GamepadAction> {
    parse_events(bytes)
}

/// Run `on_action` for every button press read from `path` until the device
/// closes or the receiver is dropped. Blocks the calling thread.
pub fn read_device(path: &Path, tx: &Sender<GamepadAction>) -> Result<(), String> {
    let mut file = File::open(path).map_err(|err| format!("open {}: {err}", path.display()))?;
    let mut pending: Vec<u8> = Vec::new();
    let mut buf = [0u8; 256];
    loop {
        match file.read(&mut buf) {
            Ok(0) => return Err("gamepad device closed".into()),
            Ok(n) => {
                pending.extend_from_slice(&buf[..n]);
                let complete = complete_len(pending.len());
                if complete > 0 {
                    for action in parse_events(&pending[..complete]) {
                        if tx.send(action).is_err() {
                            return Ok(());
                        }
                    }
                    pending.drain(..complete);
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(format!("read {}: {err}", path.display())),
        }
    }
}

/// Start the reader thread when a device exists. Returns the action receiver
/// and the device path, or an error string suitable for a log line.
pub fn start_listener() -> Result<(PathBuf, Receiver<GamepadAction>), String> {
    let path = device_path().ok_or_else(|| "no gamepad device found".to_string())?;
    // Open once here so an unreadable device fails fast on the caller thread.
    File::open(&path).map_err(|err| format!("open {}: {err}", path.display()))?;
    let (tx, rx) = channel();
    let thread_path = path.clone();
    std::thread::spawn(move || {
        if let Err(err) = read_device(&thread_path, &tx) {
            eprintln!("kibo: gamepad: {err}");
        }
    });
    Ok((path, rx))
}

/// Number of bytes in one `input_event` record (24 on 64-bit Linux).
pub const RECORD_BYTES: usize = EVENT_BYTES;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "kibo-gamepad-{}-{name}-{nanos}",
            std::process::id()
        ));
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
}
