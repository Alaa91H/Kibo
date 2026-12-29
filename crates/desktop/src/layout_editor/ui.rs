use super::*;

pub(crate) fn text_row(label_text: &str, entry: &Entry, rtl: bool) -> GtkBox {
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
    heading.add_css_class("vk-settings-title");
    heading.set_halign(Align::Start);
    root.append(&heading);
    let hint = Label::new(Some(strings.layout_editor_hint));
    hint.add_css_class("vk-settings-note");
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
    status.add_css_class("vk-settings-note");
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
            s.emit("VKBD layout_editor closed");
            Propagation::Stop
        });
    }

    editor.refresh_rows();
    editor.populate_entries();
    state.borrow_mut().layout_editor_window = Some(window.clone());
    let (row_count, key_count) = model::counts(&editor.data.borrow().rows);
    state.borrow().emit(&format!(
        "VKBD layout_editor open rows={row_count} keys={key_count}"
    ));
    window.present();
}
