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
    Align, Box as GtkBox, Button, CssProvider, DropDown, Entry, Label, Orientation, SearchEntry,
    SpinButton, Stack, StackSwitcher, Switch, Window,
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

thread_local! {
    /// State of the settings window currently being built, used to wire the
    /// per-row reset buttons without changing every page builder signature.
    static ROW_STATE: RefCell<Option<Rc<RefCell<KeyboardApp>>>> = const { RefCell::new(None) };
}

pub(crate) fn set_row_state(state: &Rc<RefCell<KeyboardApp>>) {
    ROW_STATE.with(|slot| *slot.borrow_mut() = Some(Rc::clone(state)));
}

fn active_row_state() -> Option<Rc<RefCell<KeyboardApp>>> {
    ROW_STATE.with(|slot| slot.borrow().clone())
}

thread_local! {
    /// CSS class per colour value, so rebuilding the settings window never
    /// installs a new provider for the same colour.
    static SWATCH_CLASSES: RefCell<std::collections::HashMap<String, String>> =
        RefCell::new(std::collections::HashMap::new());
}

#[allow(deprecated)]
fn paint_swatch(swatch: &GtkBox, color: &str) {
    let class = SWATCH_CLASSES.with(|slot| {
        let mut map = slot.borrow_mut();
        if let Some(class) = map.get(color) {
            return class.clone();
        }
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let class = format!(
            "vk-swatch-{}",
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let provider = CssProvider::new();
        provider.load_from_data(&format!(".{class} {{ background-color: {color}; }}\n"));
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 3,
            );
        }
        map.insert(color.to_string(), class.clone());
        class
    });
    swatch.add_css_class(&class);
}

/// Working color picker: a swatch button that opens a popover with preset
/// colors and a hex entry, applied immediately on confirm. It does not depend
/// on the platform color dialog (which does not open on Windows).
pub(crate) fn color_picker(
    state: &Rc<RefCell<KeyboardApp>>,
    initial: &str,
    key: &'static str,
    page: &'static str,
) -> Button {
    let button = Button::new();
    button.add_css_class("vk-color-button");
    button.set_focus_on_click(false);
    button.set_valign(Align::Center);
    let swatch = GtkBox::new(Orientation::Horizontal, 0);
    swatch.add_css_class("vk-color-swatch");
    swatch.set_size_request(30, 20);
    swatch.set_can_target(false);
    paint_swatch(&swatch, initial);
    button.set_child(Some(&swatch));
    button.set_tooltip_text(Some(initial));
    let popover = gtk::Popover::new();
    popover.set_parent(&button);
    let content = GtkBox::new(Orientation::Vertical, 8);
    content.set_margin_top(8);
    content.set_margin_bottom(8);
    content.set_margin_start(8);
    content.set_margin_end(8);
    let presets = gtk::FlowBox::new();
    presets.set_max_children_per_line(6);
    presets.set_selection_mode(gtk::SelectionMode::None);
    let entry = Entry::new();
    entry.set_text(initial);
    crate::text_dir::force_ltr(&entry);
    entry.set_width_chars(8);
    entry.set_max_length(9);
    const COLORS: [&str; 12] = [
        "#ffffff", "#0e232b", "#000000", "#8c9aa3", "#29b6f6", "#26a69a", "#ffca28", "#ff7043",
        "#ef5350", "#ab47bc", "#7e57c2", "#66bb6a",
    ];
    for hex in COLORS {
        let chip = Button::new();
        chip.add_css_class("vk-color-chip");
        chip.set_focus_on_click(false);
        let fill = GtkBox::new(Orientation::Horizontal, 0);
        fill.add_css_class("vk-color-chip-fill");
        fill.set_size_request(22, 22);
        paint_swatch(&fill, hex);
        chip.set_child(Some(&fill));
        chip.set_tooltip_text(Some(hex));
        let entry_for_chip = entry.clone();
        chip.connect_clicked(move |_| entry_for_chip.set_text(hex));
        presets.insert(&chip, -1);
    }
    content.append(&presets);
    let row = GtkBox::new(Orientation::Horizontal, 6);
    let apply = Button::with_label("✓");
    apply.add_css_class("vk-color-apply");
    apply.set_focus_on_click(false);
    row.append(&entry);
    row.append(&apply);
    content.append(&row);
    popover.set_child(Some(&content));
    {
        let st = Rc::clone(state);
        let entry = entry.clone();
        let popover = popover.clone();
        apply.connect_clicked(move |_| {
            let hex = entry.text().trim().to_lowercase();
            if domain::config::valid_hex_color(&hex) && apply_setting(&st, key, &hex).is_ok() {
                popover.popdown();
                reopen_on_page(&st, page);
            }
        });
    }
    {
        let st = Rc::clone(state);
        let entry_ev = entry.clone();
        let popover = popover.clone();
        entry.connect_activate(move |_| {
            let hex = entry_ev.text().trim().to_lowercase();
            if domain::config::valid_hex_color(&hex) && apply_setting(&st, key, &hex).is_ok() {
                popover.popdown();
                reopen_on_page(&st, page);
            }
        });
    }
    let popover_button = popover.clone();
    button.connect_clicked(move |_| popover_button.popup());
    button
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
        self.add_with_search(title, control, key, "")
    }

    /// Like [`Self::add`], with extra words (hint, choices) for settings search.
    pub(crate) fn add_with_search(
        &mut self,
        title: &str,
        control: &impl IsA<gtk::Widget>,
        key: &str,
        extra_search: &str,
    ) -> GtkBox {
        let row = GtkBox::new(Orientation::Horizontal, 12);
        let label = Label::new(Some(title));
        label.set_halign(Align::Start);
        label.set_hexpand(true);
        label.set_wrap(true);
        label.set_xalign(0.0);
        row.append(&label);
        row.append(control);
        if let Some(st) = active_row_state() {
            let strings = st.borrow().strings;
            let default_text = format!("{} {}", strings.settings_default_value, title);
            if crate::settings::default_value(key).is_some() {
                let reset = Button::new();
                reset.set_child(Some(&crate::toolbar_icons::icon_sized(
                    crate::toolbar_icons::ToolbarIcon::Reset,
                    16,
                )));
                reset.add_css_class("vk-row-reset");
                reset.set_focus_on_click(false);
                reset.set_can_focus(false);
                reset.set_tooltip_text(Some(strings.settings_default_value));
                reset.update_property(&[gtk::accessible::Property::Label(&default_text)]);
                let page = self.page;
                let key_name = key.to_string();
                reset.connect_clicked(move |_| {
                    if crate::settings::reset_key(&st, &key_name) {
                        reopen_on_page(&st, page.name());
                    }
                });
                row.append(&reset);
            }
        }
        self.grid.attach(&row, 0, self.next_row, 2, 1);
        self.next_row += 1;
        self.rows.borrow_mut().push(RowEntry {
            page: self.page,
            widget: row.clone().upcast(),
            haystack: format!("{title} {key} {extra_search}").to_lowercase(),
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
        let label = wrapped_note(text);
        self.widget_row(&label, text, true);
    }

    /// Explanatory note that also matches settings search and stays visible in
    /// results, for hints that are the only UI entry point of a feature.
    pub(crate) fn searchable_note(&mut self, text: &str, extra_search: &str) {
        let label = wrapped_note(text);
        self.widget_row(&label, &format!("{text} {extra_search}"), false);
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

fn wrapped_note(text: &str) -> Label {
    let label = Label::new(Some(text));
    label.add_css_class("vk-settings-note");
    label.set_halign(Align::Start);
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_wrap(true);
    label.set_max_width_chars(60);
    label
}

/// Small wrapped note used inside editor panels and for their inline errors.
pub(super) fn inline_note(text: &str) -> Label {
    let label = Label::new(Some(text));
    label.add_css_class("vk-settings-note");
    label.set_halign(Align::Start);
    label.set_xalign(0.0);
    label.set_wrap(true);
    label
}

/// Show an editor error under its fields and log it without the config path.
pub(super) fn report_editor_error(
    state: &Rc<RefCell<KeyboardApp>>,
    status: &Label,
    strings: &Strings,
    feature: &str,
    action: &str,
    err: &str,
) {
    status.set_text(&format!("{}: {err}", strings.settings_save_failed));
    state.borrow().emit(&format!(
        "VKBD settings {feature} action={action} applied=false error=\"{}\"",
        escape(err)
    ));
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

mod app_rules;
mod open;
mod pages;
mod snippets;

use app_rules::{app_rule_panel, app_rule_panel_haystack};
use pages::{appearance_page, keyboard_page, typing_page};
use snippets::snippet_panel;

pub(crate) use open::*;
