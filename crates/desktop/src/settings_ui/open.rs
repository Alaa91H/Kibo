use super::*;

thread_local! {
    /// Timer that keeps the settings window in the topmost band while visible.
    static TOPMOST_GUARD: RefCell<Option<glib::SourceId>> = const { RefCell::new(None) };
}

/// Cancel and forget the topmost guard timer, if one is stored. Safe to call
/// when no timer is stored; the timer removes itself when it returns Break,
/// so callers must not remove the same id twice.
pub(crate) fn stop_topmost_guard() {
    TOPMOST_GUARD.with(|slot| {
        if let Some(source) = slot.borrow_mut().take() {
            source.remove();
        }
    });
}

/// Forget the timer id from inside the timer itself returning Break; GLib
/// removes that source after the callback returns.
#[cfg(not(target_os = "linux"))]
fn forget_topmost_guard() {
    TOPMOST_GUARD.with(|slot| {
        let _ = slot.borrow_mut().take();
    });
}

/// Open the settings window, or present it when it already exists.
pub(crate) fn open(state: &Rc<RefCell<KeyboardApp>>) {
    // Rebuild the window each time so its controls show the current config
    // (it may have changed through `kibo set` or the CLI while it existed).
    let existing = state.borrow().settings_window.clone();
    if let Some(window) = existing {
        window.set_visible(false);
        window.destroy();
        state.borrow_mut().settings_window = None;
    }
    stop_topmost_guard();
    clear_handles(state);
    set_row_state(state);
    let (strings, config) = {
        let st = state.borrow();
        (st.strings, st.config.clone())
    };
    let window = Window::builder()
        .title(strings.settings_title)
        .resizable(true)
        .default_width(680)
        .default_height(760)
        .build();
    window.set_can_focus(true);
    let direction = {
        let st = state.borrow();
        crate::app::interface_direction(st.lang, st.config.keyboard.rtl_ui)
    };
    window.set_direction(direction);
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(16);
    root.set_margin_end(16);

    let header = GtkBox::new(Orientation::Horizontal, 8);
    let heading = Label::new(Some(strings.settings_title));
    heading.add_css_class("vk-settings-title");
    heading.set_halign(Align::Start);
    heading.set_hexpand(true);
    header.append(&heading);
    let marker = Label::new(Some(strings.settings_defaults));
    marker.add_css_class("vk-settings-marker");
    marker.set_halign(Align::End);
    header.append(&marker);
    root.append(&header);

    let search = SearchEntry::new();
    search.set_placeholder_text(Some(strings.settings_search));
    crate::text_dir::follow_direction(&search, direction);
    root.append(&search);

    let preview = Label::new(Some(strings.settings_preview));
    preview.add_css_class("vk-settings-preview");
    preview.set_halign(Align::Fill);
    preview.set_xalign(0.0);
    root.append(&preview);

    let rows: Rc<RefCell<Vec<RowEntry>>> = Rc::new(RefCell::new(Vec::new()));
    let appearance = appearance_page(state, &strings, &config, Rc::clone(&rows));
    let typing = typing_page(state, &strings, &config, Rc::clone(&rows));
    let keyboard = keyboard_page(state, &strings, &config, Rc::clone(&rows));
    let customize_page =
        crate::settings_layout::build_page(state, &strings, &config, Rc::clone(&rows));
    let stack = Stack::new();
    stack.set_vexpand(true);
    for (page, child) in [
        (SettingsPage::Appearance, appearance.into_page()),
        (SettingsPage::Typing, typing.into_page()),
        (SettingsPage::Keyboard, keyboard.into_page()),
        (SettingsPage::Layout, customize_page),
    ] {
        stack.add_titled(&child, Some(page.name()), page_title(&strings, page));
    }
    stack.set_visible_child_name(SettingsPage::Appearance.name());
    let no_results = Label::new(Some(strings.settings_no_results));
    no_results.set_visible(false);
    no_results.set_margin_top(16);
    no_results.set_margin_bottom(16);
    {
        let st = Rc::clone(state);
        let search_for_page = search.clone();
        let rows_for_page = Rc::clone(&rows);
        let no_results_page = no_results.clone();
        stack.connect_visible_child_name_notify(move |stack| {
            let name = stack
                .visible_child_name()
                .map(|s| s.to_string())
                .unwrap_or_default();
            st.borrow().emit(&format!("VKBD settings page name={name}"));
            // While a search is active, a tab with no matching rows shows the
            // no-results message instead of an empty page.
            let query = search_for_page.text().trim().to_string();
            let page_has_rows = rows_for_page
                .borrow()
                .iter()
                .any(|row| row.page.name() == name && row.widget.get_visible());
            no_results_page.set_visible(!query.is_empty() && !page_has_rows);
        });
    }
    let switcher = StackSwitcher::new();
    switcher.set_stack(Some(&stack));
    switcher.set_halign(Align::Center);
    root.append(&switcher);

    let scroll = gtk::ScrolledWindow::builder()
        .min_content_height(260)
        .max_content_height(430)
        .propagate_natural_height(true)
        .vexpand(true)
        .child(&stack)
        .build();
    root.append(&scroll);
    root.append(&no_results);

    {
        let st = Rc::clone(state);
        let rows = Rc::clone(&rows);
        let stack_for_search = stack.clone();
        let no_results = no_results.clone();
        search.connect_search_changed(move |entry| {
            let raw = entry.text().to_string();
            let query = raw.trim().to_lowercase();
            let mut matches = 0usize;
            let mut first_page: Option<&'static str> = None;
            {
                let entries = rows.borrow();
                for row in entries.iter() {
                    let hit = if row.header {
                        query.is_empty()
                    } else {
                        query.is_empty() || settings_view::matches_query(&query, &row.haystack)
                    };
                    row.widget.set_visible(hit);
                    if hit && !row.header {
                        matches += 1;
                        if first_page.is_none() {
                            first_page = Some(row.page.name());
                        }
                    }
                }
            }
            if !query.is_empty()
                && let Some(name) = first_page
            {
                stack_for_search.set_visible_child_name(name);
            }
            let empty = !query.is_empty() && matches == 0;
            no_results.set_visible(empty);
            let page = stack_for_search
                .visible_child_name()
                .map(|s| s.to_string())
                .unwrap_or_default();
            st.borrow().emit(&format!(
                "VKBD settings search chars={} matches={matches} page={page}",
                raw.chars().count()
            ));
        });
    }

    root.append(&gtk::Separator::new(Orientation::Horizontal));
    let actions = GtkBox::new(Orientation::Horizontal, 6);
    let reset = Button::with_label(strings.settings_reset);
    reset.set_halign(Align::Start);
    {
        let st = Rc::clone(state);
        reset.connect_clicked(move |_| reset_settings(&st));
    }
    let undo = Button::with_label(strings.settings_undo);
    undo.set_halign(Align::Start);
    {
        let st = Rc::clone(state);
        undo.connect_clicked(move |_| undo_settings(&st));
    }
    let close = Button::with_label(strings.settings_close);
    close.set_halign(Align::End);
    close.set_hexpand(true);
    {
        let st = Rc::clone(state);
        close.connect_clicked(move |_| close_settings(&st));
    }
    actions.append(&reset);
    actions.append(&undo);
    actions.append(&close);
    root.append(&actions);

    let preview_css_provider = CssProvider::new();
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &preview_css_provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 2,
        );
    }

    window.set_child(Some(&root));
    {
        let st = Rc::clone(state);
        window.connect_close_request(move |win| {
            win.set_visible(false);
            stop_topmost_guard();
            clear_handles(&st);
            st.borrow().emit("VKBD settings closed");
            glib::Propagation::Stop
        });
    }
    {
        let mut st = state.borrow_mut();
        st.settings_window = Some(window.clone());
        st.settings_marker = Some(marker);
        st.settings_preview_css = Some(preview_css_provider);
        st.settings_search = Some(search);
        st.settings_stack = Some(stack);
    }
    refresh_status(state);
    let total_rows = rows.borrow().len();
    state.borrow().emit(&format!(
        "VKBD settings search chars=0 matches={total_rows} page={}",
        SettingsPage::Appearance.name()
    ));
    window.present();
    // Keep the settings window above the keyboard and every other window.
    #[cfg(not(target_os = "linux"))]
    {
        let top_window = window.clone();
        crate::desktop::raise_and_topmost(top_window.upcast_ref::<gtk::Window>());
        window.connect_map(move |_| {
            crate::desktop::raise_and_topmost(top_window.upcast_ref::<gtk::Window>());
        });
        // GTK may not have a native surface yet when present() returns; assert the
        // topmost state again once the window is mapped and laid out.
        let delayed = window.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(180), move || {
            crate::desktop::raise_and_topmost(delayed.upcast_ref::<gtk::Window>());
        });
        // Keep the settings window in the topmost band while it is visible: GTK
        // reorders the native window on some configure/state events.
        let guard = window.clone();
        let source = glib::timeout_add_local(std::time::Duration::from_millis(400), move || {
            if guard.is_visible() {
                crate::desktop::raise_topmost_only(guard.upcast_ref::<gtk::Window>());
                glib::ControlFlow::Continue
            } else {
                // The timer removes itself when it returns Break; forget its id so
                // reopening the settings window does not try to remove it again.
                forget_topmost_guard();
                glib::ControlFlow::Break
            }
        });
        TOPMOST_GUARD.with(|slot| *slot.borrow_mut() = Some(source));
    }
    state.borrow().emit("VKBD settings open");
}

/// Rebuild the open settings window and show the Layout (Customize) page so
/// controls that depend on the position mode reflect the new config.
pub(crate) fn reopen_on_layout(state: &Rc<RefCell<KeyboardApp>>) {
    reopen_on_page(state, SettingsPage::Layout.name());
}

/// Rebuild the settings window and show `page`, deferred to an idle callback
/// so the control that triggered the rebuild finishes its signal first.
pub(crate) fn reopen_on_page(state: &Rc<RefCell<KeyboardApp>>, page: &'static str) {
    // Keep the search text so a rebuild after editing a snippet or app rule
    // does not drop the user's filter.
    let query = state
        .borrow()
        .settings_search
        .as_ref()
        .map(|search| search.text().to_string())
        .unwrap_or_default();
    let st = Rc::clone(state);
    glib::idle_add_local_once(move || {
        crate::settings_ui::open(&st);
        if !query.is_empty()
            && let Some(search) = st.borrow().settings_search.clone()
        {
            search.set_text(&query);
        }
        crate::settings_ui::show_page(&st, page);
    });
}

/// Report an unknown `--page` value without opening a window (CLI helper).
pub(crate) fn page_error(name: &str) -> String {
    format!("unknown settings page: {}", escape(name))
}
