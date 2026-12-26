//! Window lifecycle, drag, tray poller and test stdin commands.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Result, anyhow};
use gtk4 as gtk;
use gtk4::Application;
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, LayerShell};
use kibo_platform::clipboard::ClipboardEvent;
use kibo_platform::inject::BackendKind;
use kibo_platform::tray::TrayCommand;

use crate::app::{KeyboardApp, escape, x11_position};
use crate::specs::Page;
use crate::{rows, x11};

/// Number of clipboard history entries kept in the panel.
const CLIPBOARD_HISTORY_LIMIT: usize = 8;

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
        // The default position is computed on the first map only; later maps
        // (hide then show) keep the position where the user dragged the window.
        let first_map = !placed;
        let (x, y) = if placed {
            let s = st.borrow();
            s.x11_pos
        } else {
            x11_position(width, height, margin)
        };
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

pub(crate) fn attach_drag(state: &Rc<RefCell<KeyboardApp>>) {
    let grip = state.borrow().grip.clone();
    let drag = gtk::GestureDrag::new();
    let start_slot: Rc<RefCell<Option<(i32, i32)>>> = Rc::new(RefCell::new(None));

    {
        let start_slot = Rc::clone(&start_slot);
        let st = Rc::clone(state);
        drag.connect_drag_begin(move |_gesture, _x, _y| {
            let s = st.borrow();
            let start = match s.backend {
                BackendKind::X11Xtest => (s.x11_pos.0, s.x11_pos.1),
                _ => (s.wayland_side, s.wayland_bottom),
            };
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
                match s.backend {
                    BackendKind::X11Xtest => {
                        ((start_a + ox) - s.x11_pos.0, (start_b + oy) - s.x11_pos.1)
                    }
                    _ => (
                        (start_a + ox) - s.wayland_side,
                        (start_b - oy) - s.wayland_bottom,
                    ),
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
    grip.add_controller(drag);
}

fn move_by(state: &Rc<RefCell<KeyboardApp>>, dx: i32, dy: i32) -> Result<()> {
    let mut s = state.borrow_mut();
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
    Ok(())
}

/// Show the keyboard window.
pub fn show_window(state: &Rc<RefCell<KeyboardApp>>) {
    let (window, x11): (gtk::ApplicationWindow, Option<u32>) = {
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
            (s.window.clone(), xid)
        } else {
            (s.window.clone(), None)
        }
    };
    if let Some(xid) = x11 {
        if let Err(err) = x11::deiconify_window(xid) {
            eprintln!("kibo: X11 show failed: {err:#}");
        }
    } else {
        window.present();
    }
}

/// Hide the keyboard window (quit keeps running in the tray).
pub fn hide_window(state: &Rc<RefCell<KeyboardApp>>) {
    let mut s = state.borrow_mut();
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
}

/// True when the keyboard window is on screen.
pub fn is_shown(state: &Rc<RefCell<KeyboardApp>>) -> bool {
    let s = state.borrow();
    if s.backend == BackendKind::X11Xtest {
        !s.x11_hidden
    } else {
        s.window.is_visible()
    }
}

/// Quit the application.
pub fn quit(app: &Application) {
    app.quit();
}

pub(crate) fn spawn_tray_poller(state: &Rc<RefCell<KeyboardApp>>, app: &Application) {
    let st = Rc::clone(state);
    let app = app.clone();
    glib::timeout_add_local(Duration::from_millis(120), move || {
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
                TrayCommand::Quit => quit(&app),
            }
        }
        ControlFlow::Continue
    });
}

pub(crate) fn spawn_clipboard_poller(state: &Rc<RefCell<KeyboardApp>>) {
    let st = Rc::clone(state);
    glib::timeout_add_local(Duration::from_millis(150), move || {
        let mut events = Vec::new();
        {
            let s = st.borrow();
            while let Ok(event) = s.clipboard_rx.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            handle_clipboard_event(&st, event);
        }
        ControlFlow::Continue
    });
}

fn handle_clipboard_event(state: &Rc<RefCell<KeyboardApp>>, event: ClipboardEvent) {
    match event {
        ClipboardEvent::Text(text) => {
            let chars = text.chars().count();
            let (changed, on_page) = {
                let mut s = state.borrow_mut();
                let changed = kibo_core::history::push_history(
                    &mut s.clipboard_items,
                    &text,
                    CLIPBOARD_HISTORY_LIMIT,
                );
                if changed {
                    s.clipboard_status = None;
                    if s.page == Page::Clipboard {
                        s.set_status("");
                    }
                }
                (changed, s.page == Page::Clipboard)
            };
            if changed {
                let entries = state.borrow().clipboard_items.len();
                println!("KIBO clipboard text chars={chars} entries={entries}");
                if on_page {
                    rows::rebuild_rows(state);
                }
            }
        }
        ClipboardEvent::Error(message) => {
            let mut s = state.borrow_mut();
            println!("KIBO clipboard error=\"{}\"", escape(&message));
            s.clipboard_status = Some(message);
            if s.page == Page::Clipboard {
                let msg = format!(
                    "{}: {}",
                    s.strings.clipboard_watch_failed,
                    s.clipboard_status.as_deref().unwrap_or("")
                );
                s.set_status(&msg);
            }
        }
    }
}

fn handle_test_command(state: &Rc<RefCell<KeyboardApp>>, app: &Application, line: &str) {
    match line {
        "" => {}
        "quit" => quit(app),
        "hide" => hide_window(state),
        "show" => show_window(state),
        "toggle" => {
            if is_shown(state) {
                hide_window(state);
            } else {
                show_window(state);
            }
        }
        other => println!("KIBO unknown_command=\"{}\"", escape(other)),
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
