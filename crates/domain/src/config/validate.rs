//! Configuration path, value validation and normalization helpers.

use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::*;

/// `$XDG_CONFIG_HOME/kibo/config.json`, falling back to `$HOME/.config`.
pub fn config_path() -> Option<PathBuf> {
    Some(
        crate::paths::config_home()?
            .join("kibo")
            .join("config.json"),
    )
}

pub(crate) fn field<T: DeserializeOwned>(object: &Map<String, Value>, key: &str) -> Option<T> {
    object
        .get(key)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
}

pub(crate) fn valid_layout_override(name: Option<&str>) -> bool {
    match name {
        None => true,
        Some(name) => {
            !name.is_empty()
                && name.len() <= 16
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        }
    }
}

pub(crate) fn valid_language_field(field_name: &str, value: &str) -> bool {
    if field_name == "source" && value == "auto" {
        true
    } else {
        crate::translate::language(value).is_some()
    }
}

pub(crate) fn valid_theme(theme: &str) -> bool {
    matches!(theme, "dark" | "light" | "system")
}

pub(crate) fn valid_digit_style(style: &str) -> bool {
    matches!(style, DIGIT_STYLE_LATIN | DIGIT_STYLE_ARABIC)
}

pub(crate) fn valid_position_mode(mode: &str) -> bool {
    matches!(mode, POSITION_FREE | POSITION_CENTER | POSITION_CUSTOM)
}

pub(crate) fn valid_letter_layout(layout: &str) -> bool {
    LETTER_LAYOUTS.contains(&layout)
}

pub(crate) fn valid_show_on_input(mode: &str) -> bool {
    SHOW_ON_INPUT_MODES.contains(&mode)
}

pub(crate) fn valid_gif_provider(provider: &str) -> bool {
    GIF_PROVIDERS.contains(&provider)
}

pub(crate) fn valid_arabic_style(style: &str) -> bool {
    crate::arabic_styles::STYLES.contains(&style)
}

/// True when `items` is a non-empty comma-separated list of known toolbar
/// button ids without duplicates.
pub(crate) fn valid_toolbar_items(items: &str) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    for part in items.split(',') {
        let id = part.trim();
        if id.is_empty() {
            continue;
        }
        if !TOOLBAR_IDS.contains(&id) || seen.contains(&id) {
            return false;
        }
        seen.push(id);
    }
    !seen.is_empty()
}

pub(crate) fn valid_input_languages(list: &[String]) -> bool {
    list.len() <= INPUT_LAYOUTS.len()
        && list
            .iter()
            .all(|code| INPUT_LAYOUTS.contains(&code.as_str()))
}

pub(crate) fn normalize_input_languages(list: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for code in list {
        if !out.contains(code) {
            out.push(code.clone());
        }
    }
    out
}

/// Value of `keyboard.language` that follows the system locale.
pub const LANGUAGE_SYSTEM: &str = "system";
/// Codes accepted in `keyboard.language` besides `system`. Adding a language
/// to the app extends this list, the config parser and the settings list.
pub const UI_LANGUAGES: [&str; 75] = [
    "ar", "en", "fr", "es", "de", "it", "pt", "ru", "tr", "fa", "ur", "zh", "zh-tw", "ja", "ko",
    "hi", "bn", "id", "ms", "vi", "th", "nl", "pl", "uk", "ro", "el", "he", "sv", "da", "no", "fi",
    "cs", "sk", "hu", "bg", "sr", "hr", "sl", "sq", "mk", "bs", "is", "et", "lv", "lt", "af", "sw",
    "am", "ha", "so", "fil", "ta", "te", "mr", "gu", "kn", "ml", "pa", "ne", "si", "km", "lo",
    "my", "ka", "hy", "az", "kk", "uz", "mn", "ps", "ky", "tg", "ca", "ckb", "sd",
];

pub(crate) fn valid_ui_language(value: &str) -> bool {
    value == LANGUAGE_SYSTEM || UI_LANGUAGES.contains(&value)
}

/// A `#rrggbb` color string (six hexadecimal digits after the `#`).
pub fn valid_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

pub(crate) fn valid_url(url: &str) -> bool {
    let trimmed = url.trim();
    let scheme_ok = trimmed.starts_with("https://") || trimmed.starts_with("http://");
    scheme_ok && trimmed.len() <= 300 && !trimmed.chars().any(char::is_whitespace)
}

/// A custom layout file path: non-empty, at most 256 characters, no control chars.
pub(crate) fn valid_layout_file(path: &str) -> bool {
    let trimmed = path.trim();
    !trimmed.is_empty() && trimmed.chars().count() <= 256 && !trimmed.chars().any(char::is_control)
}

/// An API key: printable ASCII, 1 to 128 characters, no whitespace.
pub(crate) fn valid_api_key(key: &str) -> bool {
    let trimmed = key.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 128
        && trimmed
            .chars()
            .all(|ch| ch.is_ascii_graphic() && !ch.is_whitespace())
}
