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
    let last_serial: Rc<Cell<u64>> = Rc::new(Cell::new(0));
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
        // Expand, collapse and hide/show place the window explicitly. Clear
        // the tracked size so the next tick records the new size without
        // anchoring it again to the old bottom edge.
        let serial = st.borrow().placement_serial;
        if serial != last_serial.replace(serial) {
            last_size.set((0, 0));
            return ControlFlow::Continue;
        }
        // First time the mapped window reports a real size: place it now. The
        // startup placement can run before GTK finishes layout (1x1 window), so
        // this is the reliable moment to apply the configured position.
        if !placed {
            #[cfg(not(target_os = "linux"))]
            {
                let (new_x, new_y, above) = {
                    let s = st.borrow();
                    let (x, y) = desired_position(&s.config.keyboard, width, height);
                    (x, y, s.config.keyboard.always_on_top)
                };
                let mut s = st.borrow_mut();
                crate::desktop::place_window(&s.window, new_x, new_y, width, height, above);
                s.x11_pos = (new_x, new_y);
                s.x11_placed = true;
                crate::translator::sync_bar(&mut s);
                crate::suggest_window::sync_position(&mut s);
                crate::clip_edit_panel::sync_panel(&s);
                println!(
                    "VKBD position mode={} x={new_x} y={new_y} pinned=0",
                    s.config.keyboard.position_mode
                );
                last_size.set((width, height));
                return ControlFlow::Continue;
            }
            #[cfg(target_os = "linux")]
            {
                last_size.set((width, height));
                return ControlFlow::Continue;
            }
        }
        let (previous_w, previous_h) = last_size.get();
        if previous_w == 0 || previous_h == 0 {
            last_size.set((width, height));
            return ControlFlow::Continue;
        }
        if (width, height) == (previous_w, previous_h) {
            return ControlFlow::Continue;
        }
        let (left, right, top, bottom, bottom_margin, mode) = {
            let s = st.borrow();
            let rect = crate::window::work_rect(s.config.keyboard.above_taskbar);
            let (left, right, top, bottom) =
                (rect.x, rect.x + rect.width, rect.y, rect.y + rect.height);
            (
                left,
                right,
                top,
                bottom,
                crate::window::effective_bottom_margin(&s.config.keyboard),
                s.config.keyboard.position_mode.clone(),
            )
        };
        // Fixed modes recompute from the pin/center rule for the new size;
        // free mode keeps the bottom edge where the user left it and only
        // moves left when a wider window would leave the monitor.
        let (new_x, new_y) = if mode == POSITION_FREE {
            // Keep the draggable window's bottom edge above the configured
            // bottom margin (the taskbar strip) when a page changes height.
            let bottom_edge = (bottom - bottom_margin.max(0)).max(top);
            let lowest = (bottom_edge - height).max(top);
            // When the window already sits flush on the taskbar edge (or was
            // just resized there), snap its bottom to that edge instead of
            // trusting the previous height, which may belong to an earlier
            // size pass. A window the user dragged upward keeps its bottom.
            let new_y = if y + height >= bottom_edge - 4 {
                (bottom_edge - height).clamp(top, lowest)
            } else {
                anchored_y(y, previous_h, height, top, bottom_edge)
            };
            (clamped_x(x, width, left, right), new_y)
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
