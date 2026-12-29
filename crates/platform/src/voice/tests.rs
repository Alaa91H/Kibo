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
    let dir = std::env::temp_dir().join(format!("vk-voice-platform-{}-{name}", std::process::id()));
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
    let _path_guard = EnvGuard::set("PATH", Some("/nonexistent-vk-path"));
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
    let err = download_model("http://example.com/model.bin", &dest, true, None).expect_err("http");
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
    let _path = EnvGuard::set("PATH", Some("/nonexistent-vk-path"));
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
