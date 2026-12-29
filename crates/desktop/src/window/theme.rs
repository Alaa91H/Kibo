use std::cell::RefCell;
use std::rc::Rc;

use gtk4::glib::{self, ControlFlow};

use crate::app::KeyboardApp;

/// Follow desktop light/dark changes while `keyboard.theme = system` when the
/// XDG desktop portal can answer color-scheme queries. Polls every 3 s (the
/// portal call is a small D-Bus read); without a portal it does nothing.
pub(crate) fn spawn_system_theme_watch(state: &Rc<RefCell<KeyboardApp>>) {
    if !crate::ui::portal_theme_available() {
        return;
    }
    let weak = Rc::downgrade(state);
    let mut last: Option<bool> = None;
    glib::timeout_add_seconds_local(3, move || {
        let Some(state) = weak.upgrade() else {
            return ControlFlow::Break;
        };
        let system = match state.try_borrow() {
            Ok(st) => st.config.keyboard.theme == "system",
            Err(_) => return ControlFlow::Continue,
        };
        // A fixed theme never asks the portal: skip the D-Bus round trip.
        if !system {
            last = None;
            return ControlFlow::Continue;
        }
        let light = crate::ui::system_prefers_light();
        let changed = last.is_some_and(|previous| previous != light);
        last = Some(light);
        if changed && let Ok(st) = state.try_borrow() {
            crate::settings::apply_visual(&st);
            st.emit(&format!(
                "VKBD theme system={}",
                if light { "light" } else { "dark" }
            ));
        }
        ControlFlow::Continue
    });
}
