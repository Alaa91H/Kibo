//! Push-to-talk voice key (completion plan Phase 9, KBoard port K8).
//!
//! The microphone key on the Fn page works as a toggle: the first press
//! starts recording through `kibo_platform::voice_capture` (pw-record,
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

use kibo_core::voice::{installed_model, model, model_path};
use kibo_platform::voice::transcribe;
use kibo_platform::voice_capture::{self, Recording};
use std::path::PathBuf;

use crate::app::{KeyboardApp, escape};
use crate::rows;

/// Result of one background transcription.
pub(crate) struct VoiceEvent {
    pub ok: bool,
    pub text: String,
}

/// Voice-input state kept in `KeyboardApp`.
pub(crate) struct VoiceState {
    pub recording: Option<Recording>,
    pub busy: bool,
    pub tx: Sender<VoiceEvent>,
    pub rx: Receiver<VoiceEvent>,
}

pub(crate) fn new_state() -> VoiceState {
    let (tx, rx) = mpsc::channel();
    VoiceState {
        recording: None,
        busy: false,
        tx,
        rx,
    }
}

fn report(st: &mut KeyboardApp, event: &str, message: &str) {
    let failed = st.strings.voice_failed;
    let status = format!("{failed}: {message}");
    st.set_status(&status);
    st.emit(&format!("KIBO voice {event} error=\"{}\"", escape(message)));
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
    configured_model(st).is_some() && kibo_platform::voice::whisper_cli_path().is_some()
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
    if st.voice.busy {
        let busy = st.strings.voice_transcribing;
        st.set_status(busy);
        return;
    }
    if let Some(recording) = st.voice.recording.take() {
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
        let tx = st.voice.tx.clone();
        st.voice.busy = true;
        let transcribing = st.strings.voice_transcribing;
        st.set_status(transcribing);
        st.emit("KIBO voice stop state=transcribing");
        std::thread::spawn(move || {
            let result = transcribe(&wav, &path_to_model, lang.as_deref());
            let _ = std::fs::remove_file(&wav);
            let event = match result {
                Ok(text) => VoiceEvent { ok: true, text },
                Err(message) => VoiceEvent {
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
            st.voice.recording = Some(recording);
            let listening = st.strings.voice_listening;
            st.set_status(listening);
            st.emit("KIBO voice start state=listening");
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
            s.voice.rx.try_iter().collect()
        };
        if events.is_empty() {
            return;
        }
        let mut app = state.borrow_mut();
        app.voice.busy = false;
        for event in events {
            if event.ok && !event.text.trim().is_empty() {
                let text = event.text.clone();
                let chars = text.chars().count();
                app.break_word();
                app.set_status("");
                app.emit(&format!("KIBO voice done chars={chars}"));
                rows::insert_committed(&mut app, text);
            } else {
                report(&mut app, "status=error", &event.text);
            }
        }
    });
}
