// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
//! Haptic feedback through feedbackd (completion plan Phase 9, KBoard K8).
//!
//! Linux phones (PinePhone, Librem 5, Mobian, Phosh) run `feedbackd`, which
//! exposes vibration, LED and sound feedback for named events. Kibo triggers
//! the short `message-new-instant` event in the `quiet` profile through
//! `fbcli`; feedbackd's own profile and device themes decide whether a
//! vibration, a sound or nothing is produced. When `fbcli` is not installed
//! no process is started and [`pulse`] returns `false`; Kibo never reports a
//! vibration it did not request.

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Event sent for a key tap (the event naming spec's instant message cue).
pub const EVENT: &str = "message-new-instant";

/// Arguments passed to `fbcli` for a short key-tap pulse.
pub fn fbcli_args() -> [&'static str; 7] {
    [
        "--event",
        EVENT,
        "--profile",
        "quiet",
        "--timeout",
        "1",
        "--quiet",
    ]
}

fn in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// True when `fbcli` is available on PATH.
pub fn available() -> bool {
    in_path("fbcli").is_some()
}

/// Ask feedbackd for a short haptic pulse. Returns `true` only when `fbcli`
/// was found and the process was started; the hardware result is decided by
/// feedbackd and the device theme and is not observable here.
pub fn pulse() -> bool {
    let Some(binary) = in_path("fbcli") else {
        return false;
    };
    // `fbcli` exits at once when stdin is not connected to a terminal; the
    // timeout makes the daemon stop the event even without waiting.
    match Command::new(binary)
        .args(fbcli_args())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(mut child) => {
            // Reap the short-lived helper in the background so it cannot
            // become a zombie and key presses never block on it.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests;
