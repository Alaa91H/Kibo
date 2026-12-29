use super::*;

/// Pick the saved skin tone of `glyph` when it exists, else the base glyph.
/// Skin variants normalize to their base entry first so stored favorites and
/// recents never bypass the grouped long-press picker.
pub fn resolve_skin(glyph: &str, prefs: &EmojiPrefs) -> String {
    let Some(entry) = base_entry(glyph) else {
        return glyph.to_string();
    };
    if let Some(saved) = prefs.skins.get(&entry.glyph)
        && entry.skins.contains(saved)
    {
        return saved.clone();
    }
    entry.glyph.clone()
}

/// Saved emoji state: favorites, recent emoji and skin tones.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EmojiPrefs {
    pub favorites: Vec<String>,
    pub recent: Vec<String>,
    pub skins: BTreeMap<String, String>,
}

/// `$XDG_DATA_HOME/kibo/emoji-user.json`.
pub fn prefs_path() -> Option<PathBuf> {
    Some(
        crate::paths::data_home()?
            .join("kibo")
            .join("emoji-user.json"),
    )
}

impl EmojiPrefs {
    /// Load from the default path; a missing or invalid file gives defaults.
    pub fn load() -> Self {
        prefs_path()
            .map(|p| Self::load_from(&p))
            .unwrap_or_default()
    }

    pub fn load_from(path: &Path) -> Self {
        const MAX_PREFS_BYTES: u64 = 1 << 20;
        let meta = fs::metadata(path).ok();
        if !meta.is_some_and(|m| m.is_file() && m.len() <= MAX_PREFS_BYTES) {
            return Self::default();
        }
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> bool {
        prefs_path().is_some_and(|path| self.save_to(&path).is_ok())
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("emoji-user.json");
        let tmp = path.with_file_name(format!(".{name}.tmp-{}", std::process::id()));
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        let text = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        file.write_all(&text)?;
        file.sync_all()?;
        if let Err(err) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }

    pub fn is_favorite(&self, glyph: &str) -> bool {
        self.favorites.iter().any(|g| g == glyph)
    }

    /// Toggle favorite; returns true when the glyph is now a favorite.
    pub fn toggle_favorite(&mut self, glyph: &str) -> bool {
        if self.is_favorite(glyph) {
            self.favorites.retain(|g| g != glyph);
            false
        } else {
            self.favorites.push(glyph.to_string());
            true
        }
    }

    /// Remember `glyph` as most recent (no duplicates, capped).
    pub fn add_recent(&mut self, glyph: &str) {
        self.recent.retain(|g| g != glyph);
        self.recent.insert(0, glyph.to_string());
        self.recent.truncate(RECENT_LIMIT);
    }

    /// Save a skin variant (`index` 0 clears, 1..=5 picks a variant);
    /// returns false when the emoji has no such variant. The pinned tone is
    /// stored on the base glyph so every view shows the same choice.
    pub fn set_skin(&mut self, glyph: &str, index: usize) -> bool {
        let base = base_glyph(glyph);
        let skins = load_all()
            .entries
            .iter()
            .find(|e| e.glyph == base)
            .map(|e| e.skins.clone())
            .unwrap_or_default();
        if index == 0 {
            self.skins.remove(&base);
            return true;
        }
        let Some(variant) = skins.get(index - 1) else {
            return false;
        };
        self.skins.insert(base, variant.clone());
        true
    }

    /// Option index (0 = base, 1..=5 = tone) pinned for `glyph`.
    pub fn skin_index(&self, glyph: &str) -> usize {
        let base = base_glyph(glyph);
        let Some(saved) = self.skins.get(&base) else {
            return 0;
        };
        load_all()
            .entries
            .iter()
            .find(|e| e.glyph == base)
            .and_then(|e| e.skins.iter().position(|skin| skin == saved))
            .map_or(0, |index| index + 1)
    }

    /// True when the user pinned a skin tone for `glyph`.
    pub fn has_saved_skin(&self, glyph: &str) -> bool {
        self.skins.contains_key(&base_glyph(glyph))
    }

    /// Resolve a stored glyph to its chosen skin variant.
    pub fn resolve(&self, glyph: &str) -> String {
        resolve_skin(glyph, self)
    }
}

/// True when an emoji should be inserted through clipboard paste instead of
/// synthetic key events (KBoard port K5): ZWJ sequences, subdivision flags
/// (tag characters) and keycaps are often split or dropped by key injection
/// on X11 and some toolkits. Simple emoji and variation-selector sequences
/// are typed directly.
pub fn needs_paste_fallback(glyph: &str) -> bool {
    glyph
        .chars()
        .any(|ch| matches!(ch, '\u{200D}' | '\u{20E3}' | '\u{E0020}'..='\u{E007F}'))
}
