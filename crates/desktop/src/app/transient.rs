//! Owned transient session state cleared together when private mode turns on.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use platform::voice_capture::Recording;

use crate::translator::{ProbeTracker, ProviderProbeEvent, TranslatorEvent};
use crate::voice_ui::{VoiceEvent, VoiceState, new_state};

use super::SessionText;

/// Longest clipboard text accepted while editing an entry.
const CLIP_EDIT_MAX_CHARS: usize = 2000;

/// In-keyboard edit of one clipboard entry: the original text and the draft
/// typed on the letter keys (saved with Enter, cancelled with Escape).
#[derive(Debug, Clone, Default)]
pub(crate) struct ClipEdit {
    pub(crate) old: String,
    pub(crate) draft: String,
    /// Insertion cursor as a character index into `draft`.
    pub(crate) cursor: usize,
}

/// Text, pending work, worker channels, probe tracker and voice state that
/// belong to the current session. Call `clear` when private mode turns on so
/// no transient field is missed.
pub(crate) struct TransientState {
    session_text: SessionText,
    clip_edit: Option<ClipEdit>,
    provider_probe: ProbeTracker,
    translator_pending: bool,
    translator_seq: u64,
    translator_cancel: Arc<AtomicBool>,
    translator_target_window: Option<String>,
    translator_tx: Sender<TranslatorEvent>,
    translator_rx: Receiver<TranslatorEvent>,
    provider_probe_tx: Sender<ProviderProbeEvent>,
    provider_probe_rx: Receiver<ProviderProbeEvent>,
    voice: VoiceState,
    /// Test-harness only: shows the recording effect without opening the
    /// microphone, so `--test-io` can check the full-area layout.
    voice_fx_preview: bool,
}

impl TransientState {
    pub(crate) fn new() -> Self {
        let (translator_tx, translator_rx) = mpsc::channel();
        let (provider_probe_tx, provider_probe_rx) = mpsc::channel();
        Self {
            session_text: SessionText::default(),
            clip_edit: None,
            provider_probe: ProbeTracker::default(),
            translator_pending: false,
            translator_seq: 0,
            translator_cancel: Arc::new(AtomicBool::new(false)),
            translator_target_window: None,
            translator_tx,
            translator_rx,
            provider_probe_tx,
            provider_probe_rx,
            voice: new_state(),
            voice_fx_preview: false,
        }
    }

    pub(crate) fn voice_recording_active(&self) -> bool {
        self.voice.recording.is_some() || self.voice_fx_preview
    }

    /// Toggle the test-only recording-effect preview and return its new state.
    pub(crate) fn toggle_voice_fx_preview(&mut self) -> bool {
        self.voice_fx_preview = !self.voice_fx_preview;
        self.voice_fx_preview
    }

    pub(crate) fn session_text(&self) -> &SessionText {
        &self.session_text
    }

    pub(crate) fn session_text_mut(&mut self) -> &mut SessionText {
        &mut self.session_text
    }

    pub(crate) fn clip_edit_active(&self) -> bool {
        self.clip_edit.is_some()
    }

    pub(crate) fn clip_edit_draft(&self) -> &str {
        self.clip_edit
            .as_ref()
            .map(|edit| edit.draft.as_str())
            .unwrap_or("")
    }

    /// Cursor position as a character index (for the edit card display).
    pub(crate) fn clip_edit_cursor(&self) -> usize {
        self.clip_edit.as_ref().map(|edit| edit.cursor).unwrap_or(0)
    }

    pub(crate) fn start_clip_edit(&mut self, text: &str) {
        // Start from the existing entry so Backspace and typing edit it in
        // place, capped at the same limit as typed additions.
        let draft: String = text.chars().take(CLIP_EDIT_MAX_CHARS).collect();
        let cursor = draft.chars().count();
        self.clip_edit = Some(ClipEdit {
            old: text.to_string(),
            draft,
            cursor,
        });
    }

    fn char_to_byte(text: &str, index: usize) -> usize {
        text.char_indices()
            .nth(index)
            .map(|(byte, _)| byte)
            .unwrap_or(text.len())
    }

    pub(crate) fn push_clip_edit(&mut self, text: &str) {
        let Some(edit) = self.clip_edit.as_mut() else {
            return;
        };
        let added = text.chars().count();
        if edit.draft.chars().count() + added > CLIP_EDIT_MAX_CHARS {
            return;
        }
        let cursor = edit.cursor.min(edit.draft.chars().count());
        let byte = Self::char_to_byte(&edit.draft, cursor);
        edit.draft.insert_str(byte, text);
        edit.cursor = cursor + added;
    }

    pub(crate) fn pop_clip_edit(&mut self) {
        let Some(edit) = self.clip_edit.as_mut() else {
            return;
        };
        let len = edit.draft.chars().count();
        let cursor = edit.cursor.min(len);
        if cursor == 0 {
            return;
        }
        let start = Self::char_to_byte(&edit.draft, cursor - 1);
        let end = Self::char_to_byte(&edit.draft, cursor);
        edit.draft.replace_range(start..end, "");
        edit.cursor = cursor - 1;
    }

    /// Move the edit cursor: `-1` left, `1` right, or clamp to start/end.
    pub(crate) fn move_clip_cursor(&mut self, delta: isize) {
        if let Some(edit) = self.clip_edit.as_mut() {
            let len = edit.draft.chars().count();
            let next = if delta == isize::MIN {
                0
            } else if delta == isize::MAX {
                len
            } else {
                edit.cursor.saturating_add_signed(delta)
            };
            edit.cursor = next.min(len);
        }
    }

    pub(crate) fn cancel_clip_edit(&mut self) {
        self.clip_edit = None;
    }

    pub(crate) fn take_clip_edit(&mut self) -> Option<ClipEdit> {
        self.clip_edit.take()
    }

    pub(crate) fn provider_probe(&self) -> &ProbeTracker {
        &self.provider_probe
    }

    pub(crate) fn provider_probe_mut(&mut self) -> &mut ProbeTracker {
        &mut self.provider_probe
    }

    pub(crate) fn provider_probe_sender(&self) -> Sender<ProviderProbeEvent> {
        self.provider_probe_tx.clone()
    }

    pub(crate) fn drain_provider_probe_events(&self) -> Vec<ProviderProbeEvent> {
        self.provider_probe_rx.try_iter().collect()
    }

    pub(crate) fn translator_pending(&self) -> bool {
        self.translator_pending
    }

    pub(crate) fn translator_seq(&self) -> u64 {
        self.translator_seq
    }

    /// Start a new translation request: cancel the previous cancel flag,
    /// remember the focused window and return the request sequence, worker
    /// sender and fresh cancel flag.
    pub(crate) fn begin_translation(
        &mut self,
        target_window: impl FnOnce() -> Option<String>,
    ) -> (u64, Sender<TranslatorEvent>, Arc<AtomicBool>) {
        let seq = self.translator_seq;
        let tx = self.translator_tx.clone();
        self.translator_cancel.store(true, Ordering::SeqCst);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.translator_cancel = Arc::clone(&cancel_flag);
        self.translator_target_window = target_window();
        self.translator_pending = true;
        (seq, tx, cancel_flag)
    }

    pub(crate) fn finish_translation(&mut self) {
        self.translator_pending = false;
    }

    /// True when both the request's remembered window and the current window
    /// exist and differ.
    pub(crate) fn translation_target_changed(&self, current: Option<&str>) -> bool {
        matches!(
            (self.translator_target_window.as_deref(), current),
            (Some(before), Some(current)) if before != current
        )
    }

    pub(crate) fn drain_translator_events(&self) -> Vec<TranslatorEvent> {
        self.translator_rx.try_iter().collect()
    }

    pub(crate) fn voice_busy(&self) -> bool {
        self.voice.busy
    }

    pub(crate) fn set_voice_busy(&mut self, busy: bool) {
        self.voice.busy = busy;
    }

    pub(crate) fn voice_recording_take(&mut self) -> Option<Recording> {
        self.voice.recording.take()
    }

    pub(crate) fn set_voice_recording(&mut self, recording: Recording) {
        self.voice.recording = Some(recording);
    }

    pub(crate) fn voice_sender(&self) -> Sender<VoiceEvent> {
        self.voice.tx.clone()
    }

    pub(crate) fn voice_seq(&self) -> u64 {
        self.voice.seq
    }

    /// Bump the voice sequence and clear the busy flag so late transcripts
    /// from before a cancel are dropped.
    pub(crate) fn invalidate_voice(&mut self) {
        self.voice.seq = self.voice.seq.wrapping_add(1);
        self.voice.busy = false;
    }

    pub(crate) fn voice_events(&self) -> Vec<VoiceEvent> {
        self.voice.rx.try_iter().collect()
    }

    /// Cancel an in-flight translation request and invalidate its sequence so
    /// a late reply is ignored even if a new request starts.
    pub(crate) fn cancel_translation(&mut self) {
        self.translator_seq = self.translator_seq.wrapping_add(1);
        self.translator_cancel.store(true, Ordering::SeqCst);
        self.translator_pending = false;
    }

    /// Drop all transient user text, pending work, queued worker events and
    /// the queued voice flag without needing GTK.
    pub(crate) fn clear(&mut self) {
        self.session_text.clear();
        self.clip_edit = None;
        self.provider_probe.clear();
        self.cancel_translation();
        self.translator_target_window = None;
        // Drop finished worker events still queued; results that arrive later
        // are ignored by sequence or the cleared probe token.
        while self.translator_rx.try_recv().is_ok() {}
        while self.provider_probe_rx.try_recv().is_ok() {}
        self.voice.discard_queued();
        self.voice_fx_preview = false;
    }
}

#[cfg(test)]
mod tests;
