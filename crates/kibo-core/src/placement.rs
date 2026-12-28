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
mod tests {
    use super::*;

    const MON: MonitorRect = MonitorRect {
        x: 0,
        y: 0,
        width: 1100,
        height: 700,
    };

    #[test]
    fn center_and_free_are_bottom_centered_with_margin() {
        let (x, y) = compute("center", 10, 10, 784, 268, MON, 24);
        assert_eq!(x, (1100 - 784) / 2);
        assert_eq!(y, 700 - 268 - 24);
        let (fx, fy) = compute("free", 0, 0, 784, 268, MON, 24);
        assert_eq!((fx, fy), (x, y));
        // A bottom margin larger than the monitor still keeps the window visible
        // (clamped at the top edge, the largest margin that fits on screen).
        let (_, y) = compute("center", 50, 50, 784, 268, MON, 5000);
        assert_eq!(y, 0);
        // Offset monitor origins are respected.
        let offset = MonitorRect {
            x: 100,
            y: 50,
            width: 1100,
            height: 700,
        };
        let (x, y) = compute("center", 50, 50, 784, 268, offset, 24);
        assert_eq!((x, y), (100 + (1100 - 784) / 2, 50 + 700 - 268 - 24));
    }

    #[test]
    fn custom_uses_percentage_of_free_travel_and_clamps() {
        let (x, y) = compute("custom", 50, 50, 784, 268, MON, 24);
        assert_eq!(x, (1100 - 784) / 2);
        assert_eq!(y, (700 - 268) / 2);
        assert_eq!(compute("custom", 0, 0, 784, 268, MON, 24), (0, 0));
        assert_eq!(
            compute("custom", 100, 100, 784, 268, MON, 24),
            (1100 - 784, 700 - 268)
        );
        // Values beyond 100 are clamped instead of leaving the monitor.
        assert_eq!(
            compute("custom", 150, 150, 784, 268, MON, 24),
            (1100 - 784, 700 - 268)
        );
        // A window bigger than the monitor stays at its origin.
        assert_eq!(compute("center", 50, 50, 1400, 900, MON, 0), (0, 0));
    }

    #[test]
    fn pin_fractions_round_trip_custom_positions() {
        for (px, py) in [(0, 0), (50, 50), (100, 100), (25, 80)] {
            let (x, y) = compute("custom", px, py, 784, 268, MON, 24);
            let (rx, ry) = pin_fractions(x, y, 784, 268, MON);
            let (x2, y2) = compute("custom", rx, ry, 784, 268, MON, 24);
            assert_eq!((x, y), (x2, y2), "percent {px},{py}");
        }
        // Off-monitor positions clamp to the nearest edge.
        assert_eq!(pin_fractions(-500, 5000, 784, 268, MON), (0, 100));
        // No travel: both axes report 50%.
        assert_eq!(pin_fractions(10, 20, 1200, 800, MON), (50, 50));
    }

    #[test]
    fn only_free_mode_allows_dragging() {
        assert!(is_draggable("free"));
        assert!(!is_draggable("center"));
        assert!(!is_draggable("custom"));
    }
}
