//! Keyboard window placement for free, fixed bottom-center and custom pinned
//! positions. Pure geometry so the app and tests share one rule.
//!
//! `position_x` and `position_y` are percentages (0–100) of the free travel of
//! the keyboard top-left inside the monitor: 0 is the left/top screen edge,
//! 100 is the right/bottom screen edge after subtracting the keyboard size.
//! `center` is fixed at 50% horizontally and the bottom edge minus
//! `bottom_margin`; `free` starts in the same place but the user may drag it.

use crate::config::{POSITION_CENTER, POSITION_CUSTOM};

/// Monitor rectangle in screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

fn scale_percent(avail: i32, percent: u32) -> i32 {
    let avail = i64::from(avail.max(0));
    let percent = i64::from(percent.min(100));
    ((avail * percent + 50) / 100) as i32
}

/// Top-left position for the keyboard window.
///
/// `free` and `center` are horizontally centered with the bottom edge
/// `bottom_margin` pixels above the monitor bottom; `custom` uses the saved
/// percentages. The result always stays inside the monitor.
pub fn compute(
    mode: &str,
    pos_x: u32,
    pos_y: u32,
    window_w: i32,
    window_h: i32,
    monitor: MonitorRect,
    bottom_margin: i32,
) -> (i32, i32) {
    let window_w = window_w.max(1);
    let window_h = window_h.max(1);
    let avail_x = (monitor.width - window_w).max(0);
    let avail_y = (monitor.height - window_h).max(0);
    let (mut x, mut y) = if mode == POSITION_CUSTOM {
        (
            monitor.x + scale_percent(avail_x, pos_x),
            monitor.y + scale_percent(avail_y, pos_y),
        )
    } else {
        (
            monitor.x + avail_x / 2,
            monitor.y + monitor.height - window_h - bottom_margin.max(0),
        )
    };
    x = x.clamp(monitor.x, monitor.x + avail_x);
    y = y.clamp(monitor.y, monitor.y + avail_y);
    (x, y)
}

/// Convert a top-left window position into the saved percentages used by
/// `custom` mode (clamped to 0–100; centered when the axis has no travel).
pub fn pin_fractions(
    x: i32,
    y: i32,
    window_w: i32,
    window_h: i32,
    monitor: MonitorRect,
) -> (u32, u32) {
    let avail_x = (monitor.width - window_w.max(1)).max(0);
    let avail_y = (monitor.height - window_h.max(1)).max(0);
    let fraction = |delta: i32, avail: i32| -> u32 {
        if avail <= 0 {
            50
        } else {
            let value = (i64::from(delta) * 100 + i64::from(avail) / 2) / i64::from(avail);
            value.clamp(0, 100) as u32
        }
    };
    (
        fraction(x - monitor.x, avail_x),
        fraction(y - monitor.y, avail_y),
    )
}

/// True when dragging the keyboard window is allowed (only `free` mode).
pub fn is_draggable(mode: &str) -> bool {
    !matches!(mode, POSITION_CENTER | POSITION_CUSTOM)
}

#[cfg(test)]
mod tests;
