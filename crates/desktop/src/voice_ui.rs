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

/// Number of live waveform bars drawn across the visualizer width. Dense
/// equalizer bars on the compact keyboard, up to one per history frame on the
/// expanded full-width keyboard.
fn wave_bar_count(width: f64) -> usize {
    ((width / 9.0).round() as usize).clamp(32, FX_BARS)
}

fn rounded_rect(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    cr.arc(x + r, y + r, r, PI, 3.0 * FRAC_PI_2);
    cr.close_path();
}

/// Draw the full-area recording visualizer: a dark/light gradient panel with
/// drifting particles, pulsing rings around a glowing orb, and a full-width
/// equalizer waveform driven by the microphone level history.
fn draw_recording_fx(
    cr: &gtk::cairo::Context,
    width: i32,
    height: i32,
    history: &WaveHistory,
    time: f64,
    light: bool,
) {
    let w = f64::from(width);
    let h = f64::from(height);
    if w < 12.0 || h < 12.0 {
        return;
    }
    let level = f64::from(history.current());
    let (
        bg_top,
        bg_mid,
        bg_bottom,
        wave,
        orb_core,
        orb_mid,
        orb_edge,
        border_alpha,
        particle_alpha,
    ) = if light {
        (
            (0.925, 0.965, 0.976),
            (0.878, 0.933, 0.949),
            (0.820, 0.900, 0.930),
            (0.075, 0.360, 0.440),
            (0.980, 1.000, 1.000),
            (0.450, 0.760, 0.840),
            (0.130, 0.380, 0.450),
            0.22,
            0.30,
        )
    } else {
        (
            (0.043, 0.094, 0.118),
            (0.031, 0.047, 0.059),
            (0.024, 0.027, 0.035),
            (0.604, 0.851, 0.969),
            (0.860, 0.960, 1.000),
            (0.420, 0.780, 0.900),
            (0.140, 0.340, 0.400),
            0.16,
            0.24,
        )
    };
    let amber = if light {
        (0.800, 0.480, 0.040)
    } else {
        (0.878, 0.627, 0.188)
    };
    let radius = 18.0_f64.min(h * 0.24);
    rounded_rect(cr, 0.0, 0.0, w, h, radius);
    cr.clip();
    let bg = gtk::cairo::LinearGradient::new(0.0, 0.0, 0.0, h);
    bg.add_color_stop_rgb(0.0, bg_top.0, bg_top.1, bg_top.2);
    bg.add_color_stop_rgb(0.46, bg_mid.0, bg_mid.1, bg_mid.2);
    bg.add_color_stop_rgb(1.0, bg_bottom.0, bg_bottom.1, bg_bottom.2);
    let _ = cr.set_source(&bg);
    let _ = cr.paint();
    // Wide glow rising from below the keyboard edge.
    let floor_center = h * 1.06;
    let floor_radius = w.max(h) * 0.62;
    let floor = gtk::cairo::RadialGradient::new(
        w * 0.5,
        floor_center,
        0.0,
        w * 0.5,
        floor_center,
        floor_radius,
    );
    let floor_alpha = if light { 0.20 } else { 0.16 } + level * 0.10;
    floor.add_color_stop_rgba(0.0, wave.0, wave.1, wave.2, floor_alpha);
    floor.add_color_stop_rgba(1.0, wave.0, wave.1, wave.2, 0.0);
    let _ = cr.set_source(&floor);
    cr.rectangle(0.0, 0.0, w, h);
    let _ = cr.fill();
    // Soft rising particles react to the microphone level.
    for i in 0..18 {
        let fi = i as f64;
        let speed = 0.045 + (fi * 0.173).fract() * 0.055;
        let phase = (time * speed + fi * 0.173).rem_euclid(1.0);
        let base_x = ((fi * 0.618_033_988_75) + 0.05).rem_euclid(1.0) * w;
        let drift = (time * 0.35 + fi * 1.3).sin() * w * 0.035;
        let px = (base_x + drift).clamp(4.0, w - 4.0);
        let py = (h * (1.0 - phase * 0.94)).clamp(2.0, h - 2.0);
        let twinkle = 0.5 + 0.5 * (time * 2.1 + fi * 1.9).sin();
        let alpha =
            (particle_alpha * (0.30 + 0.70 * twinkle) * (0.55 + level * 0.75)).clamp(0.0, 0.65);
        let r = 1.1 + (fi % 4.0) * 0.5 + level * 0.7;
        cr.set_source_rgba(wave.0, wave.1, wave.2, alpha);
        cr.arc(px, py, r, 0.0, TAU);
        let _ = cr.fill();
    }
    // Glowing orb and expanding pulse rings above the waveform.
    let orb_x = w * 0.5;
    let orb_y = h * 0.30;
    let base_r = (h * 0.14).clamp(8.0, 34.0);
    let pulse = 1.0 + 0.08 * (time * 3.2).sin() + level * 0.22;
    let orb_r = base_r * pulse;
    let halo_r = base_r * (2.6 + level * 1.8);
    let halo = gtk::cairo::RadialGradient::new(orb_x, orb_y, 0.0, orb_x, orb_y, halo_r);
    halo.add_color_stop_rgba(0.0, wave.0, wave.1, wave.2, 0.30 + level * 0.25);
    halo.add_color_stop_rgba(0.55, wave.0, wave.1, wave.2, 0.10);
    halo.add_color_stop_rgba(1.0, wave.0, wave.1, wave.2, 0.0);
    let _ = cr.set_source(&halo);
    cr.arc(orb_x, orb_y, halo_r, 0.0, TAU);
    let _ = cr.fill();
    for k in 0..3 {
        let phase = (time * 0.5 + k as f64 / 3.0).rem_euclid(1.0);
        let ring_r = orb_r * (1.2 + phase * 2.1);
        let alpha = (1.0 - phase).powf(1.7) * (0.20 + level * 0.32);
        cr.set_source_rgba(wave.0, wave.1, wave.2, alpha);
        cr.set_line_width(1.4);
        cr.arc(orb_x, orb_y, ring_r, 0.0, TAU);
        let _ = cr.stroke();
    }
    // Full-width equalizer waveform centered in the lower half.
    let count = wave_bar_count(w);
    let inner_w = (w - 28.0).max(1.0);
    let step = inner_w / count as f64;
    let wave_cy = h * 0.66;
    let max_half = (h * 0.20).max(6.0);
    cr.set_line_cap(gtk::cairo::LineCap::Round);
    let line = gtk::cairo::LinearGradient::new(14.0, 0.0, w - 14.0, 0.0);
    line.add_color_stop_rgba(0.0, wave.0, wave.1, wave.2, 0.0);
    line.add_color_stop_rgba(0.5, wave.0, wave.1, wave.2, 0.14 + level * 0.14);
    line.add_color_stop_rgba(1.0, wave.0, wave.1, wave.2, 0.0);
    let _ = cr.set_source(&line);
    cr.set_line_width(1.0);
    cr.move_to(14.0, wave_cy);
    cr.line_to(w - 14.0, wave_cy);
    let _ = cr.stroke();
    for i in 0..count {
        let x = 14.0 + (i as f64 + 0.5) * step;
        let sample = f64::from(history.at(count - 1 - i));
        let norm = i as f64 / (count - 1).max(1) as f64;
        let edge = (PI * norm).sin();
        let envelope = 0.34 + 0.66 * edge;
        let breath = 0.09 + 0.045 * (time * 2.2 + norm * 7.0).sin();
        let ripple = 0.055 * (0.5 + 0.5 * (time * 3.4 + i as f64 * 0.7).sin());
        let amp = ((sample.powf(0.62) * 0.82 + breath + ripple).clamp(0.0, 1.0)) * envelope;
        let half = 3.0 + amp * max_half;
        let alpha = 0.32 + 0.58 * edge;
        cr.set_source_rgba(wave.0, wave.1, wave.2, 0.15 * alpha);
        cr.set_line_width((step * 1.05).clamp(3.0, 10.0));
        cr.move_to(x, wave_cy - half);
        cr.line_to(x, wave_cy + half);
        let _ = cr.stroke();
        let accent = (sample * edge * 0.80).clamp(0.0, 0.80);
        let r = wave.0 + (amber.0 - wave.0) * accent;
        let g = wave.1 + (amber.1 - wave.1) * accent;
        let b = wave.2 + (amber.2 - wave.2) * accent;
        cr.set_source_rgba(r, g, b, alpha);
        cr.set_line_width((step * 0.42).clamp(1.6, 5.0));
        cr.move_to(x, wave_cy - half);
        cr.line_to(x, wave_cy + half);
        let _ = cr.stroke();
    }
    let orb = gtk::cairo::RadialGradient::new(
        orb_x - orb_r * 0.28,
        orb_y - orb_r * 0.32,
        orb_r * 0.08,
        orb_x,
        orb_y,
        orb_r,
    );
    orb.add_color_stop_rgb(0.0, orb_core.0, orb_core.1, orb_core.2);
    orb.add_color_stop_rgb(0.42, orb_mid.0, orb_mid.1, orb_mid.2);
    orb.add_color_stop_rgb(1.0, orb_edge.0, orb_edge.1, orb_edge.2);
    let _ = cr.set_source(&orb);
    cr.arc(orb_x, orb_y, orb_r, 0.0, TAU);
    let _ = cr.fill();
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.55);
    cr.arc(
        orb_x - orb_r * 0.28,
        orb_y - orb_r * 0.32,
        orb_r * 0.15,
        0.0,
        TAU,
    );
    let _ = cr.fill();
    // Small amber spark orbiting the orb and pulsing with the voice.
    let spark_angle = time * 1.4;
    let spark_x = orb_x + (orb_r * 1.9) * spark_angle.cos();
    let spark_y = orb_y + (orb_r * 1.1) * spark_angle.sin();
    cr.set_source_rgba(amber.0, amber.1, amber.2, 0.35 + level * 0.45);
    cr.arc(spark_x, spark_y, 2.0 + level * 2.0, 0.0, TAU);
    let _ = cr.fill();
    cr.set_line_cap(gtk::cairo::LineCap::Butt);
    rounded_rect(cr, 0.5, 0.5, (w - 1.0).max(1.0), (h - 1.0).max(1.0), radius);
    cr.set_source_rgba(wave.0, wave.1, wave.2, border_alpha);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

/// Rolling history of real microphone levels for the full-area recording
/// visualizer. Fast attack and slow release make bars rise with speech and
/// settle smoothly instead of flickering between frames.
const FX_BARS: usize = 128;
const TAU: f64 = std::f64::consts::TAU;
const FRAC_PI_2: f64 = std::f64::consts::FRAC_PI_2;
const PI: f64 = std::f64::consts::PI;

struct WaveHistory {
    samples: [f32; FX_BARS],
    next: usize,
    level: f32,
}

impl WaveHistory {
    fn new() -> Self {
        Self {
            samples: [0.0; FX_BARS],
            next: 0,
            level: 0.0,
        }
    }

    fn push(&mut self, raw: f32) -> f32 {
        let target = if raw.is_finite() {
            raw.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let blend = if target > self.level { 0.55 } else { 0.16 };
        self.level = (self.level + (target - self.level) * blend).clamp(0.0, 1.0);
        self.samples[self.next] = self.level;
        self.next = (self.next + 1) % FX_BARS;
        self.level
    }

    fn current(&self) -> f32 {
        self.level
    }

    /// Sample `age` frames back (0 is newest).
    fn at(&self, age: usize) -> f32 {
        let age = age % FX_BARS;
        self.samples[(self.next + FX_BARS - 1 - age) % FX_BARS]
    }

    fn reset(&mut self) {
        self.samples = [0.0; FX_BARS];
        self.next = 0;
        self.level = 0.0;
    }
}

/// Advance the full-area visualizer: 33 ms animation ticks while recording
/// and a slow 80 ms state check while idle, so no 30 Hz timer wakes the main
/// loop when voice input is not active.
fn schedule_fx_tick(
    state: Rc<RefCell<KeyboardApp>>,
    area: gtk::DrawingArea,
    history: Rc<RefCell<WaveHistory>>,
    light: Rc<Cell<bool>>,
    was_active: Rc<Cell<bool>>,
) {
    let (active, current_light) = {
        let st = state.borrow();
        (
            st.transient.voice_recording_active(),
            crate::ui::theme_is_light(&st.config.keyboard),
        )
    };
    let delay = if active {
        light.set(current_light);
        {
            let st = state.borrow();
            sync_recording_view(&st);
        }
        let raw = f32::from(platform::voice_capture::current_level()) / 1000.0;
        history.borrow_mut().push(raw);
        area.queue_draw();
        was_active.set(true);
        std::time::Duration::from_millis(33)
    } else {
        if was_active.get() || area.is_visible() {
            history.borrow_mut().reset();
            let st = state.borrow();
            sync_recording_view(&st);
        }
        was_active.set(false);
        std::time::Duration::from_millis(80)
    };
    let next_state = Rc::clone(&state);
    let next_area = area.clone();
    let next_history = Rc::clone(&history);
    let next_light = Rc::clone(&light);
    let next_was_active = Rc::clone(&was_active);
    glib::timeout_add_local_once(delay, move || {
        schedule_fx_tick(
            next_state,
            next_area,
            next_history,
            next_light,
            next_was_active,
        );
    });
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
