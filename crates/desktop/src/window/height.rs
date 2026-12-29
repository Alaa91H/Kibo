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

/// Horizontal position for a free-mode window whose width changed: keep the
/// left edge where the user placed it, but shift left if the wider window
/// would leave the monitor (`left..=right`).
pub(crate) fn clamped_x(old_x: i32, width: i32, left: i32, right: i32) -> i32 {
    let highest = (right - width).max(left);
    old_x.clamp(left, highest)
}

/// Keep the keyboard window's bottom edge fixed when the page content or a
/// key-size setting changes its height, and keep a free-mode window inside the
/// monitor when its width changes (key width above 100%). The timer sees the
/// new size and moves the window so it stays fully on screen instead of
/// growing off an edge. Wayland layer-shell already grows upward from its
/// bottom anchor, so only X11 needs the height anchor.
pub(crate) fn spawn_height_anchor(state: &Rc<RefCell<KeyboardApp>>) {
    let st = Rc::clone(state);
    let last_size: Rc<Cell<(i32, i32)>> = Rc::new(Cell::new((0, 0)));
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
        // from its bottom anchor, so skip the extra size query there.
        #[cfg(target_os = "linux")]
        if backend != BackendKind::X11Xtest {
            return ControlFlow::Continue;
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (backend, xid);
        let (width, height) = {
            let s = st.borrow();
            (s.window.width(), s.window.height())
        };
        if width < 2 || height < 2 {
            return ControlFlow::Continue;
        }
        let (previous_w, previous_h) = last_size.get();
        if !placed || previous_w == 0 || previous_h == 0 {
            last_size.set((width, height));
            return ControlFlow::Continue;
        }
        if (width, height) == (previous_w, previous_h) {
            return ControlFlow::Continue;
        }
        let (left, right, top, bottom, mode) = {
            let s = st.borrow();
            let (left, right, top, bottom) = match crate::app::monitor_geometry() {
                Some(area) => (
                    area.x(),
                    area.x() + area.width(),
                    area.y(),
                    area.y() + area.height(),
                ),
                None => (i32::MIN / 2, i32::MAX / 2, i32::MIN / 2, i32::MAX / 2),
            };
            (
                left,
                right,
                top,
                bottom,
                s.config.keyboard.position_mode.clone(),
            )
        };
        // Fixed modes recompute from the pin/center rule for the new size;
        // free mode keeps the bottom edge where the user left it and only
        // moves left when a wider window would leave the monitor.
        let (new_x, new_y) = if mode == POSITION_FREE {
            (
                clamped_x(x, width, left, right),
                anchored_y(y, previous_h, height, top, bottom),
            )
        } else {
            let s = st.borrow();
            desired_position(&s.config.keyboard, width, height)
        };
        if new_x == x && new_y == y {
            last_size.set((width, height));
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
                    last_size.set((width, height));
                    if mode != POSITION_FREE {
                        println!("VKBD position mode={mode} x={new_x} y={new_y} pinned=1");
                    }
                }
                Err(err) => eprintln!("vkbd: X11 size anchor failed: {err:#}"),
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            let mut s = st.borrow_mut();
            let above = s.config.keyboard.always_on_top;
            crate::desktop::place_window(&s.window, new_x, new_y, width, height, above);
            s.x11_pos = (new_x, new_y);
            s.x11_placed = true;
            last_size.set((width, height));
            crate::translator::sync_bar(&mut s);
            crate::suggest_window::sync_position(&mut s);
            if mode != POSITION_FREE {
                println!("VKBD position mode={mode} x={new_x} y={new_y} pinned=1");
            }
        }
        ControlFlow::Continue
    });
}
