//! Emoji additions (KBoard port Phase K5): user-added kaomoji with add, edit
//! and delete, emoji suggestions for a typed word, and a helper that hides
//! emoji the system font cannot draw.
//!
//! User kaomoji live in `$XDG_DATA_HOME/kibo/kaomoji-user.json` (owner-only
//! 0600, atomic save, no network). Every text path converts Arabic-Indic
//! digits to Latin digits (ADR-0015). The kaomoji text is plain data: it is
//! never evaluated or interpreted.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::arabic::normalize_arabic;
use crate::digits::latin_digits;
use crate::emoji::{EmojiEntry, all, arabic_keywords};
use crate::translate::is_arabic_letter;

/// Most user kaomoji kept on disk.
pub const MAX_USER_KAOMOJI: usize = 200;
/// Longest kaomoji text in characters.
pub const MAX_KAOMOJI_CHARS: usize = 40;
/// Longest keyword list in characters.
pub const MAX_KAOMOJI_KEYS_CHARS: usize = 80;
/// Largest user kaomoji file read from disk.
const MAX_STORE_BYTES: u64 = 256 * 1024;

/// One user-added kaomoji.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserKaomoji {
    /// The kaomoji text typed into the document (Latin digits only).
    pub text: String,
    /// Lowercase search keywords separated by spaces.
    pub keys: String,
}

/// User kaomoji saved by the user.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserKaomojiStore {
    pub items: Vec<UserKaomoji>,
}

/// `$XDG_DATA_HOME/kibo/kaomoji-user.json`.
pub fn user_kaomoji_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".local").join("share"))
        })?;
    Some(base.join("kibo").join("kaomoji-user.json"))
}

fn clean_text(text: &str) -> Result<String, String> {
    let text = latin_digits(text.trim());
    if text.is_empty() {
        return Err("kaomoji text is empty".into());
    }
    if text.chars().count() > MAX_KAOMOJI_CHARS {
        return Err(format!(
            "kaomoji text is longer than {MAX_KAOMOJI_CHARS} characters"
        ));
    }
    if text.chars().any(char::is_control) {
        return Err("kaomoji text contains control characters".into());
    }
    Ok(text)
}

fn clean_keys(keys: &str) -> Result<String, String> {
    let keys = latin_digits(keys.trim())
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    if keys.chars().count() > MAX_KAOMOJI_KEYS_CHARS {
        return Err(format!(
            "kaomoji keywords are longer than {MAX_KAOMOJI_KEYS_CHARS} characters"
        ));
    }
    if keys.chars().any(char::is_control) {
        return Err("kaomoji keywords contain control characters".into());
    }
    Ok(keys)
}

fn fold(text: &str) -> String {
    normalize_arabic(&text.to_lowercase())
}

impl UserKaomojiStore {
    /// Load from the default path; a missing or invalid file gives an empty
    /// store.
    pub fn load() -> Self {
        user_kaomoji_path()
            .map(|path| Self::load_from(&path))
            .unwrap_or_default()
    }

    /// Load from `path`. Only a regular UTF-8 JSON file of at most 256 KiB
    /// is read; anything else gives an empty store.
    pub fn load_from(path: &Path) -> Self {
        let meta = fs::metadata(path).ok();
        if !meta.is_some_and(|m| m.is_file() && m.len() <= MAX_STORE_BYTES) {
            return Self::default();
        }
        let mut store: Self = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        store.items.truncate(MAX_USER_KAOMOJI);
        store
    }

    /// Save to the default path; false when there is no data directory or the
    /// write fails.
    pub fn save(&self) -> bool {
        user_kaomoji_path().is_some_and(|path| self.save_to(&path).is_ok())
    }

    /// Save atomically with owner-only permissions (0600 on Unix).
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("kaomoji-user.json");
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

    /// The kaomoji with exactly this text (digits converted, trimmed).
    pub fn get(&self, text: &str) -> Option<&UserKaomoji> {
        let wanted = latin_digits(text.trim());
        self.items.iter().find(|item| item.text == wanted)
    }

    /// Add a kaomoji. Returns `Ok(false)` when the text already exists and an
    /// error for empty or too-long text, control characters, or when the
    /// store is full.
    pub fn add(&mut self, text: &str, keys: &str) -> Result<bool, String> {
        let text = clean_text(text)?;
        let keys = clean_keys(keys)?;
        if self.items.iter().any(|item| item.text == text) {
            return Ok(false);
        }
        if self.items.len() >= MAX_USER_KAOMOJI {
            return Err(format!(
                "too many user kaomoji (at most {MAX_USER_KAOMOJI} allowed)"
            ));
        }
        self.items.push(UserKaomoji { text, keys });
        Ok(true)
    }

    /// Edit the kaomoji with `old_text`. Returns `Ok(false)` when it is not
    /// found or nothing changed, and an error when the new text or keywords
    /// are invalid or the new text already belongs to another kaomoji.
    pub fn edit(&mut self, old_text: &str, new_text: &str, new_keys: &str) -> Result<bool, String> {
        let old = latin_digits(old_text.trim());
        let Some(index) = self.items.iter().position(|item| item.text == old) else {
            return Ok(false);
        };
        let text = clean_text(new_text)?;
        let keys = clean_keys(new_keys)?;
        if text != old && self.items.iter().any(|item| item.text == text) {
            return Err(format!("kaomoji '{text}' already exists"));
        }
        if self.items[index].text == text && self.items[index].keys == keys {
            return Ok(false);
        }
        self.items[index] = UserKaomoji { text, keys };
        Ok(true)
    }

    /// Remove the kaomoji with exactly this text.
    pub fn remove(&mut self, text: &str) -> bool {
        let wanted = latin_digits(text.trim());
        let Some(index) = self.items.iter().position(|item| item.text == wanted) else {
            return false;
        };
        self.items.remove(index);
        true
    }
}

/// Search the user's kaomoji by text or keywords (case-insensitive, Arabic
/// folded). An empty query lists every item; `limit` 0 returns nothing.
pub fn search_user_kaomoji<'a>(
    store: &'a UserKaomojiStore,
    query: &str,
    limit: usize,
) -> Vec<&'a UserKaomoji> {
    if limit == 0 {
        return Vec::new();
    }
    let needle = fold(&latin_digits(query.trim()));
    store
        .items
        .iter()
        .filter(|item| {
            needle.is_empty()
                || fold(&item.text).contains(&needle)
                || fold(&item.keys).contains(&needle)
        })
        .take(limit)
        .collect()
}

/// Emoji suggestions for a word the user is typing (KBoard K5): the word is
/// matched against emoji keywords and English names, or the built-in Arabic
/// keywords when it is Arabic. Exact keyword or name matches rank first, then
/// keyword prefixes, name prefixes and words inside a name.
pub fn suggest_for_word(word: &str, limit: usize) -> Vec<&'static EmojiEntry> {
    if limit == 0 {
        return Vec::new();
    }
    let word = latin_digits(word.trim());
    if word.chars().count() < 3 || !word.chars().all(|ch| ch.is_alphabetic()) {
        return Vec::new();
    }
    let arabic = word.chars().any(is_arabic_letter);
    let needle = if arabic {
        normalize_arabic(&word)
    } else {
        word.to_lowercase()
    };
    let mut scored: Vec<(u8, usize, usize, &'static EmojiEntry)> = Vec::new();
    for (index, entry) in all().iter().enumerate() {
        let mut best: Option<u8> = None;
        let mut bump = |score: u8| {
            best = Some(best.map_or(score, |cur| cur.min(score)));
        };
        if arabic {
            for keyword in arabic_keywords(&entry.glyph) {
                let keyword = normalize_arabic(keyword);
                if keyword == needle {
                    bump(0);
                } else if keyword.starts_with(&needle) {
                    bump(1);
                }
            }
        } else {
            let name = entry.name.to_lowercase();
            if name == needle {
                bump(0);
            } else if name.starts_with(&needle) {
                bump(2);
            } else if name.contains(&needle) {
                bump(3);
            }
            for keyword in &entry.keywords {
                let keyword = keyword.to_lowercase();
                if keyword == needle {
                    bump(0);
                } else if keyword.starts_with(&needle) {
                    bump(1);
                }
            }
        }
        if let Some(score) = best {
            scored.push((score, entry.name.chars().count(), index, entry));
        }
    }
    scored.sort_by_key(|(score, name_len, index, _)| (*score, *name_len, *index));
    let mut out: Vec<&'static EmojiEntry> = Vec::new();
    for (_, _, _, entry) in scored {
        if out.iter().any(|seen| seen.glyph == entry.glyph) {
            continue;
        }
        out.push(entry);
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// True for code points that are not drawn on their own: variation
/// selectors, ZWJ, skin-tone modifiers and emoji tag characters.
pub fn is_variation_or_joiner(ch: char) -> bool {
    matches!(
        ch as u32,
        0xFE0E | 0xFE0F | 0x200D | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F
    )
}

/// True when every visible character of `text` is supported by the font
/// (`has_char`). Joiners, variation selectors, skin tones and tags are
/// ignored because the font does not need them as separate glyphs. Empty
/// text is not supported.
pub fn glyph_supported_text(text: &str, has_char: impl Fn(char) -> bool) -> bool {
    let mut any = false;
    for ch in text.chars() {
        if is_variation_or_joiner(ch) {
            continue;
        }
        any = true;
        if !has_char(ch) {
            return false;
        }
    }
    any
}

/// Keep only emoji whose base glyph the font can draw.
pub fn filter_supported(
    entries: Vec<&EmojiEntry>,
    has_char: impl Fn(char) -> bool,
) -> Vec<&EmojiEntry> {
    entries
        .into_iter()
        .filter(|entry| glyph_supported_text(&entry.glyph, &has_char))
        .collect()
}
#[cfg(test)]
#[path = "emoji_ext_tests.rs"]
mod tests;
