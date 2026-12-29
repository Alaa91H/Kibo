//! Shared keyboard window metrics.
//!
//! `keyboard.window_width` and `keyboard.window_height` describe the root
//! content area. The root box adds `WINDOW_MARGIN` on every side, and these
//! helpers are the single place that turns a configured content size into the
//! outer window size and applies it to the keyboard widgets.

use gtk4::prelude::*;
use gtk4::{ApplicationWindow, Box as GtkBox};

/// Space between the keyboard window edge and its content, on every side.
pub(crate) const WINDOW_MARGIN: i32 = 4;

/// Width available to the key boxes: the full configured root content width.
pub(crate) fn content_width(window_width: u32) -> f32 {
    (window_width as f32).max(1.0)
}

/// Outer window size for a configured keyboard content size.
pub(crate) fn window_outer_size(width: u32, height: u32) -> (i32, i32) {
    let margin = WINDOW_MARGIN * 2;
    (width as i32 + margin, height as i32 + margin)
}

/// Apply one configured content size to the keyboard root, the translation
/// bar width and the main window default size.
pub(crate) fn apply_keyboard_size(
    window: &ApplicationWindow,
    root: &GtkBox,
    translate_root: &GtkBox,
    width: u32,
    height: u32,
) {
    root.set_size_request(width as i32, height as i32);
    translate_root.set_size_request(width as i32, -1);
    let (window_w, window_h) = window_outer_size(width, height);
    window.set_default_size(window_w, window_h);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_window_is_content_plus_one_margin_per_side() {
        assert_eq!(content_width(461), 461.0);
        assert_eq!(window_outer_size(461, 156), (469, 164));
        assert_eq!(content_width(0), 1.0);
    }
}
