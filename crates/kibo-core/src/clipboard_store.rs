//! Persistent clipboard history (completion plan Phase 4, ADR-0016).
//!
//! Stored as JSON at `$XDG_DATA_HOME/kibo/clipboard.json` with owner-only
//! permissions (0600). There is no item-count or item-length limit in the
//! store. Pinned items stay until the user unpins or deletes them. Every text
//! path converts Arabic-Indic digits to Latin digits first (ADR-0015).

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

/// Rows shown on the clipboard page (pinned first, then newest unpinned).
pub const DISPLAY_LIMIT: usize = 12;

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
    /// Optional expiry in days for unpinned items; 0 turns it off.
    #[serde(default)]
    pub expiry_days: u32,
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

impl ClipboardStore {
    /// Load the store. A missing file gives an empty store; a corrupt file is
    /// copied to `<name>.corrupt` first so the next save never destroys it.
    /// Items with unknown age get the current time (their expiry window starts
    /// now) and expired items are removed from the returned store. When either
    /// happened the cleaned store is written back so expired text does not
    /// stay on disk.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        match serde_json::from_str::<ClipboardStore>(&text) {
            Ok(mut store) => {
                let now = now_secs();
                let mut dirty = false;
                for item in &mut store.items {
                    if item.added_at == 0 {
                        item.added_at = now;
                        dirty = true;
                    }
                }
                if store.prune_expired(now) > 0 {
                    dirty = true;
                }
                if dirty {
                    let _ = store.save(path);
                }
                store
            }
            Err(_) => {
                let backup = path.with_extension("json.corrupt");
                let _ = fs::copy(path, backup);
                Self::default()
            }
        }
    }

    /// Save atomically with owner-only permissions (0600 on Unix).
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).context("cannot create data directory")?;
        }
        let json = serde_json::to_string_pretty(self).context("cannot encode clipboard store")?;
        let tmp = path.with_extension("json.tmp");
        let mut file = fs::File::create(&tmp).context("cannot create clipboard store")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o600))
                .context("cannot protect clipboard store")?;
        }
        file.write_all(json.as_bytes())
            .context("cannot write clipboard store")?;
        file.sync_all().context("cannot flush clipboard store")?;
        fs::rename(&tmp, path).context("cannot replace clipboard store")?;
        Ok(())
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

    /// Remove unpinned items older than `expiry_days`; items with unknown age
    /// (`added_at == 0`, stamped on load) and pinned items stay. Returns how
    /// many were removed.
    pub fn prune_expired(&mut self, now: u64) -> usize {
        if self.expiry_days == 0 {
            return 0;
        }
        let max_age = u64::from(self.expiry_days).saturating_mul(86_400);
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

    /// Write a copy of the JSON store to `file`.
    pub fn export(&self, file: &Path) -> Result<()> {
        self.save(file)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("kibo-clip-test-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir.join("clipboard.json")
    }

    #[test]
    fn push_moves_existing_to_front_and_converts_digits() {
        let mut store = ClipboardStore::default();
        assert!(store.push("first ١٢"));
        assert!(store.push("second"));
        assert_eq!(store.items[0].text, "second");
        assert_eq!(store.items[1].text, "first 12");
        assert!(store.push("first ۱۲"));
        assert_eq!(store.items[0].text, "first 12");
        assert!(!store.push("first 12"));
        assert!(!store.push("   "));
        assert_eq!(store.len(), 2);
    }

    #[test]
    fn pinned_items_survive_push_and_clear_unpinned() {
        let mut store = ClipboardStore::default();
        store.push("keep");
        assert_eq!(store.toggle_pin(0), Some(true));
        store.push("temp1");
        store.push("temp2");
        assert_eq!(store.clear_unpinned(), 2);
        assert_eq!(store.len(), 1);
        assert_eq!(store.items[0].text, "keep");
        assert!(store.items[0].pinned);
        assert_eq!(store.toggle_pin(0), Some(false));
        assert_eq!(store.clear_unpinned(), 1);
        assert!(store.is_empty());
    }

    #[test]
    fn manual_pinned_text_and_search_and_visible_order() {
        let mut store = ClipboardStore::default();
        store.push("alpha beta");
        store.push("gamma");
        assert!(store.add_pinned("manual"));
        assert_eq!(store.items[0].text, "manual");
        assert!(store.items[0].pinned);
        assert_eq!(store.search("ALPHA"), vec![2]);
        assert_eq!(
            store.visible_texts(10),
            vec!["manual", "gamma", "alpha beta"]
        );
        assert_eq!(store.visible_texts(1), vec!["manual"]);
    }

    #[test]
    fn expiry_removes_old_unpinned_items_but_keeps_pinned_and_unknown_age() {
        let day = 86_400u64;
        let now = 100 * day;
        let mut store = ClipboardStore {
            expiry_days: 7,
            items: vec![
                ClipItem {
                    text: "old".into(),
                    pinned: false,
                    added_at: now - 8 * day,
                },
                ClipItem {
                    text: "new".into(),
                    pinned: false,
                    added_at: now - 2 * day,
                },
                ClipItem {
                    text: "pin".into(),
                    pinned: true,
                    added_at: now - 99 * day,
                },
                ClipItem {
                    text: "legacy".into(),
                    pinned: false,
                    added_at: 0,
                },
            ],
            paused: false,
        };
        assert_eq!(store.prune_expired(now), 1);
        let texts: Vec<&str> = store.items.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(texts, vec!["new", "pin", "legacy"]);
        store.expiry_days = 0;
        assert_eq!(store.prune_expired(now + 1000 * day), 0);
    }

    #[test]
    fn load_prunes_expired_items_stamps_legacy_and_rewrites_the_file() {
        let path = temp_path("loadprune");
        let dir = path.parent().unwrap_or(&path).to_path_buf();
        let now = now_secs();
        let day = 86_400u64;
        let raw = format!(
            r#"{{"paused":false,"expiry_days":7,"items":[
                {{"text":"old secret","pinned":false,"added_at":{old}}},
                {{"text":"pinned old","pinned":true,"added_at":{older}}},
                {{"text":"legacy","pinned":false}}
            ]}}"#,
            old = now.saturating_sub(10 * day),
            older = now.saturating_sub(99 * day)
        );
        fs::write(&path, raw).expect("write store");
        let loaded = ClipboardStore::load(&path);
        let texts: Vec<&str> = loaded.items.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(texts, vec!["pinned old", "legacy"]);
        let legacy = loaded
            .items
            .iter()
            .find(|i| i.text == "legacy")
            .expect("legacy");
        assert!(legacy.added_at >= now);
        let on_disk = fs::read_to_string(&path).expect("read store");
        assert!(!on_disk.contains("old secret"));
        assert!(on_disk.contains("legacy"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn replace_text_keeps_order_and_pin_and_drops_duplicates() {
        let mut store = ClipboardStore::default();
        store.push("أول");
        store.push("ثاني");
        assert_eq!(store.toggle_pin_text("أول"), Some(true));
        assert!(store.replace_text("أول", "معدل ١٢"));
        assert_eq!(store.items[1].text, "معدل 12");
        assert!(store.items[1].pinned);
        assert!(!store.replace_text("مفقود", "x"));
        assert!(!store.replace_text("ثاني", "   "));
        assert!(store.replace_text("ثاني", "معدل 12"));
        assert_eq!(store.items.len(), 1);
        assert!(store.items[0].pinned);
    }

    #[test]
    fn lookup_pin_and_delete_by_text() {
        let mut store = ClipboardStore::default();
        store.push("أول");
        store.push("ثاني");
        assert_eq!(store.toggle_pin_text("أول"), Some(true));
        assert!(store.is_pinned("أول"));
        assert!(!store.is_pinned("ثاني"));
        assert_eq!(store.toggle_pin_text("missing"), None);
        assert!(store.delete_text("ثاني").is_some());
        assert_eq!(store.len(), 1);
        assert!(store.delete_text("ثاني").is_none());
    }

    #[test]
    fn corrupt_store_is_quarantined_before_an_empty_load() {
        let path = temp_path("corrupt");
        fs::write(&path, "not json").expect("write corrupt");
        let loaded = ClipboardStore::load(&path);
        assert!(loaded.is_empty());
        let backup = path.with_extension("json.corrupt");
        assert_eq!(fs::read_to_string(&backup).expect("backup"), "not json");
        let _ = fs::remove_dir_all(path.parent().unwrap_or(&path));
    }

    #[test]
    fn save_load_roundtrip_with_owner_only_permissions() {
        let path = temp_path("roundtrip");
        let mut store = ClipboardStore::default();
        store.push("one");
        store.add_pinned("two");
        store.paused = true;
        store.save(&path).expect("save");
        let loaded = ClipboardStore::load(&path);
        assert_eq!(loaded, store);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let _ = fs::remove_dir_all(path.parent().unwrap_or(&path));
    }

    #[test]
    fn export_import_merge_keeps_pins_and_plain_text_lines() {
        let path = temp_path("import");
        let mut store = ClipboardStore::default();
        store.add_pinned("pinned one");
        store.push("plain");
        let file = path.with_extension("export.json");
        store.export(&file).expect("export");
        let mut merged = ClipboardStore::default();
        merged.push("plain");
        assert!(merged.import(&file).expect("import") >= 1);
        assert!(
            merged
                .items
                .iter()
                .any(|item| item.text == "pinned one" && item.pinned)
        );
        let lines = path.with_extension("lines.txt");
        fs::write(&lines, "line a\nline b\n").expect("write lines");
        merged.import(&lines).expect("import lines");
        assert_eq!(merged.items[0].text, "line b");
        let _ = fs::remove_dir_all(path.parent().unwrap_or(&path));
    }
}
