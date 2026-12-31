//! Current-word buffer with host-supplied time.

use domain::suggest::{
    MAX_WORD_CHARS, WORD_TIMEOUT, completion_suffix, is_arabic_mark, is_word_char, suggestions_for,
    suggestions_ranked, suggestions_with,
};
use domain::usage::Usage;

fn timeout_ms() -> u64 {
    WORD_TIMEOUT.as_millis() as u64
}

/// Current-word buffer rebuilt from committed text only. Arabic diacritics
/// remain in the raw text so callers can count and remove a styled letter unit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WordBuffer {
    word: String,
    raw: String,
    last_input_ms: Option<u64>,
    stale: bool,
}

impl WordBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn word(&self) -> &str {
        &self.word
    }

    pub fn stale(&self) -> bool {
        self.stale
    }

    pub fn raw(&self) -> &str {
        &self.raw
    }

    pub fn raw_len(&self) -> usize {
        self.raw.chars().count()
    }

    pub fn on_text(&mut self, text: &str, now_ms: u64) {
        for ch in text.chars() {
            if is_arabic_mark(ch) {
                if !self.raw.is_empty() {
                    self.raw.push(ch);
                }
                continue;
            }
            if !is_word_char(ch) {
                self.on_break();
                continue;
            }
            if self.stale {
                continue;
            }
            if self.word.chars().count() >= MAX_WORD_CHARS {
                self.on_break();
            }
            self.raw.push(ch);
            self.word.push(ch);
        }
        self.touch(now_ms);
    }

    fn touch(&mut self, now_ms: u64) {
        self.last_input_ms = if self.word.is_empty() {
            None
        } else {
            Some(now_ms)
        };
    }

    /// Drop a word after the host-reported timeout. Returns true when dropped.
    pub fn expire(&mut self, now_ms: u64) -> bool {
        if self.word.is_empty() {
            return false;
        }
        let Some(last) = self.last_input_ms else {
            return false;
        };
        if now_ms.saturating_sub(last) >= timeout_ms() {
            self.word.clear();
            self.raw.clear();
            self.last_input_ms = None;
            self.stale = true;
            true
        } else {
            false
        }
    }

    pub fn on_backspace(&mut self, now_ms: u64) {
        match self.raw.pop() {
            Some(ch) if is_arabic_mark(ch) => {}
            Some(_) => {
                self.word.pop();
            }
            None => {}
        }
        self.touch(now_ms);
    }

    pub fn on_break(&mut self) {
        self.word.clear();
        self.raw.clear();
        self.last_input_ms = None;
        self.stale = false;
    }

    pub fn accept_suggestion(&mut self, suggestion: &str, now_ms: u64) -> String {
        if self.stale {
            return String::new();
        }
        let rest = completion_suffix(&self.word, suggestion);
        self.word.push_str(&rest);
        self.raw.push_str(&rest);
        self.touch(now_ms);
        rest
    }

    pub fn replace_with(&mut self, suggestion: &str, now_ms: u64) {
        if self.stale {
            return;
        }
        self.word = suggestion.to_string();
        self.raw = suggestion.to_string();
        self.touch(now_ms);
    }

    pub fn suggestions(&self, max: usize) -> Vec<String> {
        if self.stale {
            return Vec::new();
        }
        suggestions_for(&self.word, max)
    }

    pub fn suggestions_with(&self, max: usize, extra: &[String]) -> Vec<String> {
        if self.stale {
            return Vec::new();
        }
        suggestions_with(&self.word, max, extra)
    }

    pub fn suggestions_ranked(&self, max: usize, extra: &[String], usage: &Usage) -> Vec<String> {
        if self.stale {
            return Vec::new();
        }
        suggestions_ranked(&self.word, max, extra, usage)
    }
}
