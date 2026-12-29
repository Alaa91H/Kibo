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
