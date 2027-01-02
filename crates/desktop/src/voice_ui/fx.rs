//! Recording visualizer drawing and animation state.

use super::*;

/// Number of live waveform bars drawn across the visualizer width. Dense
/// equalizer bars on the compact keyboard, up to one per history frame on the
/// expanded full-width keyboard.
pub(super) fn wave_bar_count(width: f64) -> usize {
    ((width / 9.0).round() as usize).clamp(32, FX_BARS)
}

pub(super) fn rounded_rect(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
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
pub(super) fn draw_recording_fx(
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
pub(super) const FX_BARS: usize = 128;
pub(super) const TAU: f64 = std::f64::consts::TAU;
pub(super) const FRAC_PI_2: f64 = std::f64::consts::FRAC_PI_2;
pub(super) const PI: f64 = std::f64::consts::PI;

pub(super) struct WaveHistory {
    samples: [f32; FX_BARS],
    next: usize,
    level: f32,
}

impl WaveHistory {
    pub(super) fn new() -> Self {
        Self {
            samples: [0.0; FX_BARS],
            next: 0,
            level: 0.0,
        }
    }

    pub(super) fn push(&mut self, raw: f32) -> f32 {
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

    pub(super) fn current(&self) -> f32 {
        self.level
    }

    /// Sample `age` frames back (0 is newest).
    pub(super) fn at(&self, age: usize) -> f32 {
        let age = age % FX_BARS;
        self.samples[(self.next + FX_BARS - 1 - age) % FX_BARS]
    }

    pub(super) fn reset(&mut self) {
        self.samples = [0.0; FX_BARS];
        self.next = 0;
        self.level = 0.0;
    }
}

/// Advance the full-area visualizer: 33 ms animation ticks while recording
/// and a slow 80 ms state check while idle, so no 30 Hz timer wakes the main
/// loop when voice input is not active.
pub(super) fn schedule_fx_tick(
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
