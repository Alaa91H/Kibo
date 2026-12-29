//! Push-to-talk voice key (completion plan Phase 9, KBoard port K8).
//!
//! The microphone key on the Fn page works as a toggle: the first press
//! starts recording through `platform::voice_capture` (pw-record,
//! parecord or arecord), the second press stops the recording and runs the
//! installed offline `whisper-cli` in a background thread. The transcript is
//! inserted through the normal injection queue, so the fixed Latin digits
//! rule applies. Missing recorder, model or CLI are reported in the status
//! line and never faked. whisper.cpp's CLI returns one final transcript, so
//! partial (streaming) results are not shown; the status line shows
//! "listening" and then "transcribing".

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};

use domain::voice::{installed_model, model, model_path};
use platform::voice::transcribe;
use platform::voice_capture::{self, Recording};
use std::path::PathBuf;

use crate::app::{KeyboardApp, escape};
use crate::rows;

#[cfg(test)]
mod tests;

/// Result of one background transcription.
pub(crate) struct VoiceEvent {
    pub seq: u64,
    pub ok: bool,
    pub text: String,
}

/// True when a finished transcription may be applied: it belongs to the
/// current sequence. Private mode invalidates old work and blocks new voice
/// input, so a late result from before the toggle is dropped by sequence.
pub(crate) fn voice_event_current(event_seq: u64, current_seq: u64) -> bool {
    event_seq == current_seq
}

/// Voice-input state kept in `KeyboardApp`.
pub(crate) struct VoiceState {
    pub recording: Option<Recording>,
    pub busy: bool,
    /// Bumped when an in-flight recording or transcription is discarded so
    /// its late result is ignored.
    pub seq: u64,
    pub tx: Sender<VoiceEvent>,
    pub rx: Receiver<VoiceEvent>,
}

pub(crate) fn new_state() -> VoiceState {
    let (tx, rx) = mpsc::channel();
    VoiceState {
        recording: None,
        busy: false,
        seq: 0,
        tx,
        rx,
    }
}

impl VoiceState {
    /// Drop finished transcription events still queued. A queued result means
    /// the worker is done, so the busy flag clears even when the event is
    /// discarded. Returns true when at least one event was dropped.
    pub(crate) fn discard_queued(&mut self) -> bool {
        let mut dropped = false;
        while self.rx.try_recv().is_ok() {
            dropped = true;
        }
        if dropped {
            self.busy = false;
        }
        dropped
    }
}

/// Abandon an active recording or in-flight transcription when private mode
/// turns on. The temporary WAV is removed and any late transcript is dropped.
pub(crate) fn cancel_for_private(st: &mut KeyboardApp) {
    let had_recording = st
        .transient
        .voice_recording_take()
        .is_some_and(|recording| {
            if let Ok(path) = recording.finish() {
                let _ = std::fs::remove_file(path);
            }
            true
        });
    let had_pending = st.transient.voice_busy();
    if had_recording || had_pending {
        st.transient.invalidate_voice();
    }
    if had_recording {
        st.emit("VKBD voice cancel reason=private_mode");
    }
    if had_pending {
        st.emit("VKBD voice cancel reason=private_mode pending=1");
    }
}

fn report(st: &mut KeyboardApp, event: &str, message: &str) {
    let failed = st.strings.voice_failed;
    let status = format!("{failed}: {message}");
    st.set_status(&status);
    st.emit(&format!("VKBD voice {event} error=\"{}\"", escape(message)));
}

/// Path of the installed whisper.cpp model when a model is configured.
fn configured_model(st: &KeyboardApp) -> Option<PathBuf> {
    let id = &st.config.voice.model;
    let def = model(id)?;
    let path = model_path(def)?;
    installed_model(&path, def).then_some(path)
}

/// Everything a recording or transcription needs is present.
fn ready(st: &KeyboardApp) -> bool {
    configured_model(st).is_some() && platform::voice::whisper_cli_path().is_some()
}

/// Report the missing model or CLI once and remove the temporary WAV.
fn fail_unavailable(st: &mut KeyboardApp, wav: Option<&std::path::Path>) {
    let unavailable = st.strings.voice_unavailable;
    report(st, "status=unavailable", unavailable);
    if let Some(path) = wav {
        let _ = std::fs::remove_file(path);
    }
}

/// Toggle voice input: start recording, or stop and transcribe.
pub(crate) fn toggle(state: &Rc<RefCell<KeyboardApp>>) {
    let mut st = state.borrow_mut();
    if st.engine.private_mode() {
        let hint = st.strings.private_mode_blocked;
        st.set_status(hint);
        st.emit("VKBD voice blocked=private");
        return;
    }
    if st.transient.voice_busy() {
        let busy = st.strings.voice_transcribing;
        st.set_status(busy);
        return;
    }
    if let Some(recording) = st.transient.voice_recording_take() {
        let lang = if st.layout.id().is_arabic_script() {
            Some("ar".to_string())
        } else {
            Some("en".to_string())
        };
        let wav = match recording.finish() {
            Ok(path) => path,
            Err(message) => {
                report(&mut st, "status=error", &message);
                return;
            }
        };
        let (Some(path_to_model), true) = (configured_model(&st), ready(&st)) else {
            fail_unavailable(&mut st, Some(&wav));
            return;
        };
        let tx = st.transient.voice_sender();
        let seq = st.transient.voice_seq();
        st.transient.set_voice_busy(true);
        let transcribing = st.strings.voice_transcribing;
        st.set_status(transcribing);
        st.emit("VKBD voice stop state=transcribing");
        std::thread::spawn(move || {
            let result = transcribe(&wav, &path_to_model, lang.as_deref());
            let _ = std::fs::remove_file(&wav);
            let event = match result {
                Ok(text) => VoiceEvent {
                    seq,
                    ok: true,
                    text,
                },
                Err(message) => VoiceEvent {
                    seq,
                    ok: false,
                    text: message,
                },
            };
            let _ = tx.send(event);
            crate::ui_events::wake(drain_events);
        });
        return;
    }
    if !ready(&st) {
        fail_unavailable(&mut st, None);
        return;
    }
    match voice_capture::start() {
        Ok(recording) => {
            st.transient.set_voice_recording(recording);
            let listening = st.strings.voice_listening;
            st.set_status(listening);
            st.emit("VKBD voice start state=listening");
        }
        Err(message) => report(&mut st, "status=error", &message),
    }
}

/// Drain finished transcriptions on the GTK main loop. The worker wakes the
/// loop after sending, so no polling timer runs while idle.
pub(crate) fn drain_events() {
    crate::ui_events::with_app(|state| {
        let events: Vec<VoiceEvent> = {
            let s = state.borrow();
            s.transient.voice_events()
        };
        if events.is_empty() {
            return;
        }
        let mut app = state.borrow_mut();
        for event in events {
            if !voice_event_current(event.seq, app.transient.voice_seq()) {
                app.emit("VKBD voice dropped stale=1");
                continue;
            }
            app.transient.set_voice_busy(false);
            if event.ok && !event.text.trim().is_empty() {
                let text = event.text.clone();
                let chars = text.chars().count();
                app.break_word();
                app.set_status("");
                app.emit(&format!("VKBD voice done chars={chars}"));
                rows::insert_committed(&mut app, text);
            } else {
                report(&mut app, "status=error", &event.text);
            }
        }
    });
}
