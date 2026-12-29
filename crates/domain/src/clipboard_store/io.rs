use super::*;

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
            eprintln!("vkbd: clipboard store rewrite failed: {err:#}");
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
}

impl ClipboardStore {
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
