//! Configuration JSON parsing and field validation.

use anyhow::{Context as _, Result};
use serde_json::Value;

use super::validate::*;
use super::*;

impl Config {
    /// Parse JSON into a validated configuration. Unknown fields are ignored.
    ///
    /// Malformed JSON or a non-object root is an error. A single invalid value
    /// (for example `"target": "arabic"` or a negative margin) falls back to
    /// that field's default instead of discarding the rest of the file, so
    /// valid provider, URL, consent and keyboard settings are kept. Use
    /// [`Config::from_json_report`] to learn which values were rejected.
    pub fn from_json(text: &str) -> Result<Self> {
        Ok(Self::from_json_report(text)?.0)
    }

    /// Like [`Config::from_json`], also returning the path of every rejected
    /// value (for example `translation.target`). Each rejected value falls back
    /// to its own default; the rest of the file is kept.
    pub fn from_json_report(text: &str) -> Result<(Self, Vec<String>)> {
        let value: Value = serde_json::from_str(text).context("invalid config JSON")?;
        let root = value
            .as_object()
            .context("invalid config JSON: root is not an object")?;
        let mut config = Self::default();
        let mut warnings: Vec<String> = Vec::new();
        for section in [
            "keyboard",
            "translation",
            "long_press",
            "typing",
            "gifs",
            "voice",
        ] {
            if root.contains_key(section) && !root.get(section).is_some_and(Value::is_object) {
                warnings.push(section.to_string());
            }
        }
        if root.contains_key("apps") && !root.get("apps").is_some_and(Value::is_array) {
            warnings.push("apps".to_string());
        }
        if let Some(keyboard) = root.get("keyboard").and_then(Value::as_object) {
            if keyboard.contains_key("side_margin") {
                match field::<i32>(keyboard, "side_margin") {
                    Some(value) if value >= 0 => config.keyboard.side_margin = value,
                    _ => warnings.push("keyboard.side_margin".to_string()),
                }
            }
            if keyboard.contains_key("bottom_margin") {
                match field::<i32>(keyboard, "bottom_margin") {
                    Some(value) if value >= 0 => config.keyboard.bottom_margin = value,
                    _ => warnings.push("keyboard.bottom_margin".to_string()),
                }
            }
            if keyboard.contains_key("always_on_top") {
                match field::<bool>(keyboard, "always_on_top") {
                    Some(value) => config.keyboard.always_on_top = value,
                    None => warnings.push("keyboard.always_on_top".to_string()),
                }
            }
            if keyboard.contains_key("above_taskbar") {
                match field::<bool>(keyboard, "above_taskbar") {
                    Some(value) => config.keyboard.above_taskbar = value,
                    None => warnings.push("keyboard.above_taskbar".to_string()),
                }
            }
            if keyboard.contains_key("layout_override") {
                match field::<Option<String>>(keyboard, "layout_override") {
                    Some(value) if valid_layout_override(value.as_deref()) => {
                        config.keyboard.layout_override = value;
                    }
                    _ => warnings.push("keyboard.layout_override".to_string()),
                }
            }
            if keyboard.contains_key("suggestions") {
                match field::<bool>(keyboard, "suggestions") {
                    Some(value) => config.keyboard.suggestions = value,
                    None => warnings.push("keyboard.suggestions".to_string()),
                }
            }
            if keyboard.contains_key("learning") {
                match field::<bool>(keyboard, "learning") {
                    Some(value) => config.keyboard.learning = value,
                    None => warnings.push("keyboard.learning".to_string()),
                }
            }
            if keyboard.contains_key("autocorrect") {
                match field::<bool>(keyboard, "autocorrect") {
                    Some(value) => config.keyboard.autocorrect = value,
                    None => warnings.push("keyboard.autocorrect".to_string()),
                }
            }
            if keyboard.contains_key("number_row") {
                match field::<bool>(keyboard, "number_row") {
                    Some(value) => config.keyboard.number_row = value,
                    None => warnings.push("keyboard.number_row".to_string()),
                }
            }
            if keyboard.contains_key("theme") {
                match field::<String>(keyboard, "theme") {
                    Some(value) if valid_theme(&value) => config.keyboard.theme = value,
                    _ => warnings.push("keyboard.theme".to_string()),
                }
            }
            if keyboard.contains_key("language") {
                match field::<String>(keyboard, "language") {
                    Some(value) if valid_ui_language(&value) => config.keyboard.language = value,
                    _ => warnings.push("keyboard.language".to_string()),
                }
            }
            if keyboard.contains_key("window_width") {
                match field::<u32>(keyboard, "window_width") {
                    Some(value) if (WINDOW_WIDTH_MIN..=WINDOW_WIDTH_MAX).contains(&value) => {
                        config.keyboard.window_width = value;
                    }
                    _ => warnings.push("keyboard.window_width".to_string()),
                }
            }
            if keyboard.contains_key("window_height") {
                match field::<u32>(keyboard, "window_height") {
                    // Older configs saved heights below the unified minimum
                    // (the former 212 px default). Clamp them silently to the
                    // usable minimum instead of warning on every launch.
                    Some(value) if (100..=WINDOW_HEIGHT_MAX).contains(&value) => {
                        config.keyboard.window_height = value.max(WINDOW_HEIGHT_MIN);
                    }
                    _ => warnings.push("keyboard.window_height".to_string()),
                }
            }
            if keyboard.contains_key("font_size") {
                match field::<u32>(keyboard, "font_size") {
                    Some(value) if (FONT_SIZE_MIN..=FONT_SIZE_MAX).contains(&value) => {
                        config.keyboard.font_size = value;
                    }
                    _ => warnings.push("keyboard.font_size".to_string()),
                }
            }
            if keyboard.contains_key("key_width") {
                match field::<u32>(keyboard, "key_width") {
                    Some(value) if (KEY_WIDTH_MIN..=KEY_WIDTH_MAX).contains(&value) => {
                        config.keyboard.key_width = value;
                    }
                    _ => warnings.push("keyboard.key_width".to_string()),
                }
            }
            if keyboard.contains_key("key_height") {
                match field::<u32>(keyboard, "key_height") {
                    Some(value) if (KEY_HEIGHT_MIN..=KEY_HEIGHT_MAX).contains(&value) => {
                        config.keyboard.key_height = value;
                    }
                    _ => warnings.push("keyboard.key_height".to_string()),
                }
            }
            if keyboard.contains_key("key_spacing") {
                match field::<u32>(keyboard, "key_spacing") {
                    Some(value) if (KEY_SPACING_MIN..=KEY_SPACING_MAX).contains(&value) => {
                        config.keyboard.key_spacing = value;
                    }
                    _ => warnings.push("keyboard.key_spacing".to_string()),
                }
            }
            if keyboard.contains_key("corner_radius") {
                match field::<u32>(keyboard, "corner_radius") {
                    Some(value) if value <= CORNER_RADIUS_MAX => {
                        config.keyboard.corner_radius = value;
                    }
                    _ => warnings.push("keyboard.corner_radius".to_string()),
                }
            }
            if keyboard.contains_key("opacity") {
                match field::<u8>(keyboard, "opacity") {
                    Some(value) if (OPACITY_MIN..=100).contains(&value) => {
                        config.keyboard.opacity = value;
                    }
                    _ => warnings.push("keyboard.opacity".to_string()),
                }
            }
            if keyboard.contains_key("hint_size") {
                match field::<u32>(keyboard, "hint_size") {
                    Some(value) if (HINT_SIZE_MIN..=HINT_SIZE_MAX).contains(&value) => {
                        config.keyboard.hint_size = value;
                    }
                    _ => warnings.push("keyboard.hint_size".to_string()),
                }
            }
            if keyboard.contains_key("hint_color") {
                match field::<String>(keyboard, "hint_color") {
                    Some(value) if valid_hex_color(&value) => {
                        config.keyboard.hint_color = value.to_ascii_lowercase();
                    }
                    _ => warnings.push("keyboard.hint_color".to_string()),
                }
            }
            if keyboard.contains_key("alternates") {
                match field::<crate::alternates::AlternateMap>(keyboard, "alternates") {
                    Some(map) if crate::alternates::validate_custom(&map).is_ok() => {
                        config.keyboard.alternates = crate::alternates::normalize_custom(&map);
                    }
                    _ => warnings.push("keyboard.alternates".to_string()),
                }
            }
            if keyboard.contains_key("key_text_color") {
                match keyboard.get("key_text_color") {
                    Some(Value::Null) => config.keyboard.key_text_color = None,
                    Some(Value::String(value)) if valid_hex_color(value) => {
                        config.keyboard.key_text_color = Some(value.to_ascii_lowercase());
                    }
                    _ => warnings.push("keyboard.key_text_color".to_string()),
                }
            }
            if keyboard.contains_key("digit_style") {
                match field::<String>(keyboard, "digit_style") {
                    Some(value) if valid_digit_style(&value) => {
                        config.keyboard.digit_style = value;
                    }
                    _ => warnings.push("keyboard.digit_style".to_string()),
                }
            }
            if keyboard.contains_key("input_languages") {
                match field::<Vec<String>>(keyboard, "input_languages") {
                    Some(value) if valid_input_languages(&value) => {
                        config.keyboard.input_languages = normalize_input_languages(&value);
                    }
                    _ => warnings.push("keyboard.input_languages".to_string()),
                }
            }
            if keyboard.contains_key("position_mode") {
                match field::<String>(keyboard, "position_mode") {
                    Some(value) if valid_position_mode(&value) => {
                        config.keyboard.position_mode = value;
                    }
                    _ => warnings.push("keyboard.position_mode".to_string()),
                }
            }
            if keyboard.contains_key("position_x") {
                match field::<u32>(keyboard, "position_x") {
                    Some(value) if value <= 100 => config.keyboard.position_x = value,
                    _ => warnings.push("keyboard.position_x".to_string()),
                }
            }
            if keyboard.contains_key("position_y") {
                match field::<u32>(keyboard, "position_y") {
                    Some(value) if value <= 100 => config.keyboard.position_y = value,
                    _ => warnings.push("keyboard.position_y".to_string()),
                }
            }
            type KeyboardFlag = (&'static str, fn(&mut KeyboardConfig, bool));
            let flags: [KeyboardFlag; 14] = [
                ("key_sounds", |c, v| c.key_sounds = v),
                ("split_keyboard", |c, v| c.split_keyboard = v),
                ("rtl_ui", |c, v| c.rtl_ui = v),
                ("gestures", |c, v| c.gestures = v),
                ("space_swipe_language", |c, v| c.space_swipe_language = v),
                ("extra_keys", |c, v| c.extra_keys = v),
                ("swipe_typing", |c, v| c.swipe_typing = v),
                ("haptics", |c, v| c.haptics = v),
                ("gamepad", |c, v| c.gamepad = v),
                ("newline_key", |c, v| c.newline_key = v),
                ("emoji_button", |c, v| c.emoji_button = v),
                ("language_beside_space", |c, v| c.language_beside_space = v),
                ("hide_on_physical_key", |c, v| c.hide_on_physical_key = v),
                ("arabic_style_button", |c, v| c.arabic_style_button = v),
            ];
            for (name, setter) in flags {
                if keyboard.contains_key(name) {
                    match field::<bool>(keyboard, name) {
                        Some(value) => setter(&mut config.keyboard, value),
                        None => warnings.push(format!("keyboard.{name}")),
                    }
                }
            }
            if keyboard.contains_key("layout_file") {
                match field::<Option<String>>(keyboard, "layout_file") {
                    Some(value) if value.as_deref().is_none_or(valid_layout_file) => {
                        config.keyboard.layout_file = value.map(|path| path.trim().to_string());
                    }
                    _ => warnings.push("keyboard.layout_file".to_string()),
                }
            }
            if keyboard.contains_key("letter_layout") {
                match field::<String>(keyboard, "letter_layout") {
                    Some(value) if valid_letter_layout(&value) => {
                        config.keyboard.letter_layout = value;
                    }
                    _ => warnings.push("keyboard.letter_layout".to_string()),
                }
            }
            if keyboard.contains_key("show_on_input") {
                match field::<String>(keyboard, "show_on_input") {
                    Some(value) if valid_show_on_input(&value) => {
                        config.keyboard.show_on_input = value;
                    }
                    _ => warnings.push("keyboard.show_on_input".to_string()),
                }
            }
            if keyboard.contains_key("arabic_style") {
                match field::<String>(keyboard, "arabic_style") {
                    Some(value) if valid_arabic_style(&value) => {
                        config.keyboard.arabic_style = value;
                    }
                    _ => warnings.push("keyboard.arabic_style".to_string()),
                }
            }
            if keyboard.contains_key("toolbar_items") {
                match field::<String>(keyboard, "toolbar_items") {
                    Some(value) if valid_toolbar_items(&value) => {
                        let normalized: Vec<&str> = value
                            .split(',')
                            .map(str::trim)
                            .filter(|id| !id.is_empty())
                            .collect();
                        config.keyboard.toolbar_items = normalized.join(",");
                    }
                    _ => warnings.push("keyboard.toolbar_items".to_string()),
                }
            }
        }
        if let Some(typing) = root.get("typing").and_then(Value::as_object) {
            type TypingFlag = (&'static str, fn(&mut TypingConfig, bool));
            let flags: [TypingFlag; 8] = [
                ("double_space_period", |c, v| c.double_space_period = v),
                ("punctuation_spacing", |c, v| c.punctuation_spacing = v),
                ("capitalize_sentences", |c, v| c.capitalize_sentences = v),
                ("shortcuts", |c, v| c.shortcuts = v),
                ("next_word", |c, v| c.next_word = v),
                ("middle_correction", |c, v| c.middle_correction = v),
                ("nearby_correction", |c, v| c.nearby_correction = v),
                ("grammar_hints", |c, v| c.grammar_hints = v),
            ];
            for (name, setter) in flags {
                if typing.contains_key(name) {
                    match field::<bool>(typing, name) {
                        Some(value) => setter(&mut config.typing, value),
                        None => warnings.push(format!("typing.{name}")),
                    }
                }
            }
            if typing.contains_key("snippets") {
                match field::<Vec<crate::snippets::Snippet>>(typing, "snippets") {
                    Some(list) if crate::snippets::validate_snippets(&list).is_ok() => {
                        config.typing.snippets = crate::snippets::normalize_snippets(&list);
                    }
                    _ => warnings.push("typing.snippets".to_string()),
                }
            }
        }
        if let Some(long_press) = root.get("long_press").and_then(Value::as_object) {
            if long_press.contains_key("enabled") {
                match field::<bool>(long_press, "enabled") {
                    Some(value) => config.long_press.enabled = value,
                    None => warnings.push("long_press.enabled".to_string()),
                }
            }
            if long_press.contains_key("delay_ms") {
                match field::<u32>(long_press, "delay_ms") {
                    Some(value)
                        if (LONG_PRESS_DELAY_MIN_MS..=LONG_PRESS_DELAY_MAX_MS).contains(&value) =>
                    {
                        config.long_press.delay_ms = value;
                    }
                    _ => warnings.push("long_press.delay_ms".to_string()),
                }
            }
            if long_press.contains_key("symbols") {
                match field::<bool>(long_press, "symbols") {
                    Some(value) => config.long_press.symbols = value,
                    None => warnings.push("long_press.symbols".to_string()),
                }
            }
        }
        if let Some(translation) = root.get("translation").and_then(Value::as_object) {
            if translation.contains_key("provider") {
                match field::<Option<String>>(translation, "provider") {
                    Some(value)
                        if value
                            .as_deref()
                            .is_none_or(|id| crate::translate::PROVIDER_IDS.contains(&id)) =>
                    {
                        config.translation.provider = value;
                    }
                    _ => warnings.push("translation.provider".to_string()),
                }
            }
            if translation.contains_key("libretranslate_url") {
                match field::<Option<String>>(translation, "libretranslate_url") {
                    Some(value) if value.as_deref().is_none_or(valid_url) => {
                        config.translation.libretranslate_url = value;
                    }
                    _ => warnings.push("translation.libretranslate_url".to_string()),
                }
            }
            if translation.contains_key("lingva_url") {
                match field::<Option<String>>(translation, "lingva_url") {
                    Some(value) if value.as_deref().is_none_or(valid_url) => {
                        config.translation.lingva_url = value.map(|url| url.trim().to_string());
                    }
                    _ => warnings.push("translation.lingva_url".to_string()),
                }
            }
            if translation.contains_key("mozhi_url") {
                match field::<Option<String>>(translation, "mozhi_url") {
                    Some(value) if value.as_deref().is_none_or(valid_url) => {
                        config.translation.mozhi_url = value.map(|url| url.trim().to_string());
                    }
                    _ => warnings.push("translation.mozhi_url".to_string()),
                }
            }
            if translation.contains_key("source") {
                match field::<String>(translation, "source") {
                    Some(value) if valid_language_field("source", &value) => {
                        config.translation.source = value;
                    }
                    _ => warnings.push("translation.source".to_string()),
                }
            }
            if translation.contains_key("target") {
                match field::<String>(translation, "target") {
                    Some(value) if valid_language_field("target", &value) => {
                        config.translation.target = value;
                    }
                    _ => warnings.push("translation.target".to_string()),
                }
            }
            if translation.contains_key("network_consent") {
                match field::<bool>(translation, "network_consent") {
                    Some(value) => config.translation.network_consent = value,
                    None => warnings.push("translation.network_consent".to_string()),
                }
            }
        }
        if let Some(gifs) = root.get("gifs").and_then(Value::as_object) {
            type GifFlag = (&'static str, fn(&mut GifConfig, bool));
            let flags: [GifFlag; 2] = [
                ("enabled", |c, v| c.enabled = v),
                ("network_consent", |c, v| c.network_consent = v),
            ];
            for (name, setter) in flags {
                if gifs.contains_key(name) {
                    match field::<bool>(gifs, name) {
                        Some(value) => setter(&mut config.gifs, value),
                        None => warnings.push(format!("gifs.{name}")),
                    }
                }
            }
            if gifs.contains_key("provider") {
                match field::<String>(gifs, "provider") {
                    Some(value) if valid_gif_provider(&value) => {
                        config.gifs.provider = value;
                    }
                    _ => warnings.push("gifs.provider".to_string()),
                }
            }
            if gifs.contains_key("api_key") {
                match field::<Option<String>>(gifs, "api_key") {
                    Some(value) if value.as_deref().is_none_or(valid_api_key) => {
                        config.gifs.api_key = value.map(|key| key.trim().to_string());
                    }
                    _ => warnings.push("gifs.api_key".to_string()),
                }
            }
            if gifs.contains_key("endpoint") {
                match field::<Option<String>>(gifs, "endpoint") {
                    Some(value) if value.as_deref().is_none_or(valid_url) => {
                        config.gifs.endpoint = value.map(|url| url.trim().to_string());
                    }
                    _ => warnings.push("gifs.endpoint".to_string()),
                }
            }
        }
        if let Some(voice) = root.get("voice").and_then(Value::as_object) {
            if voice.contains_key("model") {
                match field::<String>(voice, "model") {
                    Some(value) if crate::voice::model(&value).is_some() => {
                        config.voice.model = value;
                    }
                    _ => warnings.push("voice.model".to_string()),
                }
            }
            if voice.contains_key("network_consent") {
                match field::<bool>(voice, "network_consent") {
                    Some(value) => config.voice.network_consent = value,
                    None => warnings.push("voice.network_consent".to_string()),
                }
            }
        }
        if root.contains_key("apps") {
            match field::<Vec<crate::app_rules::AppRule>>(root, "apps") {
                Some(rules) if crate::app_rules::validate_rules(&rules).is_ok() => {
                    config.apps = crate::app_rules::normalize_rules(&rules);
                }
                _ => warnings.push("apps".to_string()),
            }
        }
        config.validate()?;
        Ok((config, warnings))
    }
}
