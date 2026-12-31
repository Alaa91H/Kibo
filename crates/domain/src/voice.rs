//! Offline voice input policy (completion plan Phase 9, KBoard port K8).
//!
//! Kibo does not bundle a speech model. Voice input uses an installed
//! whisper.cpp command line tool (`whisper-cli`) with a GGML model that the
//! user downloads explicitly, after giving consent, into
//! `$XDG_DATA_HOME/kibo/voice/`. This module holds the pure policy: model
//! list, installed-model checks, download URL rules, command arguments,
//! transcript cleaning, the push-to-talk state machine and the status line
//! reported by `kibo doctor`.

use std::path::{Path, PathBuf};

use crate::digits::latin_digits;

/// Model used when the user does not pick one.
pub const DEFAULT_MODEL: &str = "base";
/// Longest transcript kept from a transcription run.
pub const MAX_TRANSCRIPT_CHARS: usize = 5000;

/// One whisper.cpp GGML model that Kibo can download and use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceModel {
    pub id: &'static str,
    pub file: &'static str,
    /// Approximate file size in bytes; used only for sanity bounds.
    pub approx_bytes: u64,
}

/// Models offered by `kibo voice fetch-model` (whisper.cpp names).
pub const MODELS: &[VoiceModel] = &[
    VoiceModel {
        id: "tiny",
        file: "ggml-tiny.bin",
        approx_bytes: 77_700_000,
    },
    VoiceModel {
        id: "base",
        file: "ggml-base.bin",
        approx_bytes: 148_000_000,
    },
    VoiceModel {
        id: "small",
        file: "ggml-small.bin",
        approx_bytes: 488_000_000,
    },
];

/// Look up a model by id (case-insensitive; surrounding spaces ignored).
pub fn model(id: &str) -> Option<&'static VoiceModel> {
    let wanted = id.trim();
    MODELS
        .iter()
        .find(|entry| entry.id.eq_ignore_ascii_case(wanted))
}

/// `$XDG_DATA_HOME/kibo/voice`, falling back to `$HOME/.local/share/kibo/voice`.
pub fn voice_data_dir() -> Option<PathBuf> {
    Some(crate::paths::data_home()?.join("kibo").join("voice"))
}

/// Folder where Kibo installs the whisper.cpp command line tool and its
/// shared libraries when the user downloads the engine from the settings.
pub fn engine_dir() -> Option<PathBuf> {
    Some(voice_data_dir()?.join("whisper.cpp"))
}

/// Default path of `model`'s GGML file, or `None` when no data directory is known.
pub fn model_path(model: &VoiceModel) -> Option<PathBuf> {
    voice_data_dir().map(|dir| dir.join(model.file))
}

fn regular_file_len(path: &Path) -> Option<u64> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    meta.file_type().is_file().then_some(meta.len())
}

/// True when `path` is a regular file whose size is within half to double of
/// the model's approximate size (rejects empty, truncated or oversized files).
pub fn installed_model(path: &Path, model: &VoiceModel) -> bool {
    let Some(len) = regular_file_len(path) else {
        return false;
    };
    let low = model.approx_bytes / 2;
    let high = model.approx_bytes.saturating_mul(2);
    len >= low && len <= high
}

/// True when `model` is installed at its default data path.
pub fn is_model_installed(model: &VoiceModel) -> bool {
    model_path(model).is_some_and(|path| installed_model(&path, model))
}

/// Check a model download URL. A download needs explicit consent, must use
/// HTTPS, and must be a plain URL without whitespace or credentials.
pub fn validate_model_url(url: &str, consent: bool) -> Result<(), String> {
    if !consent {
        return Err(
            "model download needs explicit consent (pass --consent or set voice.network_consent=true)"
                .into(),
        );
    }
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed.len() > 300
        || trimmed
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
        || trimmed.contains('@')
    {
        return Err("invalid model URL".into());
    }
    match trimmed.strip_prefix("https://") {
        Some(rest) if !rest.is_empty() && !rest.starts_with('/') => Ok(()),
        _ => Err("model URL must start with https://".into()),
    }
}

fn whisper_language(lang: Option<&str>) -> String {
    let Some(raw) = lang.map(str::trim).filter(|value| !value.is_empty()) else {
        return "auto".into();
    };
    let valid = (2..=5).contains(&raw.len()) && raw.chars().all(|ch| ch.is_ascii_alphabetic());
    if valid {
        raw.to_ascii_lowercase()
    } else {
        "auto".into()
    }
}

/// Arguments passed to whisper.cpp's command line tool for one file.
pub fn build_whisper_args(model: &Path, wav: &Path, lang: Option<&str>) -> Vec<String> {
    vec![
        "-m".into(),
        model.to_string_lossy().into_owned(),
        "-f".into(),
        wav.to_string_lossy().into_owned(),
        "-l".into(),
        whisper_language(lang),
        "-nt".into(),
    ]
}

/// Remove whisper's non-speech markers (case-insensitive) from one line.
fn strip_markers(line: &str) -> String {
    const MARKERS: &[&str] = &[
        "[blank_audio]",
        "[silence]",
        "(silence)",
        "(blank audio)",
        "[music]",
        "(music)",
    ];
    let mut out = line.to_string();
    loop {
        let lower = out.to_ascii_lowercase();
        let found = MARKERS.iter().find_map(|marker| {
            lower
                .find(marker)
                .map(|start| (start, start + marker.len()))
        });
        match found {
            Some((start, end)) => {
                out.replace_range(start..end, " ");
            }
            None => break,
        }
    }
    out
}

/// Remove a leading whisper timestamp block such as
/// `[00:00:00.000 --> 00:00:02.000]` from a transcript line.
fn strip_timestamp(line: &str) -> &str {
    let trimmed = line.trim_start();
    let Some(rest) = trimmed.strip_prefix('[') else {
        return trimmed;
    };
    let Some((inside, after)) = rest.split_once(']') else {
        return trimmed;
    };
    if inside.contains("-->") {
        after.trim_start()
    } else {
        trimmed
    }
}

/// Clean whisper.cpp output into text that Kibo can show or type: timestamps
/// and non-speech markers are removed, control characters are dropped,
/// whitespace collapses to one space, digits become Latin digits (ADR-0015),
/// and the result is capped at [`MAX_TRANSCRIPT_CHARS`] characters.
pub fn clean_transcript(raw: &str) -> String {
    let mut joined = String::new();
    for line in raw.lines() {
        let line = strip_markers(strip_timestamp(line));
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if !joined.is_empty() {
            joined.push(' ');
        }
        joined.push_str(line);
    }
    let mut out = String::new();
    let mut count = 0usize;
    let mut last_space = true;
    for ch in joined.chars() {
        if count >= MAX_TRANSCRIPT_CHARS {
            break;
        }
        if ch.is_control() && !ch.is_whitespace() {
            continue;
        }
        let ch = if ch.is_whitespace() { ' ' } else { ch };
        if ch == ' ' {
            if last_space {
                continue;
            }
            last_space = true;
        } else {
            last_space = false;
        }
        out.push(ch);
        count += 1;
    }
    latin_digits(out.trim_end())
}

/// Parse the standard output of a transcription run into clean text.
pub fn parse_transcript_output(stdout: &str) -> String {
    clean_transcript(stdout)
}

/// Push-to-talk state: one recording at a time, then one transcription.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PushToTalk {
    #[default]
    Idle,
    Recording,
    Transcribing,
}

impl PushToTalk {
    /// Begin recording; only possible from `Idle`.
    pub fn start(&mut self) -> bool {
        if *self == Self::Idle {
            *self = Self::Recording;
            true
        } else {
            false
        }
    }

    /// Stop recording and start transcribing; only possible while recording.
    pub fn stop(&mut self) -> bool {
        if *self == Self::Recording {
            *self = Self::Transcribing;
            true
        } else {
            false
        }
    }

    /// Finish transcribing and return to idle; only possible while transcribing.
    pub fn finish(&mut self) -> bool {
        if *self == Self::Transcribing {
            *self = Self::Idle;
            true
        } else {
            false
        }
    }

    /// Abort whatever is active and return to idle.
    pub fn cancel(&mut self) {
        *self = Self::Idle;
    }

    pub fn is_recording(self) -> bool {
        self == Self::Recording
    }

    /// Stable name used in logs and the status line.
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Recording => "recording",
            Self::Transcribing => "transcribing",
        }
    }
}

/// Doctor-style status for voice input: `(status, detail)`.
///
/// Voice input is only `supported` when both the whisper.cpp tool and a
/// model are present. Missing pieces are reported with a reason; Kibo never
/// claims voice input works without them.
pub fn voice_status(model_installed: bool, cli_installed: bool) -> (&'static str, String) {
    match (cli_installed, model_installed) {
        (true, true) => (
            "supported",
            "whisper.cpp CLI and model present; offline transcription".into(),
        ),
        (false, _) => (
            "unsupported",
            "whisper.cpp CLI not found (install whisper-cli); no local model bundled".into(),
        ),
        (true, false) => (
            "partial",
            "whisper-cli found; model not downloaded (run kibo voice fetch-model --consent)".into(),
        ),
    }
}

#[cfg(test)]
mod tests;
