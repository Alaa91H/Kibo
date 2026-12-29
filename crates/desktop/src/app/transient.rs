//! Owned transient session state cleared together when private mode turns on.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use platform::voice_capture::Recording;

use crate::translator::{ProbeTracker, ProviderProbeEvent, TranslatorEvent};
use crate::voice_ui::{VoiceEvent, VoiceState, new_state};

use super::SessionText;

/// Text, pending work, worker channels, probe tracker and voice state that
/// belong to the current session. Call `clear` when private mode turns on so
/// no transient field is missed.
pub(crate) struct TransientState {
    session_text: SessionText,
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
}

impl TransientState {
    pub(crate) fn new() -> Self {
        let (translator_tx, translator_rx) = mpsc::channel();
        let (provider_probe_tx, provider_probe_rx) = mpsc::channel();
        Self {
            session_text: SessionText::default(),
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
        }
    }

    pub(crate) fn session_text(&self) -> &SessionText {
        &self.session_text
    }

    pub(crate) fn session_text_mut(&mut self) -> &mut SessionText {
        &mut self.session_text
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
        self.provider_probe.clear();
        self.cancel_translation();
        self.translator_target_window = None;
        // Drop finished worker events still queued; results that arrive later
        // are ignored by sequence or the cleared probe token.
        while self.translator_rx.try_recv().is_ok() {}
        while self.provider_probe_rx.try_recv().is_ok() {}
        self.voice.discard_queued();
    }
}

#[cfg(test)]
mod tests;
