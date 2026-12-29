use super::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClipItem {
    pub text: String,
    #[serde(default)]
    pub pinned: bool,
    /// Unix seconds when the item was copied or last pinned/unpinned;
    /// 0 means unknown age (never expired).
    #[serde(default)]
    pub added_at: u64,
}

/// Current Unix time in seconds (0 when the clock is before the epoch).
pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClipboardStore {
    /// Pause watching: new copies are ignored while true.
    #[serde(default)]
    pub paused: bool,
    /// Optional expiry in days for persisted unpinned items; 0 turns it off.
    /// With `persist_unpinned` off, unpinned items expire after one hour in
    /// memory instead.
    #[serde(default)]
    pub expiry_days: u32,
    /// Keep unpinned items on disk without the one-hour memory expiry
    /// (opt-in, default off: pinned items are always saved).
    #[serde(default)]
    pub persist_unpinned: bool,
    #[serde(default)]
    pub items: Vec<ClipItem>,
}

/// `$XDG_DATA_HOME/kibo/clipboard.json`, falling back to
/// `$HOME/.local/share/kibo/clipboard.json`.
pub fn clipboard_path() -> Option<PathBuf> {
    Some(
        crate::paths::data_home()?
            .join("kibo")
            .join("clipboard.json"),
    )
}

pub(crate) fn quarantine(path: &Path) -> ClipboardStore {
    let backup = path.with_extension("json.corrupt");
    if fs::copy(path, &backup).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&backup, fs::Permissions::from_mode(0o600));
        }
    }
    ClipboardStore::default()
}
