use super::*;

/// Vertical position for a window whose height changed while its bottom edge
/// stays where it was, clamped inside the monitor (`top..=bottom`).
pub(crate) fn anchored_y(
    old_y: i32,
    old_height: i32,
    new_height: i32,
    top: i32,
    bottom: i32,
) -> i32 {
    let keep_bottom = old_y + old_height - new_height;
    let lowest = (bottom - new_height).max(top);
    keep_bottom.clamp(top, lowest)
}

/// Keep the X11 keyboard window's bottom edge fixed when the page content
/// changes the window height (emoji page, status line, ...): the timer sees
/// the new height and moves the window so it stays fully on screen instead
/// of growing off the bottom edge. Wayland layer-shell already grows upward
/// from its bottom anchor, so only X11 needs this.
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

pub(crate) fn spawn_height_anchor(state: &Rc<RefCell<KeyboardApp>>) {
    let st = Rc::clone(state);
    let last_height: Rc<Cell<i32>> = Rc::new(Cell::new(0));
    glib::timeout_add_local(Duration::from_millis(100), move || {
        let (backend, placed, xid, x, y, translator_open) = {
            let s = st.borrow();
            (
                s.backend,
                s.x11_placed,
                s.xid,
                s.x11_pos.0,
                s.x11_pos.1,
                s.translator_open,
            )
        };
        if translator_open {
            crate::translator::sync_bar(&mut st.borrow_mut());
        }
        crate::suggest_window::sync_window(&st);
        // Only X11 needs the height anchor; Wayland layer-shell grows upward
        // from its bottom anchor, so skip the extra height query there.
        #[cfg(target_os = "linux")]
        if backend != BackendKind::X11Xtest {
            return ControlFlow::Continue;
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (backend, xid);
        let height = st.borrow().window.height();
        if height < 2 {
            return ControlFlow::Continue;
        }
        let previous = last_height.get();
        if !placed || previous == 0 {
            last_height.set(height);
            return ControlFlow::Continue;
        }
        if height == previous {
            return ControlFlow::Continue;
        }
        let (top, bottom, mode) = {
            let s = st.borrow();
            let bounds = match crate::app::monitor_geometry() {
                Some(area) => (area.y(), area.y() + area.height()),
                None => (i32::MIN / 2, i32::MAX / 2),
            };
            (bounds.0, bounds.1, s.config.keyboard.position_mode.clone())
        };
        // Fixed modes recompute from the pin/center rule for the new height;
        // free mode keeps the bottom edge where the user left it.
        let (new_x, new_y) = if mode == POSITION_FREE {
            (x, anchored_y(y, previous, height, top, bottom))
        } else {
            let s = st.borrow();
            desired_position(&s.config.keyboard, s.window.width().max(1), height)
        };
        if new_x == x && new_y == y {
            last_height.set(height);
            return ControlFlow::Continue;
        }
        #[cfg(target_os = "linux")]
        {
            let Some(xid) = xid else {
                return ControlFlow::Continue;
            };
            match x11::place_x11(xid, new_x, new_y) {
                Ok(()) => {
                    st.borrow_mut().x11_pos = (new_x, new_y);
                    crate::suggest_window::sync_window(&st);
                    last_height.set(height);
                    if mode != POSITION_FREE {
                        println!("VKBD position mode={mode} x={new_x} y={new_y} pinned=1");
                    }
                }
                Err(err) => eprintln!("vkbd: X11 height anchor failed: {err:#}"),
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            let mut s = st.borrow_mut();
            let width = s.window.width().max(1);
            let above = s.config.keyboard.always_on_top;
            crate::desktop::place_window(&s.window, new_x, new_y, width, height, above);
            s.x11_pos = (new_x, new_y);
            s.x11_placed = true;
            last_height.set(height);
            crate::translator::sync_bar(&mut s);
            crate::suggest_window::sync_position(&mut s);
            if mode != POSITION_FREE {
                println!("VKBD position mode={mode} x={new_x} y={new_y} pinned=1");
            }
        }
        ControlFlow::Continue
    });
}
