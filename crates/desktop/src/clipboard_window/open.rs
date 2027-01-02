use super::*;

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
    let direction = {
        let st = state.borrow();
        crate::app::interface_direction(st.lang, st.config.keyboard.rtl_ui)
    };
    window.set_direction(direction);
    let root = GtkBox::new(Orientation::Vertical, 8);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);
    let heading = Label::new(Some(strings.clipboard_tooltip));
    heading.add_css_class("vk-title");
    heading.set_halign(Align::Start);
    root.append(&heading);
    let privacy = Label::new(Some(strings.clip_privacy_hint));
    privacy.add_css_class("vk-translate-empty");
    privacy.set_halign(Align::Start);
    privacy.set_wrap(true);
    root.append(&privacy);
    let search = Entry::new();
    search.set_placeholder_text(Some(strings.clip_search_placeholder));
    crate::text_dir::follow_direction(&search, direction);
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
    crate::text_dir::follow_buffer_direction(&editor, &editor.buffer(), direction);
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
                    "VKBD clipboard window selected chars={} pinned={}",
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
                    *ui.selected.borrow_mut() = Some(domain::digits::latin_digits(&text));
                    ui.state.borrow().emit(&format!(
                        "VKBD clipboard window action=add entries={}",
                        store.len()
                    ));
                    crate::rows::request_rebuild(&ui.state);
                }
            } else {
                ui.state.borrow().emit(&format!(
                    "VKBD clipboard window action=add changed=0 chars={chars}"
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
        // Mouse wheel over the pager flips pages (scroll up = previous,
        // scroll down = next); the list keeps its own scrolling.
        let ui = Rc::clone(&ui);
        let wheel = gtk::EventControllerScroll::new(
            gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE,
        );
        wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
        wheel.connect_scroll(move |_, _dx, dy| {
            if dy == 0.0 {
                return glib::Propagation::Proceed;
            }
            ui.disarm();
            let store = fresh_store(&ui.state);
            let query = ui.search.text();
            let (total, _) = matching_items(&store, &query, 0);
            let pages = total.div_ceil(PAGE_SIZE).max(1);
            let current = ui.page.get();
            let next = if dy > 0.0 {
                (current + 1).min(pages - 1)
            } else {
                current.saturating_sub(1)
            };
            if next != current {
                ui.page.set(next);
                ui.refresh(false);
                ui.state.borrow().emit(&format!(
                    "VKBD clipboard window page={} pages={pages}",
                    next + 1
                ));
            }
            glib::Propagation::Stop
        });
        pager_box.add_controller(wheel);
    }
    {
        let ui = Rc::clone(&ui);
        close_button.connect_clicked(move |_| close(&ui.state));
    }
    {
        let ui = Rc::clone(&ui);
        window.connect_close_request(move |win| {
            win.set_visible(false);
            ui.state.borrow().emit("VKBD clipboard window closed");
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
        "VKBD clipboard window open entries={}",
        fresh_store(state).len()
    ));
}

/// Hide the clipboard manager window when it exists.
pub(crate) fn close(state: &Rc<RefCell<KeyboardApp>>) {
    let existing = state.borrow().clipboard_window.clone();
    if let Some(window) = existing {
        window.set_visible(false);
        state.borrow().emit("VKBD clipboard window closed");
    }
}
