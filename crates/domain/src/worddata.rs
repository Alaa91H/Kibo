//! Word-list data files for the suggestion bar (ADR-0018).
//!
//! The built-in lists live in `data/en_words.txt` and `data/ar_words.txt`:
//! one word per line, sorted and unique, with `#` comments allowed. At run
//! time Kibo reads them from the first place that has a valid regular file
//! of at most [`MAX_FILE_BYTES`] with at least one valid word:
//!
//! 1. `$KIBO_DATA_DIR` when set and not empty;
//! 2. a `data` directory next to the executable (`<prefix>/bin/kibo` →
//!    `<prefix>/bin/data`);
//! 3. `<prefix>/share/kibo/data` relative to the executable directory
//!    (`<prefix>/bin` → `<prefix>/share/kibo/data`).
//!
//! When no file is valid, the copy built into the binary from the same
//! `data/` files is used. No network access, no telemetry.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::suggest::{MAX_WORD_CHARS, MIN_PREFIX_CHARS};
use crate::translate::is_arabic_letter;

/// English word list compiled into the binary as fallback.
pub(crate) const EN_EMBEDDED: &str = include_str!("../../../data/en_words.txt");
/// Arabic word list compiled into the binary as fallback.
pub(crate) const AR_EMBEDDED: &str = include_str!("../../../data/ar_words.txt");
/// File name of the English list in a data directory.
pub(crate) const EN_FILE: &str = "en_words.txt";
/// File name of the Arabic list in a data directory.
pub(crate) const AR_FILE: &str = "ar_words.txt";
/// Largest data file read from disk; larger files are skipped.
pub(crate) const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// Largest number of words kept from one data file.
pub(crate) const MAX_FILE_WORDS: usize = 5000;

/// Parse a word-list file: one word per line, blank lines and lines that
/// start with `#` are ignored. A line is kept only when it is all Arabic
/// letters or all ASCII Latin letters and its length is between
/// [`MIN_PREFIX_CHARS`] and [`MAX_WORD_CHARS`] characters; Latin is
/// lowercased. The result is sorted and unique.
pub(crate) fn parse_words(text: &str) -> Vec<String> {
    let mut words: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(normalize_entry)
        .collect();
    words.sort();
    words.dedup();
    words
}

fn normalize_entry(line: &str) -> Option<String> {
    let len = line.chars().count();
    if !(MIN_PREFIX_CHARS..=MAX_WORD_CHARS).contains(&len) {
        return None;
    }
    if line.chars().all(is_arabic_letter) {
        return Some(line.to_string());
    }
    if line.chars().all(|ch| ch.is_ascii_alphabetic()) {
        return Some(line.to_ascii_lowercase());
    }
    None
}

/// Build the search directories from an optional `$KIBO_DATA_DIR` value and
/// the optional executable path.
fn candidate_dirs_from(env_dir: Option<&OsStr>, exe: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let env_dir = env_dir.filter(|dir| !dir.is_empty());
    dirs.extend(env_dir.map(PathBuf::from));
    if let Some(bin) = exe.and_then(Path::parent) {
        dirs.push(bin.join("data"));
        dirs.extend(
            bin.parent()
                .map(|prefix| prefix.join("share").join("kibo").join("data")),
        );
    }
    dirs
}

/// Directories searched for data files, in order.
pub(crate) fn candidate_dirs() -> Vec<PathBuf> {
    let env_dir = env::var_os("KIBO_DATA_DIR");
    let exe = env::current_exe().ok();
    candidate_dirs_from(env_dir.as_deref(), exe.as_deref())
}

/// Load `file` from the first candidate directory that has a valid file,
/// else parse `embedded`.
pub(crate) fn load_words(file: &str, embedded: &str) -> Vec<String> {
    load_words_from(&candidate_dirs(), file, embedded)
}

fn load_words_from(dirs: &[PathBuf], file: &str, embedded: &str) -> Vec<String> {
    for dir in dirs {
        let path = dir.join(file);
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let words = parse_words(&text);
        if !words.is_empty() && words.len() <= MAX_FILE_WORDS {
            return words;
        }
    }
    parse_words(embedded)
}

/// Built-in English words, loaded from the data file when present and cached
/// for the lifetime of the process so typing never re-reads or re-parses it.
pub(crate) fn english_words() -> &'static [String] {
    static WORDS: OnceLock<Vec<String>> = OnceLock::new();
    WORDS.get_or_init(|| load_words(EN_FILE, EN_EMBEDDED))
}

/// Built-in Arabic words, loaded from the data file when present and cached
/// for the lifetime of the process so typing never re-reads or re-parses it.
pub(crate) fn arabic_words() -> &'static [String] {
    static WORDS: OnceLock<Vec<String>> = OnceLock::new();
    WORDS.get_or_init(|| load_words(AR_FILE, AR_EMBEDDED))
}

#[cfg(test)]
mod tests;
