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
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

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
    std::env::temp_dir().join(format!("kibo-voice-{}-{nanos}.wav", std::process::id()))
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
    Ok(Recording { child, path, tool })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorder_args_target_a_mono_16khz_wav() {
        let path = Path::new("/tmp/kibo-test.wav");
        for tool in Recorder::all() {
            let args = tool.args(path);
            let joined = args.join(" ");
            assert!(joined.contains("16000"), "{tool:?}: {joined}");
            assert!(
                joined.contains('1') && (joined.contains("--channels") || joined.contains("-c")),
                "{tool:?}: {joined}"
            );
            assert!(
                args.last()
                    .is_some_and(|last| last.ends_with("kibo-test.wav"))
            );
            assert!(!tool.binary().is_empty());
        }
        let pw = Recorder::PwRecord.args(path).join(" ");
        assert!(pw.contains("--format s16"));
        let pa = Recorder::Parecord.args(path).join(" ");
        assert!(pa.contains("--file-format=wav") && pa.contains("--format=s16le"));
        let al = Recorder::Arecord.args(path).join(" ");
        assert!(al.contains("S16_LE") && al.contains("-t wav"));
    }

    #[test]
    fn recorder_lookup_uses_the_given_path() {
        let dir = std::env::temp_dir().join(format!("kibo-rec-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        fs::write(dir.join("arecord"), b"").expect("write fake");
        let path_var = std::ffi::OsString::from(dir.as_os_str());
        assert!(exists_in_path("arecord", Some(path_var.as_os_str())));
        assert!(!exists_in_path("pw-record", Some(path_var.as_os_str())));
        assert!(!exists_in_path("arecord", None));
        let _ = fs::remove_dir_all(&dir);
    }
}
