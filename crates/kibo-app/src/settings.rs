//! Focusable settings window (completion plan Phase 1).
//!
//! The keyboard window never takes focus; this separate window does, so it can
//! be used with the keyboard. Every change applies at once and is saved to
//! `config.json`.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4 as gtk;
use gtk4::glib::{self, Propagation};
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, DropDown, Label, Orientation, SpinButton, Switch, Window,
};
use gtk4_layer_shell::LayerShell;
use kibo_core::config::{
    CORNER_RADIUS_MAX, FONT_SIZE_MAX, FONT_SIZE_MIN, KEY_HEIGHT_MAX, KEY_HEIGHT_MIN,
    KEY_SPACING_MAX, KEY_SPACING_MIN, LONG_PRESS_DELAY_MAX_MS, LONG_PRESS_DELAY_MIN_MS,
    OPACITY_MIN,
};
use kibo_platform::inject::BackendKind;

use crate::app::{KeyboardApp, escape, x11_position};
use crate::{assist, rows, ui, x11};

/// Apply the visual part of the keyboard config (theme, font size, opacity).
pub(crate) fn apply_visual(st: &KeyboardApp) {
    st.style_provider
        .load_from_string(&ui::dynamic_css(&st.config.keyboard));
    st.window
        .set_opacity(f64::from(st.config.keyboard.opacity) / 100.0);
}

enum SettingValue {
    Margin(i32),
    Flag(bool),
    Text(String),
    Number(u32),
    LongPressEnabled(bool),
    LongPressDelay(u32),
}

fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "on" | "true" | "1" | "yes" => Some(true),
        "off" | "false" | "0" | "no" => Some(false),
        _ => None,
    }
}

fn parse_i32(value: &str) -> Option<i32> {
    value.parse::<i32>().ok()
}

fn parse_u32(value: &str, min: u32, max: u32) -> Option<u32> {
    value
        .parse::<u32>()
        .ok()
        .filter(|v| (min..=max).contains(v))
}

fn parse_u8(value: &str, min: u8, max: u8) -> Option<u8> {
    value.parse::<u8>().ok().filter(|v| (min..=max).contains(v))
}

fn fail(state: &Rc<RefCell<KeyboardApp>>, key: &str, message: &str) {
    let mut st = state.borrow_mut();
    st.set_status(message);
    st.emit(&format!(
        "KIBO settings error key=\"{}\" error=\"{}\"",
        escape(key),
        escape(message)
    ));
}

/// Apply one setting by name and value, save it and update the live window.
///
/// This is the single path used by the settings window controls and by the
/// `--test-io` `set <key> <value>` command.
pub(crate) fn apply_setting(
    state: &Rc<RefCell<KeyboardApp>>,
    key: &str,
    value: &str,
) -> Result<(), String> {
    let parsed: Result<SettingValue, &'static str> = match key {
        "side_margin" => parse_i32(value)
            .filter(|v| *v >= 0)
            .map(SettingValue::Margin)
            .ok_or("invalid side_margin"),
        "bottom_margin" => parse_i32(value)
            .filter(|v| *v >= 0)
            .map(SettingValue::Margin)
            .ok_or("invalid bottom_margin"),
        "always_on_top" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid always_on_top"),
        "number_row" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid number_row"),
        "suggestions" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid suggestions"),
        "learning" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid learning"),
        "autocorrect" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid autocorrect"),
        "double_space" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid double_space"),
        "punctuation_spacing" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid punctuation_spacing"),
        "shortcuts" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid shortcuts"),
        "next_word" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid next_word"),
        "capitalize" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid capitalize"),
        "middle_correction" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid middle_correction"),
        "nearby_correction" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid nearby_correction"),
        "key_spacing" => parse_u32(value, KEY_SPACING_MIN, KEY_SPACING_MAX)
            .map(SettingValue::Number)
            .ok_or("invalid key_spacing"),
        "corner_radius" => parse_u32(value, 0, CORNER_RADIUS_MAX)
            .map(SettingValue::Number)
            .ok_or("invalid corner_radius"),
        "theme" => match value {
            "dark" | "light" | "system" => Ok(SettingValue::Text(value.to_string())),
            _ => Err("invalid theme"),
        },
        "font_size" => parse_u32(value, FONT_SIZE_MIN, FONT_SIZE_MAX)
            .map(SettingValue::Number)
            .ok_or("invalid font_size"),
        "key_height" => parse_u32(value, KEY_HEIGHT_MIN, KEY_HEIGHT_MAX)
            .map(SettingValue::Number)
            .ok_or("invalid key_height"),
        "opacity" => parse_u8(value, OPACITY_MIN, 100)
            .map(|v| SettingValue::Number(u32::from(v)))
            .ok_or("invalid opacity"),
        "long_press" => parse_bool(value)
            .map(SettingValue::LongPressEnabled)
            .ok_or("invalid long_press"),
        "long_press_delay" => parse_u32(value, LONG_PRESS_DELAY_MIN_MS, LONG_PRESS_DELAY_MAX_MS)
            .map(SettingValue::LongPressDelay)
            .ok_or("invalid long_press_delay"),
        _ => Err("unknown setting"),
    };
    let parsed = match parsed {
        Ok(value) => value,
        Err(message) => {
            fail(state, key, message);
            return Err(message.to_string());
        }
    };
    // KBoard port Phase K0: re-read config.json before saving so manual edits
    // made while Kibo runs are merged instead of overwritten by stale state.
    let fresh = match kibo_core::config::config_path() {
        Some(path) => {
            (|| -> Result<(kibo_core::config::Config, kibo_core::config::Config), String> {
                let before = kibo_core::config::Config::read_from(&path)
                    .map_err(|err| format!("{err:#}"))?;
                let mut after = before.clone();
                apply_to_config(&mut after, key, parsed);
                after.save_to(&path).map_err(|err| format!("{err:#}"))?;
                Ok((before, after))
            })()
        }
        None => Err("no config directory (HOME is not set)".to_string()),
    };
    let (before, fresh) = match fresh {
        Ok(pair) => pair,
        Err(err) => {
            eprintln!("kibo: cannot save settings: {err}");
            let mut st = state.borrow_mut();
            let message = format!("{}: {err}", st.strings.settings_save_failed);
            st.set_status(&message);
            st.emit(&format!(
                "KIBO settings save_failed error=\"{}\"",
                escape(&err)
            ));
            return Err(err);
        }
    };
    let (relayout, learning_changed) = {
        let mut st = state.borrow_mut();
        st.autocorrect_undo = None;
        let old = st.config.clone();
        let relayout = old.keyboard.number_row != fresh.keyboard.number_row
            || old.keyboard.key_height != fresh.keyboard.key_height
            || old.keyboard.key_spacing != fresh.keyboard.key_spacing
            || old.keyboard.alternates != fresh.keyboard.alternates
            || old.keyboard.suggestions != fresh.keyboard.suggestions
            || old.long_press != fresh.long_press;
        let learning_changed = old.keyboard.learning != fresh.keyboard.learning;
        // Record the merged pre-write config so Undo keeps manual file edits
        // and a no-op change adds no dead undo step.
        if before != fresh {
            st.settings_undo.push(before);
        }
        st.config = fresh;
        (relayout, learning_changed)
    };
    {
        let mut st = state.borrow_mut();
        apply_visual(&st);
        let backend = st.backend;
        let margins = (
            st.config.keyboard.side_margin,
            st.config.keyboard.bottom_margin,
        );
        if backend == BackendKind::WaylandVkbd {
            st.window
                .set_margin(gtk4_layer_shell::Edge::Left, margins.0);
            st.window
                .set_margin(gtk4_layer_shell::Edge::Bottom, margins.1);
            st.wayland_side = margins.0;
            st.wayland_bottom = margins.1;
        }
        if backend == BackendKind::X11Xtest
            && let Some(xid) = st.xid
            && matches!(key, "always_on_top" | "bottom_margin")
        {
            let after = st.config.keyboard.always_on_top;
            if let Err(err) = x11::apply_x11_hints(xid, after, false) {
                eprintln!("kibo: X11 hints update failed: {err:#}");
            }
            if key == "bottom_margin" && st.x11_placed {
                let (_, y) = x11_position(st.window.width(), st.window.height(), margins.1);
                let (x, _) = st.x11_pos;
                if let Err(err) = x11::place_x11(xid, x, y) {
                    eprintln!("kibo: X11 move failed: {err:#}");
                } else {
                    st.x11_pos = (x, y);
                }
            }
        }
        st.emit(&format!(
            "KIBO settings changed key=\"{}\" value=\"{}\"",
            escape(key),
            escape(value)
        ));
    }
    if relayout {
        rows::rebuild_rows(state);
    }
    if learning_changed {
        assist::refresh(&mut state.borrow_mut());
    }
    Ok(())
}

/// Apply one validated setting to a config loaded from disk.
fn apply_to_config(config: &mut kibo_core::config::Config, key: &str, parsed: SettingValue) {
    let kb = &mut config.keyboard;
    match parsed {
        SettingValue::Margin(v) if key == "side_margin" => kb.side_margin = v,
        SettingValue::Margin(v) => kb.bottom_margin = v,
        SettingValue::Flag(v) if key == "always_on_top" => kb.always_on_top = v,
        SettingValue::Flag(v) if key == "number_row" => kb.number_row = v,
        SettingValue::Flag(v) if key == "learning" => kb.learning = v,
        SettingValue::Flag(v) if key == "autocorrect" => kb.autocorrect = v,
        SettingValue::Flag(v) if key == "double_space" => config.typing.double_space_period = v,
        SettingValue::Flag(v) if key == "punctuation_spacing" => {
            config.typing.punctuation_spacing = v
        }
        SettingValue::Flag(v) if key == "shortcuts" => config.typing.shortcuts = v,
        SettingValue::Flag(v) if key == "next_word" => config.typing.next_word = v,
        SettingValue::Flag(v) if key == "capitalize" => config.typing.capitalize_sentences = v,
        SettingValue::Flag(v) if key == "middle_correction" => config.typing.middle_correction = v,
        SettingValue::Flag(v) if key == "nearby_correction" => config.typing.nearby_correction = v,
        SettingValue::Flag(v) => kb.suggestions = v,
        SettingValue::Text(v) => kb.theme = v,
        SettingValue::Number(v) if key == "font_size" => kb.font_size = v,
        SettingValue::Number(v) if key == "key_height" => kb.key_height = v,
        SettingValue::Number(v) if key == "key_spacing" => kb.key_spacing = v,
        SettingValue::Number(v) if key == "corner_radius" => kb.corner_radius = v,
        SettingValue::Number(v) => kb.opacity = u8::try_from(v).unwrap_or(100),
        SettingValue::LongPressEnabled(v) => config.long_press.enabled = v,
        SettingValue::LongPressDelay(v) => config.long_press.delay_ms = v,
    }
}

/// Save a long-press alternate edit (or reset one key / all keys when
/// `values` is `None`). Applies at once to the live key rows.
pub(crate) fn apply_alternates(state: &Rc<RefCell<KeyboardApp>>, key: &str, values: Option<&str>) {
    let key = key.trim();
    if values.is_some() && key.is_empty() {
        let mut st = state.borrow_mut();
        let message = st.strings.alternates_bad_key.to_string();
        st.set_status(&message);
        st.emit("KIBO alternates error=\"empty key\"");
        return;
    }
    // Re-read the file first so manual edits made while Kibo runs survive.
    let Some(path) = kibo_core::config::config_path() else {
        let err = "no config directory (HOME is not set)";
        eprintln!("kibo: cannot save alternates: {err}");
        let mut st = state.borrow_mut();
        let message = format!("{}: {err}", st.strings.settings_save_failed);
        st.set_status(&message);
        return;
    };
    let mut fresh = match kibo_core::config::Config::read_from(&path) {
        Ok(fresh) => fresh,
        Err(err) => {
            let err = format!("{err:#}");
            eprintln!("kibo: cannot save alternates: {err}");
            let mut st = state.borrow_mut();
            let message = format!("{}: {err}", st.strings.settings_save_failed);
            st.set_status(&message);
            return;
        }
    };
    {
        let custom = &mut fresh.keyboard.alternates;
        if let Some(text) = values {
            let list: Vec<String> = text.split_whitespace().map(str::to_string).collect();
            if let Err(message) = kibo_core::alternates::set_list(custom, key, &list) {
                let mut st = state.borrow_mut();
                st.emit(&format!("KIBO alternates error=\"{}\"", escape(&message)));
                st.set_status(&message);
                return;
            }
        } else if key.is_empty() {
            kibo_core::alternates::reset(custom, None);
        } else {
            kibo_core::alternates::reset(custom, Some(key));
        }
    }
    if let Err(err) = fresh.save_to(&path) {
        let err = format!("{err:#}");
        eprintln!("kibo: cannot save alternates: {err}");
        let mut st = state.borrow_mut();
        let message = format!("{}: {err}", st.strings.settings_save_failed);
        st.set_status(&message);
        return;
    }
    {
        let mut st = state.borrow_mut();
        st.config = fresh;
        apply_visual(&st);
        let values = values.unwrap_or("default");
        st.emit(&format!(
            "KIBO alternates changed key=\"{}\" values=\"{}\"",
            escape(key),
            escape(values)
        ));
    }
    rows::rebuild_rows(state);
}

fn add_row(grid: &gtk::Grid, row: i32, title: &str, control: &impl IsA<gtk::Widget>) {
    let label = Label::new(Some(title));
    label.set_halign(Align::Start);
    label.set_hexpand(true);
    grid.attach(&label, 0, row, 1, 1);
    grid.attach(control, 1, row, 1, 1);
}

fn add_switch_row(
    grid: &gtk::Grid,
    row: i32,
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
    add_row(grid, row, title, &switch);
}

fn add_spin_row(
    grid: &gtk::Grid,
    row: i32,
    state: &Rc<RefCell<KeyboardApp>>,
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
    let strings = state.borrow().strings;
    let title = match key {
        "side_margin" => strings.settings_side_margin,
        "bottom_margin" => strings.settings_bottom_margin,
        "font_size" => strings.settings_font_size,
        "key_height" => strings.settings_key_height,
        "key_spacing" => strings.settings_key_spacing,
        "corner_radius" => strings.settings_corner_radius,
        "opacity" => strings.settings_opacity,
        _ => strings.settings_long_press_delay,
    };
    add_row(grid, row, title, &spin);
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
    let (strings, config) = {
        let st = state.borrow();
        (st.strings, st.config.clone())
    };
    let window = Window::builder()
        .title(strings.settings_title)
        .resizable(true)
        .default_width(420)
        .default_height(600)
        .build();
    window.set_can_focus(true);
    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(16);
    root.set_margin_end(16);
    let heading = Label::new(Some(strings.settings_title));
    heading.add_css_class("kibo-title");
    heading.set_halign(Align::Start);
    root.append(&heading);

    let grid = gtk::Grid::new();
    grid.set_row_spacing(10);
    grid.set_column_spacing(16);
    let mut row = 0;

    add_spin_row(
        &grid,
        row,
        state,
        "side_margin",
        0.0,
        2000.0,
        f64::from(config.keyboard.side_margin),
    );
    row += 1;
    add_spin_row(
        &grid,
        row,
        state,
        "bottom_margin",
        0.0,
        2000.0,
        f64::from(config.keyboard.bottom_margin),
    );
    row += 1;
    add_switch_row(
        &grid,
        row,
        state,
        strings.settings_always_on_top,
        "always_on_top",
        config.keyboard.always_on_top,
    );
    row += 1;
    add_switch_row(
        &grid,
        row,
        state,
        strings.settings_number_row,
        "number_row",
        config.keyboard.number_row,
    );
    row += 1;
    add_switch_row(
        &grid,
        row,
        state,
        strings.settings_suggestions,
        "suggestions",
        config.keyboard.suggestions,
    );
    row += 1;
    add_switch_row(
        &grid,
        row,
        state,
        strings.settings_learning,
        "learning",
        config.keyboard.learning,
    );
    row += 1;
    add_switch_row(
        &grid,
        row,
        state,
        strings.settings_autocorrect,
        "autocorrect",
        config.keyboard.autocorrect,
    );
    row += 1;
    for (title, key, active) in [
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
        add_switch_row(&grid, row, state, title, key, active);
        row += 1;
    }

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
    add_row(&grid, row, strings.settings_theme, &theme_box);
    row += 1;
    add_spin_row(
        &grid,
        row,
        state,
        "font_size",
        f64::from(FONT_SIZE_MIN),
        f64::from(FONT_SIZE_MAX),
        f64::from(config.keyboard.font_size),
    );
    row += 1;
    add_spin_row(
        &grid,
        row,
        state,
        "key_height",
        f64::from(KEY_HEIGHT_MIN),
        f64::from(KEY_HEIGHT_MAX),
        f64::from(config.keyboard.key_height),
    );
    row += 1;
    add_spin_row(
        &grid,
        row,
        state,
        "key_spacing",
        f64::from(KEY_SPACING_MIN),
        f64::from(KEY_SPACING_MAX),
        f64::from(config.keyboard.key_spacing),
    );
    row += 1;
    add_spin_row(
        &grid,
        row,
        state,
        "corner_radius",
        0.0,
        f64::from(CORNER_RADIUS_MAX),
        f64::from(config.keyboard.corner_radius),
    );
    row += 1;
    add_spin_row(
        &grid,
        row,
        state,
        "opacity",
        f64::from(OPACITY_MIN),
        100.0,
        f64::from(config.keyboard.opacity),
    );
    row += 1;
    add_switch_row(
        &grid,
        row,
        state,
        strings.settings_long_press,
        "long_press",
        config.long_press.enabled,
    );
    row += 1;
    add_spin_row(
        &grid,
        row,
        state,
        "long_press_delay",
        f64::from(LONG_PRESS_DELAY_MIN_MS),
        f64::from(LONG_PRESS_DELAY_MAX_MS),
        f64::from(config.long_press.delay_ms),
    );
    let scroll = gtk::ScrolledWindow::builder()
        .min_content_height(280)
        .max_content_height(460)
        .propagate_natural_height(true)
        .vexpand(true)
        .child(&grid)
        .build();
    root.append(&scroll);

    // Long-press alternate editor: key label + space-separated symbols.
    let alt_heading = Label::new(Some(strings.settings_alternates));
    alt_heading.set_halign(Align::Start);
    root.append(&alt_heading);
    let alt_box = GtkBox::new(Orientation::Horizontal, 6);
    let alt_key = gtk::Entry::new();
    alt_key.set_placeholder_text(Some(strings.alternates_key));
    alt_key.set_width_chars(3);
    alt_key.set_max_width_chars(4);
    let alt_values = gtk::Entry::new();
    alt_values.set_placeholder_text(Some(strings.alternates_values));
    alt_values.set_hexpand(true);
    let alt_apply = Button::with_label(strings.alternates_apply);
    let alt_reset = Button::with_label(strings.alternates_reset);
    alt_box.append(&alt_key);
    alt_box.append(&alt_values);
    alt_box.append(&alt_apply);
    alt_box.append(&alt_reset);
    root.append(&alt_box);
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
    window.set_child(Some(&root));
    {
        let st = Rc::clone(state);
        window.connect_close_request(move |win| {
            win.set_visible(false);
            st.borrow().emit("KIBO settings closed");
            glib::Propagation::Stop
        });
    }
    state.borrow_mut().settings_window = Some(window.clone());
    window.present();
    state.borrow().emit("KIBO settings open");
}

/// Apply window-level config changes (visual CSS/opacity, margins, X11 hints
/// and position) for reset and undo.
fn apply_live_window(st: &mut KeyboardApp) {
    apply_visual(st);
    let margins = (
        st.config.keyboard.side_margin,
        st.config.keyboard.bottom_margin,
    );
    if st.backend == BackendKind::WaylandVkbd {
        st.window
            .set_margin(gtk4_layer_shell::Edge::Left, margins.0);
        st.window
            .set_margin(gtk4_layer_shell::Edge::Bottom, margins.1);
        st.wayland_side = margins.0;
        st.wayland_bottom = margins.1;
    }
    if st.backend == BackendKind::X11Xtest
        && let Some(xid) = st.xid
    {
        if let Err(err) = x11::apply_x11_hints(xid, st.config.keyboard.always_on_top, false) {
            eprintln!("kibo: X11 hints update failed: {err:#}");
        }
        if st.x11_placed {
            let (x, _) = st.x11_pos;
            let (_, y) = x11_position(st.window.width(), st.window.height(), margins.1);
            if x11::place_x11(xid, x, y).is_ok() {
                st.x11_pos = (x, y);
            }
        }
    }
}

/// Restore the default config, apply it live and rebuild the settings window.
fn reset_settings(state: &Rc<RefCell<KeyboardApp>>) {
    let Some(path) = kibo_core::config::config_path() else {
        fail(state, "reset", "no config directory (HOME is not set)");
        return;
    };
    let previous = kibo_core::config::Config::read_from(&path)
        .unwrap_or_else(|_| state.borrow().config.clone());
    let fresh = kibo_core::config::Config::default();
    if let Err(err) = fresh.save_to(&path) {
        let message = format!("{err:#}");
        state.borrow_mut().emit(&format!(
            "KIBO settings save_failed error=\"{}\"",
            escape(&message)
        ));
        let text = format!("{}: {message}", state.borrow().strings.settings_save_failed);
        fail(state, "reset", &text);
        return;
    }
    {
        let mut st = state.borrow_mut();
        if previous != fresh {
            st.settings_undo.push(previous);
        }
        st.autocorrect_undo = None;
        st.config = fresh;
        apply_live_window(&mut st);
        st.emit("KIBO settings reset");
    }
    rows::rebuild_rows(state);
    assist::refresh(&mut state.borrow_mut());
    open(state);
}

/// Undo the last saved settings change (`Undo` button and `kibo settings --undo`).
pub(crate) fn undo_settings(state: &Rc<RefCell<KeyboardApp>>) {
    let previous = {
        let mut st = state.borrow_mut();
        st.settings_undo.pop()
    };
    let Some(previous) = previous else {
        state.borrow().emit("KIBO settings undo applied=false");
        return;
    };
    let Some(path) = kibo_core::config::config_path() else {
        state
            .borrow()
            .emit("KIBO settings save_failed error=\"no config directory (HOME is not set)\"");
        state.borrow_mut().settings_undo.push(previous);
        return;
    };
    if let Err(err) = previous.save_to(&path) {
        let message = escape(&format!("{err:#}"));
        let mut st = state.borrow_mut();
        st.settings_undo.push(previous);
        st.emit(&format!("KIBO settings save_failed error=\"{message}\""));
        return;
    }
    {
        let mut st = state.borrow_mut();
        st.autocorrect_undo = None;
        st.config = previous;
        apply_live_window(&mut st);
        st.emit("KIBO settings undo applied=true");
    }
    rows::rebuild_rows(state);
    assist::refresh(&mut state.borrow_mut());
    let window_visible = state
        .borrow()
        .settings_window
        .as_ref()
        .is_some_and(|window| window.is_visible());
    if window_visible {
        open(state);
    }
}

fn close_settings(state: &Rc<RefCell<KeyboardApp>>) {
    if let Some(window) = state.borrow().settings_window.clone() {
        window.set_visible(false);
        state.borrow().emit("KIBO settings closed");
    }
}

/// Hide the settings window when it exists (Ctrl+W / test command).
pub(crate) fn close(state: &Rc<RefCell<KeyboardApp>>) {
    close_settings(state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_values_are_validated() {
        assert_eq!(parse_bool("on"), Some(true));
        assert_eq!(parse_bool("off"), Some(false));
        assert_eq!(parse_bool("maybe"), None);
        assert_eq!(parse_u32("400", 150, 1500), Some(400));
        assert_eq!(parse_u32("149", 150, 1500), None);
        assert_eq!(parse_u8("100", OPACITY_MIN, 100), Some(100));
        assert_eq!(parse_u8("10", OPACITY_MIN, 100), None);
        assert_eq!(parse_i32("24"), Some(24));
        assert_eq!(parse_i32("-1").filter(|v| *v >= 0), None);
    }
}
