//! Translation extras (completion plan Phase 7): in-memory cache, HTTP 429
//! backoff, language favorites and search, and preview/undo state.
//!
//! Everything here is pure: the cache never touches the disk (the project
//! keeps no translation log), backoff does not sleep (callers pass `now`),
//! and persistence is limited to the language favorites list in
//! `$XDG_DATA_HOME/kibo/languages.json` (owner-only 0600, atomic write).

use std::collections::VecDeque;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::arabic::normalize_arabic;
use crate::digits::latin_digits;
use crate::translate::{LANGUAGES, Language, language};

/// Maximum number of translations kept in memory.
pub const CACHE_CAPACITY: usize = 64;
/// First backoff step after an HTTP 429 reply, in seconds.
pub const RATE_LIMIT_BASE_SECS: u64 = 15;
/// Longest backoff step, in seconds.
pub const RATE_LIMIT_MAX_SECS: u64 = 300;
/// Largest `retry_after` value that [`parse_retry_after`] accepts.
pub const RETRY_AFTER_PARSE_MAX_SECS: u64 = 3600;
/// Largest language preferences file read from disk.
const MAX_PREFS_BYTES: u64 = 64 * 1024;

/// In-memory translation cache (no disk, bounded, least recently used first
/// to be dropped).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TranslationCache {
    capacity: usize,
    entries: VecDeque<(String, String)>,
}

impl TranslationCache {
    /// New cache with at most `capacity` entries (`0` keeps nothing).
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            entries: VecDeque::new(),
        }
    }

    /// New cache with the default capacity [`CACHE_CAPACITY`].
    pub fn with_default_capacity() -> Self {
        Self::new(CACHE_CAPACITY)
    }

    fn key(provider: &str, source: &str, target: &str, text: &str) -> String {
        // U+001F separates the fields; it is not part of normal text.
        format!(
            "{}\u{1f}{}\u{1f}{}\u{1f}{}",
            provider.trim().to_ascii_lowercase(),
            source.trim().to_ascii_lowercase(),
            target.trim().to_ascii_lowercase(),
            text.trim()
        )
    }

    /// Look up a cached translation. A hit moves the entry to the most recent
    /// position.
    pub fn get(&mut self, provider: &str, source: &str, target: &str, text: &str) -> Option<&str> {
        if text.trim().is_empty() {
            return None;
        }
        let key = Self::key(provider, source, target, text);
        let pos = self.entries.iter().position(|(k, _)| *k == key)?;
        let entry = self.entries.remove(pos)?;
        self.entries.push_back(entry);
        self.entries.back().map(|(_, value)| value.as_str())
    }

    /// Store a translation. Empty text or translation is ignored; an existing
    /// key is replaced and moved to the most recent position; the least
    /// recently used entry is dropped when the cache is full.
    pub fn insert(
        &mut self,
        provider: &str,
        source: &str,
        target: &str,
        text: &str,
        translation: &str,
    ) {
        let text = text.trim();
        let translation = translation.trim();
        if self.capacity == 0 || text.is_empty() || translation.is_empty() {
            return;
        }
        let key = Self::key(provider, source, target, text);
        if let Some(pos) = self.entries.iter().position(|(k, _)| *k == key) {
            self.entries.remove(pos);
        }
        self.entries.push_back((key, latin_digits(translation)));
        while self.entries.len() > self.capacity {
            self.entries.pop_front();
        }
    }

    /// Number of cached translations.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when nothing is cached.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Maximum number of entries.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Forget every cached translation.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Exponential backoff state for provider HTTP 429 replies. Callers pass
/// their own clock (`now` in Unix seconds) so the type stays pure and the
/// backoff can be unit-tested without sleeping.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RateLimit {
    failures: u32,
    blocked_until: u64,
}

impl RateLimit {
    /// Record an HTTP 429 reply at time `now`. `retry_after` is the server's
    /// hint in seconds when known. Returns the wait in seconds (1 to 300).
    /// Without a hint the wait doubles each time: 15, 30, 60, 120, 240, 300.
    pub fn on_rate_limited(&mut self, retry_after: Option<u64>, now: u64) -> u64 {
        self.failures = self.failures.saturating_add(1);
        let wait = match retry_after {
            Some(secs) => secs.clamp(1, RATE_LIMIT_MAX_SECS),
            None => {
                let shift = self.failures.saturating_sub(1).min(8);
                RATE_LIMIT_BASE_SECS
                    .saturating_mul(1u64 << shift)
                    .min(RATE_LIMIT_MAX_SECS)
            }
        };
        self.blocked_until = now.saturating_add(wait);
        wait
    }

    /// Record a successful request: clears the backoff.
    pub fn on_success(&mut self) {
        self.failures = 0;
        self.blocked_until = 0;
    }

    /// True while requests should not be sent.
    pub fn is_blocked(&self, now: u64) -> bool {
        now < self.blocked_until
    }

    /// Seconds left before the next request (0 when not blocked).
    pub fn remaining(&self, now: u64) -> u64 {
        self.blocked_until.saturating_sub(now)
    }

    /// Consecutive 429 replies since the last success.
    pub fn failures(&self) -> u32 {
        self.failures
    }
}

/// Extract a retry hint such as `retry after 30`, `Retry-After: 30` or
/// `30 seconds` from an error message. Values outside `1..=3600` yield `None`.
pub fn parse_retry_after(message: &str) -> Option<u64> {
    let lower = message.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        let Ok(value) = lower[start..i].parse::<u64>() else {
            continue;
        };
        let before = lower[..start].trim_end_matches(|ch: char| ch.is_whitespace() || ch == ':');
        let after = lower[i..].trim_start();
        let before_hint = ["retry after", "retry-after", "retry_after", "in"]
            .iter()
            .any(|needle| before.ends_with(needle));
        let after_hint = ["second", "seconds", "sec", "secs", "s"]
            .iter()
            .any(|unit| {
                after.strip_prefix(unit).is_some_and(|rest| {
                    rest.is_empty() || rest.starts_with(|ch: char| !ch.is_ascii_alphanumeric())
                })
            });
        if (before_hint || after_hint) && (1..=RETRY_AFTER_PARSE_MAX_SECS).contains(&value) {
            return Some(value);
        }
    }
    None
}

/// User favorites among the supported translation languages.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LanguageFavorites {
    pub favorites: Vec<String>,
}

/// `$XDG_DATA_HOME/kibo/languages.json`, falling back to
/// `$HOME/.local/share/kibo/languages.json`.
pub fn language_prefs_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".local").join("share"))
        })?;
    Some(base.join("kibo").join("languages.json"))
}

impl LanguageFavorites {
    fn normalize(&mut self) {
        let mut seen: Vec<String> = Vec::new();
        for code in &self.favorites {
            if let Some(lang) = language(code)
                && !seen.iter().any(|c| c == lang.code)
            {
                seen.push(lang.code.to_string());
            }
        }
        self.favorites = seen;
    }

    /// Toggle a language code; returns the new state, or `None` when the code
    /// is not a supported language.
    pub fn toggle(&mut self, code: &str) -> Option<bool> {
        let lang = language(code)?;
        if let Some(pos) = self.favorites.iter().position(|c| c == lang.code) {
            self.favorites.remove(pos);
            Some(false)
        } else {
            self.favorites.push(lang.code.to_string());
            Some(true)
        }
    }

    /// True when `code` is a favorite.
    pub fn is_favorite(&self, code: &str) -> bool {
        let Some(lang) = language(code) else {
            return false;
        };
        self.favorites.iter().any(|c| c == lang.code)
    }

    /// Favorites first in favorite order, then the remaining languages in the
    /// standard order.
    pub fn ordered(&self) -> Vec<&'static Language> {
        let mut out: Vec<&'static Language> = Vec::with_capacity(LANGUAGES.len());
        for code in &self.favorites {
            if let Some(lang) = language(code)
                && !out.iter().any(|cur| cur.code == lang.code)
            {
                out.push(lang);
            }
        }
        for lang in LANGUAGES {
            if !out.iter().any(|cur| cur.code == lang.code) {
                out.push(lang);
            }
        }
        out
    }

    /// Load favorites from the default path; a missing or invalid file gives
    /// an empty list.
    pub fn load() -> Self {
        language_prefs_path()
            .map(|path| Self::load_from(&path))
            .unwrap_or_default()
    }

    /// Load favorites from `path` (regular files up to 64 KiB only).
    pub fn load_from(path: &Path) -> Self {
        let meta = fs::metadata(path).ok();
        if !meta.is_some_and(|m| m.is_file() && m.len() <= MAX_PREFS_BYTES) {
            return Self::default();
        }
        let mut prefs = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Self>(&text).ok())
            .unwrap_or_default();
        prefs.normalize();
        prefs
    }

    /// Save to the default path; false when no data directory or write error.
    pub fn save(&self) -> bool {
        language_prefs_path().is_some_and(|path| self.save_to(&path).is_ok())
    }

    /// Save to `path` atomically with owner-only permissions (0600 on Unix).
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        let mut clean = self.clone();
        clean.normalize();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("languages.json");
        let tmp = path.with_file_name(format!(".{name}.tmp-{}", std::process::id()));
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        let text = serde_json::to_vec_pretty(&clean).map_err(std::io::Error::other)?;
        file.write_all(&text)?;
        file.sync_all()?;
        if let Err(err) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }
}

fn is_arabic_query(query: &str) -> bool {
    query
        .chars()
        .any(|ch| matches!(ch as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF))
}

/// Search the supported languages by code, English name or Arabic name
/// (case-insensitive; Arabic queries are folded with the shared rules). An
/// empty query lists every language in the standard order.
pub fn search_languages(query: &str) -> Vec<&'static Language> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return LANGUAGES.iter().collect();
    }
    let arabic = is_arabic_query(trimmed);
    let needle = if arabic {
        normalize_arabic(trimmed)
    } else {
        trimmed.to_lowercase()
    };
    let code_needle = trimmed.to_lowercase();
    LANGUAGES
        .iter()
        .filter(|lang| {
            if lang.code.eq_ignore_ascii_case(&code_needle)
                || lang.name_en.to_lowercase().contains(&needle)
            {
                return true;
            }
            let name_ar = normalize_arabic(lang.name_ar);
            name_ar.contains(&needle)
        })
        .collect()
}

/// Preview of the last translation with a one-step undo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TranslationPreview {
    input: Option<String>,
    result: Option<String>,
}

impl TranslationPreview {
    /// Remember a finished translation (digits converted, trimmed). Empty
    /// input or result clears the preview instead.
    pub fn set(&mut self, input: &str, result: &str) {
        let input = latin_digits(input.trim());
        let result = latin_digits(result.trim());
        if input.is_empty() || result.is_empty() {
            self.clear();
            return;
        }
        self.input = Some(input);
        self.result = Some(result);
    }

    /// Current preview text.
    pub fn result(&self) -> Option<&str> {
        self.result.as_deref()
    }

    /// Input that produced the current preview.
    pub fn input(&self) -> Option<&str> {
        self.input.as_deref()
    }

    /// True while a preview is shown.
    pub fn is_visible(&self) -> bool {
        self.result.is_some()
    }

    /// Take the (input, result) pair for an undo and clear the preview.
    pub fn take_undo(&mut self) -> Option<(String, String)> {
        let input = self.input.take()?;
        let result = self.result.take()?;
        Some((input, result))
    }

    /// Drop the preview.
    pub fn clear(&mut self) {
        self.input = None;
        self.result = None;
    }
}

/// Seconds since the Unix epoch (0 when the clock is before it).
pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
#[cfg(test)]
#[path = "translate_ext_tests.rs"]
mod tests;
