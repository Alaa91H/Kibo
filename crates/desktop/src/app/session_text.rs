//! GTK-free transient session text cleared together when private mode turns
//! on.

use std::time::{Duration, Instant};

use domain::translate_ext::{TranslationCache, TranslationPreview};

/// Text and derived text state tied to the current session. Call `clear` when
/// private mode turns on so no text-bearing field is missed; individual
/// pieces may also clear earlier for their own flows.
pub struct SessionText {
    translator_text: String,
    /// Last translations (LRU, memory only).
    translator_cache: TranslationCache,
    /// Last inserted translation as (input, result), for the undo button.
    translator_preview: TranslationPreview,
    /// When the preview was inserted; Undo only works for a short window.
    translator_preview_at: Option<Instant>,
    emoji_query_active: bool,
    emoji_query: String,
    /// Raw text of the newest clipboard item before digit conversion (kept in
    /// memory only, for the paste conversion and clipboard restore).
    clipboard_raw: Option<String>,
}

impl Default for SessionText {
    fn default() -> Self {
        Self {
            translator_text: String::new(),
            translator_cache: TranslationCache::with_default_capacity(),
            translator_preview: TranslationPreview::default(),
            translator_preview_at: None,
            emoji_query_active: false,
            emoji_query: String::new(),
            clipboard_raw: None,
        }
    }
}

impl SessionText {
    /// Longest text kept in the translator panel buffer.
    pub(crate) const MAX_INPUT_CHARS: usize = 1000;

    /// Drop all transient user text and derived caches.
    pub(crate) fn clear(&mut self) {
        self.clear_translator_input();
        self.translator_cache.clear();
        self.clear_translator_preview();
        self.clear_emoji_query();
        self.clipboard_raw = None;
    }

    pub(crate) fn translator_text(&self) -> &str {
        &self.translator_text
    }

    /// Append typed text to the panel buffer, capped at `MAX_INPUT_CHARS`
    /// chars. Arabic digits become Latin digits (ADR-0015).
    pub(crate) fn append_translator_text(&mut self, text: &str) {
        let text = domain::digits::latin_digits(text);
        let room = Self::MAX_INPUT_CHARS.saturating_sub(self.translator_text.chars().count());
        for ch in text.chars().take(room) {
            self.translator_text.push(ch);
        }
    }

    /// Remove the last character (a full Unicode scalar) from the buffer.
    pub(crate) fn backspace_translator_text(&mut self) {
        self.translator_text.pop();
    }

    pub(crate) fn clear_translator_input(&mut self) {
        self.translator_text.clear();
    }

    pub(crate) fn set_translator_input(&mut self, text: String) {
        self.translator_text = text;
    }

    pub(crate) fn cached_translation(
        &mut self,
        scope: &str,
        source: &str,
        target: &str,
        input: &str,
    ) -> Option<&str> {
        self.translator_cache.get(scope, source, target, input)
    }

    pub(crate) fn record_translator_cache(
        &mut self,
        scope: &str,
        source: &str,
        target: &str,
        input: &str,
        result: &str,
    ) {
        self.translator_cache
            .insert(scope, source, target, input, result);
    }

    pub(crate) fn translator_undo_expired(&self, window: Duration) -> bool {
        self.translator_preview.is_visible()
            && !self
                .translator_preview_at
                .is_some_and(|at| at.elapsed() <= window)
    }

    pub(crate) fn clear_translator_preview(&mut self) {
        self.translator_preview.clear();
        self.translator_preview_at = None;
    }

    pub(crate) fn record_translator_preview(&mut self, input: &str, result: &str) {
        self.translator_preview.set(input, result);
        self.translator_preview_at = Some(Instant::now());
    }

    pub(crate) fn take_translator_undo(&mut self) -> Option<(String, String)> {
        let undo = self.translator_preview.take_undo();
        if undo.is_some() {
            self.translator_preview_at = None;
        }
        undo
    }

    pub(crate) fn emoji_query_active(&self) -> bool {
        self.emoji_query_active
    }

    pub(crate) fn emoji_query(&self) -> &str {
        &self.emoji_query
    }

    pub(crate) fn start_emoji_query(&mut self) {
        self.emoji_query_active = true;
        self.emoji_query.clear();
    }

    pub(crate) fn clear_emoji_query(&mut self) {
        self.emoji_query_active = false;
        self.emoji_query.clear();
    }

    pub(crate) fn push_emoji_query(&mut self, text: &str) {
        self.emoji_query.push_str(text);
    }

    pub(crate) fn pop_emoji_query(&mut self) {
        self.emoji_query.pop();
    }

    pub(crate) fn clipboard_raw(&self) -> Option<String> {
        self.clipboard_raw.clone()
    }

    pub(crate) fn set_clipboard_raw(&mut self, text: Option<String>) {
        self.clipboard_raw = text;
    }
}

#[cfg(test)]
mod tests;
