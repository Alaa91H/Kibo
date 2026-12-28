//! Window lifecycle, drag, tray poller and test stdin commands.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::Result;
#[cfg(target_os = "linux")]
use anyhow::anyhow;
use gtk4 as gtk;
use gtk4::Application;
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
#[cfg(target_os = "linux")]
use gtk4_layer_shell::{Edge, LayerShell};
#[cfg(target_os = "linux")]
use kibo_platform::inject::BackendKind;
use kibo_platform::tray::TrayCommand;

use crate::app::{KeyboardApp, escape};
#[cfg(target_os = "linux")]
use crate::x11;
use kibo_core::config::POSITION_FREE;
use kibo_core::placement::{self, MonitorRect};

fn monitor_rect() -> MonitorRect {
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

/// Top-left position selected by the current position mode and window size.
fn desired_position(
    config: &kibo_core::config::KeyboardConfig,
    width: i32,
    height: i32,
) -> (i32, i32) {
    placement::compute(
        &config.position_mode,
        config.position_x,
        config.position_y,
        width.max(1),
        height.max(1),
        monitor_rect(),
        config.bottom_margin,
    )
}

/// Apply the configured keyboard position to the live window. X11 moves the
/// window to the computed top-left; Wayland layer-shell updates the left and
/// bottom margins for `center`/`custom` (free mode keeps the dragged margins).
/// Logs `KIBO position mode=... x=... y=... pinned=...` when it moves.
pub(crate) fn apply_position(state: &Rc<RefCell<KeyboardApp>>, force: bool) {
    apply_position_live(&mut state.borrow_mut(), force);
}

/// Same as `apply_position` for callers that already hold a mutable borrow
/// (reset and undo in `settings.rs`).
pub(crate) fn apply_position_live(s: &mut KeyboardApp, force: bool) {
    let mode = s.config.keyboard.position_mode.clone();
    let (width, height) = (s.window.width().max(1), s.window.height().max(1));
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
                    println!(
                        "KIBO position mode={mode} x={x} y={y} pinned={}",
                        u8::from(mode != POSITION_FREE)
                    );
                }
                Err(err) => eprintln!("kibo: position move failed: {err:#}"),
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
            println!(
                "KIBO position mode={mode} side_margin={side} bottom_margin={bottom} pinned={}",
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
        println!(
            "KIBO position mode={mode} x={x} y={y} pinned={}",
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
        eprintln!("kibo: window mapped without an X11 window id");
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
            if placed && s.config.keyboard.position_mode == POSITION_FREE {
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
            eprintln!("kibo: X11 hints failed: {err:#}");
        }
        if let Err(err) = x11::place_x11(xid, x, y) {
            eprintln!("kibo: X11 place lost: {err:#}");
        }
        if let Some(previous) = restore {
            match x11::activate_window(previous) {
                Ok(()) => println!("KIBO x11 focus_restored window={previous}"),
                Err(err) => eprintln!("kibo: X11 focus restore failed: {err:#}"),
            }
        }
        println!("KIBO x11 xid={xid} x={x} y={y} size={width}x{height}");
        {
            let s = st.borrow();
            println!(
                "KIBO position mode={} x={x} y={y} pinned={}",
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
                eprintln!("kibo: X11 hints failed: {err:#}");
            }
            if let Err(err) = x11::place_x11(xid, x, y) {
                eprintln!("kibo: X11 place lost: {err:#}");
            }
        });
    });
}

/// Drag-and-drop window move: a drag that starts on the top toolbar (its
/// title or empty area; buttons keep their own clicks) moves the keyboard.
pub(crate) fn attach_drag(state: &Rc<RefCell<KeyboardApp>>) {
    let toolbar = state.borrow().toolbar.clone();
    let drag = gtk::GestureDrag::new();
    let start_slot: Rc<RefCell<Option<(i32, i32)>>> = Rc::new(RefCell::new(None));

    {
        let start_slot = Rc::clone(&start_slot);
        let st = Rc::clone(state);
        drag.connect_drag_begin(move |_gesture, _x, _y| {
            let (start, locked, mode, message) = {
                let s = st.borrow();
                #[cfg(target_os = "linux")]
                let start = match s.backend {
                    BackendKind::X11Xtest => (s.x11_pos.0, s.x11_pos.1),
                    _ => (s.wayland_side, s.wayland_bottom),
                };
                #[cfg(not(target_os = "linux"))]
                let start = {
                    let _ = s.backend;
                    (s.x11_pos.0, s.x11_pos.1)
                };
                (
                    start,
                    !placement::is_draggable(&s.config.keyboard.position_mode),
                    s.config.keyboard.position_mode.clone(),
                    s.strings.settings_position_locked.to_string(),
                )
            };
            if locked {
                *start_slot.borrow_mut() = None;
                st.borrow_mut().set_status(&message);
                println!("KIBO drag locked mode={mode}");
                return;
            }
            *start_slot.borrow_mut() = Some(start);
        });
    }
    {
        let start_slot = Rc::clone(&start_slot);
        let st = Rc::clone(state);
        drag.connect_drag_end(move |_gesture, offset_x, offset_y| {
            let Some((start_a, start_b)) = *start_slot.borrow() else {
                return;
            };
            *start_slot.borrow_mut() = None;
            let ox = offset_x.round() as i32;
            let oy = offset_y.round() as i32;
            if ox == 0 && oy == 0 {
                return;
            }
            let (dx, dy) = {
                let s = st.borrow();
                #[cfg(target_os = "linux")]
                match s.backend {
                    BackendKind::X11Xtest => {
                        ((start_a + ox) - s.x11_pos.0, (start_b + oy) - s.x11_pos.1)
                    }
                    _ => (
                        (start_a + ox) - s.wayland_side,
                        (start_b - oy) - s.wayland_bottom,
                    ),
                }
                #[cfg(not(target_os = "linux"))]
                {
                    let _ = s.backend;
                    ((start_a + ox) - s.x11_pos.0, (start_b + oy) - s.x11_pos.1)
                }
            };
            if dx == 0 && dy == 0 {
                return;
            }
            if let Err(err) = move_by(&st, dx, dy) {
                eprintln!("kibo: drag move failed: {err:#}");
            }
        });
    }
    toolbar.add_controller(drag);
}

fn move_by(state: &Rc<RefCell<KeyboardApp>>, dx: i32, dy: i32) -> Result<()> {
    let mut s = state.borrow_mut();
    #[cfg(target_os = "linux")]
    match s.backend {
        BackendKind::WaylandVkbd => {
            s.wayland_side = (s.wayland_side + dx).max(0);
            s.wayland_bottom = (s.wayland_bottom + dy).max(0);
            s.window.set_margin(Edge::Left, s.wayland_side);
            s.window.set_margin(Edge::Bottom, s.wayland_bottom);
            println!(
                "KIBO moved mode=layer-shell side_margin={} bottom_margin={}",
                s.wayland_side, s.wayland_bottom
            );
        }
        BackendKind::X11Xtest => {
            let xid = s.xid.ok_or_else(|| anyhow!("X11 window id is not ready"))?;
            let (nx, ny) = (s.x11_pos.0 + dx, s.x11_pos.1 + dy);
            x11::place_x11(xid, nx, ny)?;
            s.x11_pos = (nx, ny);
            println!("KIBO moved mode=x11 x={nx} y={ny}");
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = &s.backend;
        let (nx, ny) = (s.x11_pos.0 + dx, s.x11_pos.1 + dy);
        let (width, height) = (s.window.width().max(1), s.window.height().max(1));
        crate::desktop::place_window(
            &s.window,
            nx,
            ny,
            width,
            height,
            s.config.keyboard.always_on_top,
        );
        s.x11_pos = (nx, ny);
        s.x11_placed = true;
        println!("KIBO moved mode=native x={nx} y={ny}");
    }
    crate::translator::sync_bar(&mut s);
    Ok(())
}

/// Vertical position for a window whose height changed while its bottom edge
/// stays where it was, clamped inside the monitor (`top..=bottom`).
fn anchored_y(old_y: i32, old_height: i32, new_height: i32, top: i32, bottom: i32) -> i32 {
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
                "KIBO theme system={}",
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
                    last_height.set(height);
                    if mode != POSITION_FREE {
                        println!("KIBO position mode={mode} x={new_x} y={new_y} pinned=1");
                    }
                }
                Err(err) => eprintln!("kibo: X11 height anchor failed: {err:#}"),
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
            if mode != POSITION_FREE {
                println!("KIBO position mode={mode} x={new_x} y={new_y} pinned=1");
            }
        }
        ControlFlow::Continue
    });
}

/// Show the keyboard window.
pub fn show_window(state: &Rc<RefCell<KeyboardApp>>) {
    #[cfg(target_os = "linux")]
    {
        let (window, x11, bar_open): (gtk::ApplicationWindow, Option<u32>, bool) = {
            let mut s = state.borrow_mut();
            if s.backend == BackendKind::X11Xtest {
                s.x11_hidden = false;
                // Remember the window that has focus now so it can be restored if
                // the window manager gives the keyboard focus after de-iconify.
                if let Some(active) = x11::active_window()
                    && Some(active) != s.xid
                {
                    s.x11_restore_focus = Some(active);
                }
                let xid = s.xid;
                (s.window.clone(), xid, s.translator_open)
            } else {
                (s.window.clone(), None, s.translator_open)
            }
        };
        if let Some(xid) = x11 {
            if let Err(err) = x11::deiconify_window(xid) {
                eprintln!("kibo: X11 show failed: {err:#}");
            }
        } else {
            window.present();
            let st = state.borrow();
            if st.backend == BackendKind::WaylandVkbd
                && st.config.keyboard.position_mode != POSITION_FREE
            {
                drop(st);
                let delayed = Rc::clone(state);
                glib::timeout_add_local_once(Duration::from_millis(120), move || {
                    apply_position(&delayed, true);
                });
            }
        }
        if bar_open {
            let bar = state.borrow().translate_window.clone();
            bar.set_visible(true);
            bar.present();
            crate::translator::sync_bar(&mut state.borrow_mut());
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let (window, bar_open, bar, above) = {
            let s = state.borrow_mut();
            (
                s.window.clone(),
                s.translator_open,
                s.translate_window.clone(),
                s.config.keyboard.always_on_top,
            )
        };
        crate::desktop::show_no_focus(&window, above);
        let delayed = Rc::clone(state);
        glib::timeout_add_local_once(Duration::from_millis(80), move || {
            apply_position(&delayed, false);
        });
        if bar_open {
            crate::desktop::show_no_focus(&bar, true);
            crate::translator::sync_bar(&mut state.borrow_mut());
        }
    }
}

/// Hide the keyboard window (quit keeps running in the tray). Hiding also
/// stops the action being typed and drops queued injections.
pub fn hide_window(state: &Rc<RefCell<KeyboardApp>>) {
    {
        let mut s = state.borrow_mut();
        s.injector.cancel();
        // A pending autocorrect undo and tracked word end at hide; no modifier
        // may stay stuck after hide or close (ADR-0017).
        s.break_word();
        s.clear_modifiers();
        // Hiding cancels an unfinished emoji search and leaves favorite mode.
        s.emoji_query_active = false;
        s.emoji_query.clear();
        s.emoji_favorite_mode = false;
        s.reset_bubble();
        s.translate_window.set_visible(false);
        #[cfg(target_os = "linux")]
        if s.backend == BackendKind::X11Xtest {
            // Iconify instead of un-mapping through GTK: the window manager maps
            // the same window again later and the no-focus WM_HINTS written on the
            // first map stay in place (GTK must not re-map the window).
            if let Some(xid) = s.xid
                && let Err(err) = x11::iconify_window(xid)
            {
                eprintln!("kibo: X11 hide failed: {err:#}");
            }
            s.x11_hidden = true;
        } else {
            s.window.set_visible(false);
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = &s.backend;
            s.window.set_visible(false);
        }
    }
    crate::rows::request_rebuild(state);
}

/// True when the keyboard window is on screen.
pub fn is_shown(state: &Rc<RefCell<KeyboardApp>>) -> bool {
    let s = state.borrow();
    #[cfg(target_os = "linux")]
    if s.backend == BackendKind::X11Xtest {
        return !s.x11_hidden;
    }
    s.window.is_visible()
}

/// Quit the application and remove any tray icon.
pub fn quit(app: &Application) {
    kibo_platform::tray::shutdown();
    app.quit();
}

pub(crate) fn spawn_tray_poller(state: &Rc<RefCell<KeyboardApp>>, app: &Application) {
    // Without a registered tray icon no command can arrive: do not wake the
    // main loop for an empty channel.
    if !state.borrow().tray_active {
        return;
    }
    let st = Rc::clone(state);
    let app = app.clone();
    glib::timeout_add_local(Duration::from_millis(50), move || {
        let mut commands = Vec::new();
        {
            let s = st.borrow();
            while let Ok(command) = s.tray_rx.try_recv() {
                commands.push(command);
            }
        }
        for command in commands {
            match command {
                TrayCommand::Toggle => {
                    if is_shown(&st) {
                        hide_window(&st);
                    } else {
                        show_window(&st);
                    }
                }
                TrayCommand::Quit => {
                    st.borrow().injector.cancel();
                    quit(&app);
                }
            }
        }
        ControlFlow::Continue
    });
}

fn handle_test_command(state: &Rc<RefCell<KeyboardApp>>, app: &Application, line: &str) {
    match line {
        "" => {}
        "quit" => {
            state.borrow().injector.cancel();
            quit(app);
        }
        "hide" => hide_window(state),
        "show" => show_window(state),
        "settings" => crate::settings::open(state),
        "settings close" => crate::settings::close(state),
        "translate" => crate::translator::toggle(state),
        "translate close" => crate::translator::close(state),
        "provider check" => crate::translator::check_current_provider(state),
        "toggle" => {
            if is_shown(state) {
                hide_window(state);
            } else {
                show_window(state);
            }
        }
        other => {
            if let Some(rest) = other.strip_prefix("settings page ") {
                if !crate::settings_ui::show_page(state, rest) {
                    let message = crate::settings_ui::page_error(rest);
                    println!("KIBO settings page_error=\"{message}\"");
                }
            } else if let Some(rest) = other.strip_prefix("settings search ") {
                let _ = crate::settings_ui::set_search(state, rest);
            } else if let Some(rest) = other.strip_prefix("set ") {
                let mut parts = rest.splitn(2, ' ');
                let key = parts.next().unwrap_or("");
                let value = parts.next().unwrap_or("");
                let _ = crate::settings::apply_setting(state, key, value);
            } else if let Some(rest) = other.strip_prefix("provider ") {
                if let Some(info) = kibo_core::translate::provider_info(rest.trim()) {
                    crate::translator::select_provider(state, info.id);
                } else {
                    println!(
                        "KIBO translate provider_error=\"unknown provider '{}'\"",
                        escape(rest.trim())
                    );
                }
            } else {
                println!("KIBO unknown_command=\"{}\"", escape(other));
            }
        }
    }
}

pub(crate) fn spawn_stdin_poller(state: &Rc<RefCell<KeyboardApp>>, app: &Application) {
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut line = String::new();
        loop {
            line.clear();
            match std::io::stdin().read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if tx.send(line.clone()).is_err() {
                        break;
                    }
                }
            }
        }
    });
    let st = Rc::clone(state);
    let app = app.clone();
    glib::timeout_add_local(Duration::from_millis(30), move || {
        while let Ok(line) = rx.try_recv() {
            handle_test_command(&st, &app, line.trim());
        }
        ControlFlow::Continue
    });
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
