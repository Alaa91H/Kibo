//! Encryption and key-file helpers for the clipboard store (KBoard port Phase K0).
//!
//! The store file is a JSON envelope with hex-encoded nonce and ciphertext
//! (ChaCha20-Poly1305, `ring`). The random 32-byte key lives in
//! `clipboard.key` next to `clipboard.json` with owner-only permissions.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

/// Size of the local encryption key in bytes (ChaCha20-Poly1305, 256-bit).
pub(super) const KEY_LEN: usize = 32;
/// Size of the ChaCha20-Poly1305 nonce in bytes.
const NONCE_LEN: usize = 12;
/// Envelope version and algorithm name.
const ENVELOPE_VERSION: u32 = 1;
const ENVELOPE_ALG: &str = "chacha20poly1305";

/// Encrypted file envelope written to `clipboard.json`.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Envelope {
    pub(super) v: u32,
    pub(super) alg: String,
    pub(super) nonce: String,
    pub(super) data: String,
}

/// Key file next to the store: `clipboard.key` (0600).
pub(super) fn key_path(path: &Path) -> PathBuf {
    path.with_file_name("clipboard.key")
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[usize::from(byte >> 4)] as char);
        out.push(HEX[usize::from(byte & 0x0f)] as char);
    }
    out
}

fn hex_decode(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let digit = |byte: u8| -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    };
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks(2) {
        out.push((digit(pair[0])? << 4) | digit(pair[1])?);
    }
    Some(out)
}

/// Write `bytes` atomically with owner-only permissions (0600 on Unix).
pub(super) fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).context("cannot create data directory")?;
    }
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let mut file = fs::File::create(&tmp).context("cannot create data file")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))
            .context("cannot protect data file")?;
    }
    file.write_all(bytes).context("cannot write data file")?;
    file.sync_all().context("cannot flush data file")?;
    fs::rename(&tmp, path).context("cannot replace data file")?;
    Ok(())
}

fn read_key(path: &Path) -> Result<[u8; KEY_LEN]> {
    let key_path = key_path(path);
    let bytes = fs::read(&key_path).with_context(|| format!("read {}", key_path.display()))?;
    bytes
        .as_slice()
        .try_into()
        .map_err(|_| anyhow::anyhow!("invalid clipboard key file {}", key_path.display()))
}

fn new_key(key_path: &Path) -> Result<[u8; KEY_LEN]> {
    let mut key = [0u8; KEY_LEN];
    SystemRandom::new()
        .fill(&mut key)
        .map_err(|_| anyhow::anyhow!("cannot generate a clipboard key"))?;
    write_private(key_path, &key)?;
    Ok(key)
}

/// Read the key, or create a new one. A key file with the wrong size is kept
/// as `clipboard.key.bad` and replaced so a damaged key never blocks saves
/// forever; the old store then fails to open and is quarantined by `load`.
fn load_or_create_key(path: &Path) -> Result<[u8; KEY_LEN]> {
    let key_path = key_path(path);
    match fs::read(&key_path) {
        Ok(bytes) if bytes.len() == KEY_LEN => {
            let mut key = [0u8; KEY_LEN];
            key.copy_from_slice(&bytes);
            Ok(key)
        }
        Ok(_) => {
            let backup = key_path.with_extension("key.bad");
            let _ = fs::rename(&key_path, &backup);
            eprintln!(
                "vkbd: clipboard key had the wrong size; kept it as {}",
                backup.display()
            );
            new_key(&key_path)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => new_key(&key_path),
        Err(err) => Err(err).with_context(|| format!("read {}", key_path.display())),
    }
}

pub(super) fn seal(plain: &[u8], path: &Path) -> Result<String> {
    let key_bytes = load_or_create_key(path)?;
    let mut nonce = [0u8; NONCE_LEN];
    SystemRandom::new()
        .fill(&mut nonce)
        .map_err(|_| anyhow::anyhow!("cannot generate a clipboard nonce"))?;
    let unbound = UnboundKey::new(&CHACHA20_POLY1305, &key_bytes)
        .map_err(|_| anyhow::anyhow!("invalid clipboard key"))?;
    let key = LessSafeKey::new(unbound);
    let mut data = plain.to_vec();
    key.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::empty(), &mut data)
        .map_err(|_| anyhow::anyhow!("cannot encrypt clipboard store"))?;
    let envelope = Envelope {
        v: ENVELOPE_VERSION,
        alg: ENVELOPE_ALG.to_string(),
        nonce: hex_encode(&nonce),
        data: hex_encode(&data),
    };
    serde_json::to_string(&envelope).context("cannot encode clipboard envelope")
}

pub(super) fn open(envelope: &Envelope, path: &Path) -> Result<Vec<u8>> {
    if envelope.v != ENVELOPE_VERSION || envelope.alg != ENVELOPE_ALG {
        bail!("unsupported clipboard store format");
    }
    let key_bytes = read_key(path)?;
    let nonce: [u8; NONCE_LEN] = hex_decode(&envelope.nonce)
        .and_then(|bytes| bytes.try_into().ok())
        .context("invalid clipboard nonce")?;
    let mut data = hex_decode(&envelope.data).context("invalid clipboard data")?;
    let unbound = UnboundKey::new(&CHACHA20_POLY1305, &key_bytes)
        .map_err(|_| anyhow::anyhow!("invalid clipboard key"))?;
    let key = LessSafeKey::new(unbound);
    let plain = key
        .open_in_place(Nonce::assume_unique_for_key(nonce), Aad::empty(), &mut data)
        .map_err(|_| anyhow::anyhow!("cannot decrypt clipboard store"))?;
    Ok(plain.to_vec())
}
