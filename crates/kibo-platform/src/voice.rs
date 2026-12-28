//! Offline voice input integration: whisper.cpp CLI runner and explicit-consent
//! model download (completion plan Phase 9, KBoard port K8).
//!
//! Kibo does not bundle whisper.cpp or a model. When the tool is missing or a
//! transcription fails, the error names the reason; nothing is faked.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use kibo_core::voice::{self as core_voice, VoiceModel};

/// Hard cap for a model download (2 GiB).
pub const MAX_MODEL_DOWNLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);
const TRANSCRIBE_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_CAPTURE_BYTES: usize = 1024 * 1024;

/// Environment variable that points to a specific whisper.cpp executable.
pub const CLI_ENV: &str = "KIBO_WHISPER_CLI";
const CLI_NAMES: &[&str] = &["whisper-cli", "whisper-cpp", "whisper"];

fn executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Locate the whisper.cpp command line tool: `KIBO_WHISPER_CLI` first, then
/// `whisper-cli`, `whisper-cpp` and `whisper` on `PATH`.
pub fn whisper_cli_path() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os(CLI_ENV).filter(|value| !value.is_empty()) {
        let path = PathBuf::from(explicit);
        return executable_file(&path).then_some(path);
    }
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        for name in CLI_NAMES {
            let candidate = dir.join(name);
            if executable_file(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

fn short_detail(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut last_space = true;
    for ch in text.chars() {
        if ch.is_control() {
            if !ch.is_whitespace() {
                continue;
            }
            let ch = ' ';
            if last_space {
                continue;
            }
            last_space = true;
            out.push(ch);
            continue;
        }
        last_space = false;
        out.push(ch);
        if out.chars().count() >= max_chars {
            break;
        }
    }
    out.trim().chars().take(max_chars).collect()
}

/// Read a pipe to EOF while keeping at most `limit` bytes, so a noisy child
/// never blocks on a full pipe and never uses unbounded memory.
fn capture(
    mut reader: impl Read + Send + 'static,
    limit: usize,
) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut kept = Vec::new();
        let mut buffer = [0u8; 8192];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(count) => {
                    let room = limit.saturating_sub(kept.len());
                    if room > 0 {
                        kept.extend_from_slice(&buffer[..count.min(room)]);
                    }
                }
            }
        }
        kept
    })
}

/// Transcribe one WAV file with whisper.cpp. Fails with a reason when the
/// audio file, the model or the tool is missing, the tool exits with an error,
/// it runs longer than 120 seconds, or it returns no speech text.
pub fn transcribe(wav: &Path, model: &Path, lang: Option<&str>) -> Result<String, String> {
    if !wav.is_file() {
        return Err(format!("audio file not found: {}", wav.display()));
    }
    if !model.is_file() {
        return Err(format!(
            "whisper model not found: {} (run kibo voice fetch-model --consent)",
            model.display()
        ));
    }
    let cli = whisper_cli_path().ok_or_else(|| {
        "whisper.cpp CLI not found (install whisper-cli or set KIBO_WHISPER_CLI)".to_string()
    })?;
    let args = core_voice::build_whisper_args(model, wav, lang);
    let mut child = Command::new(&cli)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("cannot run {}: {err}", cli.display()))?;
    let stdout_reader = child
        .stdout
        .take()
        .map(|pipe| capture(pipe, MAX_CAPTURE_BYTES));
    let stderr_reader = child
        .stderr
        .take()
        .map(|pipe| capture(pipe, MAX_CAPTURE_BYTES));
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() >= TRANSCRIBE_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("whisper-cli timed out after 120 s".into());
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("whisper-cli failed: {err}"));
            }
        }
    };
    let stdout = stdout_reader
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    let stderr = stderr_reader
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    if !status.success() {
        let detail = short_detail(&String::from_utf8_lossy(&stderr), 200);
        let code = status
            .code()
            .map_or_else(|| "signal".to_string(), |value| value.to_string());
        return Err(if detail.is_empty() {
            format!("whisper-cli failed (exit {code})")
        } else {
            format!("whisper-cli failed (exit {code}): {detail}")
        });
    }
    let transcript = core_voice::clean_transcript(&String::from_utf8_lossy(&stdout));
    if transcript.is_empty() {
        return Err("whisper-cli returned no speech text".into());
    }
    Ok(transcript)
}

fn remove_temp(path: &Path) {
    let _ = fs::remove_file(path);
}

fn atomic_part_path(dest: &Path) -> PathBuf {
    let name = dest
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("model.bin");
    dest.with_file_name(format!(".{name}.part-{}", std::process::id()))
}

/// Download a GGML model to `dest` after explicit consent. The URL must be
/// HTTPS. The download is capped at 2 GiB, written to a temporary file with
/// owner-only permissions, checked against `expected_bytes` when given (half
/// to double of the expected size) and only then renamed into place. Any
/// failure removes the temporary file.
pub fn download_model(
    url: &str,
    dest: &Path,
    consent: bool,
    expected_bytes: Option<u64>,
) -> Result<u64, String> {
    core_voice::validate_model_url(url, consent)?;
    if expected_bytes == Some(0) {
        return Err("invalid expected model size".into());
    }
    let cap = match expected_bytes {
        Some(bytes) => bytes.saturating_mul(2).min(MAX_MODEL_DOWNLOAD_BYTES),
        None => MAX_MODEL_DOWNLOAD_BYTES,
    };
    let agent = ureq::AgentBuilder::new()
        .timeout(DOWNLOAD_TIMEOUT)
        .redirects(0)
        .build();
    let response = match agent.get(url.trim()).call() {
        Ok(response) => response,
        Err(ureq::Error::Status(code, _)) => {
            return Err(format!(
                "model download failed (HTTP {code}); if this is a redirect, use the direct https:// file link"
            ));
        }
        Err(err) => return Err(format!("model download failed: {err}")),
    };
    let status = response.status();
    if !(200..300).contains(&status) {
        return Err(format!("model download failed (HTTP {status})"));
    }
    if let Some(length) = response
        .header("Content-Length")
        .and_then(|value| value.trim().parse::<u64>().ok())
    {
        if length > cap {
            return Err(format!(
                "model file is too large ({length} bytes; limit {cap})"
            ));
        }
        if let Some(expected) = expected_bytes
            && (length < expected / 2 || length > expected.saturating_mul(2))
        {
            return Err(format!(
                "model file size {length} does not match the expected ~{expected} bytes"
            ));
        }
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("cannot create {}: {err}", parent.display()))?;
    }
    let part = atomic_part_path(dest);
    remove_temp(&part);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&part)
        .map_err(|err| format!("cannot create {}: {err}", part.display()))?;
    let mut reader = response.into_reader().take(cap + 1);
    let mut buffer = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let count = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(err) => {
                drop(file);
                remove_temp(&part);
                return Err(format!("model download failed: {err}"));
            }
        };
        total = total.saturating_add(count as u64);
        if total > cap {
            drop(file);
            remove_temp(&part);
            return Err(format!("model download exceeded the {cap} byte limit"));
        }
        if let Err(err) = file.write_all(&buffer[..count]) {
            drop(file);
            remove_temp(&part);
            return Err(format!("cannot write {}: {err}", part.display()));
        }
    }
    if let Err(err) = file.sync_all() {
        drop(file);
        remove_temp(&part);
        return Err(format!("cannot sync {}: {err}", part.display()));
    }
    drop(file);
    if total == 0 {
        remove_temp(&part);
        return Err("model download was empty".into());
    }
    if let Some(expected) = expected_bytes
        && (total < expected / 2 || total > expected.saturating_mul(2))
    {
        remove_temp(&part);
        return Err(format!(
            "model file size {total} does not match the expected ~{expected} bytes"
        ));
    }
    if let Err(err) = fs::rename(&part, dest) {
        remove_temp(&part);
        return Err(format!("cannot save {}: {err}", dest.display()));
    }
    Ok(total)
}

/// Doctor-style voice input capability for `model_id`: combines the
/// whisper.cpp tool check and the installed-model check.
pub fn voice_capability(model_id: &str) -> (&'static str, String) {
    let cli = whisper_cli_path().is_some();
    let installed = core_voice::model(model_id).is_some_and(core_voice::is_model_installed);
    core_voice::voice_status(installed, cli)
}

/// Look up a model and report its expected download size (used by the CLI).
pub fn expected_bytes(model: &VoiceModel) -> Option<u64> {
    Some(model.approx_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    struct EnvGuard {
        key: &'static str,
        old: Option<std::ffi::OsString>,
    }

    impl EnvGuard {
        fn set(key: &'static str, value: Option<&str>) -> Self {
            let old = std::env::var_os(key);
            // SAFETY: tests that change environment variables hold ENV_LOCK.
            unsafe {
                match value {
                    Some(value) => std::env::set_var(key, value),
                    None => std::env::remove_var(key),
                }
            }
            Self { key, old }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            // SAFETY: tests that change environment variables hold ENV_LOCK.
            unsafe {
                match &self.old {
                    Some(value) => std::env::set_var(self.key, value),
                    None => std::env::remove_var(self.key),
                }
            }
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("kibo-voice-platform-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn write_script(path: &Path, body: &str) {
        fs::write(path, format!("#!/bin/sh\n{body}\n")).expect("write script");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod");
        }
    }

    #[test]
    fn whisper_cli_path_uses_env_override_only_for_executables() {
        let _lock = ENV_LOCK.lock().expect("env lock");
        let dir = temp_dir("cli");
        let script = dir.join("fake-whisper");
        write_script(&script, "exit 0");
        let _guard = EnvGuard::set(CLI_ENV, Some(&script.to_string_lossy()));
        assert_eq!(whisper_cli_path(), Some(script.clone()));
        fs::write(&script, "not executable").expect("rewrite");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o644)).expect("chmod");
        }
        assert_ne!(whisper_cli_path(), Some(script.clone()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn transcribe_rejects_missing_files_and_tool_with_reasons() {
        let _lock = ENV_LOCK.lock().expect("env lock");
        let dir = temp_dir("missing");
        let wav = dir.join("a.wav");
        let model = dir.join("m.bin");
        let err = transcribe(&wav, &model, Some("ar")).expect_err("missing wav");
        assert!(err.contains("audio file not found"), "{err}");
        fs::write(&wav, b"RIFF").expect("wav");
        let err = transcribe(&wav, &model, Some("ar")).expect_err("missing model");
        assert!(err.contains("whisper model not found"), "{err}");
        fs::write(&model, b"model").expect("model");
        let _guard = EnvGuard::set(CLI_ENV, None);
        let _path_guard = EnvGuard::set("PATH", Some("/nonexistent-kibo-path"));
        let err = transcribe(&wav, &model, Some("ar")).expect_err("missing cli");
        assert!(err.contains("whisper.cpp CLI not found"), "{err}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn transcribe_runs_fake_cli_and_cleans_output() {
        let _lock = ENV_LOCK.lock().expect("env lock");
        let dir = temp_dir("run");
        let wav = dir.join("a.wav");
        let model = dir.join("m.bin");
        let script = dir.join("whisper-cli");
        fs::write(&wav, b"RIFF").expect("wav");
        fs::write(&model, b"model").expect("model");
        write_script(
            &script,
            "printf '[00:00:00.000 --> 00:00:01.000]  hello ١٢٣\\n[BLANK_AUDIO]\\n'",
        );
        let _guard = EnvGuard::set(CLI_ENV, Some(&script.to_string_lossy()));
        let text = transcribe(&wav, &model, Some("en")).expect("transcript");
        assert_eq!(text, "hello 123");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn transcribe_reports_nonzero_exit_and_empty_output() {
        let _lock = ENV_LOCK.lock().expect("env lock");
        let dir = temp_dir("fail");
        let wav = dir.join("a.wav");
        let model = dir.join("m.bin");
        let script = dir.join("whisper-cli");
        fs::write(&wav, b"RIFF").expect("wav");
        fs::write(&model, b"model").expect("model");
        write_script(&script, "echo 'bad model\\nsecond line' >&2\nexit 3");
        let _guard = EnvGuard::set(CLI_ENV, Some(&script.to_string_lossy()));
        let err = transcribe(&wav, &model, None).expect_err("exit 3");
        assert!(err.contains("exit 3"), "{err}");
        assert!(err.contains("bad model"), "{err}");
        write_script(&script, "printf '[BLANK_AUDIO]\\n'");
        let err = transcribe(&wav, &model, None).expect_err("empty");
        assert!(err.contains("no speech text"), "{err}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn download_model_validates_before_any_request() {
        let dir = temp_dir("download");
        let dest = dir.join("model.bin");
        let url = "https://example.com/model.bin";
        let err = download_model(url, &dest, false, None).expect_err("consent");
        assert!(err.contains("consent"), "{err}");
        let err =
            download_model("http://example.com/model.bin", &dest, true, None).expect_err("http");
        assert!(err.contains("https://"), "{err}");
        let err = download_model(url, &dest, true, Some(0)).expect_err("zero size");
        assert!(err.contains("expected model size"), "{err}");
        assert!(!dest.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn capability_never_claims_supported_without_a_model() {
        let _lock = ENV_LOCK.lock().expect("env lock");
        let dir = temp_dir("cap");
        let missing_cli = dir.join("no-such-whisper");
        let _data = EnvGuard::set("XDG_DATA_HOME", Some(&dir.to_string_lossy()));
        let _cli = EnvGuard::set(CLI_ENV, Some(&missing_cli.to_string_lossy()));
        let _path = EnvGuard::set("PATH", Some("/nonexistent-kibo-path"));
        let (status, detail) = voice_capability("base");
        assert_ne!(status, "supported");
        assert!(!detail.is_empty());
        assert_eq!(voice_capability("unknown-model").0, "unsupported");
        assert_eq!(
            expected_bytes(core_voice::model("base").expect("base")),
            Some(148_000_000)
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
