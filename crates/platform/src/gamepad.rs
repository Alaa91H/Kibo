// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
//! Gamepad device discovery and reader (completion plan Phase 9, KBoard K8).
//!
//! The device path comes from `KIBO_GAMEPAD_DEVICE` when set, otherwise the
//! first `/dev/input/by-id/*-event-joystick` link is used. A background
//! thread reads 24-byte `input_event` records and sends decoded
//! [`GamepadAction`]s through a channel; the UI polls the receiver on the
//! GTK main loop. A missing or unreadable device yields an error status
//! (`VKBD gamepad status=unavailable`), never a pretend success.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use domain::gamepad::{EVENT_BYTES, GamepadAction, complete_len, parse_events};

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
            eprintln!("vkbd: gamepad: {err}");
        }
    });
    Ok((path, rx))
}

/// Number of bytes in one `input_event` record (24 on 64-bit Linux).
pub const RECORD_BYTES: usize = EVENT_BYTES;

#[cfg(test)]
mod tests;
