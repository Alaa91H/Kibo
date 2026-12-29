//! Learned word usage counts for suggestion ranking (ADR-0018).
//!
//! The file `$XDG_DATA_HOME/kibo/usage.txt` (default
//! `~/.local/share/kibo/usage.txt`) stores only words the user accepted
//! from the suggestion bar and how many times, as `word count` lines: never
//! typed text, keystrokes or sentences. It is saved atomically with
//! owner-only permissions (0600). Learning is optional: when
//! `keyboard.learning` is off, the app neither reads nor writes this file.
//!
//! Kibo logs only the accepted count, never the file contents.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use crate::dictionary::normalize_word;

/// Upper limit on stored words.
pub const MAX_WORDS: usize = 5000;
/// Highest count kept per word.
pub const MAX_COUNT: u32 = 100_000;
/// Largest usage file read from disk; larger files are treated as errors.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// `$XDG_DATA_HOME/kibo/usage.txt`, falling back to
/// `$HOME/.local/share/kibo/usage.txt`.
pub fn usage_path() -> Option<PathBuf> {
    Some(crate::paths::data_home()?.join("kibo").join("usage.txt"))
}

/// Word -> accepted count. Words use the personal-dictionary normalization
/// (ASCII Latin lowercase, Arabic diacritics removed) so counts match the
/// suggestions they rank.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Usage {
    counts: BTreeMap<String, u32>,
}

impl Usage {
    /// Parse a usage file. Each line must be `word count` with a valid word
    /// (see [`normalize_word`]) and a positive count; other lines are ignored.
    /// Counts are capped at [`MAX_COUNT`] and the map at [`MAX_WORDS`].
    pub fn from_text(text: &str) -> Self {
        let mut counts: BTreeMap<String, u32> = BTreeMap::new();
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let (Some(raw_word), Some(raw_count), None) =
                (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let Ok(count) = raw_count.parse::<u32>() else {
                continue;
            };
            if count == 0 {
                continue;
            }
            let Ok(word) = normalize_word(raw_word) else {
                continue;
            };
            if !counts.contains_key(&word) && counts.len() >= MAX_WORDS {
                continue;
            }
            let count = count.min(MAX_COUNT);
            let slot = counts.entry(word).or_insert(0);
            *slot = slot.saturating_add(count).min(MAX_COUNT);
        }
        Self { counts }
    }

    /// Load from disk; a missing file is empty usage. Only regular files of
    /// at most [`MAX_FILE_BYTES`] that are valid UTF-8 are read; any other
    /// error is returned so callers never overwrite the existing file.
    pub fn load(path: &Path) -> Result<Self> {
        let meta = match std::fs::metadata(path) {
            Ok(meta) => meta,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(err) => return Err(err).with_context(|| format!("read {}", path.display())),
        };
        if !meta.is_file() {
            anyhow::bail!("{} is not a regular file", path.display());
        }
        if meta.len() > MAX_FILE_BYTES {
            anyhow::bail!("{} is larger than {MAX_FILE_BYTES} bytes", path.display());
        }
        let text =
            std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        Ok(Self::from_text(&text))
    }

    /// Save atomically (temporary file then rename). On Unix the file is
    /// created with owner-only permissions (0600).
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create usage directory {}", parent.display()))?;
        }
        let tmp = path.with_extension("txt.tmp");
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let result = (|| -> Result<()> {
            let mut file = options
                .open(&tmp)
                .with_context(|| format!("create {}", tmp.display()))?;
            file.write_all(self.to_text().as_bytes())
                .with_context(|| format!("write {}", tmp.display()))?;
            std::fs::rename(&tmp, path).with_context(|| format!("replace {}", path.display()))?;
            Ok(())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        result
    }

    /// Serialized form: `word count` lines sorted by word (empty when none).
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for (word, count) in &self.counts {
            text.push_str(word);
            text.push(' ');
            text.push_str(&count.to_string());
            text.push('\n');
        }
        text
    }

    /// Count one accepted use of `word`. Returns false when the word is
    /// invalid, the word limit is reached for a new word, or the count cap
    /// is already reached.
    pub fn record(&mut self, word: &str) -> bool {
        let Ok(word) = normalize_word(word) else {
            return false;
        };
        if !self.counts.contains_key(&word) && self.counts.len() >= MAX_WORDS {
            return false;
        }
        let slot = self.counts.entry(word).or_insert(0);
        if *slot >= MAX_COUNT {
            return false;
        }
        *slot += 1;
        true
    }

    /// Remove the learned count of `word`; returns true when it existed.
    pub fn forget(&mut self, word: &str) -> bool {
        normalize_word(word)
            .ok()
            .and_then(|word| self.counts.remove(&word))
            .is_some()
    }

    /// Accepted count for `word` after normalization (0 when unseen).
    pub fn count(&self, word: &str) -> u32 {
        normalize_word(word)
            .ok()
            .and_then(|word| self.counts.get(&word).copied())
            .unwrap_or(0)
    }

    pub fn len(&self) -> usize {
        self.counts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    /// Iterate learned words and counts in sorted word order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, u32)> {
        self.counts
            .iter()
            .map(|(word, count)| (word.as_str(), *count))
    }
}

/// Load usage counts for ranking; a missing or unreadable file yields none.
pub fn load_usage() -> Usage {
    usage_path()
        .and_then(|path| Usage::load(&path).ok())
        .unwrap_or_default()
}

/// Remove one learned word from the usage file at `path`; returns the removed
/// count (0 when the word is absent). A read or write error leaves the file
/// unchanged and returns an error.
pub fn forget_from(path: &Path, word: &str) -> Result<u32> {
    let mut usage = Usage::load(path)?;
    let count = usage.count(word);
    if count == 0 || !usage.forget(word) {
        return Ok(0);
    }
    usage.save(path)?;
    Ok(count)
}

/// Forget one learned word in the default usage file; returns the removed
/// count, or 0 when the word was not learned or the file could not be saved.
pub fn forget_word(word: &str) -> u32 {
    usage_path()
        .and_then(|path| forget_from(&path, word).ok())
        .unwrap_or(0)
}

/// Record one accepted suggestion in the usage file and return its new count.
/// A read or write error leaves the previous file untouched and yields 0, so
/// the caller logs no count that was not saved. Acceptance of the word never
/// depends on the disk result.
pub fn record_accepted(word: &str) -> u32 {
    let Some(path) = usage_path() else {
        return 0;
    };
    let Ok(mut usage) = Usage::load(&path) else {
        return 0;
    };
    if !usage.record(word) {
        return 0;
    }
    if usage.save(&path).is_err() {
        return 0;
    }
    usage.count(word)
}

#[cfg(test)]
mod tests;
