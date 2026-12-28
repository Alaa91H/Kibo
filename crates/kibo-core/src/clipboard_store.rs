//! Local clipboard history (completion plan Phase 4, KBoard port Phase K0).
//!
//! Two layers:
//! - **Pinned items** are always saved to `$XDG_DATA_HOME/kibo/clipboard.json`
//!   with owner-only permissions (0600). They stay until the user unpins or
//!   deletes them.
//! - **Unpinned items** live in memory by default and expire after one hour
//!   ([`MEMORY_EXPIRY_SECS`]). The user can opt in to keep unpinned items on
//!   disk with no expiry (`persist_unpinned`, `kibo clipboard persist on`).
//!   When that option is off, a save writes pinned items only.
//!
//! The file is encrypted at rest with ChaCha20-Poly1305 (`ring`). The random
//! 256-bit key is stored next to it in `clipboard.key` (0600). A plain-text
//! store from an older Kibo version is read once and rewritten encrypted on
//! the next change. No network is used. Every text path converts
//! Arabic-Indic digits to Latin digits first (ADR-0015).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

use crate::clipboard_crypto::{Envelope, open, seal, write_private};

/// Rows shown on the clipboard page (pinned first, then newest unpinned).
pub const DISPLAY_LIMIT: usize = 12;
/// Lifetime of unpinned items in memory when persistence is off (one hour).
pub const MEMORY_EXPIRY_SECS: u64 = 3600;
/// Entries longer than this many characters are pasted through the system
/// clipboard with Ctrl+V (then the previous clipboard is restored) instead of
/// typing every character key by key.
pub const LONG_PASTE_CHARS: usize = 400;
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
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".local").join("share"))
        })?;
    Some(base.join("kibo").join("clipboard.json"))
}

fn quarantine(path: &Path) -> ClipboardStore {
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

impl ClipboardStore {
    /// Load the store. A missing file gives an empty store; an unreadable,
    /// corrupt or undecryptable file is copied to `<name>.corrupt` first so
    /// the next save never destroys it. A plain JSON store from an older
    /// version is read and rewritten encrypted. Items with unknown age get
    /// the current time and expired items are removed; when either happened
    /// the cleaned store is written back so expired text does not stay on disk.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            return quarantine(path);
        };
        let is_envelope = value.get("v").and_then(serde_json::Value::as_u64).is_some()
            && value.get("data").is_some();
        let (mut store, mut dirty) = if is_envelope {
            let Ok(envelope) = serde_json::from_value::<Envelope>(value) else {
                return quarantine(path);
            };
            match open(&envelope, path)
                .and_then(|plain| serde_json::from_slice::<ClipboardStore>(&plain).context("parse"))
            {
                Ok(store) => (store, false),
                Err(_) => return quarantine(path),
            }
        } else {
            match serde_json::from_value::<ClipboardStore>(value) {
                // Plain-text legacy store: keep it in memory and encrypt on
                // the next write.
                Ok(store) => (store, true),
                Err(_) => return quarantine(path),
            }
        };
        let now = now_secs();
        for item in &mut store.items {
            if item.added_at == 0 {
                item.added_at = now;
                dirty = true;
            }
        }
        if store.prune_expired(now) > 0 {
            dirty = true;
        }
        if dirty && let Err(err) = store.save(path) {
            eprintln!("kibo: clipboard store rewrite failed: {err:#}");
        }
        store
    }

    /// The part of the store that belongs on disk: pinned items always, and
    /// unpinned items only when `persist_unpinned` is on.
    pub fn disk_items(&self) -> Vec<ClipItem> {
        self.items
            .iter()
            .filter(|item| item.pinned || self.persist_unpinned)
            .cloned()
            .collect()
    }

    /// Number of items a save writes to disk.
    pub fn disk_len(&self) -> usize {
        self.disk_items().len()
    }

    /// Save atomically with owner-only permissions (0600 on Unix). The file is
    /// encrypted (ChaCha20-Poly1305); the key lives in `clipboard.key` (0600).
    pub fn save(&self, path: &Path) -> Result<()> {
        let mut disk = self.clone();
        if !self.persist_unpinned {
            disk.items.retain(|item| item.pinned);
        }
        let json = serde_json::to_vec(&disk).context("cannot encode clipboard store")?;
        let sealed = seal(&json, path)?;
        write_private(path, sealed.as_bytes())
    }

    /// Keep unpinned session items from `old` that are not on disk. When
    /// `old` had `persist_unpinned` on, its unpinned items were on disk, so
    /// the disk copy wins and offline deletes or clears stay deleted.
    pub fn merge_memory(&mut self, old: &ClipboardStore) {
        if old.persist_unpinned {
            return;
        }
        for item in old.items.iter().rev() {
            if item.pinned {
                continue;
            }
            if !self.items.iter().any(|cur| cur.text == item.text) {
                self.items.insert(0, item.clone());
            }
        }
    }

    /// Re-read the file (offline `kibo clipboard` changes apply at once) while
    /// keeping memory-only unpinned items, then drop expired items.
    pub fn reload_keep_session(&mut self, path: &Path) {
        let mut fresh = Self::load(path);
        fresh.merge_memory(self);
        let _ = fresh.prune_expired(now_secs());
        *self = fresh;
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Newest stored text (what Paste uses).
    pub fn newest_text(&self) -> Option<String> {
        self.items.first().map(|item| item.text.clone())
    }

    /// Set the optional expiry in days (0 turns it off) and drop items that
    /// are already too old. Pinned items never expire.
    pub fn set_expiry(&mut self, days: u32) -> usize {
        self.expiry_days = days;
        self.prune_expired(now_secs())
    }

    /// Remove expired unpinned items. Pinned items never expire. When
    /// `persist_unpinned` is off the in-memory window is one hour
    /// ([`MEMORY_EXPIRY_SECS`]); when it is on, `expiry_days` applies (0 keeps
    /// items forever). Items with unknown age (`added_at == 0`, stamped on
    /// load) stay.
    pub fn prune_expired(&mut self, now: u64) -> usize {
        let max_age = if self.persist_unpinned {
            if self.expiry_days == 0 {
                return 0;
            }
            u64::from(self.expiry_days).saturating_mul(86_400)
        } else {
            MEMORY_EXPIRY_SECS
        };
        let before = self.items.len();
        self.items.retain(|item| {
            item.pinned || item.added_at == 0 || now.saturating_sub(item.added_at) < max_age
        });
        before - self.items.len()
    }

    /// Add a copied text (digits converted, deduplicated): a new item goes to
    /// the front as unpinned; an existing item moves to the front and keeps
    /// its pinned state. Empty or whitespace-only text is ignored.
    pub fn push(&mut self, text: &str) -> bool {
        if text.is_empty() || text.trim().is_empty() {
            return false;
        }
        let text = crate::digits::latin_digits(text);
        let now = now_secs();
        if let Some(index) = self.items.iter().position(|item| item.text == text) {
            if index == 0 {
                return false;
            }
            let mut item = self.items.remove(index);
            item.added_at = now;
            self.items.insert(0, item);
            return true;
        }
        self.items.insert(
            0,
            ClipItem {
                text,
                pinned: false,
                added_at: now,
            },
        );
        true
    }

    /// Add a manual item as pinned (manual pinned text).
    pub fn add_pinned(&mut self, text: &str) -> bool {
        let text = crate::digits::latin_digits(text);
        if text.trim().is_empty() {
            return false;
        }
        if let Some(item) = self.items.iter_mut().find(|item| item.text == text) {
            if item.pinned {
                return false;
            }
            item.pinned = true;
            item.added_at = now_secs();
            return true;
        }
        self.items.insert(
            0,
            ClipItem {
                text,
                pinned: true,
                added_at: now_secs(),
            },
        );
        true
    }

    /// Toggle the pin state of the item at `index`; returns the new state.
    pub fn toggle_pin(&mut self, index: usize) -> Option<bool> {
        let item = self.items.get_mut(index)?;
        item.pinned = !item.pinned;
        item.added_at = now_secs();
        Some(item.pinned)
    }

    /// Set the pin state of the item at `index`.
    pub fn set_pinned(&mut self, index: usize, pinned: bool) -> bool {
        match self.items.get_mut(index) {
            Some(item) => {
                item.pinned = pinned;
                item.added_at = now_secs();
                true
            }
            None => false,
        }
    }

    /// Delete the item at `index`.
    pub fn delete(&mut self, index: usize) -> Option<ClipItem> {
        if index < self.items.len() {
            Some(self.items.remove(index))
        } else {
            None
        }
    }

    /// True when the item with exactly this text is pinned.
    pub fn is_pinned(&self, text: &str) -> bool {
        self.items
            .iter()
            .any(|item| item.text == text && item.pinned)
    }

    /// Toggle the pin state of the item with exactly this text; returns the
    /// new state, or `None` when no item has this text.
    pub fn toggle_pin_text(&mut self, text: &str) -> Option<bool> {
        let item = self.items.iter_mut().find(|item| item.text == text)?;
        item.pinned = !item.pinned;
        item.added_at = now_secs();
        Some(item.pinned)
    }

    /// Replace the text of the item with exactly `old` by `new` (digits
    /// converted). The item keeps its position and pin state unless `new`
    /// already exists, in which case the old item is dropped. Returns false
    /// when `old` is missing or `new` is empty/whitespace.
    pub fn replace_text(&mut self, old: &str, new: &str) -> bool {
        if new.trim().is_empty() {
            return false;
        }
        let new = crate::digits::latin_digits(new);
        let Some(index) = self.items.iter().position(|item| item.text == old) else {
            return false;
        };
        if old == new {
            return false;
        }
        let item = self.items.remove(index);
        if let Some(existing) = self.items.iter_mut().find(|other| other.text == new) {
            existing.pinned |= item.pinned;
            return true;
        }
        self.items.insert(
            index.min(self.items.len()),
            ClipItem {
                text: new,
                pinned: item.pinned,
                added_at: item.added_at,
            },
        );
        true
    }

    /// Delete the item with exactly this text.
    pub fn delete_text(&mut self, text: &str) -> Option<ClipItem> {
        let index = self.items.iter().position(|item| item.text == text)?;
        self.delete(index)
    }

    /// Delete every unpinned item; returns how many were removed.
    pub fn clear_unpinned(&mut self) -> usize {
        let before = self.items.len();
        self.items.retain(|item| item.pinned);
        before - self.items.len()
    }

    /// Delete several items by index (multi-select delete); out-of-range
    /// indices are ignored and duplicates count once. Returns how many items
    /// were removed.
    pub fn delete_many(&mut self, indices: &[usize]) -> usize {
        let mut sorted: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|index| *index < self.items.len())
            .collect();
        sorted.sort_unstable();
        sorted.dedup();
        let removed = sorted.len();
        for index in sorted.into_iter().rev() {
            self.items.remove(index);
        }
        removed
    }

    /// One page of the history for on-demand loading at any size: pinned
    /// items first, then unpinned, each group newest first, filtered by
    /// `filter` and an optional case-insensitive text `query`. Returns
    /// `(matching_total, page_items)`; only the page is cloned, so a very
    /// large history costs one scan and no full copy.
    pub fn page(
        &self,
        filter: crate::clipboard_detect::ClipFilter,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> (usize, Vec<ClipItem>) {
        let needle = query.trim().to_lowercase();
        let mut total = 0usize;
        let mut out = Vec::new();
        for pinned in [true, false] {
            for item in self.items.iter().filter(|item| item.pinned == pinned) {
                if !needle.is_empty() && !item.text.to_lowercase().contains(&needle) {
                    continue;
                }
                if !crate::clipboard_detect::matches_filter(
                    &crate::clipboard_detect::detect(&item.text),
                    filter,
                ) {
                    continue;
                }
                if total >= offset && out.len() < limit {
                    out.push(item.clone());
                }
                total += 1;
            }
        }
        (total, out)
    }

    /// Indices of items whose text contains `query` (case-insensitive).
    pub fn search(&self, query: &str) -> Vec<usize> {
        let needle = query.to_lowercase();
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.text.to_lowercase().contains(&needle))
            .map(|(index, _)| index)
            .collect()
    }

    /// Item texts in display order: pinned first, then the other items, each
    /// group newest first, limited to `max` rows.
    pub fn visible_texts(&self, max: usize) -> Vec<String> {
        self.items
            .iter()
            .filter(|item| item.pinned)
            .chain(self.items.iter().filter(|item| !item.pinned))
            .take(max)
            .map(|item| item.text.clone())
            .collect()
    }

    /// Write a plain-text JSON copy of the store to `file` (for backups).
    pub fn export(&self, file: &Path) -> Result<()> {
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent).context("cannot create export directory")?;
        }
        let json = serde_json::to_string_pretty(self).context("cannot encode clipboard store")?;
        fs::write(file, json).with_context(|| format!("write {}", file.display()))
    }

    /// Merge another store file (or a plain text file with one item per line)
    /// into this store; pinned items stay pinned. Returns how many items were
    /// added or changed.
    pub fn import(&mut self, file: &Path) -> Result<usize> {
        let raw = fs::read_to_string(file).context("cannot read import file")?;
        let mut changed = 0usize;
        if let Ok(other) = serde_json::from_str::<ClipboardStore>(&raw) {
            for item in other.items {
                if item.pinned {
                    if self.add_pinned(&item.text) {
                        changed += 1;
                    }
                } else if self.push(&item.text) {
                    changed += 1;
                }
            }
            return Ok(changed);
        }
        for line in raw.lines() {
            let text = line.trim();
            if !text.is_empty() && self.push(text) {
                changed += 1;
            }
        }
        Ok(changed)
    }
}

/// True when a clipboard entry should be pasted through the system
/// clipboard (Ctrl+V, then restore) instead of being typed key by key.
pub fn paste_via_clipboard(text: &str) -> bool {
    text.chars().count() > LONG_PASTE_CHARS
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
