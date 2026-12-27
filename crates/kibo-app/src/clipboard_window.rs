//! Focusable clipboard manager window (completion plan Phase 4, ADR-0016).
//!
//! The keyboard window never takes focus; this separate window does, so the
//! user can search, edit, pin, delete and add pinned clipboard items with the
//! normal keyboard layout and clipboard shortcuts. Every action reloads the
//! store from disk first, saves it, and logs counts only (never content).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4 as gtk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, Entry, Label, ListBox, ListBoxRow, Orientation, ScrolledWindow,
    SelectionMode, TextView, Window,
};
use kibo_core::clipboard_store::{ClipItem, ClipboardStore, clipboard_path};
use kibo_core::history::summarize;

use crate::app::{KeyboardApp, escape};

const MAX_ROWS: usize = 200;
const LABEL_CHARS: usize = 40;

/// Disk store plus the memory-only unpinned items of the running keyboard.
fn fresh_store(state: &Rc<RefCell<KeyboardApp>>) -> ClipboardStore {
    let mut store = clipboard_path()
        .map(|path| ClipboardStore::load(&path))
        .unwrap_or_default();
    let memory = state.borrow().clip_store.clone();
    store.merge_memory(&memory);
    store
}

fn persist(state: &Rc<RefCell<KeyboardApp>>, store: &ClipboardStore) -> bool {
    let Some(path) = clipboard_path() else {
        state
            .borrow()
            .emit("KIBO clipboard window save_failed error=\"no data directory\"");
        return false;
    };
    match store.save(&path) {
        Ok(()) => true,
        Err(err) => {
            state.borrow().emit(&format!(
                "KIBO clipboard window save_failed error=\"{}\"",
                escape(&format!("{err:#}"))
            ));
            false
        }
    }
}

/// Save the store and make the app's clipboard page show the new items at
/// once (the page reads `KeyboardApp::clip_store` when it rebuilds).
fn commit(state: &Rc<RefCell<KeyboardApp>>, store: &ClipboardStore) -> bool {
    if !persist(state, store) {
        return false;
    }
    state.borrow_mut().clip_store = store.clone();
    true
}

/// Cancel a pending Clear unpinned confirmation after any other action.
fn disarm(clear_armed: &Rc<Cell<bool>>, clear: &Button, label: &str) {
    if clear_armed.get() {
        clear_armed.set(false);
        clear.set_label(label);
    }
}

fn row_label(item: &ClipItem, unit: &str) -> String {
    let mark = if item.pinned { "📌 " } else { "" };
    let badge =
        kibo_core::clipboard_detect::badge(&kibo_core::clipboard_detect::detect(&item.text))
            .map(|b| format!("{b} "))
            .unwrap_or_default();
    format!(
        "{badge}{mark}{} ({} {unit})",
        summarize(&item.text, LABEL_CHARS),
        item.text.chars().count()
    )
}

fn matching_items(store: &ClipboardStore, query: &str) -> Vec<ClipItem> {
    let query = query.trim();
    if query.is_empty() {
        return store
            .items
            .iter()
            .filter(|item| item.pinned)
            .chain(store.items.iter().filter(|item| !item.pinned))
            .take(MAX_ROWS)
            .cloned()
            .collect();
    }
    store
        .search(query)
        .into_iter()
        .take(MAX_ROWS)
        .filter_map(|index| store.items.get(index).cloned())
        .collect()
}

/// Rebuild the list rows for the current search text.
fn refresh_list(
    state: &Rc<RefCell<KeyboardApp>>,
    list: &ListBox,
    search: &Entry,
    editor: &TextView,
    selected: &Rc<RefCell<Option<String>>>,
    log_search: bool,
) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    let store = fresh_store(state);
    let unit = state.borrow().strings.clip_chars_unit;
    let query = search.text().to_string();
    let items = matching_items(&store, &query);
    for item in &items {
        let row = ListBoxRow::new();
        let label = Label::new(Some(&row_label(item, unit)));
        label.set_halign(Align::Start);
        label.set_margin_top(6);
        label.set_margin_bottom(6);
        label.set_margin_start(8);
        label.set_margin_end(8);
        row.set_child(Some(&label));
        list.append(&row);
    }
    if log_search {
        state.borrow().emit(&format!(
            "KIBO clipboard window search query_chars={} matches={}",
            query.chars().count(),
            items.len()
        ));
    }
    // Keep the editor on the selected item when it is still visible. Clone
    // the selection first so no RefCell borrow is held while it is cleared.
    let current = selected.borrow().clone();
    if let Some(text) = current {
        if items.iter().any(|item| item.text == text) {
            editor.buffer().set_text(&text);
        } else {
            *selected.borrow_mut() = None;
            editor.buffer().set_text("");
        }
    }
}

fn selected_text(selected: &Rc<RefCell<Option<String>>>) -> Option<String> {
    selected.borrow().clone()
}

fn save_edit(
    state: &Rc<RefCell<KeyboardApp>>,
    editor: &TextView,
    selected: &Rc<RefCell<Option<String>>>,
) {
    let buffer = editor.buffer();
    let new_text = buffer
        .text(&buffer.start_iter(), &buffer.end_iter(), false)
        .to_string();
    let old = selected_text(selected);
    let mut store = fresh_store(state);
    let changed = match &old {
        Some(old) => store.replace_text(old, &new_text),
        None => store.add_pinned(&new_text),
    };
    if !changed {
        state.borrow().emit(&format!(
            "KIBO clipboard window action=save changed=0 chars={}",
            new_text.chars().count()
        ));
        return;
    }
    if commit(state, &store) {
        *selected.borrow_mut() = Some(kibo_core::digits::latin_digits(&new_text));
        state.borrow().emit(&format!(
            "KIBO clipboard window action=save changed=1 chars={} entries={}",
            new_text.chars().count(),
            store.len()
        ));
    } else {
        *selected.borrow_mut() = old;
    }
    crate::rows::request_rebuild(state);
}

fn toggle_pin(state: &Rc<RefCell<KeyboardApp>>, selected: &Rc<RefCell<Option<String>>>) {
    let Some(text) = selected_text(selected) else {
        return;
    };
    let mut store = fresh_store(state);
    let Some(pinned) = store.toggle_pin_text(&text) else {
        return;
    };
    if commit(state, &store) {
        state.borrow().emit(&format!(
            "KIBO clipboard window action=pin pinned={} chars={} entries={}",
            u8::from(pinned),
            text.chars().count(),
            store.len()
        ));
    }
    crate::rows::request_rebuild(state);
}

fn delete_item(state: &Rc<RefCell<KeyboardApp>>, selected: &Rc<RefCell<Option<String>>>) {
    let Some(text) = selected_text(selected) else {
        return;
    };
    let mut store = fresh_store(state);
    if store.delete_text(&text).is_none() {
        return;
    }
    if commit(state, &store) {
        *selected.borrow_mut() = None;
        state.borrow().emit(&format!(
            "KIBO clipboard window action=delete chars={} entries={}",
            text.chars().count(),
            store.len()
        ));
    }
    crate::rows::request_rebuild(state);
}

fn clear_unpinned(state: &Rc<RefCell<KeyboardApp>>) {
    let mut store = fresh_store(state);
    let removed = store.clear_unpinned();
    if commit(state, &store) {
        state.borrow().emit(&format!(
            "KIBO clipboard window action=clear removed={removed} entries={}",
            store.len()
        ));
    }
    crate::rows::request_rebuild(state);
}

/// Open the clipboard manager window, or rebuild it when it already exists.
pub(crate) fn open(state: &Rc<RefCell<KeyboardApp>>) {
    // Hide the old window; it stays referenced until the new window replaces
    // it, so no GTK finalization runs while the app state is borrowed.
    let existing = state.borrow().clipboard_window.clone();
    if let Some(window) = existing {
        window.set_visible(false);
    }
    let strings = state.borrow().strings;
    let window = Window::builder()
        .title(strings.clipboard_tooltip)
        .resizable(true)
        .default_width(460)
        .default_height(520)
        .build();
    window.set_can_focus(true);
    let root = GtkBox::new(Orientation::Vertical, 8);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);
    let heading = Label::new(Some(strings.clipboard_tooltip));
    heading.add_css_class("kibo-title");
    heading.set_halign(Align::Start);
    root.append(&heading);
    let search = Entry::new();
    search.set_placeholder_text(Some(strings.clip_search_placeholder));
    search.set_hexpand(true);
    root.append(&search);
    let list = ListBox::new();
    list.set_selection_mode(SelectionMode::Single);
    let scrolled = ScrolledWindow::builder()
        .min_content_height(180)
        .vexpand(true)
        .child(&list)
        .build();
    root.append(&scrolled);
    let editor = TextView::new();
    editor.set_wrap_mode(gtk::WrapMode::WordChar);
    editor.buffer().set_text("");
    let editor_scroll = ScrolledWindow::builder()
        .min_content_height(90)
        .child(&editor)
        .build();
    root.append(&editor_scroll);
    let buttons = GtkBox::new(Orientation::Horizontal, 6);
    let save = Button::with_label(strings.clip_save);
    let add = Button::with_label(strings.clip_add);
    let toggle = Button::with_label(strings.clip_toggle_pin);
    let delete = Button::with_label(strings.clip_delete);
    let clear = Button::with_label(strings.clip_clear);
    let close_button = Button::with_label(strings.settings_close);
    for button in [&save, &add, &toggle, &delete, &clear, &close_button] {
        buttons.append(button);
    }
    root.append(&buttons);
    window.set_child(Some(&root));

    let selected: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let clear_armed = Rc::new(Cell::new(false));
    let clear_label = strings.clip_clear;

    {
        let st = Rc::clone(state);
        let list = list.clone();
        let editor_ref = editor.clone();
        let selected = Rc::clone(&selected);
        let clear_armed = Rc::clone(&clear_armed);
        let clear_ref = clear.clone();
        search.connect_changed(move |entry| {
            // Changing the search drops the selection so Save cannot edit a
            // hidden item by accident.
            *selected.borrow_mut() = None;
            editor_ref.buffer().set_text("");
            disarm(&clear_armed, &clear_ref, clear_label);
            refresh_list(&st, &list, entry, &editor_ref, &selected, true);
        });
    }
    {
        let st = Rc::clone(state);
        let search_ref = search.clone();
        let editor_ref = editor.clone();
        let selected = Rc::clone(&selected);
        list.connect_row_activated(move |_, row| {
            let index = row.index();
            let store = fresh_store(&st);
            let items = matching_items(&store, &search_ref.text());
            if let Some(item) = items.get(usize::try_from(index).unwrap_or(usize::MAX)) {
                *selected.borrow_mut() = Some(item.text.clone());
                editor_ref.buffer().set_text(&item.text);
                st.borrow().emit(&format!(
                    "KIBO clipboard window selected chars={} pinned={}",
                    item.text.chars().count(),
                    u8::from(item.pinned)
                ));
            }
        });
    }
    {
        let st = Rc::clone(state);
        let editor_ref = editor.clone();
        let selected = Rc::clone(&selected);
        let list_ref = list.clone();
        let search_ref = search.clone();
        let clear_armed = Rc::clone(&clear_armed);
        let clear_ref = clear.clone();
        save.connect_clicked(move |_| {
            disarm(&clear_armed, &clear_ref, clear_label);
            save_edit(&st, &editor_ref, &selected);
            refresh_list(&st, &list_ref, &search_ref, &editor_ref, &selected, false);
        });
    }
    {
        let st = Rc::clone(state);
        let editor_ref = editor.clone();
        let selected = Rc::clone(&selected);
        let list_ref = list.clone();
        let search_ref = search.clone();
        let clear_armed = Rc::clone(&clear_armed);
        let clear_ref = clear.clone();
        add.connect_clicked(move |_| {
            disarm(&clear_armed, &clear_ref, clear_label);
            let buffer = editor_ref.buffer();
            let text = buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .to_string();
            let mut store = fresh_store(&st);
            let chars = text.chars().count();
            if store.add_pinned(&text) {
                if commit(&st, &store) {
                    *selected.borrow_mut() = Some(kibo_core::digits::latin_digits(&text));
                    st.borrow().emit(&format!(
                        "KIBO clipboard window action=add entries={}",
                        store.len()
                    ));
                    crate::rows::request_rebuild(&st);
                }
            } else {
                st.borrow().emit(&format!(
                    "KIBO clipboard window action=add changed=0 chars={chars}"
                ));
            }
            refresh_list(&st, &list_ref, &search_ref, &editor_ref, &selected, false);
        });
    }
    {
        let st = Rc::clone(state);
        let selected = Rc::clone(&selected);
        let list_ref = list.clone();
        let search_ref = search.clone();
        let editor_ref = editor.clone();
        let clear_armed = Rc::clone(&clear_armed);
        let clear_ref = clear.clone();
        toggle.connect_clicked(move |_| {
            disarm(&clear_armed, &clear_ref, clear_label);
            toggle_pin(&st, &selected);
            refresh_list(&st, &list_ref, &search_ref, &editor_ref, &selected, false);
        });
    }
    {
        let st = Rc::clone(state);
        let selected = Rc::clone(&selected);
        let list_ref = list.clone();
        let search_ref = search.clone();
        let editor_ref = editor.clone();
        let clear_armed = Rc::clone(&clear_armed);
        let clear_ref = clear.clone();
        delete.connect_clicked(move |_| {
            disarm(&clear_armed, &clear_ref, clear_label);
            delete_item(&st, &selected);
            refresh_list(&st, &list_ref, &search_ref, &editor_ref, &selected, false);
        });
    }
    {
        let st = Rc::clone(state);
        let clear_armed = Rc::clone(&clear_armed);
        let list_ref = list.clone();
        let search_ref = search.clone();
        let editor_ref = editor.clone();
        let selected_ref = Rc::clone(&selected);
        clear.connect_clicked(move |button| {
            if clear_armed.get() {
                clear_armed.set(false);
                clear_unpinned(&st);
                refresh_list(
                    &st,
                    &list_ref,
                    &search_ref,
                    &editor_ref,
                    &selected_ref,
                    false,
                );
            } else {
                clear_armed.set(true);
                button.set_label(st.borrow().strings.clip_clear_confirm);
            }
        });
    }
    {
        let st = Rc::clone(state);
        close_button.connect_clicked(move |_| close(&st));
    }
    {
        let st = Rc::clone(state);
        let list_clone = list.clone();
        let search_ref = search.clone();
        let editor_ref = editor.clone();
        let selected_ref = Rc::clone(&selected);
        // Initial fill after the widgets exist; no search log on open.
        refresh_list(
            &st,
            &list_clone,
            &search_ref,
            &editor_ref,
            &selected_ref,
            false,
        );
    }
    {
        let st = Rc::clone(state);
        window.connect_close_request(move |win| {
            win.set_visible(false);
            st.borrow().emit("KIBO clipboard window closed");
            glib::Propagation::Stop
        });
    }
    let old = {
        let mut st = state.borrow_mut();
        st.clipboard_window.replace(window.clone())
    };
    drop(old);
    window.present();
    search.grab_focus();
    state.borrow().emit(&format!(
        "KIBO clipboard window open entries={}",
        fresh_store(state).len()
    ));
}

/// Hide the clipboard manager window when it exists.
pub(crate) fn close(state: &Rc<RefCell<KeyboardApp>>) {
    let existing = state.borrow().clipboard_window.clone();
    if let Some(window) = existing {
        window.set_visible(false);
        state.borrow().emit("KIBO clipboard window closed");
    }
}
