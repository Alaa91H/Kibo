//! Clipboard context menu and page actions.

use super::*;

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
