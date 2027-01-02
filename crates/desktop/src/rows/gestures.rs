//! Submodule of the dynamic key rows.

use super::*;

/// Hold a key with alternates: after the configured delay the popup opens
/// directly above that key and stays while the finger is down. Sliding over
/// an option highlights it; releasing picks the highlighted option, or the
/// base key when no option is highlighted. A short tap sends the base key.
/// The popup disappears as soon as the finger is lifted.
pub(crate) fn attach_alternates(
    button: &Button,
    state: &Rc<RefCell<KeyboardApp>>,
    kind: &KeyKind,
    label: &str,
    options: &[String],
    delay_ms: u32,
) {
    let press = gtk::GestureClick::new();
    press.set_button(1);
    // Capture phase so the button's own click gesture cannot swallow the
    // press/release pair; the key action is sent from `released` instead.
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fired = Rc::new(Cell::new(false));
    let selected: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));
    let anchor_point: Rc<Cell<(f64, f64)>> = Rc::new(Cell::new((0.0, 0.0)));
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let anchor_point = Rc::clone(&anchor_point);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let anchor = button.clone();
        let label = label.to_string();
        let options = options.to_vec();
        let delay = Duration::from_millis(u64::from(delay_ms));
        press.connect_pressed(move |_, _, x, y| {
            fired.set(false);
            selected.set(None);
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            // Remember where the finger is in window coordinates so a drag
            // can be matched against the popup options.
            let window = st.borrow().window.clone();
            if let Some(point) =
                anchor.compute_point(&window, &gtk::graphene::Point::new(x as f32, y as f32))
            {
                anchor_point.set((f64::from(point.x()), f64::from(point.y())));
            }
            let st = Rc::clone(&st);
            let anchor = anchor.clone();
            let label = label.clone();
            let options = options.clone();
            let fired_later = Rc::clone(&fired);
            let pending_later = Rc::clone(&pending);
            let page_at_press = st.borrow().page();
            let timeout = glib::timeout_add_local_once(delay, move || {
                *pending_later.borrow_mut() = None;
                // The page may have changed or the window may have hidden
                // while the finger was down; never open a stale popup.
                if !anchor.is_mapped() || st.borrow().page() != page_at_press {
                    return;
                }
                fired_later.set(true);
                if !show_bubble(&st, &label, &options, &anchor) {
                    fired_later.set(false);
                }
            });
            *pending.borrow_mut() = Some(timeout);
        });
    }
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        press.connect_cancel(move |_, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            fired.set(false);
            selected.set(None);
            hide_bubble(&st);
        });
    }
    // While the popup is open, sliding the finger over an option highlights
    // it; the highlighted option is chosen on release.
    let drag = gtk::GestureDrag::new();
    drag.set_button(1);
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let anchor_point = Rc::clone(&anchor_point);
        let st = Rc::clone(state);
        let fired_cancel = Rc::clone(&fired);
        let selected_cancel = Rc::clone(&selected);
        let st_cancel = Rc::clone(&st);
        drag.connect_cancel(move |_, _| {
            fired_cancel.set(false);
            selected_cancel.set(None);
            hide_bubble(&st_cancel);
        });
        drag.connect_drag_update(move |_, offset_x, offset_y| {
            if !fired.get() {
                return;
            }
            let (px, py) = anchor_point.get();
            let st = st.borrow();
            let hit = bubble_option_at(&st, (px + offset_x, py + offset_y));
            selected.set(hit);
            mark_bubble_option(&st, hit);
        });
    }
    button.add_controller(drag);
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let kind = kind.clone();
        let options = options.to_vec();
        press.connect_released(move |_, _, _, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let was_open = fired.replace(false);
            let choice = selected.replace(None);
            if consume_swipe(&mut st.borrow_mut()) {
                hide_bubble(&st);
                return;
            }
            if !was_open {
                on_key_clicked(&st, &kind);
                return;
            }
            // The popup closes as soon as the finger is lifted.
            hide_bubble(&st);
            match choice.and_then(|index| options.get(index).cloned()) {
                Some(option) => {
                    st.borrow().emit("VKBD bubble choose selected=true");
                    if !crate::emoji_ui::handle_query_text(&st, &option) {
                        press_text(&st, &option);
                    }
                }
                None => on_key_clicked(&st, &kind),
            }
        });
    }
    button.add_controller(press);
}

/// Shift/Caps Lock must see every tap, including the second tap of a fast
/// double tap. GtkButton's own click gesture turns a fast double click into a
/// single activation, so Shift is sent on each GestureClick release instead.
pub(crate) fn attach_shift_tap(button: &Button, state: &Rc<RefCell<KeyboardApp>>, kind: &KeyKind) {
    let press = gtk::GestureClick::new();
    press.set_button(1);
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let st = Rc::clone(state);
    let kind = kind.clone();
    press.connect_released(move |_, _, _, _| {
        on_key_clicked(&st, &kind);
    });
    button.add_controller(press);
}

/// Hold an emoji that has skin tones: after the long-press delay a popup
/// with the default glyph and the five skin variants opens above the key and
/// stays while the finger is down. Sliding over an option highlights it;
/// releasing picks the highlighted skin (stored for that emoji and typed) or
/// the normal pick when nothing is highlighted. A short tap picks normally.
pub(crate) fn attach_emoji_skins(
    button: &Button,
    state: &Rc<RefCell<KeyboardApp>>,
    kind: &KeyKind,
    label: &str,
    base: &str,
    options: &[String],
    delay_ms: u32,
) {
    let press = gtk::GestureClick::new();
    press.set_button(1);
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fired = Rc::new(Cell::new(false));
    let selected: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));
    let anchor_point: Rc<Cell<(f64, f64)>> = Rc::new(Cell::new((0.0, 0.0)));
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let anchor_point = Rc::clone(&anchor_point);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let anchor = button.clone();
        let label = label.to_string();
        let options = options.to_vec();
        let delay = Duration::from_millis(u64::from(delay_ms));
        press.connect_pressed(move |_, _, x, y| {
            fired.set(false);
            selected.set(None);
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let window = st.borrow().window.clone();
            if let Some(point) =
                anchor.compute_point(&window, &gtk::graphene::Point::new(x as f32, y as f32))
            {
                anchor_point.set((f64::from(point.x()), f64::from(point.y())));
            }
            let st = Rc::clone(&st);
            let anchor = anchor.clone();
            let label = label.clone();
            let options = options.clone();
            let fired_later = Rc::clone(&fired);
            let pending_later = Rc::clone(&pending);
            let page_at_press = st.borrow().page();
            let timeout = glib::timeout_add_local_once(delay, move || {
                *pending_later.borrow_mut() = None;
                if !anchor.is_mapped() || st.borrow().page() != page_at_press {
                    return;
                }
                fired_later.set(true);
                if !show_bubble(&st, &label, &options, &anchor) {
                    fired_later.set(false);
                    return;
                }
                // Mark the tone already pinned for this emoji so the current
                // choice is visible before sliding.
                let pinned = domain::emoji::EmojiPrefs::load().skin_index(&label);
                mark_bubble_option(&st.borrow(), Some(pinned));
                st.borrow().emit(&format!(
                    "VKBD emoji skin_popup options={} anchored=key",
                    options.len()
                ));
            });
            *pending.borrow_mut() = Some(timeout);
        });
    }
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        press.connect_cancel(move |_, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            fired.set(false);
            selected.set(None);
            hide_bubble(&st);
        });
    }
    let drag = gtk::GestureDrag::new();
    drag.set_button(1);
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let anchor_point = Rc::clone(&anchor_point);
        let st = Rc::clone(state);
        let fired_cancel = Rc::clone(&fired);
        let selected_cancel = Rc::clone(&selected);
        let st_cancel = Rc::clone(&st);
        drag.connect_cancel(move |_, _| {
            fired_cancel.set(false);
            selected_cancel.set(None);
            hide_bubble(&st_cancel);
        });
        drag.connect_drag_update(move |_, offset_x, offset_y| {
            if !fired.get() {
                return;
            }
            let (px, py) = anchor_point.get();
            let st = st.borrow();
            let hit = bubble_option_at(&st, (px + offset_x, py + offset_y));
            selected.set(hit);
            mark_bubble_option(&st, hit);
        });
    }
    button.add_controller(drag);
    {
        let fired = Rc::clone(&fired);
        let selected = Rc::clone(&selected);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let kind = kind.clone();
        let base = base.to_string();
        press.connect_released(move |_, _, _, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let was_open = fired.replace(false);
            let choice = selected.replace(None);
            if consume_swipe(&mut st.borrow_mut()) {
                hide_bubble(&st);
                return;
            }
            if !was_open {
                on_key_clicked(&st, &kind);
                return;
            }
            // The popup closes as soon as the finger is lifted.
            hide_bubble(&st);
            match choice {
                Some(index) => {
                    st.borrow().emit("VKBD bubble choose selected=true");
                    crate::emoji_ui::pick_skin(&st, &base, index as u8);
                }
                None => on_key_clicked(&st, &kind),
            }
        });
    }
    button.add_controller(press);
}

/// Repeat a held key (space, Backspace, Delete and the arrows only). A short
/// click sends one key on release; holding repeats until release. `dragged`
/// is shared with the drag gesture on the same key: while a drag is active
/// the repeat stops and the release does not send a tap, so swiping the
/// space bar never types spaces.
pub(crate) fn attach_repeat(
    button: &Button,
    state: &Rc<RefCell<KeyboardApp>>,
    kind: &KeyKind,
    dragged: Rc<Cell<bool>>,
) {
    let press = gtk::GestureClick::new();
    press.set_button(1);
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let held = Rc::new(Cell::new(false));
    let repeated = Rc::new(Cell::new(false));
    let source: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    {
        let held = Rc::clone(&held);
        let repeated = Rc::clone(&repeated);
        let source = Rc::clone(&source);
        let dragged = Rc::clone(&dragged);
        let st = Rc::clone(state);
        let kind = kind.clone();
        press.connect_pressed(move |_, _, _, _| {
            dragged.set(false);
            held.set(true);
            repeated.set(false);
            let held = Rc::clone(&held);
            let repeated = Rc::clone(&repeated);
            let dragged = Rc::clone(&dragged);
            let source_timer = Rc::clone(&source);
            let st = Rc::clone(&st);
            let kind = kind.clone();
            let mut next = Instant::now() + Duration::from_millis(REPEAT_DELAY_MS);
            let id = glib::timeout_add_local(Duration::from_millis(30), move || {
                if !held.get() || dragged.get() {
                    // The source removes itself on Break; forget its id so the
                    // release handler never removes a dead source.
                    source_timer.borrow_mut().take();
                    return ControlFlow::Break;
                }
                if Instant::now() >= next {
                    repeated.set(true);
                    on_key_clicked(&st, &kind);
                    next = Instant::now() + Duration::from_millis(REPEAT_INTERVAL_MS);
                }
                ControlFlow::Continue
            });
            *source.borrow_mut() = Some(id);
        });
    }
    {
        let held = Rc::clone(&held);
        let repeated = Rc::clone(&repeated);
        let source = Rc::clone(&source);
        let dragged = Rc::clone(&dragged);
        let st = Rc::clone(state);
        let kind = kind.clone();
        press.connect_released(move |_, _, _, _| {
            held.set(false);
            if let Some(id) = source.borrow_mut().take() {
                id.remove();
            }
            let was_dragged = dragged.replace(false);
            let repeated_once = repeated.replace(false);
            if !was_dragged && !repeated_once {
                on_key_clicked(&st, &kind);
            }
        });
    }
    button.add_controller(press);
}

/// KBoard port K7: drag gestures on the space bar (move the cursor by steps)
/// and on Backspace (delete words with Ctrl+Backspace). A tap does nothing
/// here: the normal click handler already ran. Gestures are off when
/// `keyboard.gestures` is false.
pub(crate) fn attach_gestures(
    button: &Button,
    state: &Rc<RefCell<KeyboardApp>>,
    kind: &KeyKind,
    dragged: Rc<Cell<bool>>,
) {
    let which = match kind {
        KeyKind::Text(text) if text == " " => domain::gesture::SpaceOrBackspace::Space,
        KeyKind::Control(ControlKey::Backspace) => domain::gesture::SpaceOrBackspace::Backspace,
        _ => return,
    };
    let drag = gtk::GestureDrag::new();
    drag.set_button(1);
    drag.connect_drag_begin(move |_, _, _| dragged.set(true));
    let st = Rc::clone(state);
    drag.connect_drag_end(move |_, dx, dy| {
        // Synthetic or re-entrant pointer events can arrive while another
        // handler still holds the app borrow; skip them instead of panicking.
        let Ok(app) = st.try_borrow() else {
            return;
        };
        let (gestures, space_language, can_switch) = (
            app.config.keyboard.gestures,
            app.config.keyboard.space_swipe_language,
            app.can_switch_language(),
        );
        drop(app);
        if !gestures {
            return;
        }
        // Opt-in language switching: a long horizontal Space drag cycles the
        // active input language when the configuration can switch (two or
        // more input languages, or a system layout adapter; never with a
        // custom layout). Otherwise the drag keeps moving the cursor.
        if which == domain::gesture::SpaceOrBackspace::Space
            && space_language
            && can_switch
            && let Some(direction) = domain::gesture::language_swipe_direction(dx, dy)
        {
            if let Ok(app) = st.try_borrow() {
                app.emit(&format!(
                    "VKBD gesture language direction={}",
                    if direction > 0 { "right" } else { "left" }
                ));
            }
            crate::app::switch_language_from_direction(&st, direction > 0);
            return;
        }
        match domain::gesture::classify_key(which, dx, dy) {
            domain::gesture::GestureIntent::Tap
            | domain::gesture::GestureIntent::None
            | domain::gesture::GestureIntent::Delete => {}
            domain::gesture::GestureIntent::Hide => {
                st.borrow().emit("VKBD gesture hide=1");
                crate::window::hide_window(&st);
            }
            domain::gesture::GestureIntent::Cursor(steps) => {
                let direction = if steps < 0 {
                    ControlKey::Left
                } else {
                    ControlKey::Right
                };
                let count = steps
                    .unsigned_abs()
                    .min(domain::gesture::MAX_CURSOR_STEPS as u32);
                let mut st = st.borrow_mut();
                st.emit(&format!(
                    "VKBD gesture cursor steps={count} direction={}",
                    if steps < 0 { "left" } else { "right" }
                ));
                st.break_word();
                crate::assist::refresh(&mut st);
                for _ in 0..count {
                    queue_injection(
                        &mut st,
                        InjectionTag::Control(direction),
                        InjectAction::TapControl(direction),
                    );
                }
            }
            domain::gesture::GestureIntent::WordDelete(words) => {
                let mut st = st.borrow_mut();
                st.emit(&format!("VKBD gesture backspace words={words}"));
                st.break_word();
                crate::assist::refresh(&mut st);
                for _ in 0..words {
                    queue_injection(
                        &mut st,
                        InjectionTag::Chord {
                            mods: mods_string(&[Modifier::Ctrl]),
                            key: ControlKey::Backspace,
                        },
                        InjectAction::TapChord {
                            mods: vec![Modifier::Ctrl],
                            key: ControlKey::Backspace,
                        },
                    );
                }
            }
        }
    });
    button.add_controller(drag);
}
