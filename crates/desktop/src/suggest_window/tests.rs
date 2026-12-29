use super::*;

#[test]
fn suggestion_strip_sits_centered_above_the_keyboard() {
    // 768 px wide keyboard at x=40, a 650x46 strip: centered at x=99,
    // bottom edge 6 px above the keyboard top (y=400 -> y=348).
    assert_eq!(position_above(40, 400, 768, 650, 46, 0), (99, 348));
    // Narrower two-suggestion strip stays centered as well.
    assert_eq!(position_above(40, 400, 768, 438, 46, 0), (205, 348));
    // Never above the monitor top.
    assert_eq!(position_above(40, 20, 768, 650, 46, 0), (99, 0));
}

#[test]
fn wayland_margins_center_and_stack_the_strip_above() {
    // Keyboard left margin 64, bottom margin 54, 768x260 keyboard and a
    // 438 px strip: left = 64 + (768 - 438) / 2 = 229,
    // bottom = 54 + 260 + 6 = 320.
    assert_eq!(wayland_margins(64, 54, 768, 260, 438), (229, 320));
}
