//! Focusable clipboard manager window (completion plan Phase 4, ADR-0016).
//!
//! The keyboard window never takes focus; this separate window does, so the
//! user can search, edit, pin, delete and add pinned clipboard items with the
//! normal keyboard layout and clipboard shortcuts. Every action reloads the
//! store from disk first, saves it, and logs counts only (never content).
//!
//! Phase 8 additions: a Pause/Resume button (same state as the clipboard page
//! pause key), a short local-only privacy hint, multi-select delete (the list
//! uses `SelectionMode::Multiple`; Delete removes every selected row and falls
//! back to the editor item when nothing is selected) and Prev/Next paging
//! through `ClipboardStore::page` (100 rows per page).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4 as gtk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, Entry, Label, ListBox, ListBoxRow, Orientation, ScrolledWindow,
    SelectionMode, TextView, Window,
};
use kibo_core::clipboard_detect::ClipFilter;
use kibo_core::clipboard_store::{ClipItem, ClipboardStore, clipboard_path};
use kibo_core::history::summarize;

use crate::app::{KeyboardApp, escape};

/// Rows shown per page (paging keeps large histories fast).
const PAGE_SIZE: usize = 100;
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

fn row_label(item: &ClipItem, unit: &str) -> String {
    let mark = if item.pinned { "📌 " } else { "" };
    let det = kibo_core::clipboard_detect::detect(&item.text);
    let badge = kibo_core::clipboard_detect::badge(&det)
        .map(|b| format!("{b} "))
        .unwrap_or_default();
    // Link entries show a host/path card label when the URL has one.
    let summary = if det.kind == kibo_core::clipboard_detect::ClipKind::Link {
        match kibo_core::clipboard_detect::link_card(&item.text) {
            Some((host, path)) => format!("{host}{path}"),
            None => summarize(&item.text, LABEL_CHARS),
        }
    } else {
        summarize(&item.text, LABEL_CHARS)
    };
    format!(
        "{badge}{mark}{} ({} {unit})",
        summarize(&summary, LABEL_CHARS),
        item.text.chars().count()
    )
}

/// One page of matching items (pinned first) and the total match count.
fn matching_items(store: &ClipboardStore, query: &str, page: usize) -> (usize, Vec<ClipItem>) {
    store.page(ClipFilter::All, query, page * PAGE_SIZE, PAGE_SIZE)
}

/// Widgets shared by the window's signal handlers.
struct Ui {
    state: Rc<RefCell<KeyboardApp>>,
    list: ListBox,
    search: Entry,
    editor: TextView,
    selected: Rc<RefCell<Option<String>>>,
    clear_armed: Rc<Cell<bool>>,
    clear: Button,
    pause: Button,
    page: Rc<Cell<usize>>,
    pager: Label,
}

impl Ui {
    fn clear_label(&self) -> &'static str {
        self.state.borrow().strings.clip_clear
    }

    /// Cancel a pending Clear unpinned confirmation after any other action.
    fn disarm(&self) {
        if self.clear_armed.get() {
            self.clear_armed.set(false);
            self.clear.set_label(self.clear_label());
        }
    }

    /// Rebuild the list rows for the current search text and page.
    fn refresh(&self, log_search: bool) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let store = fresh_store(&self.state);
        let unit = self.state.borrow().strings.clip_chars_unit;
        let query = self.search.text().to_string();
        let pages = {
            let (total, _) = matching_items(&store, &query, 0);
            total.div_ceil(PAGE_SIZE).max(1)
        };
        if self.page.get() >= pages {
            self.page.set(pages - 1);
        }
        let (total, items) = matching_items(&store, &query, self.page.get());
        for item in &items {
            let row = ListBoxRow::new();
            let label = Label::new(Some(&row_label(item, unit)));
            label.set_halign(Align::Start);
            label.set_margin_top(6);
            label.set_margin_bottom(6);
            label.set_margin_start(8);
            label.set_margin_end(8);
            row.set_child(Some(&label));
            self.list.append(&row);
        }
        self.pager
            .set_label(&format!("{} / {}", self.page.get() + 1, pages));
        if log_search {
            self.state.borrow().emit(&format!(
                "KIBO clipboard window search query_chars={} matches={} page={} pages={}",
                query.chars().count(),
                total,
                self.page.get() + 1,
                pages
            ));
        }
        // Keep the editor on the selected item when it is still visible.
        let current = self.selected.borrow().clone();
        if let Some(text) = current {
            if items.iter().any(|item| item.text == text) {
                self.editor.buffer().set_text(&text);
            } else {
                *self.selected.borrow_mut() = None;
                self.editor.buffer().set_text("");
            }
        }
    }

    /// Texts of every highlighted list row on the current page.
    fn checked_texts(&self) -> Vec<String> {
        let store = fresh_store(&self.state);
        let query = self.search.text();
        let (_, items) = matching_items(&store, &query, self.page.get());
        self.list
            .selected_rows()
            .into_iter()
            .filter_map(|row| {
                let index = usize::try_from(row.index()).ok()?;
                items.get(index).map(|item| item.text.clone())
            })
            .collect()
    }

    fn save_edit(&self, new_text: &str) {
        let old = self.selected.borrow().clone();
        let mut store = fresh_store(&self.state);
        let changed = match &old {
            Some(old) => store.replace_text(old, new_text),
            None => store.add_pinned(new_text),
        };
        if !changed {
            self.state.borrow().emit(&format!(
                "KIBO clipboard window action=save changed=0 chars={}",
                new_text.chars().count()
            ));
            return;
        }
        if commit(&self.state, &store) {
            *self.selected.borrow_mut() = Some(kibo_core::digits::latin_digits(new_text));
            self.state.borrow().emit(&format!(
                "KIBO clipboard window action=save changed=1 chars={} entries={}",
                new_text.chars().count(),
                store.len()
            ));
        } else {
            *self.selected.borrow_mut() = old;
        }
        crate::rows::request_rebuild(&self.state);
    }

    fn toggle_pin(&self) {
        let Some(text) = self.selected.borrow().clone() else {
            return;
        };
        let mut store = fresh_store(&self.state);
        let Some(pinned) = store.toggle_pin_text(&text) else {
            return;
        };
        if commit(&self.state, &store) {
            self.state.borrow().emit(&format!(
                "KIBO clipboard window action=pin pinned={} chars={} entries={}",
                u8::from(pinned),
                text.chars().count(),
                store.len()
            ));
        }
        crate::rows::request_rebuild(&self.state);
    }

    /// Delete every checked row; with no highlighted rows delete the item in
    /// the editor selection (the pre-paging behavior).
    fn delete(&self) {
        let checked = self.checked_texts();
        let mut store = fresh_store(&self.state);
        if !checked.is_empty() {
            let removed = checked
                .iter()
                .filter(|text| store.delete_text(text).is_some())
                .count();
            if removed > 0 && commit(&self.state, &store) {
                let editor_selected = self.selected.borrow().clone();
                if editor_selected.is_some_and(|text| checked.contains(&text)) {
                    *self.selected.borrow_mut() = None;
                }
                self.state.borrow().emit(&format!(
                    "KIBO clipboard window action=delete_selected removed={removed} entries={}",
                    store.len()
                ));
                crate::rows::request_rebuild(&self.state);
            }
            return;
        }
        let Some(text) = self.selected.borrow().clone() else {
            return;
        };
        if store.delete_text(&text).is_none() {
            return;
        }
        if commit(&self.state, &store) {
            *self.selected.borrow_mut() = None;
            self.state.borrow().emit(&format!(
                "KIBO clipboard window action=delete chars={} entries={}",
                text.chars().count(),
                store.len()
            ));
        }
        crate::rows::request_rebuild(&self.state);
    }

    fn clear_unpinned(&self) {
        let mut store = fresh_store(&self.state);
        let removed = store.clear_unpinned();
        if commit(&self.state, &store) {
            self.state.borrow().emit(&format!(
                "KIBO clipboard window action=clear removed={removed} entries={}",
                store.len()
            ));
        }
        crate::rows::request_rebuild(&self.state);
    }

    /// Pause or resume saving new copies (same store flag as the page key).
    fn toggle_pause(&self) {
        let mut store = fresh_store(&self.state);
        store.paused = !store.paused;
        let paused = store.paused;
        if commit(&self.state, &store) {
            self.state
                .borrow()
                .emit(&format!("KIBO clipboard paused={}", u8::from(paused)));
        }
        crate::rows::request_rebuild(&self.state);
    }

    fn sync_pause_label(&self) {
        let strings = self.state.borrow().strings;
        let paused = fresh_store(&self.state).paused;
        self.pause.set_label(if paused {
            strings.clip_resume
        } else {
            strings.clip_pause
        });
    }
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
        .default_width(480)
        .default_height(560)
        .build();
    window.set_can_focus(true);
    let rtl = {
        let st = state.borrow();
        st.lang.is_rtl() && st.config.keyboard.rtl_ui
    };
    window.set_direction(if rtl {
        gtk::TextDirection::Rtl
    } else {
        gtk::TextDirection::Ltr
    });
    let root = GtkBox::new(Orientation::Vertical, 8);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);
    let heading = Label::new(Some(strings.clipboard_tooltip));
    heading.add_css_class("kibo-title");
    heading.set_halign(Align::Start);
    root.append(&heading);
    let privacy = Label::new(Some(strings.clip_privacy_hint));
    privacy.add_css_class("kibo-translate-empty");
    privacy.set_halign(Align::Start);
    privacy.set_wrap(true);
    root.append(&privacy);
    let search = Entry::new();
    search.set_placeholder_text(Some(strings.clip_search_placeholder));
    search.set_hexpand(true);
    root.append(&search);
    let list = ListBox::new();
    // Multiple selection: Ctrl/Shift click marks rows for Delete selected.
    list.set_selection_mode(SelectionMode::Multiple);
    let scrolled = ScrolledWindow::builder()
        .min_content_height(180)
        .vexpand(true)
        .child(&list)
        .build();
    root.append(&scrolled);
    let pager_box = GtkBox::new(Orientation::Horizontal, 6);
    let prev = Button::with_label(strings.clip_prev);
    let pager = Label::new(Some(""));
    pager.set_hexpand(true);
    pager.set_halign(Align::Center);
    let next = Button::with_label(strings.clip_next);
    pager_box.append(&prev);
    pager_box.append(&pager);
    pager_box.append(&next);
    root.append(&pager_box);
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
    let delete = Button::with_label(strings.clip_delete_selected);
    let clear = Button::with_label(strings.clip_clear);
    let pause = Button::with_label(strings.clip_pause);
    let close_button = Button::with_label(strings.settings_close);
    for button in [&save, &add, &toggle, &delete, &clear, &pause, &close_button] {
        buttons.append(button);
    }
    root.append(&buttons);
    window.set_child(Some(&root));

    let ui = Rc::new(Ui {
        state: Rc::clone(state),
        list,
        search,
        editor,
        selected: Rc::new(RefCell::new(None)),
        clear_armed: Rc::new(Cell::new(false)),
        clear,
        pause,
        page: Rc::new(Cell::new(0)),
        pager,
    });
    ui.sync_pause_label();

    {
        let ui = Rc::clone(&ui);
        let search = ui.search.clone();
        search.connect_changed(move |_| {
            // Changing the search drops the selection and returns to page 1
            // so Save cannot edit a hidden item by accident.
            *ui.selected.borrow_mut() = None;
            ui.editor.buffer().set_text("");
            ui.disarm();
            ui.page.set(0);
            ui.refresh(true);
        });
    }
    {
        let ui = Rc::clone(&ui);
        let list = ui.list.clone();
        list.connect_row_activated(move |_, row| {
            let index = usize::try_from(row.index()).unwrap_or(usize::MAX);
            let store = fresh_store(&ui.state);
            let (_, items) = matching_items(&store, &ui.search.text(), ui.page.get());
            if let Some(item) = items.get(index) {
                *ui.selected.borrow_mut() = Some(item.text.clone());
                ui.editor.buffer().set_text(&item.text);
                ui.state.borrow().emit(&format!(
                    "KIBO clipboard window selected chars={} pinned={}",
                    item.text.chars().count(),
                    u8::from(item.pinned)
                ));
            }
        });
    }
    {
        let ui = Rc::clone(&ui);
        save.connect_clicked(move |_| {
            ui.disarm();
            let buffer = ui.editor.buffer();
            let text = buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .to_string();
            ui.save_edit(&text);
            ui.refresh(false);
        });
    }
    {
        let ui = Rc::clone(&ui);
        add.connect_clicked(move |_| {
            ui.disarm();
            let buffer = ui.editor.buffer();
            let text = buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .to_string();
            let mut store = fresh_store(&ui.state);
            let chars = text.chars().count();
            if store.add_pinned(&text) {
                if commit(&ui.state, &store) {
                    *ui.selected.borrow_mut() = Some(kibo_core::digits::latin_digits(&text));
                    ui.state.borrow().emit(&format!(
                        "KIBO clipboard window action=add entries={}",
                        store.len()
                    ));
                    crate::rows::request_rebuild(&ui.state);
                }
            } else {
                ui.state.borrow().emit(&format!(
                    "KIBO clipboard window action=add changed=0 chars={chars}"
                ));
            }
            ui.refresh(false);
        });
    }
    {
        let ui = Rc::clone(&ui);
        toggle.connect_clicked(move |_| {
            ui.disarm();
            ui.toggle_pin();
            ui.refresh(false);
        });
    }
    {
        let ui = Rc::clone(&ui);
        delete.connect_clicked(move |_| {
            ui.disarm();
            ui.delete();
            ui.refresh(false);
        });
    }
    {
        let ui = Rc::clone(&ui);
        let pause = ui.pause.clone();
        pause.connect_clicked(move |_| {
            ui.disarm();
            ui.toggle_pause();
            ui.sync_pause_label();
            ui.refresh(false);
        });
    }
    {
        let ui = Rc::clone(&ui);
        let clear = ui.clear.clone();
        clear.connect_clicked(move |button| {
            if ui.clear_armed.get() {
                ui.clear_armed.set(false);
                button.set_label(ui.clear_label());
                ui.clear_unpinned();
                ui.refresh(false);
            } else {
                ui.clear_armed.set(true);
                button.set_label(ui.state.borrow().strings.clip_clear_confirm);
            }
        });
    }
    {
        let ui = Rc::clone(&ui);
        prev.connect_clicked(move |_| {
            let current = ui.page.get();
            if current > 0 {
                ui.page.set(current - 1);
                ui.refresh(false);
            }
        });
    }
    {
        let ui = Rc::clone(&ui);
        next.connect_clicked(move |_| {
            let store = fresh_store(&ui.state);
            let (total, _) = matching_items(&store, &ui.search.text(), 0);
            let pages = total.div_ceil(PAGE_SIZE).max(1);
            let current = ui.page.get();
            if current + 1 < pages {
                ui.page.set(current + 1);
                ui.refresh(false);
            }
        });
    }
    {
        let ui = Rc::clone(&ui);
        close_button.connect_clicked(move |_| close(&ui.state));
    }
    {
        let ui = Rc::clone(&ui);
        window.connect_close_request(move |win| {
            win.set_visible(false);
            ui.state.borrow().emit("KIBO clipboard window closed");
            glib::Propagation::Stop
        });
    }
    ui.refresh(false);
    let old = {
        let mut st = state.borrow_mut();
        st.clipboard_window.replace(window.clone())
    };
    drop(old);
    window.present();
    ui.search.grab_focus();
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
