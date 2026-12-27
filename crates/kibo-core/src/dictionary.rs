//! Local personal dictionary for the word-suggestion bar (WA-08).
//!
//! Words are stored one per line in `$XDG_DATA_HOME/kibo/dictionary.txt`.
//! Only explicit user actions change the file (`kibo dictionary ...`).
//! Input is validated before saving: only ASCII Latin or Arabic letters are
//! accepted, Latin words are stored lowercase and Arabic diacritics and
//! tatweel are removed so completion matching stays consistent with the word
//! tracker.

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};

use crate::suggest::{MAX_WORD_CHARS, is_arabic_mark};
use crate::translate::is_arabic_letter;

/// Shortest word accepted by the personal dictionary.
pub const MIN_WORD_CHARS: usize = 2;
/// Upper limit on stored words.
pub const MAX_WORDS: usize = 5000;

/// Normalize and validate one dictionary word: trim, drop Arabic diacritics
/// and tatweel, lowercase ASCII Latin letters. Only ASCII Latin (`a-z`, `A-Z`)
/// or Arabic letters are accepted so every accepted word can be matched by
/// the suggestion prefix rules.
pub fn normalize_word(input: &str) -> Result<String> {
    // Digits are converted first (ADR-0015) and then rejected like any other
    // non-letter, so no Arabic digit can enter the personal dictionary.
    let converted = crate::digits::latin_digits(input);
    let trimmed = converted.trim();
    if trimmed.is_empty() {
        bail!("word is empty");
    }
    let mut out = String::new();
    let mut has_latin = false;
    let mut has_arabic = false;
    for ch in trimmed.chars() {
        if is_arabic_mark(ch) {
            continue;
        }
        if ch.is_ascii_alphabetic() {
            has_latin = true;
            out.push(ch.to_ascii_lowercase());
        } else if is_arabic_letter(ch) && ch.is_alphabetic() {
            has_arabic = true;
            out.push(ch);
        } else {
            bail!("word '{trimmed}' contains unsupported character '{ch}'");
        }
    }
    // Suggestions and the profanity filter treat a word as one script, so a
    // word that mixes Latin and Arabic letters is refused.
    if has_latin && has_arabic {
        bail!("word '{trimmed}' mixes Arabic and Latin letters");
    }
    let count = out.chars().count();
    if count < MIN_WORD_CHARS {
        bail!("word '{trimmed}' is too short (minimum {MIN_WORD_CHARS} characters)");
    }
    if count > MAX_WORD_CHARS {
        bail!("word '{trimmed}' is too long (maximum {MAX_WORD_CHARS} characters)");
    }
    Ok(out)
}

/// `$XDG_DATA_HOME/kibo/dictionary.txt`, falling back to
/// `$HOME/.local/share/kibo/dictionary.txt`.
pub fn dictionary_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".local").join("share"))
        })?;
    Some(base.join("kibo").join("dictionary.txt"))
}

/// Sorted, unique list of normalized personal words.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Dictionary {
    words: Vec<String>,
}

impl Dictionary {
    /// Parse a dictionary file: one word per line, blank lines and lines
    /// starting with `#` are ignored. Any invalid line rejects the whole file.
    pub fn from_text(text: &str) -> Result<Self> {
        let mut set = BTreeSet::new();
        for (index, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let word = normalize_word(trimmed).with_context(|| format!("line {}", index + 1))?;
            set.insert(word);
            if set.len() > MAX_WORDS {
                bail!("dictionary is limited to {MAX_WORDS} words");
            }
        }
        Ok(Self {
            words: set.into_iter().collect(),
        })
    }

    /// Words already stored before the profanity filter existed are kept
    /// (suggestions hide them); `remove` can delete any stored word.
    /// Load from disk; a missing file is an empty dictionary.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_text(&text).with_context(|| format!("parse {}", path.display())),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err).with_context(|| format!("read {}", path.display())),
        }
    }

    /// Save atomically (temporary file then rename). On Unix the file is
    /// created with owner-only permissions (0600).
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create dictionary directory {}", parent.display()))?;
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

    /// Serialized form: sorted words, one per line (empty when no words).
    pub fn to_text(&self) -> String {
        if self.words.is_empty() {
            String::new()
        } else {
            let mut text = self.words.join("\n");
            text.push('\n');
            text
        }
    }

    pub fn words(&self) -> &[String] {
        &self.words
    }

    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    fn ensure_allowed(word: &str) -> Result<()> {
        if crate::profanity::is_blocked(word) {
            bail!("word '{word}' is not allowed by the profanity filter");
        }
        Ok(())
    }

    /// Add one word. Returns the normalized word and whether it was new.
    /// Words on the profanity filter list are refused.
    pub fn add(&mut self, input: &str) -> Result<(String, bool)> {
        let word = normalize_word(input)?;
        Self::ensure_allowed(&word)?;
        match self.words.binary_search(&word) {
            Ok(_) => Ok((word, false)),
            Err(index) => {
                if self.words.len() >= MAX_WORDS {
                    bail!("dictionary is limited to {MAX_WORDS} words");
                }
                self.words.insert(index, word.clone());
                Ok((word, true))
            }
        }
    }

    /// Remove one word. Returns the normalized word and whether it existed.
    pub fn remove(&mut self, input: &str) -> Result<(String, bool)> {
        let word = normalize_word(input)?;
        match self.words.binary_search(&word) {
            Ok(index) => {
                self.words.remove(index);
                Ok((word, true))
            }
            Err(_) => Ok((word, false)),
        }
    }

    /// Merge words from `text`. All lines are validated and the word limit is
    /// checked before `self` changes; returns the number of new words.
    pub fn import(&mut self, text: &str) -> Result<usize> {
        let incoming = Self::from_text(text)?;
        for word in &incoming.words {
            Self::ensure_allowed(word)?;
        }
        let mut merged: BTreeSet<String> = self.words.iter().cloned().collect();
        let before = merged.len();
        for word in incoming.words {
            merged.insert(word);
        }
        if merged.len() > MAX_WORDS {
            bail!("dictionary is limited to {MAX_WORDS} words");
        }
        let added = merged.len() - before;
        self.words = merged.into_iter().collect();
        Ok(added)
    }

    /// Remove all words; returns how many were removed.
    pub fn clear(&mut self) -> usize {
        let count = self.words.len();
        self.words.clear();
        count
    }
}

/// Remove one word from the dictionary file at `path`; returns true when it
/// existed and the file was saved.
pub fn forget_from(path: &Path, input: &str) -> Result<bool> {
    let mut dict = Dictionary::load(path)?;
    let (_, removed) = dict.remove(input)?;
    if removed {
        dict.save(path)?;
    }
    Ok(removed)
}

/// Forget one word in the default personal dictionary; returns true when it
/// was removed and saved.
pub fn forget_word(input: &str) -> bool {
    dictionary_path()
        .and_then(|path| forget_from(&path, input).ok())
        .unwrap_or(false)
}

/// Load the personal dictionary words for suggestions; a missing or unreadable
/// file yields no words.
pub fn load_words() -> Vec<String> {
    let Some(path) = dictionary_path() else {
        return Vec::new();
    };
    Dictionary::load(&path)
        .map(|dict| dict.words)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_accepts_only_matchable_letters() {
        assert_eq!(normalize_word("  Kibology ").unwrap(), "kibology");
        assert_eq!(normalize_word("مَرحبا").unwrap(), "مرحبا");
        assert_eq!(normalize_word("مــرحبا").unwrap(), "مرحبا");
        assert!(normalize_word("k").is_err());
        assert!(normalize_word("two words").is_err());
        assert!(normalize_word("😀").is_err());
        assert!(normalize_word("Привет").is_err());
        assert!(normalize_word("").is_err());
        // Words the suggestion matcher could never reach are rejected:
        // accented Latin, digits, apostrophe and hyphen.
        assert!(normalize_word("über").is_err());
        assert!(normalize_word("café").is_err());
        assert!(normalize_word("O'Brien").is_err());
        assert!(normalize_word("covid19").is_err());
        assert!(normalize_word("well-known").is_err());
    }

    #[test]
    fn filtered_words_are_refused_on_add_and_import() {
        let mut dict = Dictionary::default();
        assert!(dict.add("fuck").is_err());
        assert!(dict.add("Fucking").is_err());
        assert!(dict.add("شرموطة").is_err());
        assert!(dict.add("fuckش").is_err());
        assert!(dict.add("شرموطa").is_err());
        assert!(normalize_word("abcشر").is_err());
        assert!(dict.is_empty());
        assert!(dict.add("hello").is_ok());
        assert!(dict.import("fine\nfucking\n").is_err());
        assert_eq!(dict.words(), ["hello"]);
    }

    #[test]
    fn add_remove_and_clear() {
        let mut dict = Dictionary::default();
        assert_eq!(dict.add("Kibology").unwrap(), ("kibology".into(), true));
        assert_eq!(dict.add("kibology").unwrap(), ("kibology".into(), false));
        assert_eq!(dict.add("مرحبا").unwrap(), ("مرحبا".into(), true));
        assert_eq!(dict.words(), ["kibology", "مرحبا"]);
        assert_eq!(dict.remove("KIBOLOGY").unwrap(), ("kibology".into(), true));
        assert_eq!(dict.remove("missing").unwrap(), ("missing".into(), false));
        assert_eq!(dict.clear(), 1);
        assert!(dict.is_empty());
    }

    #[test]
    fn text_roundtrip_and_import_validation() {
        let dict = Dictionary::from_text("# comment\nKibology\n\nمرحبا\nkibology\n").unwrap();
        assert_eq!(dict.words(), ["kibology", "مرحبا"]);
        assert_eq!(dict.to_text(), "kibology\nمرحبا\n");
        let reparsed = Dictionary::from_text(&dict.to_text()).unwrap();
        assert_eq!(reparsed, dict);
        assert!(Dictionary::from_text("okword\nbad word\n").is_err());

        let mut target = Dictionary::default();
        target.add("alpha").unwrap();
        let added = target.import("beta\nalpha\ngamma\n").unwrap();
        assert_eq!(added, 2);
        assert_eq!(target.words(), ["alpha", "beta", "gamma"]);
        // A bad import changes nothing.
        assert!(target.import("delta\nno good\n").is_err());
        assert_eq!(target.words(), ["alpha", "beta", "gamma"]);
    }

    #[test]
    fn normalize_word_converts_then_rejects_arabic_digits() {
        // Fixed digits rule (ADR-0015): the input passes through latin_digits
        // first, then the digit is rejected like any other non-letter.
        let err = normalize_word("مر١").expect_err("Arabic digit is not a letter");
        assert!(err.to_string().contains("'1'"), "{err}");
        assert!(normalize_word("٤٥٦").is_err());
        assert_eq!(normalize_word("مرحبا").expect("letters only"), "مرحبا");
    }

    #[test]
    fn save_and_load_roundtrip_and_missing_file() {
        let dir = std::env::temp_dir().join(format!("kibo-dict-test-{}", std::process::id()));
        let path = dir.join("dictionary.txt");
        let _ = std::fs::remove_file(&path);
        assert_eq!(Dictionary::load(&path).unwrap().len(), 0);
        let mut dict = Dictionary::default();
        dict.add("Kibology").unwrap();
        dict.add("مرحبا").unwrap();
        dict.save(&path).unwrap();
        let loaded = Dictionary::load(&path).unwrap();
        assert_eq!(loaded, dict);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        assert!(!forget_from(&path, "missing").unwrap());
        assert!(forget_from(&path, "KIBOLOGY").unwrap());
        let after = Dictionary::load(&path).unwrap();
        assert_eq!(after.words(), ["مرحبا"]);
        assert!(forget_from(&path, "مرحبا").unwrap());
        assert!(Dictionary::load(&path).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
