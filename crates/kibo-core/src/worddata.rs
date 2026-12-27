//! Word-list data files for the suggestion bar (ADR-0018).
//!
//! The built-in lists live in `data/en_words.txt` and `data/ar_words.txt`:
//! one word per line, sorted and unique, with `#` comments allowed. At run
//! time Kibo reads them from the first place that has a valid file:
//!
//! 1. `$KIBO_DATA_DIR` when set and not empty;
//! 2. a `data` directory next to the executable (`<prefix>/bin/kibo` →
//!    `<prefix>/bin/data`);
//! 3. `<prefix>/share/kibo/data` relative to the executable directory
//!    (`<prefix>/bin` → `<prefix>/share/kibo/data`).
//!
//! When no file is found, or the file has no valid words, the copy built
//! into the binary from the same `data/` files is used. No network access,
//! no telemetry.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::translate::is_arabic_letter;

/// English word list compiled into the binary as fallback.
pub const EN_EMBEDDED: &str = include_str!("../../../data/en_words.txt");
/// Arabic word list compiled into the binary as fallback.
pub const AR_EMBEDDED: &str = include_str!("../../../data/ar_words.txt");
/// File name of the English list in a data directory.
pub const EN_FILE: &str = "en_words.txt";
/// File name of the Arabic list in a data directory.
pub const AR_FILE: &str = "ar_words.txt";

/// Parse a word-list file: one word per line, blank lines and lines that
/// start with `#` are ignored. A line is kept only when it is all Arabic
/// letters or all ASCII Latin letters; Latin is lowercased. The result is
/// sorted and unique.
pub fn parse_words(text: &str) -> Vec<String> {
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
    if line.chars().all(is_arabic_letter) {
        return Some(line.to_string());
    }
    if line.chars().all(|ch| ch.is_ascii_alphabetic()) {
        return Some(line.to_ascii_lowercase());
    }
    None
}

/// Directories searched for data files, in order.
pub fn candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let env_dir = env::var_os("KIBO_DATA_DIR").filter(|dir| !dir.is_empty());
    dirs.extend(env_dir.map(PathBuf::from));
    let bin = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    if let Some(bin) = bin {
        dirs.push(bin.join("data"));
        dirs.extend(
            bin.parent()
                .map(|prefix| prefix.join("share").join("kibo").join("data")),
        );
    }
    dirs
}

/// Load `file` from the first candidate directory that has a non-empty valid
/// list, else parse `embedded`.
pub fn load_words(file: &str, embedded: &str) -> Vec<String> {
    load_words_from(&candidate_dirs(), file, embedded)
}

fn load_words_from(dirs: &[PathBuf], file: &str, embedded: &str) -> Vec<String> {
    for dir in dirs {
        if let Ok(text) = fs::read_to_string(dir.join(file)) {
            let words = parse_words(&text);
            if !words.is_empty() {
                return words;
            }
        }
    }
    parse_words(embedded)
}

/// Built-in English words, loaded from the data file when present.
pub fn english_words() -> Vec<String> {
    load_words(EN_FILE, EN_EMBEDDED)
}

/// Built-in Arabic words, loaded from the data file when present.
pub fn arabic_words() -> Vec<String> {
    load_words(AR_FILE, AR_EMBEDDED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = env::temp_dir().join(format!(
            "kibo-worddata-{tag}-{}-{nanos}",
            std::process::id()
        ));
        assert!(fs::create_dir_all(&dir).is_ok(), "create temp dir");
        dir
    }

    #[test]
    fn embedded_lists_are_valid_and_sorted() {
        for (name, text, min) in [("en", EN_EMBEDDED, 305), ("ar", AR_EMBEDDED, 280)] {
            let words = parse_words(text);
            assert!(words.len() >= min, "{name}: only {} words", words.len());
            for pair in words.windows(2) {
                assert!(pair[0] < pair[1], "{name}: not sorted/unique at {pair:?}");
            }
        }
        assert_eq!(english_words(), parse_words(EN_EMBEDDED));
        assert_eq!(arabic_words(), parse_words(AR_EMBEDDED));
    }

    #[test]
    fn parse_words_skips_comments_blank_and_invalid_lines() {
        let words = parse_words(
            "# comment\n\nHello\nworld\r\n123\n!!!\nمرحبا\nHello world\nكلمة English\nzebra\n",
        );
        assert_eq!(words, vec!["hello", "world", "zebra", "مرحبا"]);
    }

    #[test]
    fn data_file_overrides_embedded_with_fallback() {
        let dir = temp_dir("override");
        assert!(fs::write(dir.join(EN_FILE), "# custom\n\nZeta\nalpha\nalpha\n").is_ok());
        assert!(fs::write(dir.join(AR_FILE), "123\n!!!\n").is_ok());
        let dirs = vec![dir.clone()];
        assert_eq!(
            load_words_from(&dirs, EN_FILE, EN_EMBEDDED),
            vec!["alpha", "zeta"]
        );
        // An empty or invalid file falls back to the embedded list.
        assert_eq!(
            load_words_from(&dirs, AR_FILE, AR_EMBEDDED),
            parse_words(AR_EMBEDDED)
        );
        // A missing file falls back too.
        assert_eq!(
            load_words_from(&dirs, "missing.txt", EN_EMBEDDED),
            parse_words(EN_EMBEDDED)
        );
        // The first directory with a valid file wins.
        let first = temp_dir("first");
        assert!(fs::write(first.join(EN_FILE), "first\n").is_ok());
        let second = temp_dir("second");
        assert!(fs::write(second.join(EN_FILE), "second\n").is_ok());
        assert_eq!(
            load_words_from(&[first.clone(), second.clone()], EN_FILE, EN_EMBEDDED),
            vec!["first"]
        );
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&first);
        let _ = fs::remove_dir_all(&second);
    }
}
