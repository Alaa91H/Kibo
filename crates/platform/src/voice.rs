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

use domain::voice::{self as core_voice, VoiceModel};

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
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

/// Locate the whisper.cpp command line tool: `KIBO_WHISPER_CLI` first, then
/// `whisper-cli`, `whisper-cpp` and `whisper` on `PATH`.
pub fn whisper_cli_path() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os(CLI_ENV).filter(|value| !value.is_empty()) {
        let path = PathBuf::from(explicit);
        return executable_file(&path).then_some(path);
    }
    // Existing provider first: a bundled whisper-cli next to the Kibo
    // executable, then the voice data folder downloaded/placed by the user.
    let mut local_dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        local_dirs.push(dir.to_path_buf());
    }
    if let Some(dir) = core_voice::voice_data_dir() {
        local_dirs.push(dir);
    }
    if let Some(dir) = core_voice::engine_dir() {
        local_dirs.push(dir);
    }
    for dir in &local_dirs {
        for name in CLI_NAMES {
            for candidate in [dir.join(name), dir.join(format!("{name}.exe"))] {
                if executable_file(&candidate) {
                    return Some(candidate);
                }
            }
        }
    }
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        for name in CLI_NAMES {
            for candidate in [dir.join(name), dir.join(format!("{name}.exe"))] {
                if executable_file(&candidate) {
                    return Some(candidate);
                }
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
    download_file(url, dest, consent, expected_bytes, "model")
}

fn download_file(
    url: &str,
    dest: &Path,
    consent: bool,
    expected_bytes: Option<u64>,
    kind: &str,
) -> Result<u64, String> {
    core_voice::validate_model_url(url, consent)?;
    if expected_bytes == Some(0) {
        return Err(format!("invalid expected {kind} size"));
    }
    let cap = match expected_bytes {
        Some(bytes) => bytes.saturating_mul(2).min(MAX_MODEL_DOWNLOAD_BYTES),
        None => MAX_MODEL_DOWNLOAD_BYTES,
    };
    // Hugging Face serves the model files through a short-lived HTTPS CDN
    // redirect, so follow a bounded number of redirects (the initial URL was
    // already validated as HTTPS above).
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(DOWNLOAD_TIMEOUT))
        .max_redirects(10)
        .http_status_as_error(false)
        .build()
        .into();
    let response = match agent.get(url.trim()).call() {
        Ok(response) => response,
        Err(err) => return Err(format!("{kind} download failed: {err}")),
    };
    let status = response.status().as_u16();
    if (300..400).contains(&status) {
        return Err(format!(
            "{kind} download failed (HTTP {status}); the server redirected too many times"
        ));
    }
    if !(200..300).contains(&status) {
        return Err(format!("{kind} download failed (HTTP {status})"));
    }
    if let Some(length) = response
        .headers()
        .get("Content-Length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok())
    {
        if length > cap {
            return Err(format!(
                "{kind} file is too large ({length} bytes; limit {cap})"
            ));
        }
        if let Some(expected) = expected_bytes
            && (length < expected / 2 || length > expected.saturating_mul(2))
        {
            return Err(format!(
                "{kind} file size {length} does not match the expected ~{expected} bytes"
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
    let mut reader = response.into_body().into_reader().take(cap + 1);
    let mut buffer = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let count = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(err) => {
                drop(file);
                remove_temp(&part);
                return Err(format!("{kind} download failed: {err}"));
            }
        };
        total = total.saturating_add(count as u64);
        if total > cap {
            drop(file);
            remove_temp(&part);
            return Err(format!("{kind} download exceeded the {cap} byte limit"));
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
        return Err(format!("{kind} download was empty"));
    }
    if let Some(expected) = expected_bytes
        && (total < expected / 2 || total > expected.saturating_mul(2))
    {
        remove_temp(&part);
        return Err(format!(
            "{kind} file size {total} does not match the expected ~{expected} bytes"
        ));
    }
    if let Err(err) = fs::rename(&part, dest) {
        remove_temp(&part);
        return Err(format!("cannot save {}: {err}", dest.display()));
    }
    Ok(total)
}

/// Approximate size of the official Windows whisper.cpp archive.
#[cfg(target_os = "windows")]
pub const ENGINE_APPROX_BYTES: u64 = 9_200_000;
/// Official whisper.cpp Windows x64 release used by the one-click engine
/// installer in the voice settings, with the SHA-256 of that archive so a
/// changed or corrupted download is never executed.
#[cfg(target_os = "windows")]
pub const ENGINE_VERSION: &str = "b5907";
#[cfg(target_os = "windows")]
pub const ENGINE_DOWNLOAD_URL: &str =
    "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip";
#[cfg(target_os = "windows")]
pub const ENGINE_SHA256: &str = "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b";

#[cfg(target_os = "windows")]
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (index, word) in w.iter_mut().take(16).enumerate() {
            *word = u32::from_be_bytes([
                chunk[index * 4],
                chunk[index * 4 + 1],
                chunk[index * 4 + 2],
                chunk[index * 4 + 3],
            ]);
        }
        for index in 16..64 {
            let s0 = w[index - 15].rotate_right(7)
                ^ w[index - 15].rotate_right(18)
                ^ (w[index - 15] >> 3);
            let s1 = w[index - 2].rotate_right(17)
                ^ w[index - 2].rotate_right(19)
                ^ (w[index - 2] >> 10);
            w[index] = w[index - 16]
                .wrapping_add(s0)
                .wrapping_add(w[index - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for index in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[index])
                .wrapping_add(w[index]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        for (slot, value) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(value);
        }
    }
    h.iter()
        .map(|word| format!("{word:08x}"))
        .collect::<Vec<_>>()
        .join("")
}

/// Download and install the whisper.cpp command line tool (`whisper-cli.exe`
/// with its DLLs) into the voice data folder after explicit consent. The
/// archive comes from the official whisper.cpp release. On other platforms
/// Kibo reports that the engine must be installed with the system package
/// manager or `KIBO_WHISPER_CLI`.
pub fn download_engine(consent: bool) -> Result<u64, String> {
    #[cfg(target_os = "windows")]
    {
        download_engine_windows(consent)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = consent;
        Err("automatic whisper-cli download is available on Windows only; install whisper-cli or set KIBO_WHISPER_CLI".into())
    }
}

#[cfg(target_os = "windows")]
fn extract_zip_archive(archive: &Path, dest: &Path) -> Result<(), String> {
    let system_tar = std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join("System32").join("tar.exe"))
        .filter(|path| path.is_file());
    let tar = system_tar.unwrap_or_else(|| PathBuf::from("tar.exe"));
    let tar_ok = Command::new(&tar)
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(dest)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if tar_ok {
        return Ok(());
    }
    // Fallback for systems without bsdtar: Windows PowerShell can unpack ZIP.
    let script = "Expand-Archive -LiteralPath $env:KIBO_ENGINE_ZIP -DestinationPath $env:KIBO_ENGINE_DEST -Force";
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .env("KIBO_ENGINE_ZIP", archive)
        .env("KIBO_ENGINE_DEST", dest)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("cannot start PowerShell to unpack whisper.cpp: {err}"))?;
    if output.status.success() {
        return Ok(());
    }
    let detail = short_detail(&String::from_utf8_lossy(&output.stderr), 200);
    Err(if detail.is_empty() {
        "cannot unpack whisper.cpp archive".into()
    } else {
        format!("cannot unpack whisper.cpp archive: {detail}")
    })
}

#[cfg(target_os = "windows")]
fn download_engine_windows(consent: bool) -> Result<u64, String> {
    let data_dir = core_voice::voice_data_dir()
        .ok_or_else(|| "no data directory (HOME is not set)".to_string())?;
    let engine_dir = core_voice::engine_dir()
        .ok_or_else(|| "no data directory (HOME is not set)".to_string())?;
    fs::create_dir_all(&data_dir)
        .map_err(|err| format!("cannot create {}: {err}", data_dir.display()))?;
    let archive = data_dir.join("whisper-cli-engine.zip");
    let bytes = download_file(
        ENGINE_DOWNLOAD_URL,
        &archive,
        consent,
        Some(ENGINE_APPROX_BYTES),
        "engine",
    )?;
    let digest = fs::read(&archive)
        .map(|data| sha256_hex(&data))
        .map_err(|err| format!("cannot read {}: {err}", archive.display()));
    let digest = match digest {
        Ok(value) => value,
        Err(err) => {
            remove_temp(&archive);
            return Err(err);
        }
    };
    if digest != ENGINE_SHA256 {
        remove_temp(&archive);
        return Err(format!(
            "whisper.cpp archive checksum mismatch (got {digest})"
        ));
    }
    let pid = std::process::id();
    let staging = data_dir.join(format!("whisper-engine-staging-{pid}"));
    let install = data_dir.join(format!("whisper.cpp.new-{pid}"));
    let backup = data_dir.join(format!("whisper.cpp.old-{pid}"));
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_dir_all(&install);
    let _ = fs::remove_dir_all(&backup);
    let result = (|| -> Result<(), String> {
        fs::create_dir_all(&staging)
            .map_err(|err| format!("cannot create {}: {err}", staging.display()))?;
        extract_zip_archive(&archive, &staging)?;
        let release = staging.join("Release");
        let source = if release.is_dir() {
            release
        } else {
            staging.clone()
        };
        if !source.join("whisper-cli.exe").is_file() {
            return Err("whisper.cpp archive did not contain whisper-cli.exe".into());
        }
        // Build the complete new engine folder beside the old one, then swap
        // the folders so a failure never leaves a mixed or partial engine.
        fs::create_dir_all(&install)
            .map_err(|err| format!("cannot create {}: {err}", install.display()))?;
        let entries = fs::read_dir(&source)
            .map_err(|err| format!("cannot read {}: {err}", source.display()))?;
        let mut installed_cli = false;
        for entry in entries {
            let entry = entry.map_err(|err| format!("cannot read whisper.cpp archive: {err}"))?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name();
            let lower = name.to_string_lossy().to_ascii_lowercase();
            if lower != "whisper-cli.exe" && !lower.ends_with(".dll") {
                continue;
            }
            let dest = install.join(&name);
            fs::copy(&path, &dest)
                .map_err(|err| format!("cannot install {}: {err}", dest.display()))?;
            if lower == "whisper-cli.exe" {
                installed_cli = true;
            }
        }
        if !installed_cli || !install.join("whisper-cli.exe").is_file() {
            return Err("cannot install whisper-cli.exe".into());
        }
        let had_old = engine_dir.exists();
        if had_old {
            fs::rename(&engine_dir, &backup)
                .map_err(|err| format!("cannot replace {}: {err}", engine_dir.display()))?;
        }
        if let Err(err) = fs::rename(&install, &engine_dir) {
            if had_old {
                let _ = fs::rename(&backup, &engine_dir);
            }
            return Err(format!("cannot install {}: {err}", engine_dir.display()));
        }
        let _ = fs::remove_dir_all(&backup);
        Ok(())
    })();
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_dir_all(&install);
    if result.is_ok() {
        let _ = fs::remove_dir_all(&backup);
    }
    remove_temp(&archive);
    result.map(|()| bytes)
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
mod tests;
