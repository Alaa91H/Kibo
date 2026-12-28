//! Drag-and-drop custom keyboard layout editor.
//!
//! Opened from the Layout (Customize) settings page. It loads the active
//! custom layout when one exists, otherwise the current XKB layout rows. Keys
//! can be selected and edited (label, typed text, optional Shift text),
//! reordered by dragging a key onto another key, added, deleted, or reloaded
//! from the XKB layout. `Save and apply` validates the JSON through
//! `kibo_core::layout_json::save_layout`, writes
//! `<config>/layouts/<name>.json`, and applies it with `layout_file`.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4 as gtk;
use gtk4::glib::Propagation;
use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Entry, Label, Orientation, Window};
use kibo_core::layout_json::{self, CustomKey, CustomLayout, MAX_LABEL_CHARS, MAX_TEXT_CHARS};

use crate::app::{KeyboardApp, escape};
use crate::i18n::Strings;
use crate::layout_editor_model::{self as model, EditError, EditorData};

struct Editor {
    keyboard: Rc<RefCell<KeyboardApp>>,
    window: Window,
    rows_box: GtkBox,
    name_entry: Entry,
    label_entry: Entry,
    text_entry: Entry,
    shift_entry: Entry,
    info: Label,
    status: Label,
    strings: Strings,
    data: Rc<RefCell<EditorData>>,
}

/// Build editable rows from the active XKB layout (base and Shift levels).
fn rows_from_xkb(st: &KeyboardApp) -> Vec<Vec<CustomKey>> {
    let base = st.layout.row_texts(false);
    let shifted = st.layout.row_texts(true);
    base.into_iter()
        .enumerate()
        .map(|(row_index, row)| {
            row.into_iter()
                .enumerate()
                .map(|(key_index, text)| {
                    let shifted_text = shifted
                        .get(row_index)
                        .and_then(|shifted_row| shifted_row.get(key_index))
                        .filter(|shifted| **shifted != text)
                        .cloned();
                    CustomKey {
                        label: kibo_core::keys::display_label(&text),
                        text,
                        shift: shifted_text,
                    }
                })
                .collect()
        })
        .collect()
}

fn initial_data(st: &KeyboardApp) -> EditorData {
    let strings = st.strings;
    let mut name = None;
    let mut rows = None;
    if let Some(layout) = &st.custom_layout {
        name = Some(layout.name.clone());
        rows = Some(layout.rows.clone());
    } else if let Some(path) = st.config.keyboard.layout_file.as_deref()
        && let Ok(layout) = layout_json::load_layout(std::path::Path::new(path))
    {
        name = Some(layout.name.clone());
        rows = Some(layout.rows);
    }
    let rows = rows.unwrap_or_else(|| rows_from_xkb(st));
    let rows = if rows.is_empty() {
        model::default_rows()
    } else {
        rows
    };
    model::new_data(
        name.unwrap_or_else(|| strings.layout_editor_default_name.to_string()),
        rows,
    )
}

impl Editor {
    fn emit(&self, line: &str) {
        self.keyboard.borrow().emit(line);
    }

    fn set_status(&self, text: &str) {
        self.status.set_label(text);
    }

    fn update_title(&self) {
        let dirty = self.data.borrow().dirty;
        self.window.set_title(Some(&format!(
            "{}{}",
            self.strings.layout_editor_title,
            if dirty { " *" } else { "" }
        )));
    }

    fn refresh_rows(self: &Rc<Self>) {
        while let Some(child) = self.rows_box.first_child() {
            self.rows_box.remove(&child);
        }
        let (rows, selected) = {
            let data = self.data.borrow();
            (data.rows.clone(), data.selected)
        };
        for (row_index, row) in rows.iter().enumerate() {
            let row_box = GtkBox::new(Orientation::Horizontal, 4);
            row_box.add_css_class("kibo-layout-row");
            // Match the keyboard, which keeps key rows left-to-right even in
            // the right-to-left Arabic interface.
            row_box.set_direction(gtk::TextDirection::Ltr);
            row_box.set_halign(Align::Center);
            for (key_index, key) in row.iter().enumerate() {
                let label_text = if key.label.is_empty() {
                    key.text.as_str()
                } else {
                    key.label.as_str()
                };
                let button = Button::with_label(label_text);
                button.add_css_class("kibo-layout-editor-key");
                button.set_size_request(44, 40);
                if selected == Some((row_index, key_index)) {
                    button.add_css_class("kibo-editor-selected");
                }
                let tooltip = match &key.shift {
                    Some(shift) => format!("{} / {shift}", key.text),
                    None => key.text.clone(),
                };
                button.set_tooltip_text(Some(&tooltip));
                {
                    let editor = Rc::clone(self);
                    button.connect_clicked(move |_| editor.select(row_index, key_index));
                }
                // Drag source: carry this key's coordinates to a drop target.
                let payload = format!("{row_index}:{key_index}");
                let source = gtk::DragSource::new();
                source.set_actions(gtk::gdk::DragAction::MOVE);
                source.connect_prepare(move |_, _, _| {
                    Some(gtk::gdk::ContentProvider::for_value(
                        &gtk::glib::Value::from(payload.as_str()),
                    ))
                });
                button.add_controller(source);
                // Drop target: a key dropped here swaps the two keys.
                let target =
                    gtk::DropTarget::new(gtk::glib::Type::STRING, gtk::gdk::DragAction::MOVE);
                {
                    let editor = Rc::clone(self);
                    target.connect_drop(move |_, value, _, _| {
                        let Ok(payload) = value.get::<String>() else {
                            return false;
                        };
                        let Some((from_row, from_col)) = model::parse_payload(&payload) else {
                            return false;
                        };
                        editor.swap_keys(from_row, from_col, row_index, key_index)
                    });
                }
                button.add_controller(target);
                row_box.append(&button);
            }
            self.rows_box.append(&row_box);
        }
    }

    fn populate_entries(&self) {
        let data = self.data.borrow();
        let Some((row, col)) = data.selected else {
            self.info.set_label(self.strings.layout_editor_select_hint);
            self.label_entry.set_text("");
            self.text_entry.set_text("");
            self.shift_entry.set_text("");
            return;
        };
        let Some(key) = data.rows.get(row).and_then(|keys| keys.get(col)) else {
            return;
        };
        self.label_entry.set_text(&key.label);
        self.text_entry.set_text(&key.text);
        self.shift_entry
            .set_text(key.shift.as_deref().unwrap_or(""));
        self.info.set_label(&format!(
            "{} ({}, {}): {}",
            self.strings.layout_editor_selected,
            row + 1,
            col + 1,
            key.label
        ));
    }

    fn select(self: &Rc<Self>, row: usize, col: usize) {
        {
            let mut data = self.data.borrow_mut();
            if data.rows.get(row).and_then(|keys| keys.get(col)).is_none() {
                return;
            }
            data.selected = Some((row, col));
        }
        self.populate_entries();
        self.refresh_rows();
        let (label, text) = {
            let data = self.data.borrow();
            let key = &data.rows[row][col];
            (key.label.clone(), key.text.clone())
        };
        self.emit(&format!(
            "KIBO layout_editor selected row={} col={} label=\"{}\" text=\"{}\"",
            row + 1,
            col + 1,
            escape(&label),
            escape(&text)
        ));
    }

    fn clear_selection(&self) {
        model::clear_selection(&mut self.data.borrow_mut());
        self.populate_entries();
    }

    /// Map a model error to the localized status text shown under the grid.
    fn error_status(&self, error: &EditError) -> &'static str {
        match error {
            EditError::NeedKey => self.strings.layout_editor_need_key,
            EditError::MaxKey => self.strings.layout_editor_max_key,
            EditError::MaxRow => self.strings.layout_editor_max_row,
            EditError::MinKey => self.strings.layout_editor_min_key,
            EditError::Invalid(_) | EditError::OutOfRange => self.strings.layout_editor_invalid,
        }
    }

    /// Keyboard-accessible swap: move the selected key one place left
    /// (`delta = -1`) or right (`delta = 1`) inside its row.
    fn swap_selected_with(self: &Rc<Self>, delta: i32) {
        let target = model::swap_neighbor_target(&self.data.borrow(), delta);
        let Some((row, col, neighbor)) = target else {
            if self.data.borrow().selected.is_none() {
                self.set_status(self.strings.layout_editor_need_key);
            }
            return;
        };
        self.swap_keys(row, col, row, neighbor);
    }

    /// Swap the key at `(from_row, from_col)` with `(to_row, to_col)`.
    fn swap_keys(
        self: &Rc<Self>,
        from_row: usize,
        from_col: usize,
        to_row: usize,
        to_col: usize,
    ) -> bool {
        let swapped = model::swap_keys(
            &mut self.data.borrow_mut(),
            from_row,
            from_col,
            to_row,
            to_col,
        );
        if !swapped {
            return false;
        }
        self.populate_entries();
        self.refresh_rows();
        self.update_title();
        self.set_status(self.strings.layout_editor_swapped);
        self.emit(&format!(
            "KIBO layout_editor swapped from={},{} to={},{}",
            from_row + 1,
            from_col + 1,
            to_row + 1,
            to_col + 1
        ));
        true
    }

    fn apply_change(self: &Rc<Self>) {
        let raw_label = self.label_entry.text().to_string();
        let raw_text = self.text_entry.text().to_string();
        let raw_shift = self.shift_entry.text().to_string();
        let outcome = {
            let mut data = self.data.borrow_mut();
            model::apply_change(&mut data, &raw_label, &raw_text, &raw_shift)
        };
        let key = match outcome {
            Ok(key) => key,
            Err(err) => {
                self.set_status(self.error_status(&err));
                if let EditError::Invalid(detail) = &err {
                    self.emit(&format!(
                        "KIBO layout_editor edit_failed error=\"{}\"",
                        escape(detail)
                    ));
                }
                return;
            }
        };
        let (row, col) = self.data.borrow().selected.unwrap_or((0, 0));
        self.populate_entries();
        self.refresh_rows();
        self.update_title();
        self.set_status("");
        self.emit(&format!(
            "KIBO layout_editor edited row={} col={} label=\"{}\" text=\"{}\"",
            row + 1,
            col + 1,
            escape(&key.label),
            escape(&key.text)
        ));
    }

    fn add_key(self: &Rc<Self>) {
        let outcome = model::add_key(&mut self.data.borrow_mut());
        let (row, new_col) = match outcome {
            Ok(position) => position,
            Err(err) => {
                self.set_status(self.error_status(&err));
                return;
            }
        };
        self.populate_entries();
        self.refresh_rows();
        self.update_title();
        self.set_status("");
        self.emit(&format!(
            "KIBO layout_editor key_added row={} col={}",
            row + 1,
            new_col + 1
        ));
    }

    fn add_row(self: &Rc<Self>) {
        let outcome = model::add_row(&mut self.data.borrow_mut());
        let row = match outcome {
            Ok(row) => row,
            Err(err) => {
                self.set_status(self.error_status(&err));
                return;
            }
        };
        self.populate_entries();
        self.refresh_rows();
        self.update_title();
        self.set_status("");
        self.emit(&format!("KIBO layout_editor row_added row={}", row + 1));
    }

    fn delete_key(self: &Rc<Self>) {
        let outcome = model::delete_key(&mut self.data.borrow_mut());
        let (row, col) = match outcome {
            Ok(position) => position,
            Err(err) => {
                self.set_status(self.error_status(&err));
                return;
            }
        };
        self.clear_selection();
        self.refresh_rows();
        self.update_title();
        self.set_status("");
        self.emit(&format!(
            "KIBO layout_editor key_deleted row={} col={}",
            row + 1,
            col + 1
        ));
    }

    fn reset_from_keyboard(self: &Rc<Self>) {
        let rows = {
            let st = self.keyboard.borrow();
            rows_from_xkb(&st)
        };
        model::reset_rows(&mut self.data.borrow_mut(), rows);
        self.clear_selection();
        self.refresh_rows();
        self.update_title();
        self.set_status("");
        let (row_count, key_count) = model::counts(&self.data.borrow().rows);
        self.emit(&format!(
            "KIBO layout_editor reset rows={row_count} keys={key_count}"
        ));
    }

    fn save_and_apply(self: &Rc<Self>) {
        let layout = {
            let data = self.data.borrow();
            CustomLayout {
                name: data.name.trim().to_string(),
                rows: data.rows.clone(),
            }
        };
        let json = match layout_json::to_json(&layout) {
            Ok(json) => json,
            Err(err) => {
                let message = format!("{}: {err}", self.strings.layout_editor_invalid);
                self.set_status(&message);
                self.emit(&format!(
                    "KIBO layout_editor save_failed error=\"{}\"",
                    escape(&err)
                ));
                return;
            }
        };
        if let Err(err) = layout_json::parse_layout(&json) {
            let message = format!("{}: {err}", self.strings.layout_editor_invalid);
            self.set_status(&message);
            self.emit(&format!(
                "KIBO layout_editor save_failed error=\"{}\"",
                escape(&err)
            ));
            return;
        }
        let Some(config_path) = kibo_core::config::config_path() else {
            let message = self.strings.layout_editor_save_failed;
            self.set_status(message);
            self.emit("KIBO layout_editor save_failed error=\"no config directory\"");
            return;
        };
        let Some(config_dir) = config_path.parent() else {
            let message = self.strings.layout_editor_save_failed;
            self.set_status(message);
            self.emit("KIBO layout_editor save_failed error=\"no config directory\"");
            return;
        };
        let filename = model::sanitize_filename(&layout.name);
        let path = config_dir.join("layouts").join(format!("{filename}.json"));
        if let Err(err) = layout_json::save_layout(&path, &layout) {
            let message = format!("{}: {err}", self.strings.layout_editor_save_failed);
            self.set_status(&message);
            self.emit(&format!(
                "KIBO layout_editor save_failed error=\"{}\"",
                escape(&err)
            ));
            return;
        }
        let Some(path_text) = path.to_str() else {
            let message = self.strings.layout_editor_save_failed;
            self.set_status(message);
            return;
        };
        match crate::settings::apply_setting(&self.keyboard, "layout_file", path_text) {
            Ok(()) => {
                model::mark_saved(&mut self.data.borrow_mut());
                self.update_title();
                self.set_status(self.strings.layout_editor_applied);
                // Refresh the Layout page behind the editor so the source
                // label and the clear button match the saved layout.
                crate::settings_ui::reopen_on_layout(&self.keyboard);
            }
            Err(err) => {
                let message = format!("{}: {err}", self.strings.layout_editor_save_failed);
                self.set_status(&message);
                self.emit(&format!(
                    "KIBO layout_editor save_failed error=\"{}\"",
                    escape(&err)
                ));
                return;
            }
        }
        let (row_count, key_count) = model::counts(&layout.rows);
        self.emit(&format!(
            "KIBO layout_editor saved name=\"{}\" path=\"{}\" rows={row_count} keys={key_count}",
            escape(&layout.name),
            escape(path_text)
        ));
    }
}

fn text_row(label_text: &str, entry: &Entry, rtl: bool) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 8);
    let label = Label::new(Some(label_text));
    label.set_halign(Align::Start);
    label.set_size_request(150, -1);
    entry.set_hexpand(true);
    if rtl {
        gtk::prelude::EditableExt::set_alignment(entry, 1.0);
    }
    row.append(&label);
    row.append(entry);
    row
}

/// Open (or present) the layout editor window for `state`.
pub(crate) fn open(state: &Rc<RefCell<KeyboardApp>>) {
    let existing = state.borrow().layout_editor_window.clone();
    if let Some(existing) = existing {
        existing.present();
        return;
    }
    let (strings, data, rtl) = {
        let st = state.borrow();
        let rtl = st.lang.is_rtl() && st.config.keyboard.rtl_ui;
        (st.strings, initial_data(&st), rtl)
    };
    let window = Window::builder()
        .title(strings.layout_editor_title)
        .resizable(true)
        .default_width(780)
        .default_height(640)
        .build();
    window.set_can_focus(true);
    window.set_hide_on_close(true);
    window.set_direction(if rtl {
        gtk::TextDirection::Rtl
    } else {
        gtk::TextDirection::Ltr
    });
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(14);
    root.set_margin_end(14);

    let heading = Label::new(Some(strings.layout_editor_title));
    heading.add_css_class("kibo-settings-title");
    heading.set_halign(Align::Start);
    root.append(&heading);
    let hint = Label::new(Some(strings.layout_editor_hint));
    hint.add_css_class("kibo-settings-note");
    hint.set_halign(Align::Start);
    hint.set_xalign(0.0);
    hint.set_wrap(true);
    root.append(&hint);

    let name_entry = Entry::new();
    name_entry.set_text(&data.name);
    name_entry.set_max_length(32);
    root.append(&text_row(strings.layout_editor_name, &name_entry, rtl));

    let rows_box = GtkBox::new(Orientation::Vertical, 6);
    rows_box.set_halign(Align::Center);
    let scroll = gtk::ScrolledWindow::builder()
        .min_content_height(200)
        .max_content_height(300)
        .propagate_natural_height(true)
        .vexpand(true)
        .child(&rows_box)
        .build();
    root.append(&scroll);

    let info = Label::new(Some(strings.layout_editor_select_hint));
    info.set_halign(Align::Start);
    info.set_xalign(0.0);
    root.append(&info);

    let label_entry = Entry::new();
    label_entry.set_max_length(MAX_LABEL_CHARS as i32);
    let text_entry = Entry::new();
    text_entry.set_max_length(MAX_TEXT_CHARS as i32);
    let shift_entry = Entry::new();
    shift_entry.set_max_length(MAX_TEXT_CHARS as i32);
    root.append(&text_row(strings.layout_editor_label, &label_entry, rtl));
    root.append(&text_row(strings.layout_editor_text, &text_entry, rtl));
    root.append(&text_row(strings.layout_editor_shift, &shift_entry, rtl));

    let status = Label::new(None);
    status.add_css_class("kibo-settings-note");
    status.set_halign(Align::Start);
    status.set_xalign(0.0);
    root.append(&status);

    let buttons = GtkBox::new(Orientation::Horizontal, 6);
    let apply_button = Button::with_label(strings.layout_editor_apply);
    let add_key_button = Button::with_label(strings.layout_editor_add_key);
    let add_row_button = Button::with_label(strings.layout_editor_add_row);
    let delete_button = Button::with_label(strings.layout_editor_remove_key);
    let reset_button = Button::with_label(strings.layout_editor_reset);
    let save_button = Button::with_label(strings.layout_editor_save);
    let close_button = Button::with_label(strings.layout_editor_close);
    save_button.add_css_class("suggested-action");
    for button in [
        &apply_button,
        &add_key_button,
        &add_row_button,
        &delete_button,
        &reset_button,
    ] {
        buttons.append(button);
    }
    buttons.append(&close_button);
    buttons.append(&save_button);
    root.append(&buttons);

    window.set_child(Some(&root));
    let data = Rc::new(RefCell::new(data));
    let editor = Rc::new(Editor {
        keyboard: Rc::clone(state),
        window: window.clone(),
        rows_box,
        name_entry,
        label_entry,
        text_entry,
        shift_entry,
        info,
        status,
        strings,
        data,
    });

    {
        let editor = Rc::clone(&editor);
        let name_entry = editor.name_entry.clone();
        name_entry.connect_changed(move |entry| {
            model::set_name(&mut editor.data.borrow_mut(), &entry.text());
            editor.update_title();
        });
    }
    {
        let editor = Rc::clone(&editor);
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, state| {
            if !state.contains(gtk::gdk::ModifierType::ALT_MASK) {
                return Propagation::Proceed;
            }
            match key {
                gtk::gdk::Key::Left => {
                    editor.swap_selected_with(-1);
                    Propagation::Stop
                }
                gtk::gdk::Key::Right => {
                    editor.swap_selected_with(1);
                    Propagation::Stop
                }
                _ => Propagation::Proceed,
            }
        });
        window.add_controller(keys);
    }
    {
        let editor = Rc::clone(&editor);
        apply_button.connect_clicked(move |_| editor.apply_change());
    }
    {
        let editor = Rc::clone(&editor);
        add_key_button.connect_clicked(move |_| editor.add_key());
    }
    {
        let editor = Rc::clone(&editor);
        add_row_button.connect_clicked(move |_| editor.add_row());
    }
    {
        let editor = Rc::clone(&editor);
        delete_button.connect_clicked(move |_| editor.delete_key());
    }
    {
        let editor = Rc::clone(&editor);
        reset_button.connect_clicked(move |_| editor.reset_from_keyboard());
    }
    {
        let editor = Rc::clone(&editor);
        save_button.connect_clicked(move |_| editor.save_and_apply());
    }
    {
        let st = Rc::clone(state);
        close_button.connect_clicked(move |_| {
            // Drop the borrow before `close()`, which synchronously emits
            // `close_request` and borrows the keyboard state mutably.
            let window = st.borrow().layout_editor_window.clone();
            if let Some(window) = window {
                window.close();
            }
        });
    }
    {
        let st = Rc::clone(state);
        window.connect_close_request(move |win| {
            win.set_visible(false);
            let mut s = st.borrow_mut();
            s.layout_editor_window = None;
            s.emit("KIBO layout_editor closed");
            Propagation::Stop
        });
    }

    editor.refresh_rows();
    editor.populate_entries();
    state.borrow_mut().layout_editor_window = Some(window.clone());
    let (row_count, key_count) = model::counts(&editor.data.borrow().rows);
    state.borrow().emit(&format!(
        "KIBO layout_editor open name=\"{}\" rows={row_count} keys={key_count}",
        escape(&editor.data.borrow().name)
    ));
    window.present();
}
