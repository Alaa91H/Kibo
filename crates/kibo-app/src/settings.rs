//! Focusable settings window (completion plan Phase 1).
//!
//! The keyboard window never takes focus; this separate window does, so it can
//! be used with the keyboard. Every change applies at once and is saved to
//! `config.json`.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
#[cfg(target_os = "linux")]
use gtk4_layer_shell::LayerShell;
use kibo_core::config::{
    CORNER_RADIUS_MAX, DIGIT_STYLE_ARABIC, DIGIT_STYLE_LATIN, FONT_SIZE_MAX, FONT_SIZE_MIN,
    HINT_SIZE_MAX, HINT_SIZE_MIN, INPUT_LAYOUTS, KEY_HEIGHT_MAX, KEY_HEIGHT_MIN, KEY_SPACING_MAX,
    KEY_SPACING_MIN, LONG_PRESS_DELAY_MAX_MS, LONG_PRESS_DELAY_MIN_MS, OPACITY_MIN,
    POSITION_CENTER, POSITION_CUSTOM, POSITION_FREE,
};
#[cfg(target_os = "linux")]
use kibo_platform::inject::BackendKind;

use crate::app::{KeyboardApp, escape};
use crate::i18n::{Lang, strings};
#[cfg(target_os = "linux")]
use crate::x11;
use crate::{assist, rows, ui};

/// Apply the visual part of the keyboard config (theme, font size, opacity).
/// The theme applies to the keyboard and to every app window: secondary
/// windows (settings, clipboard manager, translation bar) use the system GTK
/// theme with the matching dark/light preference set here.
pub(crate) fn apply_visual(st: &KeyboardApp) {
    let light = ui::theme_is_light(&st.config.keyboard);
    st.style_provider
        .load_from_string(&ui::dynamic_css(&st.config.keyboard));
    st.window
        .set_opacity(f64::from(st.config.keyboard.opacity) / 100.0);
    if let Some(settings) = gtk4::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(!light);
    }
}

/// Rebuild the interface strings for `keyboard.language` and refresh the texts
/// of widgets that live outside the rebuilt key rows. Callers that show the
/// settings window reopen it so every label uses the new language.
pub(crate) fn apply_language(st: &mut KeyboardApp) {
    let lang = Lang::resolve(&st.config.keyboard.language);
    st.lang = lang;
    st.strings = strings(lang);
    let s = st.strings;
    st.hide_button.set_label(s.hide);
    st.hide_button.set_tooltip_text(Some(s.hide_tooltip));
    st.mode_button.set_tooltip_text(Some(s.symbols_tooltip));
    st.emoji_button.set_tooltip_text(Some(s.emoji_tooltip));
    st.clip_button.set_tooltip_text(Some(s.clipboard_tooltip));
    st.fn_button.set_tooltip_text(Some(s.fn_tooltip));
    st.edit_button.set_tooltip_text(Some(s.edit_tooltip));
    st.phone_button.set_tooltip_text(Some(s.phone_tooltip));
    st.translate_button
        .set_tooltip_text(Some(s.translate_tooltip));
    st.settings_button
        .set_tooltip_text(Some(s.settings_tooltip));
    st.quick_button
        .set_tooltip_text(Some(s.quick_paste_tooltip));
    st.quick_clear_button
        .set_tooltip_text(Some(s.quick_dismiss_tooltip));
    st.toolbar.set_tooltip_text(Some(s.drag_tooltip));
    crate::translator::refresh_strings(st);
    let tray = crate::i18n::strings(lang);
    kibo_platform::tray::set_labels(kibo_platform::tray::TrayLabels {
        description: tray.tray_description,
        toggle: tray.tray_toggle,
        quit: tray.tray_quit,
    });
    st.set_status("");
}

enum SettingValue {
    Margin(i32),
    Flag(bool),
    Text(String),
    Number(u32),
    LongPressEnabled(bool),
    LongPressDelay(u32),
    LayoutFile(String),
    KeyTextColor(Option<String>),
    InputLanguages(Vec<String>),
    Position(u32, u32),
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

/// Normalize a `#rrggbb` hint color (trimmed and lowercase).
fn parse_hint_color(value: &str) -> Option<String> {
    let color = value.trim().to_ascii_lowercase();
    kibo_core::config::valid_hex_color(&color).then_some(color)
}

/// Normalize the key text color: empty or `default`/`theme` clears the
/// override, otherwise a `#rrggbb` value (trimmed, lowercase).
fn parse_key_text_color(value: &str) -> Option<Option<String>> {
    let color = value.trim().to_ascii_lowercase();
    if color.is_empty() || color == "default" || color == "theme" {
        return Some(None);
    }
    kibo_core::config::valid_hex_color(&color).then_some(Some(color))
}

/// Parse a comma/space separated input-language list (`none`/`system`/empty
/// clears it). Every code must be in `INPUT_LAYOUTS`; duplicates are dropped
/// and the order is kept as entered.
fn parse_input_languages(value: &str) -> Option<Vec<String>> {
    let raw = value.trim().to_ascii_lowercase();
    if raw.is_empty() || raw == "none" || raw == "system" {
        return Some(Vec::new());
    }
    let mut out: Vec<String> = Vec::new();
    for part in raw.split([',', ' ', ';']) {
        let code = part.trim();
        if code.is_empty() {
            continue;
        }
        if !INPUT_LAYOUTS.contains(&code) {
            return None;
        }
        if !out.iter().any(|seen| seen == code) {
            out.push(code.to_string());
        }
    }
    Some(out)
}

/// Parse a custom position `x,y` where each axis is 0–100 percent of the
/// keyboard's free travel inside the monitor.
fn parse_position(value: &str) -> Option<(u32, u32)> {
    let (x, y) = value.trim().split_once(',')?;
    let x = parse_u32(x.trim(), 0, 100)?;
    let y = parse_u32(y.trim(), 0, 100)?;
    Some((x, y))
}

/// Parse a provider id (`none`/`off`/`null`/empty clears it).
fn parse_provider(value: &str) -> Option<String> {
    let raw = value.trim().to_ascii_lowercase();
    if raw.is_empty() || matches!(raw.as_str(), "none" | "off" | "null") {
        return Some(String::new());
    }
    kibo_core::translate::PROVIDER_IDS
        .contains(&raw.as_str())
        .then_some(raw)
}

/// Normalize an optional server URL: empty clears it, otherwise it must be
/// an http(s) URL without spaces (same rule as `config.json`).
fn parse_optional_url(value: &str) -> Option<String> {
    let url = value.trim();
    if url.is_empty() {
        return Some(String::new());
    }
    let scheme_ok = url.starts_with("https://") || url.starts_with("http://");
    (scheme_ok && url.len() <= 300 && !url.chars().any(char::is_whitespace))
        .then(|| url.to_string())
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
        "grammar_hints" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid grammar_hints"),
        "key_sounds" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid key_sounds"),
        "split_keyboard" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid split_keyboard"),
        "rtl_ui" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid rtl_ui"),
        "gestures" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid gestures"),
        "swipe_typing" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid swipe_typing"),
        "haptics" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid haptics"),
        "gamepad" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid gamepad"),
        "provider" => parse_provider(value)
            .map(SettingValue::Text)
            .ok_or("invalid provider"),
        "mozhi_url" => parse_optional_url(value)
            .map(SettingValue::Text)
            .ok_or("invalid mozhi_url"),
        "extra_keys" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid extra_keys"),
        "hint_size" => parse_u32(value, HINT_SIZE_MIN, HINT_SIZE_MAX)
            .map(SettingValue::Number)
            .ok_or("invalid hint_size"),
        "hint_color" => parse_hint_color(value)
            .map(SettingValue::Text)
            .ok_or("invalid hint_color"),
        "layout_file" => {
            let path = value.trim();
            if path.chars().count() <= 256 && !path.chars().any(char::is_control) {
                Ok(SettingValue::LayoutFile(path.to_string()))
            } else {
                Err("invalid layout_file")
            }
        }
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
        "language" => {
            if Lang::valid_setting(value) {
                Ok(SettingValue::Text(value.to_string()))
            } else {
                Err("invalid language")
            }
        }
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
        "digit_style" => match value {
            DIGIT_STYLE_LATIN | DIGIT_STYLE_ARABIC => Ok(SettingValue::Text(value.to_string())),
            _ => Err("invalid digit_style"),
        },
        "newline_key" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid newline_key"),
        "language_beside_space" => parse_bool(value)
            .map(SettingValue::Flag)
            .ok_or("invalid language_beside_space"),
        "key_text_color" => parse_key_text_color(value)
            .map(SettingValue::KeyTextColor)
            .ok_or("invalid key_text_color"),
        "input_languages" => parse_input_languages(value)
            .map(SettingValue::InputLanguages)
            .ok_or("invalid input_languages"),
        "position_mode" => match value {
            POSITION_FREE | POSITION_CENTER | POSITION_CUSTOM => {
                Ok(SettingValue::Text(value.to_string()))
            }
            _ => Err("invalid position_mode"),
        },
        "position" => parse_position(value)
            .map(|(x, y)| SettingValue::Position(x, y))
            .ok_or("invalid position"),
        "position_x" => parse_u32(value, 0, 100)
            .map(SettingValue::Number)
            .ok_or("invalid position_x"),
        "position_y" => parse_u32(value, 0, 100)
            .map(SettingValue::Number)
            .ok_or("invalid position_y"),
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
    let (relayout, learning_changed, gamepad_enabled, language_changed) = {
        let mut st = state.borrow_mut();
        st.autocorrect_undo = None;
        let old = st.config.clone();
        let language_changed = old.keyboard.language != fresh.keyboard.language;
        let relayout = old.keyboard.number_row != fresh.keyboard.number_row
            || language_changed
            || old.keyboard.key_height != fresh.keyboard.key_height
            || old.keyboard.key_spacing != fresh.keyboard.key_spacing
            || old.keyboard.alternates != fresh.keyboard.alternates
            || old.keyboard.suggestions != fresh.keyboard.suggestions
            || old.keyboard.split_keyboard != fresh.keyboard.split_keyboard
            || old.keyboard.layout_file != fresh.keyboard.layout_file
            || old.keyboard.rtl_ui != fresh.keyboard.rtl_ui
            || old.keyboard.extra_keys != fresh.keyboard.extra_keys
            || old.keyboard.gestures != fresh.keyboard.gestures
            || old.keyboard.key_sounds != fresh.keyboard.key_sounds
            || old.keyboard.swipe_typing != fresh.keyboard.swipe_typing
            || old.keyboard.digit_style != fresh.keyboard.digit_style
            || old.keyboard.newline_key != fresh.keyboard.newline_key
            || old.keyboard.language_beside_space != fresh.keyboard.language_beside_space
            || old.keyboard.input_languages != fresh.keyboard.input_languages
            || old.long_press != fresh.long_press;
        let learning_changed = old.keyboard.learning != fresh.keyboard.learning;
        let gamepad_enabled = !old.keyboard.gamepad && fresh.keyboard.gamepad;
        // Record the merged pre-write config so Undo keeps manual file edits
        // and a no-op change adds no dead undo step.
        if before != fresh {
            st.settings_undo.push(before);
        }
        let translation_urls_changed = old.translation.mozhi_url != st.config.translation.mozhi_url
            || old.translation.lingva_url != st.config.translation.lingva_url
            || old.translation.libretranslate_url != st.config.translation.libretranslate_url;
        let translation_source_changed =
            old.translation.provider != st.config.translation.provider || translation_urls_changed;
        st.config = fresh;
        if translation_urls_changed {
            // Server URL changes invalidate all cached checks and any probe in
            // flight; selecting another provider keeps each provider's ✓/✕.
            crate::translator::reset_provider_checks(&mut st);
        }
        if translation_source_changed {
            crate::translator::refresh_provider_ui(&mut st);
        }
        if language_changed {
            apply_language(&mut st);
        }
        crate::app::refresh_runtime(&mut st);
        (
            relayout,
            learning_changed,
            gamepad_enabled,
            language_changed,
        )
    };
    let position_key = matches!(
        key,
        "position_mode"
            | "position"
            | "position_x"
            | "position_y"
            | "bottom_margin"
            | "side_margin"
    );
    let wayland_free = {
        let mut st = state.borrow_mut();
        apply_visual(&st);
        #[cfg(target_os = "linux")]
        let free = {
            let backend = st.backend;
            let margins = (
                st.config.keyboard.side_margin,
                st.config.keyboard.bottom_margin,
            );
            let free = st.config.keyboard.position_mode == POSITION_FREE;
            if backend == BackendKind::WaylandVkbd && free {
                st.window
                    .set_margin(gtk4_layer_shell::Edge::Left, margins.0);
                st.window
                    .set_margin(gtk4_layer_shell::Edge::Bottom, margins.1);
                st.wayland_side = margins.0;
                st.wayland_bottom = margins.1;
            }
            if backend == BackendKind::X11Xtest
                && let Some(xid) = st.xid
                && key == "always_on_top"
            {
                let after = st.config.keyboard.always_on_top;
                if let Err(err) = x11::apply_x11_hints(xid, after, false) {
                    eprintln!("kibo: X11 hints update failed: {err:#}");
                }
            }
            free
        };
        #[cfg(not(target_os = "linux"))]
        let free = {
            let _ = &st.backend;
            if key == "always_on_top" {
                crate::desktop::set_always_on_top(&st.window, st.config.keyboard.always_on_top);
            }
            true
        };
        crate::translator::sync_bar(&mut st);
        st.emit(&format!(
            "KIBO settings changed key=\"{}\" value=\"{}\"",
            escape(key),
            escape(value)
        ));
        free
    };
    #[cfg(target_os = "linux")]
    let reposition = position_key || !wayland_free;
    #[cfg(not(target_os = "linux"))]
    let reposition = position_key || !wayland_free || key == "always_on_top";
    if reposition {
        crate::window::apply_position(state, position_key);
    }
    if relayout {
        rows::rebuild_rows(state);
    }
    if gamepad_enabled {
        crate::gamepad_ui::start(state);
    }
    if learning_changed {
        assist::refresh(&mut state.borrow_mut());
    }
    if language_changed {
        // The settings and clipboard windows build their labels once, so
        // rebuild whichever ones are open in the new language (never open a
        // window from a background setting).
        let (reopen_settings, reopen_clipboard) = {
            let st = state.borrow();
            (
                st.settings_window
                    .as_ref()
                    .is_some_and(|window| window.is_visible()),
                st.clipboard_window
                    .as_ref()
                    .is_some_and(|window| window.is_visible()),
            )
        };
        if reopen_settings {
            let st = Rc::clone(state);
            gtk4::glib::idle_add_local_once(move || crate::settings_ui::open(&st));
        }
        if reopen_clipboard {
            let st = Rc::clone(state);
            gtk4::glib::idle_add_local_once(move || crate::clipboard_window::open(&st));
        }
    }
    crate::settings_ui::refresh_status(state);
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
        SettingValue::Flag(v) if key == "grammar_hints" => config.typing.grammar_hints = v,
        SettingValue::Flag(v) if key == "key_sounds" => kb.key_sounds = v,
        SettingValue::Flag(v) if key == "split_keyboard" => kb.split_keyboard = v,
        SettingValue::Flag(v) if key == "rtl_ui" => kb.rtl_ui = v,
        SettingValue::Flag(v) if key == "gestures" => kb.gestures = v,
        SettingValue::Flag(v) if key == "extra_keys" => kb.extra_keys = v,
        SettingValue::Flag(v) if key == "swipe_typing" => kb.swipe_typing = v,
        SettingValue::Flag(v) if key == "haptics" => kb.haptics = v,
        SettingValue::Flag(v) if key == "gamepad" => kb.gamepad = v,
        SettingValue::Flag(v) if key == "newline_key" => kb.newline_key = v,
        SettingValue::Flag(v) if key == "language_beside_space" => kb.language_beside_space = v,
        SettingValue::Text(v) if key == "provider" => {
            config.translation.provider = (!v.is_empty()).then_some(v)
        }
        SettingValue::Text(v) if key == "mozhi_url" => {
            config.translation.mozhi_url = (!v.is_empty()).then_some(v)
        }
        SettingValue::LayoutFile(v) => kb.layout_file = (!v.is_empty()).then_some(v),
        SettingValue::Flag(v) => kb.suggestions = v,
        SettingValue::Text(v) if key == "hint_color" => kb.hint_color = v,
        SettingValue::Text(v) if key == "language" => kb.language = v,
        SettingValue::Text(v) if key == "digit_style" => kb.digit_style = v,
        SettingValue::Text(v) if key == "position_mode" => kb.position_mode = v,
        SettingValue::Text(v) => kb.theme = v,
        SettingValue::KeyTextColor(v) => kb.key_text_color = v,
        SettingValue::InputLanguages(v) => kb.input_languages = v,
        SettingValue::Position(x, y) => {
            kb.position_x = x;
            kb.position_y = y;
            kb.position_mode = POSITION_CUSTOM.to_string();
        }
        SettingValue::Number(v) if key == "position_x" => {
            kb.position_x = v;
            kb.position_mode = POSITION_CUSTOM.to_string();
        }
        SettingValue::Number(v) if key == "position_y" => {
            kb.position_y = v;
            kb.position_mode = POSITION_CUSTOM.to_string();
        }
        SettingValue::Number(v) if key == "font_size" => kb.font_size = v,
        SettingValue::Number(v) if key == "key_height" => kb.key_height = v,
        SettingValue::Number(v) if key == "key_spacing" => kb.key_spacing = v,
        SettingValue::Number(v) if key == "corner_radius" => kb.corner_radius = v,
        SettingValue::Number(v) if key == "hint_size" => kb.hint_size = v,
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
        crate::app::refresh_runtime(&mut st);
        apply_visual(&st);
        let values = values.unwrap_or("default");
        st.emit(&format!(
            "KIBO alternates changed key=\"{}\" values=\"{}\"",
            escape(key),
            escape(values)
        ));
    }
    rows::rebuild_rows(state);
    crate::settings_ui::refresh_status(state);
}

/// Open the settings window (pages, search, preview and marker live in `settings_ui.rs`).
pub(crate) fn open(state: &Rc<RefCell<KeyboardApp>>) {
    crate::settings_ui::open(state);
}

/// Apply window-level config changes (visual CSS/opacity, margins, X11 hints
/// and position) for reset and undo.
fn apply_live_window(st: &mut KeyboardApp) {
    apply_visual(st);
    let margins = (
        st.config.keyboard.side_margin,
        st.config.keyboard.bottom_margin,
    );
    #[cfg(target_os = "linux")]
    {
        if st.backend == BackendKind::WaylandVkbd
            && st.config.keyboard.position_mode == POSITION_FREE
        {
            st.window
                .set_margin(gtk4_layer_shell::Edge::Left, margins.0);
            st.window
                .set_margin(gtk4_layer_shell::Edge::Bottom, margins.1);
            st.wayland_side = margins.0;
            st.wayland_bottom = margins.1;
        }
        if st.backend == BackendKind::X11Xtest
            && let Some(xid) = st.xid
            && let Err(err) = x11::apply_x11_hints(xid, st.config.keyboard.always_on_top, false)
        {
            eprintln!("kibo: X11 hints update failed: {err:#}");
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = margins;
        crate::desktop::set_always_on_top(&st.window, st.config.keyboard.always_on_top);
    }
    crate::window::apply_position_live(st, true);
    crate::translator::sync_bar(st);
}

/// Restore the default config, apply it live and rebuild the settings window.
pub(crate) fn reset_settings(state: &Rc<RefCell<KeyboardApp>>) {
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
        apply_language(&mut st);
        crate::app::refresh_runtime(&mut st);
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
        apply_language(&mut st);
        crate::app::refresh_runtime(&mut st);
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
    } else {
        crate::settings_ui::refresh_status(state);
    }
}

pub(crate) fn close_settings(state: &Rc<RefCell<KeyboardApp>>) {
    let window = state.borrow().settings_window.clone();
    if let Some(window) = window {
        window.set_visible(false);
        crate::settings_ui::clear_handles(state);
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
        assert_eq!(parse_hint_color(" #FFCC00 "), Some("#ffcc00".to_string()));
        assert_eq!(parse_hint_color("#e0a030"), Some("#e0a030".to_string()));
        assert_eq!(parse_hint_color("red"), None);
        assert_eq!(parse_hint_color("#12345"), None);
        assert_eq!(parse_hint_color("#gggggg"), None);
        assert_eq!(
            parse_optional_url(" https://mozhi.example "),
            Some("https://mozhi.example".to_string())
        );
        assert_eq!(parse_optional_url("  "), Some(String::new()));
        assert_eq!(parse_optional_url("mozhi.example"), None);
        assert_eq!(parse_optional_url("https://a b"), None);
        assert_eq!(parse_key_text_color(" default "), Some(None));
        assert_eq!(parse_key_text_color(""), Some(None));
        assert_eq!(
            parse_key_text_color(" #AABBCC "),
            Some(Some("#aabbcc".to_string()))
        );
        assert_eq!(parse_key_text_color("blue"), None);
        assert_eq!(
            parse_input_languages("ARA, us ,ara"),
            Some(vec!["ara".to_string(), "us".to_string()])
        );
        assert_eq!(parse_input_languages("none"), Some(Vec::new()));
        assert_eq!(parse_input_languages(""), Some(Vec::new()));
        assert_eq!(parse_input_languages("ara,xx"), None);
        assert_eq!(parse_position(" 25 , 80 "), Some((25, 80)));
        assert_eq!(parse_position("25"), None);
        assert_eq!(parse_position("25,101"), None);
        assert_eq!(parse_position("0,100"), Some((0, 100)));
    }

    #[test]
    fn new_setting_values_reach_the_config() {
        use kibo_core::config::{Config, KeyboardConfig};
        let mut cfg = Config {
            keyboard: KeyboardConfig::default(),
            ..Config::default()
        };
        for (key, value) in [
            ("digit_style", SettingValue::Text("arabic".into())),
            ("newline_key", SettingValue::Flag(true)),
            ("language_beside_space", SettingValue::Flag(true)),
            (
                "key_text_color",
                SettingValue::KeyTextColor(Some("#aabbcc".into())),
            ),
            (
                "input_languages",
                SettingValue::InputLanguages(vec!["ara".into(), "us".into()]),
            ),
            ("position", SettingValue::Position(25, 80)),
            ("position_x", SettingValue::Number(40)),
            ("key_text_color", SettingValue::KeyTextColor(None)),
            ("provider", SettingValue::Text("google".into())),
        ] {
            apply_to_config(&mut cfg, key, value);
        }
        assert_eq!(cfg.keyboard.digit_style, "arabic");
        assert!(cfg.keyboard.newline_key);
        assert!(cfg.keyboard.language_beside_space);
        assert_eq!(cfg.keyboard.key_text_color, None);
        assert_eq!(cfg.keyboard.input_languages, vec!["ara", "us"]);
        assert_eq!(cfg.keyboard.position_mode, "custom");
        assert_eq!(cfg.keyboard.position_x, 40);
        assert_eq!(cfg.keyboard.position_y, 80);
        assert_eq!(cfg.translation.provider.as_deref(), Some("google"));
        apply_to_config(&mut cfg, "provider", SettingValue::Text(String::new()));
        assert_eq!(cfg.translation.provider, None);
    }

    #[test]
    fn provider_setting_accepts_builtin_ids_and_none() {
        for id in kibo_core::translate::PROVIDER_IDS {
            assert_eq!(parse_provider(id), Some((*id).to_string()));
            assert_eq!(parse_provider(&id.to_uppercase()), Some((*id).to_string()));
        }
        assert_eq!(parse_provider("none"), Some(String::new()));
        assert_eq!(parse_provider("off"), Some(String::new()));
        assert_eq!(parse_provider(""), Some(String::new()));
        assert_eq!(parse_provider("notaprovider"), None);
    }
}
