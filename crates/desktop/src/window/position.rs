use super::*;

pub(crate) fn monitor_rect() -> MonitorRect {
    match crate::app::monitor_geometry() {
        Some(area) => MonitorRect {
            x: area.x(),
            y: area.y(),
            width: area.width(),
            height: area.height(),
        },
        None => MonitorRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
    }
}

/// Placement rectangle: the Windows work area (monitor without the taskbar)
/// when `above_taskbar` is on, otherwise the full monitor.
pub(crate) fn work_rect(above_taskbar: bool) -> MonitorRect {
    if above_taskbar {
        #[cfg(target_os = "windows")]
        if let Some((x, y, width, height)) = platform::work_area() {
            return MonitorRect {
                x,
                y,
                width,
                height,
            };
        }
    }
    let _ = above_taskbar;
    monitor_rect()
}

/// Bottom margin used for placement. When the keyboard is kept above the
/// taskbar and a work area is available, it sits directly on the taskbar
/// edge (margin 0); otherwise the configured bottom margin applies.
pub(crate) fn effective_bottom_margin(config: &domain::config::KeyboardConfig) -> i32 {
    if config.above_taskbar {
        #[cfg(target_os = "windows")]
        if platform::work_area().is_some() {
            return 0;
        }
    }
    config.bottom_margin
}

/// Keep a restored top-left position fully inside the monitor rectangle.
pub(crate) fn clamp_top_left(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    monitor: MonitorRect,
) -> (i32, i32) {
    let max_x = (monitor.x + monitor.width - width.max(1)).max(monitor.x);
    let max_y = (monitor.y + monitor.height - height.max(1)).max(monitor.y);
    (x.clamp(monitor.x, max_x), y.clamp(monitor.y, max_y))
}

/// Top-left position selected by the current position mode and window size.
pub(crate) fn desired_position(
    config: &domain::config::KeyboardConfig,
    width: i32,
    height: i32,
) -> (i32, i32) {
    placement::compute(
        &config.position_mode,
        config.position_x,
        config.position_y,
        width.max(1),
        height.max(1),
        work_rect(config.above_taskbar),
        effective_bottom_margin(config),
    )
}

/// Apply the configured keyboard position to the live window. X11 moves the
/// window to the computed top-left; Wayland layer-shell updates the left and
/// bottom margins for `center`/`custom` (free mode keeps the dragged margins).
/// Logs `VKBD position mode=... x=... y=... pinned=...` when it moves.
pub(crate) fn apply_position(state: &Rc<RefCell<KeyboardApp>>, force: bool) {
    apply_position_live(&mut state.borrow_mut(), force);
}

/// Same as `apply_position` for callers that already hold a mutable borrow
/// (reset and undo in `settings.rs`).
pub(crate) fn apply_position_live(s: &mut KeyboardApp, force: bool) {
    let mode = s.config.keyboard.position_mode.clone();
    let (width, height) = (s.window.width().max(1), s.window.height().max(1));
    // Before the first layout pass GTK reports a 1x1 window; placing it with
    // that size would push the keyboard off screen. Wait for the mapped size.
    if width < 4 || height < 4 {
        return;
    }
    #[cfg(target_os = "linux")]
    match s.backend {
        BackendKind::X11Xtest => {
            if !s.x11_placed {
                return;
            }
            if !force && mode == POSITION_FREE {
                return;
            }
            let Some(xid) = s.xid else { return };
            let (x, y) = desired_position(&s.config.keyboard, width, height);
            if !force && (x, y) == s.x11_pos {
                return;
            }
            match x11::place_x11(xid, x, y) {
                Ok(()) => {
                    s.x11_pos = (x, y);
                    crate::suggest_window::sync_position(s);
                    println!(
                        "VKBD position mode={mode} x={x} y={y} pinned={}",
                        u8::from(mode != POSITION_FREE)
                    );
                }
                Err(err) => eprintln!("vkbd: position move failed: {err:#}"),
            }
        }
        BackendKind::WaylandVkbd => {
            if mode == POSITION_FREE {
                return;
            }
            let monitor = monitor_rect();
            let (x, y) = desired_position(&s.config.keyboard, width, height);
            let side = (x - monitor.x).max(0);
            let bottom = (monitor.y + monitor.height - (y + height)).max(0);
            if !force && (side, bottom) == (s.wayland_side, s.wayland_bottom) {
                return;
            }
            s.wayland_side = side;
            s.wayland_bottom = bottom;
            s.window.set_margin(Edge::Left, side);
            s.window.set_margin(Edge::Bottom, bottom);
            crate::suggest_window::sync_position(s);
            println!(
                "VKBD position mode={mode} side_margin={side} bottom_margin={bottom} pinned={}",
                u8::from(mode != POSITION_FREE)
            );
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        if mode == POSITION_FREE && !force && s.x11_placed {
            return;
        }
        let (x, y) = desired_position(&s.config.keyboard, width, height);
        if !force && s.x11_placed && (x, y) == s.x11_pos {
            return;
        }
        let above = s.config.keyboard.always_on_top;
        crate::desktop::place_window(&s.window, x, y, width, height, above);
        s.x11_pos = (x, y);
        s.x11_placed = true;
        crate::translator::sync_bar(s);
        crate::suggest_window::sync_position(s);
        crate::clip_edit_panel::sync_panel(s);
        println!(
            "VKBD position mode={mode} x={x} y={y} pinned={}",
            u8::from(mode != POSITION_FREE)
        );
    }
}

/// Convert the live window position to custom-mode percentages (0–100), or
/// `None` when the monitor geometry is unavailable.
pub(crate) fn pin_current_position(state: &Rc<RefCell<KeyboardApp>>) -> Option<(u32, u32)> {
    let s = state.borrow();
    let area = crate::app::monitor_geometry()?;
    let monitor = MonitorRect {
        x: area.x(),
        y: area.y(),
        width: area.width(),
        height: area.height(),
    };
    #[cfg(target_os = "linux")]
    let (x, y) = match s.backend {
        BackendKind::X11Xtest => s.x11_pos,
        _ => (
            monitor.x + s.wayland_side,
            monitor.y + monitor.height - s.wayland_bottom - s.window.height().max(1),
        ),
    };
    #[cfg(not(target_os = "linux"))]
    let (x, y) = {
        let _ = s.backend;
        s.x11_pos
    };
    Some(placement::pin_fractions(
        x,
        y,
        s.window.width().max(1),
        s.window.height().max(1),
        monitor,
    ))
}

#[cfg(target_os = "linux")]
pub(crate) fn on_x11_map(state: &Rc<RefCell<KeyboardApp>>) {
    let (xid, above) = {
        let s = state.borrow();
        (s.xid, s.config.keyboard.always_on_top)
    };
    let Some(_xid) = xid else {
        eprintln!("vkbd: window mapped without an X11 window id");
        return;
    };
    let st = Rc::clone(state);
    glib::timeout_add_local_once(Duration::from_millis(120), move || {
        let (xid, width, height, margin, placed, restore) = {
            let s = st.borrow();
            (
                s.xid,
                s.window.width(),
                s.window.height(),
                s.config.keyboard.bottom_margin,
                s.x11_placed,
                s.x11_restore_focus,
            )
        };
        let Some(xid) = xid else { return };
        // Free mode computes the start position on the first map only; later
        // maps (hide then show) keep where the user dragged the window. Fixed
        // center/custom modes recompute on every map so the pin always holds.
        let first_map = !placed;
        let (x, y) = {
            let s = st.borrow();
            if placed && (s.config.keyboard.position_mode == POSITION_FREE || s.expanded) {
                s.x11_pos
            } else {
                desired_position(&s.config.keyboard, width, height)
            }
        };
        let _ = margin;
        {
            let mut s = st.borrow_mut();
            s.x11_pos = (x, y);
            s.x11_placed = true;
            s.x11_restore_focus = None;
        }
        if let Err(err) = x11::apply_x11_hints(xid, above, first_map) {
            eprintln!("vkbd: X11 hints failed: {err:#}");
        }
        if let Err(err) = x11::place_x11(xid, x, y) {
            eprintln!("vkbd: X11 place lost: {err:#}");
        }
        crate::suggest_window::sync_window(&st);
        if let Some(previous) = restore {
            match x11::activate_window(previous) {
                Ok(()) => println!("VKBD x11 focus_restored window={previous}"),
                Err(err) => eprintln!("vkbd: X11 focus restore failed: {err:#}"),
            }
        }
        println!("VKBD x11 xid={xid} x={x} y={y} size={width}x{height}");
        {
            let s = st.borrow();
            println!(
                "VKBD position mode={} x={x} y={y} pinned={}",
                s.config.keyboard.position_mode,
                u8::from(s.config.keyboard.position_mode != POSITION_FREE)
            );
        }
        // The window manager may still be processing the map; re-apply once
        // shortly after so hints and position stick.
        let st2 = Rc::clone(&st);
        glib::timeout_add_local_once(Duration::from_millis(300), move || {
            let (xid, x, y) = {
                let s = st2.borrow();
                (s.xid, s.x11_pos.0, s.x11_pos.1)
            };
            let Some(xid) = xid else { return };
            if let Err(err) = x11::apply_x11_hints(xid, above, first_map) {
                eprintln!("vkbd: X11 hints failed: {err:#}");
            }
            if let Err(err) = x11::place_x11(xid, x, y) {
                eprintln!("vkbd: X11 place lost: {err:#}");
            }
            crate::suggest_window::sync_window(&st2);
        });
    });
}
