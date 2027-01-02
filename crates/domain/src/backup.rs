//! Selective backup and restore for local Kibo data.
//!
//! A backup is one JSON file with a version number, a creation time and a
//! map of logical file names to hex-encoded bytes. Every file carries a
//! SHA-256 checksum; an import rejects the whole bundle when a checksum or
//! the format does not match. Clipboard files are stored encrypted exactly as
//! they are on disk (the ChaCha20-Poly1305 envelope plus its local key), so a
//! backup remains protected at rest.

use std::collections::BTreeMap;

use ring::digest::{SHA256, digest};
use serde::{Deserialize, Serialize};

/// Backup format version.
pub const BUNDLE_VERSION: u32 = 1;
/// Largest accepted backup file.
pub const MAX_BUNDLE_BYTES: u64 = 16 * 1024 * 1024;
/// Largest accepted backup JSON text (hex encoding and metadata headroom).
pub const MAX_BUNDLE_JSON_BYTES: u64 = MAX_BUNDLE_BYTES * 3;
/// Largest accepted single file inside a backup.
pub const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;
/// Allowed logical file names in a bundle.
pub const FILE_KEYS: &[&str] = &[
    "config",
    "dictionary",
    "usage",
    "emoji_prefs",
    "kaomoji",
    "clipboard",
    "clipboard_key",
];

/// One file inside a backup: hex-encoded bytes plus their SHA-256 checksum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupEntry {
    /// Lower-case hex SHA-256 of the original bytes.
    pub sha256: String,
    /// Lower-case hex encoding of the original bytes.
    pub data: String,
}

/// Versioned backup bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupBundle {
    /// Format version, currently [`BUNDLE_VERSION`].
    pub backup_version: u32,
    /// Creation time as Unix seconds.
    pub created_unix: u64,
    /// Logical file name -> encoded file.
    pub files: BTreeMap<String, BackupEntry>,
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

fn hex_decode(text: &str) -> Result<Vec<u8>, String> {
    if !text.len().is_multiple_of(2) {
        return Err("hex data has an odd length".into());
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
        let high = digit(pair[0]).ok_or_else(|| "hex data has a bad digit".to_string())?;
        let low = digit(pair[1]).ok_or_else(|| "hex data has a bad digit".to_string())?;
        out.push((high << 4) | low);
    }
    Ok(out)
}

/// Lower-case hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex_encode(digest(&SHA256, bytes).as_ref())
}

/// Encode one file for a bundle.
pub fn encode_entry(bytes: &[u8]) -> Result<BackupEntry, String> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(format!(
            "file is too large for a backup ({} bytes, maximum {MAX_FILE_BYTES})",
            bytes.len()
        ));
    }
    Ok(BackupEntry {
        sha256: sha256_hex(bytes),
        data: hex_encode(bytes),
    })
}

/// Decode and verify one file from a bundle.
pub fn decode_entry(key: &str, entry: &BackupEntry) -> Result<Vec<u8>, String> {
    if !FILE_KEYS.contains(&key) {
        return Err(format!("unknown backup file '{key}'"));
    }
    let bytes = hex_decode(&entry.data).map_err(|err| format!("{key}: {err}"))?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err(format!("{key}: file is too large"));
    }
    let actual = sha256_hex(&bytes);
    if !actual.eq_ignore_ascii_case(&entry.sha256) {
        return Err(format!("{key}: SHA-256 checksum mismatch"));
    }
    Ok(bytes)
}

/// Build a validated bundle from logical name -> bytes.
pub fn create_bundle(
    files: BTreeMap<String, Vec<u8>>,
    created_unix: u64,
) -> Result<BackupBundle, String> {
    let mut entries = BTreeMap::new();
    let mut total = 0usize;
    for (key, bytes) in files {
        if !FILE_KEYS.contains(&key.as_str()) {
            return Err(format!("unknown backup file '{key}'"));
        }
        total = total.saturating_add(bytes.len());
        if total > MAX_BUNDLE_BYTES as usize {
            return Err("backup is too large".into());
        }
        entries.insert(key, encode_entry(&bytes)?);
    }
    Ok(BackupBundle {
        backup_version: BUNDLE_VERSION,
        created_unix,
        files: entries,
    })
}

impl BackupBundle {
    /// Encode the bundle as pretty JSON.
    pub fn to_json(&self) -> Result<String, String> {
        if self.backup_version != BUNDLE_VERSION {
            return Err(format!(
                "unsupported backup version {} (expected {BUNDLE_VERSION})",
                self.backup_version
            ));
        }
        for (key, entry) in &self.files {
            decode_entry(key, entry)?;
        }
        serde_json::to_string_pretty(self).map_err(|err| format!("encode backup: {err}"))
    }

    /// Parse a backup and verify every entry (version, names, hex, SHA-256,
    /// size). Any failure rejects the whole bundle.
    pub fn from_json(text: &str) -> Result<Self, String> {
        if text.len() as u64 > MAX_BUNDLE_JSON_BYTES {
            return Err("backup file is too large".into());
        }
        let bundle: Self =
            serde_json::from_str(text).map_err(|err| format!("invalid backup JSON: {err}"))?;
        if bundle.backup_version != BUNDLE_VERSION {
            return Err(format!(
                "unsupported backup version {} (expected {BUNDLE_VERSION})",
                bundle.backup_version
            ));
        }
        let mut total = 0usize;
        for (key, entry) in &bundle.files {
            let bytes = decode_entry(key, entry)?;
            total = total.saturating_add(bytes.len());
            if total > MAX_BUNDLE_BYTES as usize {
                return Err("backup is too large".into());
            }
        }
        Ok(bundle)
    }

    /// Decode every entry into logical name -> raw bytes.
    pub fn decode_files(&self) -> Result<BTreeMap<String, Vec<u8>>, String> {
        let mut out = BTreeMap::new();
        for (key, entry) in &self.files {
            out.insert(key.clone(), decode_entry(key, entry)?);
        }
        Ok(out)
    }
}

/// Write bytes atomically. With `private`, owner-only permissions (0600) are
/// set on Unix before the data is written.
pub fn write_atomic(path: &std::path::Path, bytes: &[u8], private: bool) -> std::io::Result<()> {
    use std::io::Write as _;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("backup.tmp");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut file = options.open(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
