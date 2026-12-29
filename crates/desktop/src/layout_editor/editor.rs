use super::*;

pub(crate) struct Editor {
    pub(crate) keyboard: Rc<RefCell<KeyboardApp>>,
    pub(crate) window: Window,
    pub(crate) rows_box: GtkBox,
    pub(crate) name_entry: Entry,
    pub(crate) label_entry: Entry,
    pub(crate) text_entry: Entry,
    pub(crate) shift_entry: Entry,
    pub(crate) info: Label,
    pub(crate) status: Label,
    pub(crate) strings: Strings,
    pub(crate) data: Rc<RefCell<EditorData>>,
}

/// Build editable rows from the active XKB layout (base and Shift levels).
pub(crate) fn rows_from_xkb(st: &KeyboardApp) -> Vec<Vec<CustomKey>> {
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
                        label: domain::keys::display_label(&text),
                        text,
                        shift: shifted_text,
                    }
                })
                .collect()
        })
        .collect()
}

pub(crate) fn initial_data(st: &KeyboardApp) -> EditorData {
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
    pub(crate) fn emit(&self, line: &str) {
        self.keyboard.borrow().emit(line);
    }

    pub(crate) fn set_status(&self, text: &str) {
        self.status.set_label(text);
    }

    pub(crate) fn update_title(&self) {
        let dirty = self.data.borrow().dirty;
        self.window.set_title(Some(&format!(
            "{}{}",
            self.strings.layout_editor_title,
            if dirty { " *" } else { "" }
        )));
    }

    pub(crate) fn refresh_rows(self: &Rc<Self>) {
        while let Some(child) = self.rows_box.first_child() {
            self.rows_box.remove(&child);
        }
        let (rows, selected) = {
            let data = self.data.borrow();
            (data.rows.clone(), data.selected)
        };
        for (row_index, row) in rows.iter().enumerate() {
            let row_box = GtkBox::new(Orientation::Horizontal, 4);
            row_box.add_css_class("vk-layout-row");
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
                button.add_css_class("vk-layout-editor-key");
                button.set_size_request(44, 40);
                if selected == Some((row_index, key_index)) {
                    button.add_css_class("vk-editor-selected");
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

    pub(crate) fn populate_entries(&self) {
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

    pub(crate) fn select(self: &Rc<Self>, row: usize, col: usize) {
        {
            let mut data = self.data.borrow_mut();
            if data.rows.get(row).and_then(|keys| keys.get(col)).is_none() {
                return;
            }
            data.selected = Some((row, col));
        }
        self.populate_entries();
        self.refresh_rows();
        self.emit(&format!(
            "VKBD layout_editor selected row={} col={}",
            row + 1,
            col + 1
        ));
    }

    pub(crate) fn clear_selection(&self) {
        model::clear_selection(&mut self.data.borrow_mut());
        self.populate_entries();
    }

    /// Map a model error to the localized status text shown under the grid.
    pub(crate) fn error_status(&self, error: &EditError) -> &'static str {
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
    pub(crate) fn swap_selected_with(self: &Rc<Self>, delta: i32) {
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
    pub(crate) fn swap_keys(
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
            "VKBD layout_editor swapped from={},{} to={},{}",
            from_row + 1,
            from_col + 1,
            to_row + 1,
            to_col + 1
        ));
        true
    }

    pub(crate) fn apply_change(self: &Rc<Self>) {
        let raw_label = self.label_entry.text().to_string();
        let raw_text = self.text_entry.text().to_string();
        let raw_shift = self.shift_entry.text().to_string();
        let outcome = {
            let mut data = self.data.borrow_mut();
            model::apply_change(&mut data, &raw_label, &raw_text, &raw_shift)
        };
        match outcome {
            Ok(_) => {}
            Err(err) => {
                self.set_status(self.error_status(&err));
                if let EditError::Invalid(detail) = &err {
                    self.emit(&format!(
                        "VKBD layout_editor edit_failed error=\"{}\"",
                        escape(detail)
                    ));
                }
                return;
            }
        }
        let (row, col) = self.data.borrow().selected.unwrap_or((0, 0));
        self.populate_entries();
        self.refresh_rows();
        self.update_title();
        self.set_status("");
        self.emit(&format!(
            "VKBD layout_editor edited row={} col={}",
            row + 1,
            col + 1
        ));
    }

    pub(crate) fn add_key(self: &Rc<Self>) {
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
            "VKBD layout_editor key_added row={} col={}",
            row + 1,
            new_col + 1
        ));
    }

    pub(crate) fn add_row(self: &Rc<Self>) {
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
        self.emit(&format!("VKBD layout_editor row_added row={}", row + 1));
    }

    pub(crate) fn delete_key(self: &Rc<Self>) {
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
            "VKBD layout_editor key_deleted row={} col={}",
            row + 1,
            col + 1
        ));
    }

    pub(crate) fn reset_from_keyboard(self: &Rc<Self>) {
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
            "VKBD layout_editor reset rows={row_count} keys={key_count}"
        ));
    }

    pub(crate) fn save_and_apply(self: &Rc<Self>) {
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
                    "VKBD layout_editor save_failed error=\"{}\"",
                    escape(&err)
                ));
                return;
            }
        };
        if let Err(err) = layout_json::parse_layout(&json) {
            let message = format!("{}: {err}", self.strings.layout_editor_invalid);
            self.set_status(&message);
            self.emit(&format!(
                "VKBD layout_editor save_failed error=\"{}\"",
                escape(&err)
            ));
            return;
        }
        let Some(config_path) = domain::config::config_path() else {
            let message = self.strings.layout_editor_save_failed;
            self.set_status(message);
            self.emit("VKBD layout_editor save_failed error=\"no config directory\"");
            return;
        };
        let Some(config_dir) = config_path.parent() else {
            let message = self.strings.layout_editor_save_failed;
            self.set_status(message);
            self.emit("VKBD layout_editor save_failed error=\"no config directory\"");
            return;
        };
        let filename = model::sanitize_filename(&layout.name);
        let path = config_dir.join("layouts").join(format!("{filename}.json"));
        if let Err(err) = layout_json::save_layout(&path, &layout) {
            let message = format!("{}: {err}", self.strings.layout_editor_save_failed);
            self.set_status(&message);
            self.emit(&format!(
                "VKBD layout_editor save_failed error=\"{}\"",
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
                    "VKBD layout_editor save_failed error=\"{}\"",
                    escape(&err)
                ));
                return;
            }
        }
        let (row_count, key_count) = model::counts(&layout.rows);
        self.emit(&format!(
            "VKBD layout_editor saved rows={row_count} keys={key_count}"
        ));
    }
}
