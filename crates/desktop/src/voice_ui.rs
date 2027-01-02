//! Push-to-talk voice key on the top toolbar.
//!
//! The microphone key works from every page as a toggle: the first press
//! starts recording through `platform::voice_capture` (WinMM waveIn on
//! Windows), the second press stops the recording and runs the installed
//! offline `whisper-cli` in a background thread. The transcript is inserted
//! through the normal injection queue, so the fixed Latin digits rule
//! applies. Missing recorder, model or CLI are reported in the status line
//! and never faked. whisper.cpp's CLI returns one final transcript, so
//! partial (streaming) results are not shown. While recording, the key rows
//! below the top toolbar are hidden and a full-area visualizer driven by the
//! real microphone level fills that space; the toolbar stays visible so its
//! microphone button stops the recording. After stopping, the status line
//! shows "transcribing" and the keys return.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};

use domain::voice::{VoiceModel, installed_model, model, model_path};
use gtk4 as gtk;
use gtk4::glib;
use gtk4::prelude::*;
use platform::voice::transcribe;
use platform::voice_capture::{self, Recording};
use std::path::PathBuf;

use crate::app::{KeyboardApp, escape};
use crate::rows;

mod fx;
#[cfg(test)]
use fx::{FX_BARS, wave_bar_count};
use fx::{WaveHistory, draw_recording_fx, schedule_fx_tick};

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
    sync_recording_view(st);
}

/// Single owner of the recording layout: while recording, hide the key rows
/// and status line and show the full-area visualizer below the top toolbar;
/// otherwise restore the keys and the status line (when it has text) and hide
/// the visualizer. Also keeps the toolbar microphone highlight in sync.
pub(crate) fn sync_recording_view(st: &KeyboardApp) {
    let active = st.transient.voice_recording_active();
    let fx = st
        .root
        .last_child()
        .and_then(|widget| widget.downcast::<gtk::DrawingArea>().ok())
        .filter(|area| area.has_css_class("vk-voice-fx"));
    if let Some(area) = fx
        && active != area.is_visible()
    {
        area.set_visible(active);
    }
    if active {
        if st.rows_scroll.is_visible() {
            st.rows_scroll.set_visible(false);
        }
        if st.status_label.is_visible() {
            st.status_label.set_visible(false);
        }
    } else {
        if !st.rows_scroll.is_visible() {
            st.rows_scroll.set_visible(true);
        }
        let has_status = !st.status_label.label().is_empty();
        if st.status_label.is_visible() != has_status {
            st.status_label.set_visible(has_status);
        }
    }
    sync_voice_button(st);
}

/// Keep the toolbar microphone highlighted while recording or transcribing,
/// including voice changes that happen without a row rebuild.
fn sync_voice_button(st: &KeyboardApp) {
    let active = st.transient.voice_recording_active() || st.transient.voice_busy();
    if active {
        st.voice_button.add_css_class("vk-chip-active");
    } else {
        st.voice_button.remove_css_class("vk-chip-active");
    }
}

fn report(st: &mut KeyboardApp, event: &str, message: &str) {
    let failed = st.strings.voice_failed;
    let status = format!("{failed}: {message}");
    st.set_status(&status);
    st.emit(&format!("VKBD voice {event} error=\"{}\"", escape(message)));
    sync_recording_view(st);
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
    sync_recording_view(st);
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
        sync_recording_view(&st);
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
            sync_recording_view(&st);
        }
        Err(message) => report(&mut st, "status=error", &message),
    }
}

/// Download one Whisper model for the primary offline voice provider from
/// the official whisper.cpp repository. The explicit button click supplies
/// consent and the downloaded file size is verified before it is installed.
pub(crate) fn download_voice_model(entry: &'static VoiceModel) -> Result<u64, String> {
    let dest =
        model_path(entry).ok_or_else(|| "no data directory (HOME is not set)".to_string())?;
    let url = format!(
        "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}",
        entry.file
    );
    platform::voice::download_model(&url, &dest, true, platform::voice::expected_bytes(entry))
}

/// Download and install the official whisper.cpp CLI (Windows) into the
/// voice data folder. The explicit button click supplies consent. The
/// settings page adds this next to the model downloads so voice input can
/// be set up without any manual tools.
#[cfg(target_os = "windows")]
pub(crate) fn download_voice_engine() -> Result<u64, String> {
    platform::voice::download_engine(true)
}

/// Full-area live visualizer shown below the toolbar while recording. The
/// key rows are hidden for the duration, so only the top toolbar stays
/// visible and its microphone button stops the recording. The effect covers
/// all remaining space with a full-width equalizer, pulse rings, a glowing
/// orb and drifting particles driven by the real captured microphone samples
/// (`platform::voice_capture::current_level`), sampled every 33 ms.
pub(crate) fn wire_waveform(state: &Rc<RefCell<KeyboardApp>>) {
    let area = gtk::DrawingArea::new();
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.set_halign(gtk::Align::Fill);
    area.set_valign(gtk::Align::Fill);
    area.set_can_target(false);
    area.set_can_focus(false);
    area.add_css_class("vk-voice-fx");
    area.set_visible(false);
    let history = Rc::new(RefCell::new(WaveHistory::new()));
    let draw_history = Rc::clone(&history);
    let light = Rc::new(Cell::new({
        let st = state.borrow();
        crate::ui::theme_is_light(&st.config.keyboard)
    }));
    let draw_light = Rc::clone(&light);
    let started = std::time::Instant::now();
    area.set_draw_func(move |_, cr, width, height| {
        let history = draw_history.borrow();
        draw_recording_fx(
            cr,
            width,
            height,
            &history,
            started.elapsed().as_secs_f64(),
            draw_light.get(),
        );
    });
    {
        let st = state.borrow();
        st.root.append(&area);
    }
    let next_state = Rc::clone(state);
    let next_area = area.clone();
    let next_history = Rc::clone(&history);
    let next_light = Rc::clone(&light);
    let was_active = Rc::new(Cell::new(false));
    glib::timeout_add_local_once(std::time::Duration::from_millis(80), move || {
        schedule_fx_tick(next_state, next_area, next_history, next_light, was_active);
    });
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
        sync_recording_view(&app);
    });
}
