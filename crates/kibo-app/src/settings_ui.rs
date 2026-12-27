//! Settings window UI (KBoard port Phase K7): pages, search, live preview and
//! the modified marker. Configuration apply/save logic lives in `settings.rs`.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4 as gtk;
use gtk4::glib::{self, Propagation};
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, CssProvider, DropDown, Entry, Label, Orientation, SearchEntry,
    SpinButton, Stack, StackSwitcher, Switch, Window,
};
use kibo_core::config::{
    CORNER_RADIUS_MAX, FONT_SIZE_MAX, FONT_SIZE_MIN, KEY_HEIGHT_MAX, KEY_HEIGHT_MIN,
    KEY_SPACING_MAX, KEY_SPACING_MIN, LONG_PRESS_DELAY_MAX_MS, LONG_PRESS_DELAY_MIN_MS,
    OPACITY_MIN,
};
use kibo_core::settings_view::{self, SettingsPage};

use crate::app::{KeyboardApp, escape};
use crate::i18n::Strings;
use crate::settings::{
    apply_alternates, apply_setting, close_settings, reset_settings, undo_settings,
};

#[derive(Clone)]
struct RowEntry {
    page: SettingsPage,
    widget: gtk::Widget,
    haystack: String,
}

struct PageBuilder {
    page: SettingsPage,
    grid: gtk::Grid,
    next_row: i32,
    rows: Rc<RefCell<Vec<RowEntry>>>,
}

impl PageBuilder {
    fn new(page: SettingsPage, rows: Rc<RefCell<Vec<RowEntry>>>) -> Self {
        let grid = gtk::Grid::new();
        grid.set_row_spacing(10);
        grid.set_column_spacing(16);
        Self {
            page,
            grid,
            next_row: 0,
            rows,
        }
    }

    fn add(&mut self, title: &str, control: &impl IsA<gtk::Widget>, key: &str) -> GtkBox {
        let row = GtkBox::new(Orientation::Horizontal, 12);
        let label = Label::new(Some(title));
        label.set_halign(Align::Start);
        label.set_hexpand(true);
        label.set_wrap(true);
        label.set_xalign(0.0);
        row.append(&label);
        row.append(control);
        self.grid.attach(&row, 0, self.next_row, 2, 1);
        self.next_row += 1;
        self.rows.borrow_mut().push(RowEntry {
            page: self.page,
            widget: row.clone().upcast(),
            haystack: format!("{title} {key}").to_lowercase(),
        });
        row
    }

    fn switch(
        &mut self,
        state: &Rc<RefCell<KeyboardApp>>,
        title: &str,
        key: &'static str,
        active: bool,
    ) {
        let switch = Switch::new();
        switch.set_active(active);
        switch.set_halign(Align::End);
        let st = Rc::clone(state);
        switch.connect_state_set(move |_, value| {
            let _ = apply_setting(&st, key, if value { "on" } else { "off" });
            Propagation::Proceed
        });
        self.add(title, &switch, key);
    }

    fn spin(
        &mut self,
        state: &Rc<RefCell<KeyboardApp>>,
        title: &str,
        key: &'static str,
        min: f64,
        max: f64,
        value: f64,
    ) {
        let spin = SpinButton::with_range(min, max, 1.0);
        spin.set_value(value);
        spin.set_numeric(true);
        spin.set_halign(Align::End);
        let st = Rc::clone(state);
        spin.connect_value_changed(move |spin| {
            let text = format!("{}", spin.value_as_int());
            let _ = apply_setting(&st, key, &text);
        });
        self.add(title, &spin, key);
    }

    fn into_page(self) -> GtkBox {
        let page = GtkBox::new(Orientation::Vertical, 0);
        page.set_margin_top(12);
        page.set_margin_bottom(12);
        page.set_margin_start(4);
        page.set_margin_end(4);
        page.append(&self.grid);
        page
    }
}

fn page_title(strings: &Strings, page: SettingsPage) -> &'static str {
    match page {
        SettingsPage::Appearance => strings.settings_page_appearance,
        SettingsPage::Typing => strings.settings_page_typing,
        SettingsPage::Keyboard => strings.settings_page_keyboard,
    }
}

fn preview_css(config: &kibo_core::config::KeyboardConfig) -> String {
    let pad = 4 + config.key_spacing / 2;
    format!(
        ".kibo-settings-preview {{ font-size: {}px; border-radius: {}px; padding: {pad}px 12px; }}\n",
        config.font_size, config.corner_radius
    )
}

/// Update the settings window marker and live preview from the current config.
/// Does nothing and logs nothing while the settings window is closed.
pub(crate) fn refresh_status(state: &Rc<RefCell<KeyboardApp>>) {
    let (config, strings, marker, css) = {
        let st = state.borrow();
        (
            st.config.clone(),
            st.strings,
            st.settings_marker.clone(),
            st.settings_preview_css.clone(),
        )
    };
    let Some(marker) = marker else {
        return;
    };
    let keys = settings_view::modified_keys(&config);
    let modified = settings_view::is_modified(&config);
    marker.set_label(if modified {
        strings.settings_modified
    } else {
        strings.settings_defaults
    });
    if modified {
        let tip = format!("{}\n{}", strings.settings_modified_tooltip, keys.join(", "));
        marker.set_tooltip_text(Some(&tip));
        marker.add_css_class("kibo-settings-modified");
    } else {
        marker.set_tooltip_text(None);
        marker.remove_css_class("kibo-settings-modified");
    }
    if let Some(css) = css {
        css.load_from_string(&preview_css(&config.keyboard));
    }
    state.borrow().emit(&format!(
        "KIBO settings marker modified={} count={}",
        u8::from(modified),
        keys.len()
    ));
    state.borrow().emit(&format!(
        "KIBO settings preview font_size={} corner_radius={} opacity={}",
        config.keyboard.font_size, config.keyboard.corner_radius, config.keyboard.opacity
    ));
}

/// Drop widget handles when the settings window closes and remove the
/// preview CSS provider from the display so rebuilds do not accumulate it.
pub(crate) fn clear_handles(state: &Rc<RefCell<KeyboardApp>>) {
    let css = {
        let mut st = state.borrow_mut();
        st.settings_marker = None;
        st.settings_search = None;
        st.settings_stack = None;
        st.settings_preview_css.take()
    };
    if let Some(css) = css
        && let Some(display) = gtk::gdk::Display::default()
    {
        gtk::style_context_remove_provider_for_display(&display, &css);
    }
}

/// Set the search text of the open settings window (CLI `--search` and tests).
pub(crate) fn set_search(state: &Rc<RefCell<KeyboardApp>>, query: &str) -> bool {
    let entry = state.borrow().settings_search.clone();
    match entry {
        Some(entry) => {
            entry.set_text(query);
            true
        }
        None => false,
    }
}

/// Show one settings page by name (CLI `--page` and tests).
pub(crate) fn show_page(state: &Rc<RefCell<KeyboardApp>>, name: &str) -> bool {
    let Some(page) = SettingsPage::from_name(name) else {
        return false;
    };
    let stack = state.borrow().settings_stack.clone();
    match stack {
        Some(stack) => {
            stack.set_visible_child_name(page.name());
            true
        }
        None => false,
    }
}

/// Open the settings window, or present it when it already exists.
pub(crate) fn open(state: &Rc<RefCell<KeyboardApp>>) {
    // Rebuild the window each time so its controls show the current config
    // (it may have changed through `kibo set` or the CLI while it existed).
    let existing = state.borrow().settings_window.clone();
    if let Some(window) = existing {
        window.set_visible(false);
        state.borrow_mut().settings_window = None;
    }
    clear_handles(state);
    let (strings, config) = {
        let st = state.borrow();
        (st.strings, st.config.clone())
    };
    let window = Window::builder()
        .title(strings.settings_title)
        .resizable(true)
        .default_width(460)
        .default_height(680)
        .build();
    window.set_can_focus(true);
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(16);
    root.set_margin_end(16);

    let header = GtkBox::new(Orientation::Horizontal, 8);
    let heading = Label::new(Some(strings.settings_title));
    heading.add_css_class("kibo-title");
    heading.set_halign(Align::Start);
    heading.set_hexpand(true);
    header.append(&heading);
    let marker = Label::new(Some(strings.settings_defaults));
    marker.add_css_class("kibo-settings-marker");
    marker.set_halign(Align::End);
    header.append(&marker);
    root.append(&header);

    let search = SearchEntry::new();
    search.set_placeholder_text(Some(strings.settings_search));
    root.append(&search);

    let preview = Label::new(Some(strings.settings_preview));
    preview.add_css_class("kibo-settings-preview");
    preview.set_halign(Align::Fill);
    preview.set_xalign(0.0);
    root.append(&preview);

    let rows: Rc<RefCell<Vec<RowEntry>>> = Rc::new(RefCell::new(Vec::new()));
    let grid_state = Rc::clone(state);

    let mut appearance = PageBuilder::new(SettingsPage::Appearance, Rc::clone(&rows));
    appearance.spin(
        &grid_state,
        strings.settings_side_margin,
        "side_margin",
        0.0,
        2000.0,
        f64::from(config.keyboard.side_margin),
    );
    appearance.spin(
        &grid_state,
        strings.settings_bottom_margin,
        "bottom_margin",
        0.0,
        2000.0,
        f64::from(config.keyboard.bottom_margin),
    );
    appearance.switch(
        &grid_state,
        strings.settings_always_on_top,
        "always_on_top",
        config.keyboard.always_on_top,
    );
    let theme_box = DropDown::from_strings(&[
        strings.settings_theme_dark,
        strings.settings_theme_light,
        strings.settings_theme_system,
    ]);
    theme_box.set_selected(match config.keyboard.theme.as_str() {
        "light" => 1,
        "system" => 2,
        _ => 0,
    });
    theme_box.set_halign(Align::End);
    {
        let st = Rc::clone(state);
        theme_box.connect_selected_notify(move |combo| {
            let theme = match combo.selected() {
                1 => "light",
                2 => "system",
                _ => "dark",
            };
            let _ = apply_setting(&st, "theme", theme);
        });
    }
    appearance.add(strings.settings_theme, &theme_box, "theme");
    appearance.spin(
        &grid_state,
        strings.settings_font_size,
        "font_size",
        f64::from(FONT_SIZE_MIN),
        f64::from(FONT_SIZE_MAX),
        f64::from(config.keyboard.font_size),
    );
    appearance.spin(
        &grid_state,
        strings.settings_key_height,
        "key_height",
        f64::from(KEY_HEIGHT_MIN),
        f64::from(KEY_HEIGHT_MAX),
        f64::from(config.keyboard.key_height),
    );
    appearance.spin(
        &grid_state,
        strings.settings_key_spacing,
        "key_spacing",
        f64::from(KEY_SPACING_MIN),
        f64::from(KEY_SPACING_MAX),
        f64::from(config.keyboard.key_spacing),
    );
    appearance.spin(
        &grid_state,
        strings.settings_corner_radius,
        "corner_radius",
        0.0,
        f64::from(CORNER_RADIUS_MAX),
        f64::from(config.keyboard.corner_radius),
    );
    appearance.spin(
        &grid_state,
        strings.settings_opacity,
        "opacity",
        f64::from(OPACITY_MIN),
        100.0,
        f64::from(config.keyboard.opacity),
    );

    let mut typing = PageBuilder::new(SettingsPage::Typing, Rc::clone(&rows));
    for (title, key, active) in [
        (
            strings.settings_suggestions,
            "suggestions",
            config.keyboard.suggestions,
        ),
        (
            strings.settings_learning,
            "learning",
            config.keyboard.learning,
        ),
        (
            strings.settings_autocorrect,
            "autocorrect",
            config.keyboard.autocorrect,
        ),
        (
            strings.settings_double_space,
            "double_space",
            config.typing.double_space_period,
        ),
        (
            strings.settings_punctuation_spacing,
            "punctuation_spacing",
            config.typing.punctuation_spacing,
        ),
        (
            strings.settings_shortcuts,
            "shortcuts",
            config.typing.shortcuts,
        ),
        (
            strings.settings_next_word,
            "next_word",
            config.typing.next_word,
        ),
        (
            strings.settings_capitalize,
            "capitalize",
            config.typing.capitalize_sentences,
        ),
        (
            strings.settings_middle_correction,
            "middle_correction",
            config.typing.middle_correction,
        ),
        (
            strings.settings_nearby_correction,
            "nearby_correction",
            config.typing.nearby_correction,
        ),
    ] {
        typing.switch(&grid_state, title, key, active);
    }

    let mut keyboard = PageBuilder::new(SettingsPage::Keyboard, Rc::clone(&rows));
    keyboard.switch(
        &grid_state,
        strings.settings_number_row,
        "number_row",
        config.keyboard.number_row,
    );
    keyboard.switch(
        &grid_state,
        strings.settings_long_press,
        "long_press",
        config.long_press.enabled,
    );
    keyboard.spin(
        &grid_state,
        strings.settings_long_press_delay,
        "long_press_delay",
        f64::from(LONG_PRESS_DELAY_MIN_MS),
        f64::from(LONG_PRESS_DELAY_MAX_MS),
        f64::from(config.long_press.delay_ms),
    );
    // Long-press alternate editor: key label + space-separated symbols.
    let alt_box = GtkBox::new(Orientation::Horizontal, 6);
    let alt_key = Entry::new();
    alt_key.set_placeholder_text(Some(strings.alternates_key));
    alt_key.set_width_chars(3);
    alt_key.set_max_width_chars(4);
    let alt_values = Entry::new();
    alt_values.set_placeholder_text(Some(strings.alternates_values));
    alt_values.set_hexpand(true);
    let alt_apply = Button::with_label(strings.alternates_apply);
    let alt_reset = Button::with_label(strings.alternates_reset);
    alt_box.append(&alt_key);
    alt_box.append(&alt_values);
    alt_box.append(&alt_apply);
    alt_box.append(&alt_reset);
    {
        let st = Rc::clone(state);
        let key_entry = alt_key.clone();
        let value_entry = alt_values.clone();
        alt_apply.connect_clicked(move |_| {
            let key = key_entry.text().to_string();
            let values = value_entry.text().to_string();
            apply_alternates(&st, &key, Some(&values));
        });
    }
    {
        let st = Rc::clone(state);
        let key_entry = alt_key.clone();
        alt_reset.connect_clicked(move |_| {
            let key = key_entry.text().to_string();
            apply_alternates(&st, &key, None);
        });
    }
    keyboard.add(strings.settings_alternates, &alt_box, "alternates");

    let stack = Stack::new();
    stack.set_vexpand(true);
    for (page, builder) in [
        (SettingsPage::Appearance, appearance),
        (SettingsPage::Typing, typing),
        (SettingsPage::Keyboard, keyboard),
    ] {
        let child = builder.into_page();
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
            st.borrow().emit(&format!("KIBO settings page name={name}"));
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
                    let hit =
                        query.is_empty() || settings_view::matches_query(&query, &row.haystack);
                    row.widget.set_visible(hit);
                    if hit {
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
                "KIBO settings search chars={} matches={matches} page={page}",
                raw.chars().count()
            ));
        });
    }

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
            clear_handles(&st);
            st.borrow().emit("KIBO settings closed");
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
        "KIBO settings search chars=0 matches={total_rows} page={}",
        SettingsPage::Appearance.name()
    ));
    window.present();
    state.borrow().emit("KIBO settings open");
}

/// Report an unknown `--page` value without opening a window (CLI helper).
pub(crate) fn page_error(name: &str) -> String {
    format!("unknown settings page: {}", escape(name))
}
