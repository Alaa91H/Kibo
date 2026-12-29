//! Settings window UI (KBoard port Phase K7): pages, search, live preview and
//! the modified marker. Configuration apply/save logic lives in `settings.rs`.

use std::cell::RefCell;
use std::rc::Rc;

use domain::config::{
    CORNER_RADIUS_MAX, FONT_SIZE_MAX, FONT_SIZE_MIN, HINT_SIZE_MAX, HINT_SIZE_MIN, KEY_HEIGHT_MAX,
    KEY_HEIGHT_MIN, KEY_SPACING_MAX, KEY_SPACING_MIN, KEY_WIDTH_MAX, KEY_WIDTH_MIN,
    LONG_PRESS_DELAY_MAX_MS, LONG_PRESS_DELAY_MIN_MS, OPACITY_MIN, WINDOW_HEIGHT_MAX,
    WINDOW_HEIGHT_MIN, WINDOW_WIDTH_MAX, WINDOW_WIDTH_MIN,
};
use domain::settings_view::{self, SettingsPage};
use gtk4 as gtk;
use gtk4::glib::{self, Propagation};
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, ColorDialogButton, CssProvider, DropDown, Entry, Label,
    Orientation, SearchEntry, SpinButton, Stack, StackSwitcher, Switch, Window,
};

use crate::app::{KeyboardApp, escape};
use crate::i18n::{Lang, Strings};
use crate::settings::{
    apply_alternates, apply_setting, close_settings, reset_settings, undo_settings,
};
use crate::ui;

#[derive(Clone)]
pub(crate) struct RowEntry {
    page: SettingsPage,
    widget: gtk::Widget,
    haystack: String,
    /// Section heading: visible only while the search box is empty.
    header: bool,
}

pub(crate) struct PageBuilder {
    page: SettingsPage,
    grid: gtk::Grid,
    next_row: i32,
    rows: Rc<RefCell<Vec<RowEntry>>>,
}

impl PageBuilder {
    pub(crate) fn new(page: SettingsPage, rows: Rc<RefCell<Vec<RowEntry>>>) -> Self {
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

    pub(crate) fn add(
        &mut self,
        title: &str,
        control: &impl IsA<gtk::Widget>,
        key: &str,
    ) -> GtkBox {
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
            header: false,
        });
        row
    }

    /// Add a full-width widget that is not a labeled setting row (notes,
    /// language grid, preview buttons). `header` rows stay out of search.
    pub(crate) fn widget_row(
        &mut self,
        widget: &impl IsA<gtk::Widget>,
        haystack: &str,
        header: bool,
    ) {
        self.grid.attach(widget, 0, self.next_row, 2, 1);
        self.next_row += 1;
        self.rows.borrow_mut().push(RowEntry {
            page: self.page,
            widget: widget.clone().upcast(),
            haystack: haystack.to_lowercase(),
            header,
        });
    }

    /// Small wrapped explanatory note under a setting (hidden while searching).
    pub(crate) fn note(&mut self, text: &str) {
        let label = Label::new(Some(text));
        label.add_css_class("vk-settings-note");
        label.set_halign(Align::Start);
        label.set_xalign(0.0);
        label.set_hexpand(true);
        label.set_wrap(true);
        label.set_max_width_chars(60);
        self.widget_row(&label, text, true);
    }

    /// Add a small bold section heading above the next settings rows. Headings
    /// stay out of search results and show again when the search is cleared.
    pub(crate) fn section(&mut self, title: &str) {
        let label = Label::new(Some(title));
        label.add_css_class("vk-settings-section");
        label.set_halign(Align::Start);
        label.set_xalign(0.0);
        self.grid.attach(&label, 0, self.next_row, 2, 1);
        self.next_row += 1;
        self.rows.borrow_mut().push(RowEntry {
            page: self.page,
            widget: label.upcast(),
            haystack: title.to_lowercase(),
            header: true,
        });
    }

    pub(crate) fn switch(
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

    pub(crate) fn into_page(self) -> GtkBox {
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
        SettingsPage::Layout => strings.settings_page_layout,
    }
}

fn preview_css(config: &domain::config::KeyboardConfig) -> String {
    let pad = 4 + config.key_spacing / 2;
    let color = config
        .key_text_color
        .as_deref()
        .filter(|color| domain::config::valid_hex_color(color))
        .map(|color| format!(" color: {color};"))
        .unwrap_or_default();
    format!(
        ".vk-settings-preview {{ font-size: {}px; border-radius: {}px; padding: {pad}px 12px;{color} }}\n",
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
        marker.add_css_class("vk-settings-modified");
    } else {
        marker.set_tooltip_text(None);
        marker.remove_css_class("vk-settings-modified");
    }
    if let Some(css) = css {
        css.load_from_string(&preview_css(&config.keyboard));
    }
    state.borrow().emit(&format!(
        "VKBD settings marker modified={} count={}",
        u8::from(modified),
        keys.len()
    ));
    state.borrow().emit(&format!(
        "VKBD settings preview font_size={} corner_radius={} opacity={}",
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

mod open;
mod pages;

use pages::{appearance_page, keyboard_page, typing_page};

pub(crate) use open::*;
