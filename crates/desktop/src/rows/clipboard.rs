//! Submodule of the dynamic key rows.

use super::*;

pub(crate) fn attach_clip_entry(
    button: &Button,
    state: &Rc<RefCell<KeyboardApp>>,
    text: String,
    delay_ms: u32,
) {
    // KBoard K6: a left swipe on an entry deletes it (when `keyboard.gestures`
    // is on). A drag far enough to leave the button never fires a click.
    let swipe = gtk::GestureDrag::new();
    swipe.set_button(1);
    {
        let swipe_state = Rc::clone(state);
        let swipe_text = text.clone();
        swipe.connect_drag_end(move |_, dx, dy| {
            if !swipe_state.borrow().config.keyboard.gestures {
                return;
            }
            if domain::gesture::classify_clip(dx, dy) == domain::gesture::GestureIntent::Delete {
                swipe_state.borrow().emit("VKBD gesture clip_delete=1");
                hide_bubble(&swipe_state);
                click_clip_delete(&swipe_state, &swipe_text);
                // Delete rebuilt the page, so this button is gone.
            }
        });
    }
    button.add_controller(swipe);
    let press = gtk::GestureClick::new();
    press.set_button(1);
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fired = Rc::new(Cell::new(false));
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    {
        let fired = Rc::clone(&fired);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let anchor = button.clone();
        let text = text.clone();
        let delay = Duration::from_millis(u64::from(delay_ms.max(300)));
        press.connect_pressed(move |_, _, _, _| {
            fired.set(false);
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let st = Rc::clone(&st);
            let anchor = anchor.clone();
            let text = text.clone();
            let fired_later = Rc::clone(&fired);
            let pending_later = Rc::clone(&pending);
            let page_at_press = st.borrow().page();
            let timeout = glib::timeout_add_local_once(delay, move || {
                *pending_later.borrow_mut() = None;
                if !anchor.is_mapped() || st.borrow().page() != page_at_press {
                    return;
                }
                fired_later.set(true);
                show_clip_bubble(&st, &text, &anchor);
            });
            *pending.borrow_mut() = Some(timeout);
        });
    }
    {
        let fired = Rc::clone(&fired);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        press.connect_cancel(move |_, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            fired.set(false);
            hide_bubble(&st);
        });
    }
    {
        let fired = Rc::clone(&fired);
        let pending = Rc::clone(&pending);
        let st = Rc::clone(state);
        let entry = text;
        press.connect_released(move |_, _, _, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            if fired.replace(false) {
                // The bubble stays for the Paste / Pin / Edit / Delete menu;
                // it closes on their click or on the next key click.
                return;
            }
            paste_clip_entry(&st, &entry);
        });
    }
    button.add_controller(press);
}

/// Paste one clipboard entry: long entries go through the system clipboard
/// (one Ctrl+V, then restore) instead of being typed key by key.
pub(crate) fn paste_clip_entry(state: &Rc<RefCell<KeyboardApp>>, text: &str) {
    if domain::clipboard_store::paste_via_clipboard(text) {
        crate::edit::paste_long(state, text);
    } else {
        on_key_clicked(state, &KeyKind::Text(text.to_string()));
    }
}

/// Localized "Edit" label of the clipboard context menu (Arabic/English
/// Gboard wording, the localized Manage word elsewhere).
pub(crate) fn clip_edit_label(st: &KeyboardApp) -> &'static str {
    match st.lang {
        crate::i18n::Lang::Ar => "تعديل",
        crate::i18n::Lang::En => "Edit",
        _ => st.strings.clip_manage,
    }
}

/// Start editing one clipboard entry in the floating edit card above the
/// keyboard: the letter keys edit the draft, Enter/Save stores it back and
/// Escape/Cancel closes the card.
pub(crate) fn start_clip_edit(state: &Rc<RefCell<KeyboardApp>>, text: &str) {
    {
        let mut st = state.borrow_mut();
        st.transient.start_clip_edit(text);
        // Switch first: `set_page` resets the status line for the new page.
        let _ = st.set_page(Page::Letters);
        st.set_status("");
    }
    state.borrow().emit(&format!(
        "VKBD clipboard edit_start chars={}",
        text.chars().count()
    ));
    crate::clip_edit_panel::refresh(state);
    request_rebuild(state);
}

/// Handle a key while a clipboard entry is being edited. Text keys append to
/// the draft, Backspace removes the last character, Enter saves and Escape
/// cancels; every other control key is consumed so it cannot edit the target
/// application by accident.
pub(crate) fn handle_clip_edit_key(state: &Rc<RefCell<KeyboardApp>>, kind: &KeyKind) -> bool {
    if !state.borrow().transient.clip_edit_active() {
        return false;
    }
    // Only text, control and arrow chord keys edit the draft; every other
    // key (including utility keys on the arrow/edit page) is consumed so it
    // can never leak into the target application while the card is open.
    // Arrow keys on the Edit page become Shift+Arrow chords in selection
    // mode; while editing they still move the caret or scroll the draft.
    match kind {
        KeyKind::Text(_) | KeyKind::Control(_) | KeyKind::Chord { .. } => {}
        _ => return true,
    }
    match kind {
        KeyKind::Text(raw) => {
            let text = domain::digits::latin_digits(&clean_key_text(raw));
            if text.is_empty() {
                return true;
            }
            let had_latched = {
                let mut st = state.borrow_mut();
                st.transient.push_clip_edit(&text);
                // One-shot Shift applies to this character and is consumed,
                // exactly like typing into an application.
                let had_latched = st.engine.shift_latched();
                st.clear_oneshot_modifiers();
                had_latched
            };
            crate::clip_edit_panel::refresh(state);
            if had_latched {
                request_rebuild(state);
            }
            true
        }
        KeyKind::Control(ControlKey::Backspace) => {
            let had_latched = {
                let mut st = state.borrow_mut();
                st.transient.pop_clip_edit();
                let had_latched = st.engine.shift_latched();
                st.clear_oneshot_modifiers();
                had_latched
            };
            crate::clip_edit_panel::refresh(state);
            if had_latched {
                request_rebuild(state);
            }
            true
        }
        KeyKind::Control(ControlKey::Left) => {
            state.borrow_mut().transient.move_clip_cursor(-1);
            crate::clip_edit_panel::refresh(state);
            true
        }
        KeyKind::Control(ControlKey::Right) => {
            state.borrow_mut().transient.move_clip_cursor(1);
            crate::clip_edit_panel::refresh(state);
            true
        }
        KeyKind::Control(ControlKey::Home) => {
            state.borrow_mut().transient.move_clip_cursor(isize::MIN);
            crate::clip_edit_panel::refresh(state);
            true
        }
        KeyKind::Control(ControlKey::End) => {
            state.borrow_mut().transient.move_clip_cursor(isize::MAX);
            crate::clip_edit_panel::refresh(state);
            true
        }
        KeyKind::Control(ControlKey::Up) => {
            crate::clip_edit_panel::scroll_lines(state, -1.0);
            true
        }
        KeyKind::Control(ControlKey::Down) => {
            crate::clip_edit_panel::scroll_lines(state, 1.0);
            true
        }
        KeyKind::Control(ControlKey::PageUp) => {
            crate::clip_edit_panel::scroll_lines(state, -4.0);
            true
        }
        KeyKind::Control(ControlKey::PageDown) => {
            crate::clip_edit_panel::scroll_lines(state, 4.0);
            true
        }
        KeyKind::Control(ControlKey::Escape) => {
            cancel_clip_edit(state);
            true
        }
        KeyKind::Control(ControlKey::Enter) => {
            save_clip_edit(state);
            true
        }
        KeyKind::Chord { key, .. } => {
            match key {
                ControlKey::Left => {
                    state.borrow_mut().transient.move_clip_cursor(-1);
                    crate::clip_edit_panel::refresh(state);
                }
                ControlKey::Right => {
                    state.borrow_mut().transient.move_clip_cursor(1);
                    crate::clip_edit_panel::refresh(state);
                }
                ControlKey::Home => {
                    state.borrow_mut().transient.move_clip_cursor(isize::MIN);
                    crate::clip_edit_panel::refresh(state);
                }
                ControlKey::End => {
                    state.borrow_mut().transient.move_clip_cursor(isize::MAX);
                    crate::clip_edit_panel::refresh(state);
                }
                ControlKey::Up => crate::clip_edit_panel::scroll_lines(state, -1.0),
                ControlKey::Down => crate::clip_edit_panel::scroll_lines(state, 1.0),
                ControlKey::PageUp => crate::clip_edit_panel::scroll_lines(state, -4.0),
                ControlKey::PageDown => crate::clip_edit_panel::scroll_lines(state, 4.0),
                _ => {}
            }
            true
        }
        KeyKind::Control(_) => true,
        _ => true,
    }
}

pub(crate) fn cancel_clip_edit(state: &Rc<RefCell<KeyboardApp>>) {
    {
        let mut st = state.borrow_mut();
        st.transient.cancel_clip_edit();
        let _ = st.set_page(Page::Clipboard);
        st.set_status("");
        st.clear_oneshot_modifiers();
        crate::clip_edit_panel::hide(&mut st);
    }
    state.borrow().emit("VKBD clipboard edit_cancel");
    request_rebuild(state);
}

pub(crate) fn save_clip_edit(state: &Rc<RefCell<KeyboardApp>>) {
    let Some(edit) = state.borrow_mut().transient.take_clip_edit() else {
        let mut st = state.borrow_mut();
        crate::clip_edit_panel::hide(&mut st);
        return;
    };
    let new_text = edit.draft.trim().to_string();
    if new_text.is_empty() {
        {
            let mut st = state.borrow_mut();
            let _ = st.set_page(Page::Clipboard);
            st.set_status("");
            crate::clip_edit_panel::hide(&mut st);
        }
        state.borrow().emit("VKBD clipboard edit_cancel");
        request_rebuild(state);
        return;
    }
    reload_clipboard(state);
    let changed = state
        .borrow_mut()
        .clip_store
        .replace_text(&edit.old, &new_text);
    let mut saved = true;
    let mut error_status: Option<String> = None;
    if changed {
        saved = save_clipboard(state);
        if !saved {
            // Put the old text back so the page matches the store on disk,
            // and keep the failure prompt visible after returning.
            error_status = Some(state.borrow().status_label.label().to_string());
            state
                .borrow_mut()
                .clip_store
                .replace_text(&new_text, &edit.old);
        }
    }
    {
        let mut st = state.borrow_mut();
        let _ = st.set_page(Page::Clipboard);
        st.set_status(error_status.as_deref().unwrap_or(""));
        st.clear_oneshot_modifiers();
        crate::clip_edit_panel::hide(&mut st);
        if changed && saved {
            st.emit(&format!(
                "VKBD clipboard edit saved chars={}",
                new_text.chars().count()
            ));
        } else if !changed {
            st.emit("VKBD clipboard edit unchanged=1");
        }
    }
    request_rebuild(state);
}

/// Save the clipboard store after a page action; on failure show and log it.
pub(crate) fn save_clipboard(state: &Rc<RefCell<KeyboardApp>>) -> bool {
    let mut st = state.borrow_mut();
    let Some(path) = domain::clipboard_store::clipboard_path() else {
        let msg = st.strings.clip_store_failed.to_string();
        st.set_status(&msg);
        st.emit("VKBD clipboard save_failed error=\"no data directory\"");
        return false;
    };
    match st.clip_store.save(&path) {
        Ok(()) => true,
        Err(err) => {
            let msg = format!("{}: {err:#}", st.strings.clip_store_failed);
            st.set_status(&msg);
            st.emit(&format!(
                "VKBD clipboard save_failed error=\"{}\"",
                escape(&format!("{err:#}"))
            ));
            false
        }
    }
}

/// Reload the store from disk before a page action so changes made by
/// `kibo clipboard ...` while the page was open are kept.
pub(crate) fn reload_clipboard(state: &Rc<RefCell<KeyboardApp>>) {
    if let Some(path) = domain::clipboard_store::clipboard_path() {
        state.borrow_mut().clip_store.reload_keep_session(&path);
    }
}

pub(crate) fn show_clip_bubble(state: &Rc<RefCell<KeyboardApp>>, text: &str, anchor: &Button) {
    reload_clipboard(state);
    let bubble = state.borrow().bubble_box.clone();
    while let Some(child) = bubble.first_child() {
        bubble.remove(&child);
    }
    bubble.set_orientation(gtk::Orientation::Vertical);
    bubble.set_spacing(4);
    bubble.add_css_class("vk-clip-menu");
    let (pinned, paste_label, pin_label, edit_label, delete_label, chars) = {
        let st = state.borrow();
        let pin_label = if st.clip_store.is_pinned(text) {
            st.strings.clip_unpin
        } else {
            st.strings.clip_pin
        };
        (
            st.clip_store.is_pinned(text),
            st.strings.edit_paste,
            pin_label,
            clip_edit_label(&st),
            st.strings.clip_delete,
            text.chars().count(),
        )
    };
    // Gboard context menu, top to bottom: Paste, Pin/Unpin, Edit, Delete.
    let actions: [(crate::toolbar_icons::ToolbarIcon, &str); 4] = [
        (crate::toolbar_icons::ToolbarIcon::Clipboard, paste_label),
        (crate::toolbar_icons::ToolbarIcon::Pin, pin_label),
        (crate::toolbar_icons::ToolbarIcon::Pencil, edit_label),
        (crate::toolbar_icons::ToolbarIcon::Trash, delete_label),
    ];
    let mut buttons = Vec::new();
    for (icon, label) in actions {
        let button = Button::new();
        button.set_focus_on_click(false);
        button.set_can_focus(false);
        button.add_css_class("vk-key");
        button.add_css_class("vk-clip-menu-item");
        button.set_size_request(188, 40);
        button.set_child(Some(&crate::toolbar_icons::icon_label(icon, label, 20)));
        button.set_tooltip_text(Some(label));
        button.update_property(&[gtk::accessible::Property::Label(label)]);
        bubble.append(&button);
        buttons.push(button);
    }
    if let Some(paste_button) = buttons.first() {
        let st = Rc::clone(state);
        let text = text.to_string();
        paste_button.connect_clicked(move |_| {
            hide_bubble(&st);
            paste_clip_entry(&st, &text);
        });
    }
    if let Some(pin_button) = buttons.get(1) {
        let st = Rc::clone(state);
        let text = text.to_string();
        pin_button.connect_clicked(move |_| {
            hide_bubble(&st);
            click_clip_pin_text(&st, &text);
        });
    }
    if let Some(edit_button) = buttons.get(2) {
        let st = Rc::clone(state);
        let text = text.to_string();
        edit_button.connect_clicked(move |_| {
            hide_bubble(&st);
            start_clip_edit(&st, &text);
        });
    }
    if let Some(delete_button) = buttons.get(3) {
        let st = Rc::clone(state);
        let text = text.to_string();
        delete_button.connect_clicked(move |_| {
            hide_bubble(&st);
            click_clip_delete(&st, &text);
        });
    }
    // The four menu items are real buttons, so this bubble needs pointer targets.
    open_popover(state, anchor, true);
    {
        let mut st = state.borrow_mut();
        st.bubble_visible = true;
        st.bubble_key = summarize(text, 30);
        st.bubble_options = vec![
            paste_label.to_string(),
            pin_label.to_string(),
            edit_label.to_string(),
            delete_label.to_string(),
        ];
        st.bubble_buttons = buttons;
        st.emit(&format!(
            "VKBD bubble kind=clipboard chars={chars} pinned={}",
            u8::from(pinned)
        ));
    }
    schedule_geometry(state);
}

/// Toggle the pin state of a clipboard entry and rebuild the page. A failed
/// save reverts the change so the page never shows state that is not on disk.
pub(crate) fn click_clip_pin_text(state: &Rc<RefCell<KeyboardApp>>, text: &str) {
    reload_clipboard(state);
    let (new_state, chars, entries) = {
        let mut st = state.borrow_mut();
        let Some(pinned) = st.clip_store.toggle_pin_text(text) else {
            return;
        };
        (pinned, text.chars().count(), st.clip_store.len())
    };
    if save_clipboard(state) {
        state.borrow().emit(&format!(
            "VKBD clipboard pin pinned={} chars={chars} entries={entries}",
            u8::from(new_state)
        ));
    } else {
        state.borrow_mut().clip_store.toggle_pin_text(text);
    }
    request_rebuild(state);
}

/// Delete one clipboard entry and rebuild the page. A failed save puts the
/// item back at its old position.
pub(crate) fn click_clip_delete(state: &Rc<RefCell<KeyboardApp>>, text: &str) {
    reload_clipboard(state);
    let (chars, entries, index, removed) = {
        let mut st = state.borrow_mut();
        let Some(index) = st
            .clip_store
            .items
            .iter()
            .position(|item| item.text == text)
        else {
            return;
        };
        let Some(removed) = st.clip_store.delete(index) else {
            return;
        };
        (text.chars().count(), st.clip_store.len(), index, removed)
    };
    if save_clipboard(state) {
        state.borrow().emit(&format!(
            "VKBD clipboard delete chars={chars} entries={entries}"
        ));
    } else {
        let mut st = state.borrow_mut();
        let at = index.min(st.clip_store.items.len());
        st.clip_store.items.insert(at, removed);
    }
    request_rebuild(state);
}

pub(crate) fn click_clip_filter(state: &Rc<RefCell<KeyboardApp>>) {
    use domain::clipboard_detect::{ClipFilter, filter_texts};
    reload_clipboard(state);
    let (filter, shown) = {
        let mut st = state.borrow_mut();
        st.clip_filter = match st.clip_filter {
            ClipFilter::All => ClipFilter::Text,
            ClipFilter::Text => ClipFilter::Links,
            ClipFilter::Links => ClipFilter::Otp,
            ClipFilter::Otp => ClipFilter::All,
        };
        let texts = st.clip_store.visible_texts(usize::MAX);
        let shown = filter_texts(&texts, st.clip_filter).len();
        (st.clip_filter, shown)
    };
    state.borrow_mut().clip_page = 0;
    state.borrow().emit(&format!(
        "VKBD clipboard filter={} entries={shown}",
        filter.name()
    ));
    request_rebuild(state);
}

/// Flip one clipboard page (in-keyboard page state, shared with the wheel).
pub(crate) fn click_clip_page(state: &Rc<RefCell<KeyboardApp>>, forward: bool) {
    let (page, pages) = {
        let mut st = state.borrow_mut();
        let pages =
            crate::specs::clipboard_page_count_for(crate::specs::clipboard_filtered(&st).len());
        st.clip_page = crate::specs::flipped_clipboard_page(st.clip_page, pages, forward);
        (st.clip_page, pages)
    };
    state
        .borrow()
        .emit(&format!("VKBD clipboard page={} pages={pages}", page + 1));
    request_rebuild(state);
}

pub(crate) fn click_clip_pause(state: &Rc<RefCell<KeyboardApp>>) {
    reload_clipboard(state);
    let paused = {
        let mut st = state.borrow_mut();
        st.clip_store.paused = !st.clip_store.paused;
        st.clip_store.paused
    };
    if save_clipboard(state) {
        state
            .borrow()
            .emit(&format!("VKBD clipboard paused={}", u8::from(paused)));
    } else {
        // Keep the page label and the disk store in agreement.
        state.borrow_mut().clip_store.paused = !paused;
    }
    request_rebuild(state);
}

pub(crate) fn click_clip_clear(state: &Rc<RefCell<KeyboardApp>>) {
    reload_clipboard(state);
    let armed = {
        let mut st = state.borrow_mut();
        if !st.clip_store.items.iter().any(|item| !item.pinned) {
            return;
        }
        if !st.clip_clear_armed {
            st.clip_clear_armed = true;
            let msg = st.strings.clip_clear_confirm.to_string();
            st.set_status(&msg);
            true
        } else {
            st.clip_clear_armed = false;
            false
        }
    };
    if armed {
        return;
    }
    let (before, removed, entries) = {
        let mut st = state.borrow_mut();
        let before = st.clip_store.clone();
        let removed = st.clip_store.clear_unpinned();
        (before, removed, st.clip_store.len())
    };
    if save_clipboard(state) {
        state.borrow().emit(&format!(
            "VKBD clipboard cleared_unpinned={removed} entries={entries}"
        ));
    } else {
        state.borrow_mut().clip_store = before;
    }
    request_rebuild(state);
}
