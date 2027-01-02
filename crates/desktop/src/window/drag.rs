use super::*;

/// Translate a drag offset (screen pixels, y positive down) into the move
/// passed to the window backend: X11/native move by the offset directly,
/// layer-shell margins grow upward when dragging up.
#[cfg(target_os = "linux")]
pub(crate) fn drag_target_offset(backend: BackendKind, ox: i32, oy: i32) -> (i32, i32) {
    match backend {
        BackendKind::X11Xtest => (ox, oy),
        BackendKind::WaylandVkbd => (ox, -oy),
    }
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn drag_target_offset(
    _backend: platform::inject::BackendKind,
    ox: i32,
    oy: i32,
) -> (i32, i32) {
    (ox, oy)
}

/// Drag-and-drop window move: a drag that starts on the top toolbar (its
/// title or empty area; buttons keep their own clicks) moves the keyboard
/// live while dragging and logs the final position once on release.
pub(crate) fn attach_drag(state: &Rc<RefCell<KeyboardApp>>) {
    let toolbar = state.borrow().toolbar.clone();
    let drag = gtk::GestureDrag::new();
    let active = Rc::new(Cell::new(false));
    let moved = Rc::new(Cell::new(false));

    {
        let active = Rc::clone(&active);
        let moved = Rc::clone(&moved);
        let st = Rc::clone(state);
        drag.connect_drag_begin(move |_gesture, _x, _y| {
            let (locked, mode, message) = {
                let s = st.borrow();
                (
                    !placement::is_draggable(&s.config.keyboard.position_mode),
                    s.config.keyboard.position_mode.clone(),
                    s.strings.settings_position_locked.to_string(),
                )
            };
            if locked {
                active.set(false);
                st.borrow_mut().set_status(&message);
                println!("VKBD drag locked mode={mode}");
                return;
            }
            moved.set(false);
            active.set(true);
            // Moving the keyboard by hand takes ownership of its position;
            // pending size-fit passes must not put back a captured position.
            {
                let mut s = st.borrow_mut();
                s.size_fit_serial = s.size_fit_serial.wrapping_add(1);
            }
        });
    }
    {
        let active = Rc::clone(&active);
        let moved = Rc::clone(&moved);
        let st = Rc::clone(state);
        drag.connect_drag_update(move |_gesture, offset_x, offset_y| {
            if !active.get() {
                return;
            }
            // Moving the window under the pointer shifts the surface origin,
            // so GTK's drag offset (relative to the window) is the remaining
            // delta since the last applied move, not the total travel.
            let (dx, dy) = drag_target_offset(
                st.borrow().backend,
                offset_x.round() as i32,
                offset_y.round() as i32,
            );
            if dx == 0 && dy == 0 {
                return;
            }
            if let Err(err) = move_by_with(&st, dx, dy, false) {
                eprintln!("vkbd: drag move failed: {err:#}");
            } else {
                moved.set(true);
            }
        });
    }
    {
        let active = Rc::clone(&active);
        let moved = Rc::clone(&moved);
        let st = Rc::clone(state);
        drag.connect_drag_end(move |_gesture, offset_x, offset_y| {
            if !active.replace(false) {
                return;
            }
            let mut any = moved.replace(false);
            let (dx, dy) = drag_target_offset(
                st.borrow().backend,
                offset_x.round() as i32,
                offset_y.round() as i32,
            );
            if dx != 0 || dy != 0 {
                if let Err(err) = move_by_with(&st, dx, dy, false) {
                    eprintln!("vkbd: drag move failed: {err:#}");
                } else {
                    any = true;
                }
            }
            if any {
                log_moved(&st.borrow());
            }
            // Resume a size fit that was pending when the drag began, now at
            // the position the user chose.
            crate::window::schedule_fit_to_target(&st);
        });
    }
    toolbar.add_controller(drag);
}

pub(crate) fn log_moved(s: &KeyboardApp) {
    #[cfg(target_os = "linux")]
    match s.backend {
        BackendKind::WaylandVkbd => {
            println!(
                "VKBD moved mode=layer-shell side_margin={} bottom_margin={}",
                s.wayland_side, s.wayland_bottom
            );
        }
        BackendKind::X11Xtest => {
            println!("VKBD moved mode=x11 x={} y={}", s.x11_pos.0, s.x11_pos.1);
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = &s.backend;
        println!("VKBD moved mode=native x={} y={}", s.x11_pos.0, s.x11_pos.1);
    }
}

/// Move the keyboard by `(dx, dy)`; logs the new position when `announce`
/// is true (release) so live drag previews log only once.
pub(crate) fn move_by_with(
    state: &Rc<RefCell<KeyboardApp>>,
    dx: i32,
    dy: i32,
    announce: bool,
) -> Result<()> {
    let mut s = state.borrow_mut();
    #[cfg(target_os = "linux")]
    match s.backend {
        BackendKind::WaylandVkbd => {
            s.wayland_side = (s.wayland_side + dx).max(0);
            s.wayland_bottom = (s.wayland_bottom + dy).max(0);
            s.window.set_margin(Edge::Left, s.wayland_side);
            s.window.set_margin(Edge::Bottom, s.wayland_bottom);
        }
        BackendKind::X11Xtest => {
            let xid = s.xid.ok_or_else(|| anyhow!("X11 window id is not ready"))?;
            let (nx, ny) = (s.x11_pos.0 + dx, s.x11_pos.1 + dy);
            x11::place_x11(xid, nx, ny)?;
            s.x11_pos = (nx, ny);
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
    }
    crate::translator::sync_bar(&mut s);
    crate::suggest_window::sync_position(&mut s);
    if announce {
        log_moved(&s);
    }
    Ok(())
}

/// Mouse-wheel paging on the keyboard window for the emoji and clipboard
/// pages (scroll up = previous page, down = next page).
pub(crate) fn attach_wheel(state: &Rc<RefCell<KeyboardApp>>) {
    let scroll = gtk::EventControllerScroll::new(
        gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE,
    );
    scroll.set_propagation_phase(gtk::PropagationPhase::Capture);
    let st = Rc::clone(state);
    scroll.connect_scroll(move |_, _dx, dy| {
        if crate::rows::handle_wheel(&st, dy) {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    state.borrow().window.add_controller(scroll);
}
