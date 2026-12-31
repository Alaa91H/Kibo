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

#[derive(Clone, Copy)]
enum FakeCli {
    Ok,
    Fail,
    Blank,
}

fn write_script(path: &Path, behavior: FakeCli) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let body = match behavior {
            FakeCli::Ok => "printf '[00:00:00.000 --> 00:00:01.000]  hello ١٢٣\\n[BLANK_AUDIO]\\n'",
            FakeCli::Fail => "echo 'bad model\\nsecond line' >&2\nexit 3",
            FakeCli::Blank => "printf '[BLANK_AUDIO]\\n'",
        };
        fs::write(path, format!("#!/bin/sh\n{body}\n")).expect("write script");
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod");
        path.to_path_buf()
    }
    #[cfg(not(unix))]
    {
        let script = path.with_extension("cmd");
        let body = match behavior {
            FakeCli::Ok => {
                "@echo off\r\necho [00:00:00.000 --^> 00:00:01.000]  hello 123\r\necho [BLANK_AUDIO]\r\n"
            }
            FakeCli::Fail => {
                "@echo off\r\necho bad model 1>&2\r\necho second line 1>&2\r\nexit /b 3\r\n"
            }
            FakeCli::Blank => "@echo off\r\necho [BLANK_AUDIO]\r\n",
        };
        fs::write(&script, body).expect("write script");
        script
    }
}

#[test]
fn whisper_cli_path_uses_env_override_only_for_executables() {
    let _lock = ENV_LOCK.lock().expect("env lock");
    let dir = temp_dir("cli");
    let script = write_script(&dir.join("fake-whisper"), FakeCli::Blank);
    let _guard = EnvGuard::set(CLI_ENV, Some(&script.to_string_lossy()));
    assert_eq!(whisper_cli_path(), Some(script.clone()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(&script, "not executable").expect("rewrite");
        fs::set_permissions(&script, fs::Permissions::from_mode(0o644)).expect("chmod");
    }
    #[cfg(not(unix))]
    {
        fs::remove_file(&script).expect("remove script");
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
    fs::write(&wav, b"RIFF").expect("wav");
    fs::write(&model, b"model").expect("model");
    let script = write_script(&dir.join("whisper-cli"), FakeCli::Ok);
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
    fs::write(&wav, b"RIFF").expect("wav");
    fs::write(&model, b"model").expect("model");
    let script = write_script(&dir.join("whisper-cli"), FakeCli::Fail);
    let _guard = EnvGuard::set(CLI_ENV, Some(&script.to_string_lossy()));
    let err = transcribe(&wav, &model, None).expect_err("exit 3");
    assert!(err.contains("exit 3"), "{err}");
    assert!(err.contains("bad model"), "{err}");
    let _ = fs::remove_file(&script);
    let script = write_script(&dir.join("whisper-cli"), FakeCli::Blank);
    let _guard = EnvGuard::set(CLI_ENV, Some(&script.to_string_lossy()));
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

#[cfg(target_os = "windows")]
#[test]
fn sha256_matches_known_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b"The quick brown fox jumps over the lazy dog"),
        "d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592"
    );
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
