//! Clipboard page scrolling helpers.

use super::*;

thread_local! {
    /// Vertical adjustment of the clipboard page's scrolling list, so
    /// physical arrow/Page keys can scroll it while the clipboard page is
    /// open. Cleared on every rebuild and on hide.
    pub(super) static CLIPBOARD_ADJ: std::cell::RefCell<Option<gtk::Adjustment>> =
        const { std::cell::RefCell::new(None) };
}

/// Scroll the open clipboard list by `delta` pixels. Returns true when the
/// clipboard scroller is active.
#[cfg(target_os = "windows")]
pub(crate) fn scroll_clipboard(delta: f64) -> bool {
    CLIPBOARD_ADJ.with(|slot| {
        if let Some(adj) = slot.borrow().as_ref() {
            adj.set_value(adj.value() + delta);
            true
        } else {
            false
        }
    })
}

/// Forget the previous clipboard adjustment before rows are rebuilt.
pub(crate) fn clear_clipboard_scroll() {
    CLIPBOARD_ADJ.with(|slot| {
        *slot.borrow_mut() = None;
    });
    crate::window::set_keyboard_scroll_capture(false);
}
