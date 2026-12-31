//! Push-to-talk voice key on the top toolbar.
//!
//! The microphone key works from every page as a toggle: the first press
//! starts recording through `platform::voice_capture` (WinMM waveIn on
//! Windows), the second press stops the recording and runs the installed
//! offline `whisper-cli` in a background thread. The transcript is inserted
//! through the normal injection queue, so the fixed Latin digits rule
//! applies. Missing recorder, model or CLI are reported in the status line
//! and never faked. whisper.cpp's CLI returns one final transcript, so
//! partial (streaming) results are not shown; the status line shows
//! "listening" and then "transcribing".

use std::cell::RefCell;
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

/// Left position of the live waveform pill inside the keyboard window. The
/// toolbar has eight equal slots; the microphone is the third slot from the
/// left in RTL (Arabic letter layout) and the sixth slot from the left in
/// LTR (every other page and layout). The 190 px pill goes left of the mic
/// when it fits, otherwise right of it, so the microphone button always
/// stays visible to stop the recording.
pub(crate) fn wave_pill_start(win_w: f32, rtl: bool) -> f32 {
    const PILL: f32 = 190.0;
    const GAP: f32 = 6.0;
    let slot = win_w / 8.0;
    let mic_left = if rtl { 2.0 * slot } else { 5.0 * slot };
    let mic_right = mic_left + slot;
    let limit = (win_w - PILL - 4.0).max(4.0);
    if mic_left - PILL - GAP >= 4.0 {
        mic_left - PILL - GAP
    } else {
        (mic_right + GAP).min(limit)
    }
}

/// Live waveform shown over the top of the keyboard while recording. The
/// level comes from the real captured microphone samples
/// (`platform::voice_capture::current_level`), sampled every 50 ms.
pub(crate) fn wire_waveform(state: &Rc<RefCell<KeyboardApp>>) {
    const BARS: usize = 28;
    let area = gtk::DrawingArea::new();
    area.set_content_width(190);
    area.set_content_height(36);
    area.set_size_request(190, 36);
    // The pill sits beside the microphone button (never on top of it), so the
    // same visible button stops the recording. The timer below keeps the
    // placement next to the mic when the toolbar flips direction per page or
    // the window expands.
    area.set_halign(gtk::Align::Start);
    area.set_valign(gtk::Align::Start);
    area.set_margin_top(6);
    area.set_can_target(false);
    area.set_can_focus(false);
    area.add_css_class("vk-voice-wave");
    area.set_visible(false);
    let samples: Rc<RefCell<Vec<f32>>> = Rc::new(RefCell::new(vec![0.0; BARS]));
    let draw_samples = Rc::clone(&samples);
    area.set_draw_func(move |_, cr, width, height| {
        let w = f64::from(width);
        let h = f64::from(height);
        // Rounded dark pill behind the bars.
        let r = h / 2.0;
        cr.set_source_rgba(0.04, 0.05, 0.07, 0.90);
        cr.new_sub_path();
        cr.arc(
            w - r,
            r,
            r,
            -std::f64::consts::FRAC_PI_2,
            std::f64::consts::FRAC_PI_2,
        );
        cr.arc(
            r,
            r,
            r,
            std::f64::consts::FRAC_PI_2,
            3.0 * std::f64::consts::FRAC_PI_2,
        );
        cr.close_path();
        let _ = cr.fill();
        let bars = draw_samples.borrow();
        let inner_w = (w - 24.0).max(1.0);
        let step = inner_w / bars.len().max(1) as f64;
        let bar_w = (step * 0.55).clamp(2.0, 5.0);
        cr.set_source_rgb(0.604, 0.851, 0.969);
        for (index, level) in bars.iter().enumerate() {
            let amp = (level.clamp(0.0, 1.0) as f64).powf(0.7);
            let bar_h = (4.0 + amp * (h - 14.0)).min(h - 8.0);
            let x = 12.0 + index as f64 * step + (step - bar_w) / 2.0;
            let y = (h - bar_h) / 2.0;
            cr.rectangle(x, y, bar_w, bar_h);
        }
        let _ = cr.fill();
    });
    {
        let st = state.borrow();
        st.overlay.add_overlay(&area);
    }
    let timer_state = Rc::clone(state);
    glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
        let active = {
            let st = timer_state.borrow();
            st.transient.voice_recording_active()
        };
        if active {
            if !area.is_visible() {
                area.set_visible(true);
            }
            let (rtl, win_w) = {
                let st = timer_state.borrow();
                let rtl =
                    st.page() == crate::app::Page::Letters && st.layout.id().is_arabic_script();
                (rtl, st.window.width().max(1) as f32)
            };
            let start = wave_pill_start(win_w, rtl);
            area.set_margin_start(start.round().max(0.0) as i32);
            let level = f32::from(platform::voice_capture::current_level()) / 1000.0;
            let mut bars = samples.borrow_mut();
            if bars.len() >= BARS {
                bars.remove(0);
            }
            bars.push(level.clamp(0.05, 1.0));
            drop(bars);
            area.queue_draw();
        } else if area.is_visible() {
            area.set_visible(false);
            let mut bars = samples.borrow_mut();
            bars.clear();
            bars.extend(std::iter::repeat_n(0.0, BARS));
        }
        glib::ControlFlow::Continue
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
    });
}
