// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
//! Microphone capture for push-to-talk (completion plan Phase 9, KBoard K8).
//!
//! Kibo records a mono 16 kHz 16-bit WAV through the first available session
//! recorder: PipeWire `pw-record`, PulseAudio `parecord` or ALSA `arecord`.
//! The recording runs until [`Recording::finish`] sends `SIGINT`, which makes
//! all three tools finalize the WAV header. No audio is stored unless the
//! user starts a recording; the temporary file is removed after
//! transcription by the caller. When no recorder is installed, [`start`]
//! returns an error and never reports a started recording.

use std::ffi::OsStr;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static ACTIVE_PATH: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();
static WAVE_LEVEL: AtomicU16 = AtomicU16::new(0);

/// Current microphone level (0–1000) measured from the real PCM samples of
/// the active recording, so the keyboard can draw a live waveform.
pub fn current_level() -> u16 {
    let Some(path) = ACTIVE_PATH
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
    else {
        return 0;
    };
    let Ok(mut file) = fs::File::open(&path) else {
        return 0;
    };
    let len = file.metadata().map(|meta| meta.len()).unwrap_or(0);
    if len <= 3200 {
        return 0;
    }
    let start = len.saturating_sub(3200);
    if file.seek(SeekFrom::Start(start)).is_err() {
        return 0;
    }
    let mut bytes = Vec::with_capacity(3200);
    if file.take(3200).read_to_end(&mut bytes).is_err() || bytes.len() < 2 {
        return 0;
    }
    let mut sum = 0.0f64;
    let mut count = 0usize;
    for pair in bytes.chunks_exact(2) {
        let sample = i16::from_le_bytes([pair[0], pair[1]]);
        let value = f64::from(sample);
        sum += value * value;
        count += 1;
    }
    if count == 0 {
        return 0;
    }
    let rms = (sum / count as f64).sqrt();
    let level = ((rms / 32_768.0) * 6_000.0).clamp(0.0, 1_000.0) as u16;
    WAVE_LEVEL.store(level, Ordering::Relaxed);
    level
}

/// Session recorder used for push-to-talk capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorder {
    PwRecord,
    Parecord,
    Arecord,
}

impl Recorder {
    /// Executable name looked up on `PATH`.
    pub fn binary(self) -> &'static str {
        match self {
            Self::PwRecord => "pw-record",
            Self::Parecord => "parecord",
            Self::Arecord => "arecord",
        }
    }

    /// Arguments that record a mono 16 kHz WAV to `path` until interrupted.
    pub fn args(self, path: &Path) -> Vec<String> {
        let target = path.to_string_lossy().into_owned();
        match self {
            Self::PwRecord => vec![
                "--rate".into(),
                "16000".into(),
                "--channels".into(),
                "1".into(),
                "--format".into(),
                "s16".into(),
                target,
            ],
            Self::Parecord => vec![
                "--rate=16000".into(),
                "--channels=1".into(),
                "--format=s16le".into(),
                "--file-format=wav".into(),
                target,
            ],
            Self::Arecord => vec![
                "-q".into(),
                "-f".into(),
                "S16_LE".into(),
                "-r".into(),
                "16000".into(),
                "-c".into(),
                "1".into(),
                "-t".into(),
                "wav".into(),
                target,
            ],
        }
    }

    /// All known recorders in preference order.
    pub fn all() -> [Recorder; 3] {
        [Self::PwRecord, Self::Parecord, Self::Arecord]
    }
}

fn exists_in_path(name: &str, path_var: Option<&OsStr>) -> bool {
    let Some(path_var) = path_var else {
        return false;
    };
    std::env::split_paths(path_var)
        .map(|dir| dir.join(name))
        .any(|candidate| candidate.is_file())
}

/// Find the first recorder installed on `PATH`.
pub fn find_recorder() -> Option<Recorder> {
    let path = std::env::var_os("PATH");
    Recorder::all()
        .into_iter()
        .find(|tool| exists_in_path(tool.binary(), path.as_deref()))
}

/// An in-progress recording. Dropping it kills the recorder without waiting.
pub struct Recording {
    child: Child,
    path: PathBuf,
    tool: Recorder,
}

impl Recording {
    /// Temporary WAV path being written.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Recorder in use.
    pub fn tool(&self) -> Recorder {
        self.tool
    }

    /// Stop the recorder with `SIGINT` (so the WAV header is finalized), wait
    /// for it to exit, and return the WAV path when the file has audio data.
    pub fn finish(mut self) -> Result<PathBuf, String> {
        // `/bin/kill` is part of coreutils/util-linux on every Linux system;
        // SIGINT lets the recorder write the final WAV header.
        let interrupt = Command::new("kill")
            .arg("-INT")
            .arg(self.child.id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if !interrupt.is_ok_and(|status| status.success()) {
            let _ = self.child.kill();
        }
        let status = self
            .child
            .wait()
            .map_err(|err| format!("wait for {}: {err}", self.tool.binary()))?;
        let _ = status;
        let len = fs::metadata(&self.path)
            .map_err(|err| format!("recording missing: {err}"))?
            .len();
        // A canonical WAV header is 44 bytes; shorter means no audio arrived.
        if len <= 44 {
            let _ = fs::remove_file(&self.path);
            return Err(format!(
                "{} produced no audio ({} bytes)",
                self.tool.binary(),
                len
            ));
        }
        // Hand the WAV to the caller and disarm the Drop cleanup.
        let finished = self.path.clone();
        self.path = PathBuf::new();
        if let Ok(mut guard) = ACTIVE_PATH.get_or_init(|| Mutex::new(None)).lock() {
            *guard = None;
        }
        WAVE_LEVEL.store(0, Ordering::Relaxed);
        Ok(finished)
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        if !self.path.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn temp_wav_path() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("vk-voice-{}-{nanos}.wav", std::process::id()))
}

/// Start recording from the default microphone. Returns an error when no
/// recorder binary exists or the process cannot start.
pub fn start() -> Result<Recording, String> {
    let tool = find_recorder().ok_or_else(|| {
        "no microphone recorder found (install pw-record, parecord or arecord)".to_string()
    })?;
    let path = temp_wav_path();
    let child = Command::new(tool.binary())
        .args(tool.args(&path))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("start {}: {err}", tool.binary()))?;
    let recording = Recording { child, path, tool };
    if let Ok(mut guard) = ACTIVE_PATH.get_or_init(|| Mutex::new(None)).lock() {
        *guard = Some(recording.path.clone());
    }
    Ok(recording)
}

#[cfg(test)]
mod tests;
