//! Extracted keyboard session state machine.

use domain::usage::Usage;

use crate::buffer::WordBuffer;
use crate::modifiers::{Modifier, ModifierState, Modifiers, ShiftToggle};
use crate::page::Page;
use crate::policy::{PrivacyAction, PrivacyPolicy};
use crate::suggestions::{Suggestion, SuggestionState};
use crate::types::{Capabilities, InputContext, Revision, Sensitivity, SessionId, SuggestionId};
use crate::undo::{UndoRecord, UndoState};

/// Synchronous session state. Direct methods serve the GTK host; [`Engine`]
/// exposes the event-to-output contract used by tests and future views.
#[derive(Debug, Clone)]
pub struct Session {
    session_id: SessionId,
    active: bool,
    page: Page,
    modifiers: ModifierState,
    buffer: WordBuffer,
    last_word: String,
    prev_word: String,
    suggestions: SuggestionState,
    undo: UndoState,
    context: InputContext,
    capabilities: Capabilities,
    privacy: PrivacyPolicy,
    private_mode: bool,
    action_seq: u64,
    request_seq: u64,
    last_event_ms: u64,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Self {
        let context = InputContext::default();
        Self {
            session_id: SessionId(0),
            active: false,
            page: Page::Letters,
            modifiers: ModifierState::new(),
            buffer: WordBuffer::new(),
            last_word: String::new(),
            prev_word: String::new(),
            suggestions: SuggestionState::new(),
            undo: UndoState::new(),
            privacy: PrivacyPolicy::for_context(&context),
            context,
            capabilities: Capabilities::default(),
            private_mode: false,
            action_seq: 0,
            request_seq: 0,
            last_event_ms: 0,
        }
    }

    pub fn session_id(&self) -> SessionId {
        self.session_id
    }

    pub fn page(&self) -> Page {
        self.page
    }

    /// Change page. Ends the tracked word and clears undo and suggestions.
    pub fn set_page(&mut self, page: Page) -> bool {
        if self.page == page {
            return false;
        }
        self.page = page;
        self.clear_extracted_session();
        if page != Page::Letters {
            self.modifiers.clear_shift_latch();
        }
        true
    }

    pub fn shift_active(&self) -> bool {
        self.modifiers.shift_active()
    }

    pub fn shift_latched(&self) -> bool {
        self.modifiers.shift_latched()
    }

    pub fn shift_locked(&self) -> bool {
        self.modifiers.shift_locked()
    }

    pub fn modifier_state(&self, modifier: Modifier) -> u8 {
        self.modifiers.modifier_state(modifier)
    }

    pub fn toggle_modifier(&mut self, modifier: Modifier) -> u8 {
        self.modifiers.toggle_modifier(modifier)
    }

    pub fn toggle_shift(&mut self, now_ms: u64) -> ShiftToggle {
        self.modifiers.toggle_shift(now_ms)
    }

    pub fn clear_oneshot_modifiers(&mut self) {
        self.modifiers.clear_oneshot();
    }

    pub fn clear_modifiers(&mut self) {
        self.modifiers.clear_all();
    }

    pub fn clear_shift_latch(&mut self) {
        self.modifiers.clear_shift_latch();
    }

    pub fn active_modifiers(&self) -> Modifiers {
        self.modifiers.active()
    }

    pub fn word(&self) -> &str {
        self.buffer.word()
    }

    pub fn raw(&self) -> &str {
        self.buffer.raw()
    }

    pub fn raw_len(&self) -> usize {
        self.buffer.raw_len()
    }

    pub fn stale(&self) -> bool {
        self.buffer.stale()
    }

    pub fn break_word(&mut self) {
        self.buffer.on_break();
        self.clear_word_context();
        self.undo.clear();
    }

    /// Clear the tracked word, next-word context, suggestions and undo.
    fn clear_extracted_session(&mut self) {
        self.buffer.on_break();
        self.clear_word_context();
        self.undo.clear();
        self.suggestions.clear();
    }

    /// End the tracked word buffer without clearing the pending undo or the
    /// next-word context.
    pub fn end_word(&mut self) {
        self.buffer.on_break();
    }

    /// Last completed word used for next-word predictions.
    pub fn last_word(&self) -> &str {
        &self.last_word
    }

    /// Word before [`last_word`](Self::last_word), for trigram predictions.
    pub fn prev_word(&self) -> &str {
        &self.prev_word
    }

    /// Remember a completed word for next-word predictions.
    pub fn remember_completed_word(&mut self, word: &str) {
        let trimmed = word.trim();
        if trimmed.is_empty() {
            return;
        }
        self.prev_word = std::mem::take(&mut self.last_word);
        self.last_word = trimmed.to_lowercase();
    }

    /// Remember an accepted suggestion, moving the old last word to `prev_word`.
    pub fn remember_accepted_word(&mut self, completed: &str) {
        let completed = completed.trim().to_lowercase();
        self.prev_word = std::mem::take(&mut self.last_word);
        if !completed.is_empty() {
            self.last_word = completed;
        }
    }

    /// Update the next-word context after an autocorrect undo.
    pub fn replace_last_word(&mut self, from: &str, to: &str) {
        if self.last_word == from.to_lowercase() {
            self.last_word = to.to_lowercase();
        }
    }

    /// Forget the last two completed words.
    pub fn clear_word_context(&mut self) {
        self.last_word.clear();
        self.prev_word.clear();
    }

    pub fn on_text(&mut self, text: &str, now_ms: u64) {
        self.buffer.on_text(text, now_ms);
    }

    pub fn expire(&mut self, now_ms: u64) -> bool {
        self.buffer.expire(now_ms)
    }

    pub fn on_backspace(&mut self, now_ms: u64) {
        self.buffer.on_backspace(now_ms);
    }

    pub fn replace_with(&mut self, suggestion: &str, now_ms: u64) {
        self.buffer.replace_with(suggestion, now_ms);
    }

    pub fn accept_buffer_suggestion(&mut self, suggestion: &str, now_ms: u64) -> String {
        self.buffer.accept_suggestion(suggestion, now_ms)
    }

    pub fn suggestions_ranked(&self, max: usize, extra: &[String], usage: &Usage) -> Vec<String> {
        self.buffer.suggestions_ranked(max, extra, usage)
    }

    pub fn suggestions(&self) -> &[Suggestion] {
        self.suggestions.items()
    }

    pub fn suggestions_revision(&self) -> Revision {
        self.suggestions.revision()
    }

    pub fn selected_suggestion(&self) -> Option<SuggestionId> {
        self.suggestions.selected()
    }

    /// Replace the suggestion list and bump its revision.
    pub fn replace_suggestions(&mut self, labels: Vec<String>) -> Revision {
        self.suggestions.replace(labels)
    }

    pub fn select_suggestion(&mut self, id: SuggestionId, revision: Revision) -> bool {
        self.suggestions.select(id, revision)
    }

    pub fn select_suggestion_index(&mut self, index: usize) -> Option<SuggestionId> {
        self.suggestions.select_index(index)
    }

    pub fn set_undo(&mut self, corrected: &str, original: &str, created_ms: u64) {
        self.undo.set(corrected, original, created_ms);
    }

    pub fn take_undo(&mut self, now_ms: u64) -> Option<UndoRecord> {
        self.undo.take(now_ms)
    }

    pub fn clear_undo(&mut self) {
        self.undo.clear();
    }

    pub fn undo_available(&self) -> bool {
        self.undo.peek().is_some()
    }

    pub fn privacy(&self) -> &PrivacyPolicy {
        &self.privacy
    }

    pub fn allows(&self, action: PrivacyAction) -> bool {
        self.privacy.allows(action)
    }

    pub fn context(&self) -> &InputContext {
        &self.context
    }

    pub fn capabilities(&self) -> &Capabilities {
        &self.capabilities
    }

    /// True while the user has turned on one-touch private mode.
    pub fn private_mode(&self) -> bool {
        self.private_mode
    }

    /// Turn private mode on or off. Turning it on applies the `Sensitive`
    /// policy to every action and clears the tracked word, next-word context,
    /// suggestions and undo. Returns true when the mode changed.
    pub fn set_private_mode(&mut self, on: bool) -> bool {
        if self.private_mode == on {
            return false;
        }
        self.private_mode = on;
        self.recompute_privacy();
        if on {
            self.clear_extracted_session();
            self.clear_oneshot_modifiers();
        }
        true
    }

    /// One-touch private mode toggle. Returns the new state.
    pub fn toggle_private_mode(&mut self) -> bool {
        let next = !self.private_mode;
        self.set_private_mode(next);
        next
    }

    fn recompute_privacy(&mut self) {
        if self.private_mode {
            let mut context = self.context.clone();
            context.sensitivity = Sensitivity::Sensitive;
            self.privacy = PrivacyPolicy::for_context(&context);
        } else {
            self.privacy = PrivacyPolicy::for_context(&self.context);
        }
    }

    /// Apply a new context. A context change ends the tracked word, clears
    /// undo and suggestions, and recomputes privacy policy. Private mode
    /// stays in force until the user turns it off.
    pub fn set_context(&mut self, context: InputContext) -> bool {
        if self.context == context {
            return false;
        }
        self.context = context;
        self.recompute_privacy();
        self.clear_extracted_session();
        true
    }
}

mod events;
