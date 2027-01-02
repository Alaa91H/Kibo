use super::*;

#[cfg(any(target_os = "windows", test))]
#[test]
fn auto_show_opens_on_click_or_new_text_focus_only() {
    let mut tracker = AutoShowTracker::default();
    // Shown ticks keep the tracker idle even with a text field focused.
    assert!(!tracker.observe(true, true, true));
    // Hiding with X while the same field still has focus must not reopen it.
    assert!(!tracker.observe(false, true, false));
    assert!(!tracker.observe(false, true, false));
    // A fresh click on that same text field opens the keyboard once.
    assert!(tracker.observe(false, true, true));
    assert!(!tracker.observe(false, true, false));
    // Moving focus from a non-text control to a text field opens it.
    let mut tracker = AutoShowTracker::default();
    assert!(!tracker.observe(true, false, false));
    assert!(!tracker.observe(false, false, false));
    assert!(tracker.observe(false, true, false));
    assert!(!tracker.observe(false, true, false));
    // A click on non-text content is ignored; a later text focus still opens.
    let mut tracker = AutoShowTracker::default();
    assert!(!tracker.observe(false, false, true));
    assert!(tracker.observe(false, true, false));
    // First hidden poll accepts a click that happened right after hiding.
    let mut tracker = AutoShowTracker::default();
    assert!(!tracker.observe(true, false, false));
    assert!(tracker.observe(false, true, true));
}

#[cfg(target_os = "linux")]
#[test]
fn drag_offsets_map_to_backends() {
    use platform::inject::BackendKind;
    assert_eq!(
        drag_target_offset(BackendKind::X11Xtest, 40, -30),
        (40, -30)
    );
    assert_eq!(
        drag_target_offset(BackendKind::WaylandVkbd, 40, -30),
        (40, 30)
    );
}

#[test]
fn clamped_x_keeps_a_free_window_inside_the_monitor() {
    assert_eq!(clamped_x(100, 400, 0, 1920), 100);
    assert_eq!(clamped_x(1700, 400, 0, 1920), 1520);
    assert_eq!(clamped_x(100, 3000, 0, 1920), 0);
    assert_eq!(clamped_x(-50, 400, 0, 1920), 0);
}

#[test]
fn restored_top_left_stays_inside_the_work_area() {
    let monitor = MonitorRect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1040,
    };
    assert_eq!(clamp_top_left(300, 120, 469, 358, monitor), (300, 120));
    assert_eq!(clamp_top_left(-50, 900, 469, 358, monitor), (0, 682));
    assert_eq!(clamp_top_left(1900, 120, 469, 358, monitor), (1451, 120));
}

#[test]
fn in_place_resize_keeps_free_anchor_and_fixed_rules() {
    let monitor = MonitorRect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1040,
    };
    let config = domain::config::KeyboardConfig {
        position_mode: POSITION_FREE.to_string(),
        ..Default::default()
    };
    // Free mode away from the bottom: height change keeps the bottom edge.
    assert_eq!(
        resize_top_left(
            &config,
            false,
            true,
            (300, 300, 469, 358),
            (669, 500),
            monitor,
            24
        ),
        (300, 158)
    );
    // Free mode flush above the taskbar: shrinking keeps it flush.
    assert_eq!(
        resize_top_left(
            &config,
            false,
            true,
            (300, 658, 469, 358),
            (469, 420),
            monitor,
            24
        ),
        (300, 596)
    );
    // A wider window near the right edge is clamped back into the monitor.
    assert_eq!(
        resize_top_left(
            &config,
            false,
            true,
            (1451, 658, 469, 358),
            (900, 420),
            monitor,
            24
        ),
        (1020, 596)
    );
    // Expanded mode keeps its bottom-centre anchor.
    assert_eq!(
        resize_top_left(
            &config,
            true,
            true,
            (8, 616, 1904, 400),
            (1200, 300),
            monitor,
            24
        ),
        (360, 716)
    );
    // Fixed centre recomputes from the monitor and bottom margin.
    let center = domain::config::KeyboardConfig {
        position_mode: domain::config::POSITION_CENTER.to_string(),
        ..Default::default()
    };
    assert_eq!(
        resize_top_left(
            &center,
            false,
            true,
            (0, 0, 469, 358),
            (600, 400),
            monitor,
            24
        ),
        (660, 616)
    );
}

#[test]
fn anchored_y_keeps_the_bottom_edge_and_clamps_to_the_monitor() {
    // Letter page 260 px at y=416; the emoji page grows to 364 px:
    // the bottom edge 676 stays, so the window rises to y=312.
    assert_eq!(anchored_y(416, 260, 364, 0, 700), 312);
    // Back to the shorter page: the window returns to its old place.
    assert_eq!(anchored_y(312, 364, 260, 0, 700), 416);
    // A dragged window near the top never leaves the monitor.
    assert_eq!(anchored_y(10, 260, 364, 0, 700), 0);
    // A taller window than the monitor still starts at the top.
    assert_eq!(anchored_y(20, 100, 800, 0, 700), 0);
}
