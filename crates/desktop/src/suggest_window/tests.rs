use super::*;

fn monitor(left: i32, top: i32, width: i32) -> MonitorBounds {
    MonitorBounds { left, top, width }
}

#[test]
fn suggestion_strip_sits_centered_above_the_keyboard() {
    // 768 px wide keyboard at x=40, a 650x46 strip: centered at x=99,
    // bottom edge 6 px above the keyboard top (y=400 -> y=348).
    assert_eq!(
        position_above(40, 400, 768, 650, 46, monitor(0, 0, 1920)),
        (99, 348)
    );
    // Narrower two-suggestion strip stays centered as well.
    assert_eq!(
        position_above(40, 400, 768, 438, 46, monitor(0, 0, 1920)),
        (205, 348)
    );
    // Never above the monitor top.
    assert_eq!(
        position_above(40, 20, 768, 650, 46, monitor(0, 0, 1920)),
        (99, 0)
    );
}

#[test]
fn suggestion_strip_wider_than_keyboard_stays_centered_and_on_screen() {
    // Default 469 px keyboard at x=725, 650x50 strip: centered at x=635
    // (90 px past the keyboard on both sides), bottom edge 6 px above y=662.
    assert_eq!(
        position_above(725, 662, 469, 650, 50, monitor(0, 0, 1920)),
        (635, 606)
    );
    // A keyboard pushed to the right edge clamps the strip inside the monitor.
    assert_eq!(
        position_above(1500, 662, 469, 650, 50, monitor(0, 0, 1920)),
        (1270, 606)
    );
    // A keyboard at the left edge clamps at the monitor left edge.
    assert_eq!(
        position_above(0, 662, 469, 650, 50, monitor(0, 0, 1920)),
        (0, 606)
    );
    // Secondary monitor with a non-zero origin: a keyboard there stays on its
    // own monitor instead of being clamped to the primary monitor.
    assert_eq!(
        position_above(1920, 662, 469, 650, 50, monitor(1920, 0, 1280)),
        (1920, 606)
    );
    assert_eq!(
        position_above(2500, 662, 469, 650, 50, monitor(1920, 0, 1280)),
        (2410, 606)
    );
    assert_eq!(
        position_above(3000, 662, 469, 650, 50, monitor(1920, 0, 1280)),
        (2550, 606)
    );
    // Unknown monitor: center without horizontal clamping.
    assert_eq!(
        position_above(725, 662, 469, 650, 50, monitor(0, 0, 0)),
        (635, 606)
    );
}

#[test]
fn wayland_margins_center_and_stack_the_strip_above() {
    // Keyboard left margin 64, bottom margin 54, 768x260 keyboard and a
    // 438 px strip: left = 64 + (768 - 438) / 2 = 229,
    // bottom = 54 + 260 + 6 = 320.
    assert_eq!(wayland_margins(64, 54, 768, 260, 438), (229, 320));
    // A wider-than-keyboard strip centers as far as the left screen edge
    // allows; with enough side margin it centers fully.
    assert_eq!(wayland_margins(24, 54, 469, 260, 650), (0, 320));
    assert_eq!(wayland_margins(200, 54, 469, 260, 650), (110, 320));
}
