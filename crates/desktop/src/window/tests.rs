use super::*;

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
