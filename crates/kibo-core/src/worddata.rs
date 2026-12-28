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
    }

    #[test]
    fn parse_words_skips_comments_blank_and_invalid_lines() {
        let words = parse_words(
            "# comment\n\nHello\nworld\r\n123\n!!!\nمرحبا\nHello world\nكلمة English\nzebra\nx\n",
        );
        // One-letter `x` is shorter than the minimum word length.
        assert_eq!(words, vec!["hello", "world", "zebra", "مرحبا"]);
    }

    #[test]
    fn parse_words_enforces_word_length_limits() {
        let long = "a".repeat(MAX_WORD_CHARS + 1);
        let text = format!("ok\n{long}\n");
        assert_eq!(parse_words(&text), vec!["ok"]);
        let max = "b".repeat(MAX_WORD_CHARS);
        assert_eq!(parse_words(&max), vec![max]);
        let arabic_long = "م".repeat(MAX_WORD_CHARS + 1);
        assert!(parse_words(&arabic_long).is_empty());
    }

    #[test]
    fn candidate_dirs_follow_the_documented_order() {
        let exe = Path::new("/opt/kibo/bin/kibo");
        let dirs = candidate_dirs_from(Some(OsStr::new("/custom/data")), Some(exe));
        assert_eq!(
            dirs,
            vec![
                PathBuf::from("/custom/data"),
                PathBuf::from("/opt/kibo/bin/data"),
                PathBuf::from("/opt/kibo/share/kibo/data"),
            ]
        );
        // An empty variable or missing executable adds nothing for that part.
        let dirs = candidate_dirs_from(Some(OsStr::new("")), None);
        assert!(dirs.is_empty());
        let dirs = candidate_dirs_from(None, Some(Path::new("kibo")));
        assert_eq!(dirs, vec![PathBuf::from("data")]);
        let dirs = candidate_dirs_from(None, Some(exe));
        assert_eq!(
            dirs,
            vec![
                PathBuf::from("/opt/kibo/bin/data"),
                PathBuf::from("/opt/kibo/share/kibo/data"),
            ]
        );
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
            load_words_from(&dirs, AR_FILE, EN_EMBEDDED),
            parse_words(EN_EMBEDDED)
        );
        // A missing file falls back too.
        assert_eq!(
            load_words_from(&dirs, "missing.txt", EN_EMBEDDED),
            parse_words(EN_EMBEDDED)
        );
        // A directory with the data file name is skipped.
        let sub = dir.join("as_dir");
        assert!(fs::create_dir_all(sub.join(EN_FILE)).is_ok());
        assert_eq!(
            load_words_from(std::slice::from_ref(&sub), EN_FILE, EN_EMBEDDED),
            parse_words(EN_EMBEDDED)
        );
        // A file larger than the size cap is skipped.
        let big = temp_dir("big");
        let oversized = vec![b'a'; MAX_FILE_BYTES as usize + 1];
        assert!(fs::write(big.join(EN_FILE), &oversized).is_ok());
        assert_eq!(
            load_words_from(std::slice::from_ref(&big), EN_FILE, EN_EMBEDDED),
            parse_words(EN_EMBEDDED)
        );
        // More words than the count cap is skipped.
        let many = temp_dir("many");
        let mut text = String::new();
        for i in 0..=MAX_FILE_WORDS {
            text.push_str(&format!("w{i:05}\n"));
        }
        assert!(fs::write(many.join(EN_FILE), text).is_ok());
        assert_eq!(
            load_words_from(std::slice::from_ref(&many), EN_FILE, EN_EMBEDDED),
            parse_words(EN_EMBEDDED)
        );
        // The first directory with a valid file wins.
        let first = temp_dir("first");
        assert!(fs::write(first.join(EN_FILE), "First\n").is_ok());
        let second = temp_dir("second");
        assert!(fs::write(second.join(EN_FILE), "Second\n").is_ok());
        assert_eq!(
            load_words_from(&[first.clone(), second.clone()], EN_FILE, EN_EMBEDDED),
            vec!["first"]
        );
        for path in [dir, sub, big, many, first, second] {
            let _ = fs::remove_dir_all(path);
        }
    }
}
