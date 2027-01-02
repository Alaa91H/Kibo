//! Download, checksum and installation of the whisper.cpp engine.

#[cfg(target_os = "windows")]
use super::*;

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
pub(super) fn sha256_hex(data: &[u8]) -> String {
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
pub(super) fn extract_zip_archive(archive: &Path, dest: &Path) -> Result<(), String> {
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
pub(super) fn download_engine_windows(consent: bool) -> Result<u64, String> {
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
