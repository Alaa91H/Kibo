//! Suggestion strip in its own non-focusable window above the keyboard.
//!
//! Keeping the strip out of the keyboard window means suggestions never
//! change the keyboard height or push the keys, and they always sit above the
//! top toolbar. The window follows the keyboard on moves, drags, height
//! changes and Wayland margin updates.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
#[cfg(target_os = "linux")]
use gtk4_layer_shell::{Edge, LayerShell as _};
#[cfg(target_os = "linux")]
use platform::inject::BackendKind;

use crate::app::KeyboardApp;

/// Gap between the suggestions window and the top of the keyboard.
pub(crate) const GAP_PX: i32 = 6;

/// Monitor rectangle used to clamp the suggestion strip. A zero width means
/// no monitor was found, so the strip is centered without horizontal clamping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MonitorBounds {
    pub left: i32,
    pub top: i32,
    pub width: i32,
}

/// Position of the suggestion strip above the keyboard: centered on the
/// keyboard, its bottom edge `GAP_PX` above the keyboard top, clamped inside
/// the monitor bounds so a strip wider than the keyboard stays on screen.
pub(crate) fn position_above(
    keyboard_x: i32,
    keyboard_y: i32,
    keyboard_w: i32,
    strip_w: i32,
    strip_h: i32,
    monitor: MonitorBounds,
) -> (i32, i32) {
    let centered = keyboard_x + (keyboard_w - strip_w) / 2;
    let x = if monitor.width > 0 {
        let max_x = monitor.left + (monitor.width - strip_w).max(0);
        centered.clamp(monitor.left, max_x)
    } else {
        centered
    };
    let y = (keyboard_y - strip_h - GAP_PX).max(monitor.top);
    (x, y)
}

/// Monitor that contains the keyboard window's center point.
fn keyboard_monitor(st: &KeyboardApp) -> MonitorBounds {
    let keyboard_w = st.window.width().max(1);
    let keyboard_h = st.window.height().max(1);
    let center_x = st.x11_pos.0 + keyboard_w / 2;
    let center_y = st.x11_pos.1 + keyboard_h / 2;
    crate::app::monitor_geometry_at(center_x, center_y)
        .map(|area| MonitorBounds {
            left: area.x(),
            top: area.y(),
            width: area.width(),
        })
        .unwrap_or(MonitorBounds {
            left: 0,
            top: 0,
            width: 0,
        })
}

/// Wayland layer-shell margins for a strip centered above the keyboard. The
/// strip is anchored to the left edge, so a wider-than-keyboard strip centers
/// as far as the screen's left edge allows.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn wayland_margins(
    keyboard_side: i32,
    keyboard_bottom: i32,
    keyboard_w: i32,
    keyboard_h: i32,
    strip_w: i32,
) -> (i32, i32) {
    let left = (keyboard_side + (keyboard_w - strip_w) / 2).max(0);
    let bottom = keyboard_bottom + keyboard_h.max(1) + GAP_PX;
    (left, bottom)
}

/// Show or hide the suggestion strip. Showing is deferred to the main loop
/// because realizing the window updates `suggest_xid` in the app state, and
/// callers such as `assist::refresh` already hold a mutable borrow.
pub(crate) fn update_visibility(st: &mut KeyboardApp, visible: bool) {
    st.suggest_bar.set_visible(visible);
    if !visible {
        st.suggest_window.set_visible(false);
        // Force the next show to place the strip again: the window manager
        // may map it at a new default position after it was hidden.
        st.suggest_placed = false;
        return;
    }
    if !st.suggest_window.is_visible() {
        schedule_show();
    }
    schedule_refresh();
}

fn schedule_show() {
    glib::idle_add_local_once(|| {
        crate::ui_events::with_app(|state| {
            let (window, activate_x11) = {
                let Ok(st) = state.try_borrow_mut() else {
                    schedule_show();
                    return;
                };
                #[cfg(target_os = "linux")]
                let mut st = st;
                // Do not use the child's `is_visible()`: GTK reports a child
                // of a hidden toplevel as not visible even after
                // `set_visible(true)`. The suggestion list is the state that
                // decides whether the strip belongs on screen.
                if st.engine.suggestions().is_empty() || st.suggest_window.is_visible() {
                    return;
                }
                #[cfg(target_os = "linux")]
                let wayland = st.backend == BackendKind::WaylandVkbd;
                #[cfg(target_os = "linux")]
                if !wayland {
                    remember_overlay_focus(&mut st);
                }
                #[cfg(not(target_os = "linux"))]
                let wayland = true;
                (st.suggest_window.clone(), wayland)
            };
            #[cfg(target_os = "linux")]
            {
                // X11: map without `present()`, which asks the window manager
                // to focus the strip and steals focus from the focused app.
                window.set_visible(true);
                if activate_x11 {
                    window.present();
                }
            }
            #[cfg(not(target_os = "linux"))]
            {
                let _ = activate_x11;
                crate::desktop::show_no_focus(&window, true);
            }
            // The realize handler has run by now; place and schedule a second
            // sync once GTK has allocated the new width and height.
            if let Ok(mut st) = state.try_borrow_mut() {
                sync_position(&mut st);
            }
            schedule_refresh();
        });
    });
}

/// Re-place the strip soon after suggestions change or the keyboard moves.
pub(crate) fn schedule_refresh() {
    glib::timeout_add_local_once(Duration::from_millis(25), || {
        crate::ui_events::with_app(|state| {
            if let Ok(mut st) = state.try_borrow_mut()
                && !st.engine.suggestions().is_empty()
            {
                sync_position(&mut st);
            }
        });
    });
}

/// Sync the strip window with the current keyboard geometry.
pub(crate) fn sync_window(state: &Rc<RefCell<KeyboardApp>>) {
    if let Ok(mut st) = state.try_borrow_mut()
        && !st.engine.suggestions().is_empty()
    {
        sync_position(&mut st);
    }
}

/// Sync the strip position with the keyboard position and size.
pub(crate) fn sync_position(st: &mut KeyboardApp) {
    if st.engine.suggestions().is_empty() {
        return;
    }
    let keyboard_w = st.window.width().max(1);
    #[cfg(target_os = "linux")]
    match st.backend {
        BackendKind::WaylandVkbd => {
            let keyboard_h = st.window.height().max(1);
            let strip_w = st.suggest_window.width().max(1);
            let (left, bottom) = wayland_margins(
                st.wayland_side,
                st.wayland_bottom,
                keyboard_w,
                keyboard_h,
                strip_w,
            );
            if (left, bottom) == st.suggest_pos && st.suggest_placed {
                return;
            }
            let strip_h = st.suggest_window.height().max(1);
            st.suggest_window.set_margin(Edge::Left, left);
            st.suggest_window.set_margin(Edge::Bottom, bottom);
            st.suggest_pos = (left, bottom);
            st.suggest_placed = true;
            st.emit(&format!(
                "VKBD suggest window mode=layer-shell side_margin={left} bottom_margin={bottom} size={strip_w}x{strip_h}"
            ));
        }
        BackendKind::X11Xtest => {
            let Some(xid) = st.suggest_xid else {
                return;
            };
            let strip_w = st.suggest_window.width().max(1);
            let strip_h = st.suggest_window.height();
            if strip_h < 2 {
                return;
            }
            let monitor = keyboard_monitor(st);
            let (x, y) = position_above(
                st.x11_pos.0,
                st.x11_pos.1,
                keyboard_w,
                strip_w,
                strip_h,
                monitor,
            );
            if (x, y) == st.suggest_pos && st.suggest_placed {
                return;
            }
            match crate::x11::place_x11(xid, x, y) {
                Ok(()) => {
                    st.suggest_pos = (x, y);
                    st.suggest_placed = true;
                    st.emit(&format!(
                        "VKBD suggest window mode=x11 x={x} y={y} size={strip_w}x{strip_h}"
                    ));
                }
                Err(err) => eprintln!("vkbd: suggestion window move failed: {err:#}"),
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = &st.backend;
        let strip_w = st.suggest_window.width().max(1);
        let strip_h = st.suggest_window.height();
        if strip_h < 2 {
            return;
        }
        let monitor = keyboard_monitor(st);
        let (x, y) = position_above(
            st.x11_pos.0,
            st.x11_pos.1,
            keyboard_w,
            strip_w,
            strip_h,
            monitor,
        );
        if (x, y) == st.suggest_pos && st.suggest_placed {
            return;
        }
        let above = st.config.keyboard.always_on_top;
        crate::desktop::place_window(&st.suggest_window, x, y, strip_w, strip_h, above);
        st.suggest_pos = (x, y);
        st.suggest_placed = true;
        st.emit(&format!(
            "VKBD suggest window mode=native x={x} y={y} size={strip_w}x{strip_h}"
        ));
    }
}

/// Center point of a suggestion button in the keyboard window's coordinate
/// space, so test geometry clicks (keyboard origin + point) land on the strip
/// even though the strip is a separate window above the keyboard.
pub(crate) fn button_point_in_keyboard(
    st: &KeyboardApp,
    button: &gtk4::Button,
) -> Option<(f64, f64)> {
    let bounds = button.compute_bounds(&st.suggest_bar)?;
    if bounds.width() < 4.0 || bounds.height() < 4.0 {
        return None;
    }
    let center = gtk4::graphene::Point::new(bounds.width() / 2.0, bounds.height() / 2.0);
    let point = button.compute_point(&st.suggest_window, &center)?;
    let local_x = f64::from(point.x());
    let local_y = f64::from(point.y());
    let strip_w = st.suggest_window.width().max(st.suggest_bar.width()).max(1);
    let strip_h = st.suggest_window.height().max(1);
    #[cfg(target_os = "linux")]
    match st.backend {
        BackendKind::WaylandVkbd => {
            let keyboard_w = st.window.width().max(1);
            let keyboard_h = st.window.height().max(1);
            let left = wayland_margins(
                st.wayland_side,
                st.wayland_bottom,
                keyboard_w,
                keyboard_h,
                strip_w,
            )
            .0;
            let x = f64::from(left - st.wayland_side) + local_x;
            let y = -f64::from(GAP_PX + strip_h) + local_y;
            Some((x, y))
        }
        BackendKind::X11Xtest => {
            let monitor = keyboard_monitor(st);
            let (sx, sy) = if st.suggest_placed {
                st.suggest_pos
            } else {
                position_above(
                    st.x11_pos.0,
                    st.x11_pos.1,
                    st.window.width().max(1),
                    strip_w,
                    strip_h,
                    monitor,
                )
            };
            Some((
                f64::from(sx - st.x11_pos.0) + local_x,
                f64::from(sy - st.x11_pos.1) + local_y,
            ))
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = &st.backend;
        let monitor = keyboard_monitor(st);
        let (sx, sy) = if st.suggest_placed {
            st.suggest_pos
        } else {
            position_above(
                st.x11_pos.0,
                st.x11_pos.1,
                st.window.width().max(1),
                strip_w,
                strip_h,
                monitor,
            )
        };
        Some((
            f64::from(sx - st.x11_pos.0) + local_x,
            f64::from(sy - st.x11_pos.1) + local_y,
        ))
    }
}

/// Remember which foreign window had focus before an overlay (suggestion
/// strip or translation bar) is mapped, so it can be activated again if the
/// window manager still gives the overlay focus.
#[cfg(target_os = "linux")]
pub(crate) fn remember_overlay_focus(st: &mut KeyboardApp) {
    let Some(active) = crate::x11::active_window() else {
        return;
    };
    if ![st.xid, st.translate_xid, st.suggest_xid].contains(&Some(active)) {
        st.overlay_restore_focus = Some(active);
    }
}

/// Put focus back on the app that had it before the overlay mapped, but only
/// when the overlay itself is still the active window (never steal focus from
/// a window the user chose in the meantime).
#[cfg(target_os = "linux")]
pub(crate) fn restore_overlay_focus(st: &mut KeyboardApp, overlay_xid: u32) {
    let Some(previous) = st.overlay_restore_focus.take() else {
        return;
    };
    if crate::x11::active_window() != Some(overlay_xid) {
        return;
    }
    match crate::x11::activate_window(previous) {
        Ok(()) => st.emit(&format!(
            "VKBD x11 overlay_focus_restored window={previous}"
        )),
        Err(err) => eprintln!("vkbd: overlay focus restore failed: {err:#}"),
    }
}

/// X11 map handler for the suggestion strip: no-focus, above window and
/// placed above the keyboard.
#[cfg(target_os = "linux")]
pub(crate) fn on_x11_map(state: &Rc<RefCell<KeyboardApp>>) {
    let st = Rc::clone(state);
    glib::timeout_add_local_once(Duration::from_millis(120), move || {
        let xid = st.borrow().suggest_xid;
        let Some(xid) = xid else { return };
        if st.borrow().engine.suggestions().is_empty() {
            return;
        }
        // The strip is a DOCK window, so never touch WM_HINTS after it is
        // mapped (that crashes Openbox 3.6.1); only re-apply the DOCK type,
        // EWMH state and WM_TAKE_FOCUS removal.
        if let Err(err) = crate::x11::apply_overlay_x11_hints(xid, true, false) {
            eprintln!("vkbd: suggestion window X11 hints failed: {err:#}");
        }
        sync_window(&st);
        if let Ok(mut s) = st.try_borrow_mut() {
            restore_overlay_focus(&mut s, xid);
        }
        let st2 = Rc::clone(&st);
        glib::timeout_add_local_once(Duration::from_millis(250), move || {
            if st2.borrow().engine.suggestions().is_empty() {
                return;
            }
            let xid = st2.borrow().suggest_xid;
            if let Some(xid) = xid
                && let Err(err) = crate::x11::apply_overlay_x11_hints(xid, true, false)
            {
                eprintln!("vkbd: suggestion window X11 hints failed: {err:#}");
            }
            sync_window(&st2);
        });
    });
}

#[cfg(test)]
mod tests;
