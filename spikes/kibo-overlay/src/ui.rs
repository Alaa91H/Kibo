//! Overlay UI: fixed 780x300 keyboard layout and drag gesture on the grip.

use std::cell::RefCell;
use std::rc::Rc;

use anyhow::{Context, Result, anyhow, bail};
use gtk4 as gtk;
use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Button, Fixed, Orientation};
use gtk4_layer_shell::{Edge, LayerShell};
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt as _};

use crate::{Backend, Injector, OverlayState, inject_and_log};

pub(crate) fn move_by(state: &Rc<RefCell<OverlayState>>, dx: i32, dy: i32) -> Result<()> {
    let mut st = state.borrow_mut();
    match st.backend {
        Backend::Wayland => {
            st.wayland_side = (st.wayland_side + dx).max(0);
            st.wayland_bottom = (st.wayland_bottom + dy).max(0);
            st.window.set_margin(Edge::Left, st.wayland_side);
            st.window.set_margin(Edge::Bottom, st.wayland_bottom);
            println!(
                "OVERLAY moved mode=layer-shell side_margin={} bottom_margin={}",
                st.wayland_side, st.wayland_bottom
            );
        }
        Backend::X11 => {
            let xid = st
                .xid
                .ok_or_else(|| anyhow!("X11 window id is not ready"))?;
            st.x11_pos = (st.x11_pos.0 + dx, st.x11_pos.1 + dy);
            let (conn, _screen) = x11rb::connect(None).context("x11rb connect")?;
            conn.configure_window(
                xid,
                &ConfigureWindowAux::new().x(st.x11_pos.0).y(st.x11_pos.1),
            )?
            .check()
            .context("configure_window")?;
            conn.flush()?;
            println!(
                "OVERLAY moved mode=x11 x={} y={}",
                st.x11_pos.0, st.x11_pos.1
            );
        }
        Backend::Auto => bail!("backend not resolved"),
    }
    Ok(())
}

/// Let the user drag the overlay with the pointer: moving margins on
/// layer-shell, moving the X11 window position on X11.
pub(crate) fn attach_drag(grip: &GtkBox, state: &Rc<RefCell<OverlayState>>) {
    let drag = gtk::GestureDrag::new();
    let start_slot: Rc<RefCell<Option<(i32, i32)>>> = Rc::new(RefCell::new(None));

    let start_for_begin = Rc::clone(&start_slot);
    let state_for_begin = Rc::clone(state);
    drag.connect_drag_begin(move |_gesture, _x, _y| {
        let st = state_for_begin.borrow();
        let start = match st.backend {
            Backend::X11 => (st.x11_pos.0, st.x11_pos.1),
            _ => (st.wayland_side, st.wayland_bottom),
        };
        *start_for_begin.borrow_mut() = Some(start);
        println!("OVERLAY drag_begin start=({},{})", start.0, start.1);
    });

    let start_for_update = Rc::clone(&start_slot);
    let state_for_update = Rc::clone(state);
    // Layer-shell surfaces get pointer positions relative to themselves. Moving
    // the surface while the pointer moves would feed back into those positions,
    // so the move is committed when the drag ends, using the total offset.
    drag.connect_drag_end(move |_gesture, offset_x, offset_y| {
        let Some((start_a, start_b)) = *start_for_update.borrow() else {
            return;
        };
        *start_for_update.borrow_mut() = None;
        let ox = offset_x.round() as i32;
        let oy = offset_y.round() as i32;
        println!("OVERLAY drag_end offset=({ox},{oy}) start=({start_a},{start_b})");
        if ox == 0 && oy == 0 {
            return;
        }
        let (dx, dy) = {
            let st = state_for_update.borrow();
            match st.backend {
                Backend::X11 => ((start_a + ox) - st.x11_pos.0, (start_b + oy) - st.x11_pos.1),
                _ => (
                    (start_a + ox) - st.wayland_side,
                    (start_b - oy) - st.wayland_bottom,
                ),
            }
        };
        if (dx != 0 || dy != 0)
            && let Err(err) = move_by(&state_for_update, dx, dy)
        {
            println!("OVERLAY drag failed error=\"{err:#}\"");
        }
    });

    grip.add_controller(drag);
}

/// Build the fixed 780x300 keyboard layout and return (root fixed, "a" button, drag grip).
pub(crate) fn build_ui(injector: &Rc<RefCell<Injector>>) -> (Fixed, Button, GtkBox) {
    let fixed = Fixed::new();
    fixed.set_size_request(780, 300);

    // Mock top toolbar (visual only in this spike).
    let toolbar = GtkBox::new(Orientation::Horizontal, 6);
    for label in ["ترجمة", "Emoji", "حافظة", "AR", "إعدادات"] {
        let btn = Button::with_label(label);
        btn.set_focus_on_click(false);
        btn.set_can_focus(false);
        toolbar.append(&btn);
    }
    fixed.put(&toolbar, 10.0, 10.0);

    let rows: [&[&str]; 4] = [
        &["ض", "ص", "ث", "ق", "ف", "غ", "ع", "ه", "خ", "ح", "ج", "د"],
        &["ش", "س", "ي", "ب", "ل", "ا", "ت", "ن", "م", "ك", "ط"],
        &[
            "⇧", "ذ", "ئ", "ء", "ؤ", "ر", "لا", "ى", "ة", "و", "ز", "ظ", "⌫",
        ],
        &["123", "،", "مسافة", ".", "a", "⏎"],
    ];
    let mut a_button: Option<Button> = None;

    for (row_index, row) in rows.iter().enumerate() {
        let y = 58 + row_index as i32 * 50;
        let mut x = 10;
        for label in row.iter() {
            let (w, h) = if row_index < 2 {
                (58, 44)
            } else if row_index == 2 {
                (54, 44)
            } else {
                match *label {
                    "123" | "a" => (80, 44),
                    "،" | "." => (58, 44),
                    "مسافة" => (240, 44),
                    _ => (110, 44),
                }
            };
            let btn = Button::with_label(label);
            btn.set_focus_on_click(false);
            btn.set_can_focus(false);
            btn.set_size_request(w, h);
            let text: Option<String> = match *label {
                "⇧" | "⌫" | "123" => None,
                "مسافة" => Some(" ".to_string()),
                other => Some(other.to_string()),
            };
            match text {
                Some(text) => {
                    let injector = Rc::clone(injector);
                    let label_owned = label.to_string();
                    btn.connect_clicked(move |_| inject_and_log(&injector, &text, &label_owned));
                }
                None => {
                    btn.set_sensitive(false);
                }
            }
            if *label == "a" {
                a_button = Some(btn.clone());
            }
            fixed.put(&btn, x as f64, y as f64);
            x += w + 4;
        }
    }

    let a_button = match a_button {
        Some(button) => button,
        None => Button::with_label("a"),
    };

    // Dedicated drag grip at the bottom: only drags that start here move the
    // overlay, so key clicks never interfere with the gesture.
    let grip = GtkBox::new(Orientation::Horizontal, 0);
    grip.set_size_request(780, 44);
    let grip_label = gtk4::Label::new(Some("⠿⠿  drag  ⠿⠿"));
    grip_label.set_hexpand(true);
    grip_label.set_halign(gtk4::Align::Center);
    grip.append(&grip_label);
    fixed.put(&grip, 0.0, 252.0);

    (fixed, a_button, grip)
}
