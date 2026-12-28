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
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".local").join("share"))
        })?;
    Some(base.join("kibo").join("voice"))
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
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("kibo-voice-core-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn model_lookup_is_case_insensitive_and_lists_three_models() {
        assert_eq!(MODELS.len(), 3);
        assert_eq!(model("base").map(|m| m.file), Some("ggml-base.bin"));
        assert_eq!(model("  TINY ").map(|m| m.id), Some("tiny"));
        assert_eq!(model("small").map(|m| m.approx_bytes), Some(488_000_000));
        assert!(model("large").is_none());
        assert!(model("").is_none());
        assert!(MODELS.iter().all(|m| m.file.ends_with(".bin")));
        assert_eq!(model(DEFAULT_MODEL).map(|m| m.id), Some("base"));
    }

    #[test]
    fn installed_model_checks_regular_file_and_size_bounds() {
        let dir = temp_dir("installed");
        let base = model("tiny").expect("tiny");
        let path = dir.join("model.bin");
        assert!(!installed_model(&path, base), "missing file");
        std::fs::write(&path, b"").expect("write");
        assert!(!installed_model(&path, base), "empty file");
        // Half to double of approx_bytes is accepted.
        let low = base.approx_bytes / 2;
        let data = vec![0u8; usize::try_from(low).expect("size")];
        std::fs::write(&path, &data).expect("write");
        assert!(installed_model(&path, base));
        std::fs::write(
            &path,
            vec![0u8; usize::try_from(base.approx_bytes / 4).unwrap()],
        )
        .expect("write");
        assert!(!installed_model(&path, base), "truncated file");
        assert!(!installed_model(&dir, base), "directory is not a model");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn model_url_requires_consent_and_https() {
        let ok = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin";
        assert!(validate_model_url(ok, true).is_ok());
        assert!(validate_model_url(ok, false).is_err());
        assert!(
            validate_model_url(ok, false)
                .unwrap_err()
                .contains("consent")
        );
        for bad in [
            "http://example.com/model.bin",
            "ftp://example.com/model.bin",
            "https://",
            "https:///model.bin",
            "https://user:pass@example.com/model.bin",
            "https://example.com/model bin",
            "",
            "   ",
        ] {
            assert!(
                validate_model_url(bad, true).is_err(),
                "should reject {bad:?}"
            );
        }
        let long = format!("https://example.com/{}", "a".repeat(400));
        assert!(validate_model_url(&long, true).is_err());
    }

    #[test]
    fn whisper_args_include_model_file_language_and_no_timestamps() {
        let args = build_whisper_args(
            Path::new("/m/base.bin"),
            Path::new("/tmp/a.wav"),
            Some("AR"),
        );
        assert_eq!(
            args,
            vec!["-m", "/m/base.bin", "-f", "/tmp/a.wav", "-l", "ar", "-nt"]
        );
        let auto = build_whisper_args(Path::new("m"), Path::new("w"), None);
        assert_eq!(auto[5], "auto");
        let bad = build_whisper_args(Path::new("m"), Path::new("w"), Some("english"));
        assert_eq!(bad[5], "auto");
        let digits = build_whisper_args(Path::new("m"), Path::new("w"), Some("ar1"));
        assert_eq!(digits[5], "auto");
    }

    #[test]
    fn clean_transcript_strips_timestamps_markers_controls_and_digits() {
        let raw = "\n[00:00:00.000 --> 00:00:02.000]   مرحبا ١٢٣\n\
                   [00:00:02.000 --> 00:00:03.000]   hello\u{0007} world\n\
                   [BLANK_AUDIO]\n(silence)\nplain line\n";
        assert_eq!(clean_transcript(raw), "مرحبا 123 hello world plain line");
        assert_eq!(parse_transcript_output("  a\t b  "), "a b");
        assert_eq!(clean_transcript("[00:00:01.000 --> 00:00:02.000]\n"), "");
        assert_eq!(clean_transcript("(music)  song  [BLANK_AUDIO]"), "song");
        assert_eq!(clean_transcript("[unterminated"), "[unterminated");
        assert_eq!(clean_transcript("וק ۴۵"), "וק 45");
        let long = "word ".repeat(3000);
        let cleaned = clean_transcript(&long);
        assert!(cleaned.chars().count() <= MAX_TRANSCRIPT_CHARS);
        assert!(!cleaned.ends_with(' '));
        assert!(!crate::digits::has_forbidden_digit(&cleaned));
    }

    #[test]
    fn push_to_talk_moves_only_through_valid_states() {
        let mut ptt = PushToTalk::default();
        assert_eq!(ptt, PushToTalk::Idle);
        assert_eq!(ptt.label(), "idle");
        assert!(!ptt.is_recording());
        assert!(!ptt.stop());
        assert!(!ptt.finish());
        assert!(ptt.start());
        assert_eq!(ptt.label(), "recording");
        assert!(ptt.is_recording());
        assert!(!ptt.start());
        assert!(ptt.stop());
        assert_eq!(ptt.label(), "transcribing");
        assert!(!ptt.stop());
        assert!(!ptt.start());
        assert!(ptt.finish());
        assert_eq!(ptt, PushToTalk::Idle);
        assert!(ptt.start());
        ptt.cancel();
        assert_eq!(ptt, PushToTalk::Idle);
        ptt.cancel();
        assert_eq!(ptt, PushToTalk::Idle);
    }

    #[test]
    fn voice_status_reports_missing_tools_and_models_with_reasons() {
        let (status, detail) = voice_status(true, true);
        assert_eq!(status, "supported");
        assert!(detail.contains("whisper.cpp"));
        let (status, detail) = voice_status(false, false);
        assert_eq!(status, "unsupported");
        assert!(detail.contains("whisper.cpp CLI not found"));
        assert!(detail.contains("no local model bundled"));
        let (status, detail) = voice_status(true, false);
        assert_eq!(status, "unsupported");
        assert!(detail.contains("not found"));
        let (status, detail) = voice_status(false, true);
        assert_eq!(status, "partial");
        assert!(detail.contains("not downloaded"));
        assert!(detail.contains("fetch-model"));
    }
}
