use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarginSetting {
    Side,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FlagSetting {
    AlwaysOnTop,
    AboveTaskbar,
    NumberRow,
    Suggestions,
    Learning,
    Autocorrect,
    DoubleSpace,
    PunctuationSpacing,
    Shortcuts,
    NextWord,
    Capitalize,
    MiddleCorrection,
    NearbyCorrection,
    GrammarHints,
    KeySounds,
    SplitKeyboard,
    RtlUi,
    Gestures,
    SpaceSwipeLanguage,
    ExtraKeys,
    SwipeTyping,
    Haptics,
    Gamepad,
    NewlineKey,
    EmojiButton,
    LanguageBesideSpace,
    GifEnabled,
    HideOnPhysicalKey,
    LongPressSymbols,
    ArabicStyleButton,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextSetting {
    Provider,
    HintColor,
    Theme,
    Language,
    DigitStyle,
    PositionMode,
    LetterLayout,
    ShowOnInput,
    GifProvider,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NumberSetting {
    HintSize,
    KeySpacing,
    CornerRadius,
    WindowWidth,
    WindowHeight,
    FontSize,
    KeyWidth,
    KeyHeight,
    Opacity,
    PositionX,
    PositionY,
}

pub(crate) enum SettingValue {
    Margin(MarginSetting, i32),
    Flag(FlagSetting, bool),
    Text(TextSetting, String),
    /// Server URL values (private in logs).
    Url(String),
    Number(NumberSetting, u32),
    LongPressEnabled(bool),
    LongPressDelay(u32),
    LayoutFile(String),
    KeyTextColor(Option<String>),
    InputLanguages(Vec<String>),
    Position(u32, u32),
    /// GIF provider API key; an empty string clears it.
    GifKey(String),
    /// Custom GIF provider endpoint URL; an empty string clears it.
    GifEndpoint(String),
    /// Primary offline voice model id (`tiny`, `base` or `small`).
    VoiceModel(String),
    /// Arabic writing style id from `domain::arabic_styles::STYLES`.
    ArabicStyle(String),
    /// Ordered comma-separated toolbar button ids.
    ToolbarItems(String),
}

impl SettingValue {
    /// True when the value is safe for normal runtime logs; layout paths,
    /// server URLs and API keys stay private.
    pub(crate) fn log_is_public(&self) -> bool {
        !matches!(
            self,
            Self::LayoutFile(_) | Self::Url(_) | Self::GifKey(_) | Self::GifEndpoint(_)
        )
    }

    /// True when the value can change the window's size, margins or screen
    /// position and needs a reposition or relayout pass.
    pub(crate) fn affects_position(&self) -> bool {
        matches!(
            self,
            Self::Margin(..)
                | Self::Position(..)
                | Self::Flag(FlagSetting::AboveTaskbar, _)
                | Self::Text(TextSetting::PositionMode, _)
                | Self::Number(
                    NumberSetting::PositionX
                        | NumberSetting::PositionY
                        | NumberSetting::WindowWidth
                        | NumberSetting::WindowHeight,
                    _,
                )
        )
    }

    /// True for the always-on-top flag, which also updates compositor hints.
    pub(crate) fn is_always_on_top(&self) -> bool {
        matches!(self, Self::Flag(FlagSetting::AlwaysOnTop, _))
    }
}

pub(crate) fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "on" | "true" | "1" | "yes" => Some(true),
        "off" | "false" | "0" | "no" => Some(false),
        _ => None,
    }
}

pub(crate) fn parse_i32(value: &str) -> Option<i32> {
    value.parse::<i32>().ok()
}

pub(crate) fn parse_u32(value: &str, min: u32, max: u32) -> Option<u32> {
    value
        .parse::<u32>()
        .ok()
        .filter(|v| (min..=max).contains(v))
}

pub(crate) fn parse_u8(value: &str, min: u8, max: u8) -> Option<u8> {
    value.parse::<u8>().ok().filter(|v| (min..=max).contains(v))
}

/// Normalize a `#rrggbb` hint color (trimmed and lowercase).
pub(crate) fn parse_hint_color(value: &str) -> Option<String> {
    let color = value.trim().to_ascii_lowercase();
    domain::config::valid_hex_color(&color).then_some(color)
}

/// Normalize the key text color: empty or `default`/`theme` clears the
/// override, otherwise a `#rrggbb` value (trimmed, lowercase).
pub(crate) fn parse_key_text_color(value: &str) -> Option<Option<String>> {
    let color = value.trim().to_ascii_lowercase();
    if color.is_empty() || color == "default" || color == "theme" {
        return Some(None);
    }
    domain::config::valid_hex_color(&color).then_some(Some(color))
}

/// Parse a comma/space separated input-language list (`none`/`system`/empty
/// clears it). Every code must be in `INPUT_LAYOUTS`; duplicates are dropped
/// and the order is kept as entered.
pub(crate) fn parse_input_languages(value: &str) -> Option<Vec<String>> {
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
pub(crate) fn parse_position(value: &str) -> Option<(u32, u32)> {
    let (x, y) = value.trim().split_once(',')?;
    let x = parse_u32(x.trim(), 0, 100)?;
    let y = parse_u32(y.trim(), 0, 100)?;
    Some((x, y))
}

/// Parse a provider id (`none`/`off`/`null`/empty clears it).
pub(crate) fn parse_provider(value: &str) -> Option<String> {
    let raw = value.trim().to_ascii_lowercase();
    if raw.is_empty() || matches!(raw.as_str(), "none" | "off" | "null") {
        return Some(String::new());
    }
    domain::translate::PROVIDER_IDS
        .contains(&raw.as_str())
        .then_some(raw)
}

/// Normalize an optional server URL: empty clears it, otherwise it must be
/// an http(s) URL without spaces (same rule as `config.json`).
pub(crate) fn parse_optional_url(value: &str) -> Option<String> {
    let url = value.trim();
    if url.is_empty() {
        return Some(String::new());
    }
    let scheme_ok = url.starts_with("https://") || url.starts_with("http://");
    (scheme_ok && url.len() <= 300 && !url.chars().any(char::is_whitespace))
        .then(|| url.to_string())
}

pub(crate) fn fail(state: &Rc<RefCell<KeyboardApp>>, key: &str, message: &str) {
    let mut st = state.borrow_mut();
    st.set_status(message);
    st.emit(&format!(
        "VKBD settings error key=\"{}\" error=\"{}\"",
        escape(key),
        escape(message)
    ));
}

/// Parse and validate one setting key/value pair without touching app state.
pub(crate) fn parse_setting(key: &str, value: &str) -> Result<SettingValue, &'static str> {
    match key {
        "side_margin" => parse_i32(value)
            .filter(|v| *v >= 0)
            .map(|v| SettingValue::Margin(MarginSetting::Side, v))
            .ok_or("invalid side_margin"),
        "bottom_margin" => parse_i32(value)
            .filter(|v| *v >= 0)
            .map(|v| SettingValue::Margin(MarginSetting::Bottom, v))
            .ok_or("invalid bottom_margin"),
        "always_on_top" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::AlwaysOnTop, v))
            .ok_or("invalid always_on_top"),
        "above_taskbar" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::AboveTaskbar, v))
            .ok_or("invalid above_taskbar"),
        "number_row" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::NumberRow, v))
            .ok_or("invalid number_row"),
        "suggestions" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::Suggestions, v))
            .ok_or("invalid suggestions"),
        "learning" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::Learning, v))
            .ok_or("invalid learning"),
        "autocorrect" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::Autocorrect, v))
            .ok_or("invalid autocorrect"),
        "double_space" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::DoubleSpace, v))
            .ok_or("invalid double_space"),
        "punctuation_spacing" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::PunctuationSpacing, v))
            .ok_or("invalid punctuation_spacing"),
        "shortcuts" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::Shortcuts, v))
            .ok_or("invalid shortcuts"),
        "next_word" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::NextWord, v))
            .ok_or("invalid next_word"),
        "capitalize" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::Capitalize, v))
            .ok_or("invalid capitalize"),
        "middle_correction" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::MiddleCorrection, v))
            .ok_or("invalid middle_correction"),
        "nearby_correction" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::NearbyCorrection, v))
            .ok_or("invalid nearby_correction"),
        "grammar_hints" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::GrammarHints, v))
            .ok_or("invalid grammar_hints"),
        "key_sounds" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::KeySounds, v))
            .ok_or("invalid key_sounds"),
        "split_keyboard" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::SplitKeyboard, v))
            .ok_or("invalid split_keyboard"),
        "rtl_ui" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::RtlUi, v))
            .ok_or("invalid rtl_ui"),
        "gestures" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::Gestures, v))
            .ok_or("invalid gestures"),
        "space_swipe_language" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::SpaceSwipeLanguage, v))
            .ok_or("invalid space_swipe_language"),
        "swipe_typing" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::SwipeTyping, v))
            .ok_or("invalid swipe_typing"),
        "haptics" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::Haptics, v))
            .ok_or("invalid haptics"),
        "gamepad" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::Gamepad, v))
            .ok_or("invalid gamepad"),
        "provider" => parse_provider(value)
            .map(|v| SettingValue::Text(TextSetting::Provider, v))
            .ok_or("invalid provider"),
        "mozhi_url" => parse_optional_url(value)
            .map(SettingValue::Url)
            .ok_or("invalid mozhi_url"),
        "extra_keys" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::ExtraKeys, v))
            .ok_or("invalid extra_keys"),
        "hint_size" => parse_u32(value, HINT_SIZE_MIN, HINT_SIZE_MAX)
            .map(|v| SettingValue::Number(NumberSetting::HintSize, v))
            .ok_or("invalid hint_size"),
        "hint_color" => parse_hint_color(value)
            .map(|v| SettingValue::Text(TextSetting::HintColor, v))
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
            .map(|v| SettingValue::Number(NumberSetting::KeySpacing, v))
            .ok_or("invalid key_spacing"),
        "corner_radius" => parse_u32(value, 0, CORNER_RADIUS_MAX)
            .map(|v| SettingValue::Number(NumberSetting::CornerRadius, v))
            .ok_or("invalid corner_radius"),
        "theme" => match value {
            "dark" | "light" | "system" => {
                Ok(SettingValue::Text(TextSetting::Theme, value.to_string()))
            }
            _ => Err("invalid theme"),
        },
        "language" => {
            if Lang::valid_setting(value) {
                Ok(SettingValue::Text(TextSetting::Language, value.to_string()))
            } else {
                Err("invalid language")
            }
        }
        "font_size" => parse_u32(value, FONT_SIZE_MIN, FONT_SIZE_MAX)
            .map(|v| SettingValue::Number(NumberSetting::FontSize, v))
            .ok_or("invalid font_size"),
        "window_width" => parse_u32(value, WINDOW_WIDTH_MIN, WINDOW_WIDTH_MAX)
            .map(|v| SettingValue::Number(NumberSetting::WindowWidth, v))
            .ok_or("invalid window_width"),
        "window_height" => parse_u32(value, WINDOW_HEIGHT_MIN, WINDOW_HEIGHT_MAX)
            .map(|v| SettingValue::Number(NumberSetting::WindowHeight, v))
            .ok_or("invalid window_height"),
        "key_width" => parse_u32(value, KEY_WIDTH_MIN, KEY_WIDTH_MAX)
            .map(|v| SettingValue::Number(NumberSetting::KeyWidth, v))
            .ok_or("invalid key_width"),
        "key_height" => parse_u32(value, KEY_HEIGHT_MIN, KEY_HEIGHT_MAX)
            .map(|v| SettingValue::Number(NumberSetting::KeyHeight, v))
            .ok_or("invalid key_height"),
        "opacity" => parse_u8(value, OPACITY_MIN, 100)
            .map(|v| SettingValue::Number(NumberSetting::Opacity, u32::from(v)))
            .ok_or("invalid opacity"),
        "long_press" => parse_bool(value)
            .map(SettingValue::LongPressEnabled)
            .ok_or("invalid long_press"),
        "long_press_delay" => parse_u32(value, LONG_PRESS_DELAY_MIN_MS, LONG_PRESS_DELAY_MAX_MS)
            .map(SettingValue::LongPressDelay)
            .ok_or("invalid long_press_delay"),
        "long_press_symbols" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::LongPressSymbols, v))
            .ok_or("invalid long_press_symbols"),
        "hide_on_physical_key" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::HideOnPhysicalKey, v))
            .ok_or("invalid hide_on_physical_key"),
        "arabic_style" => {
            let style = value.trim().to_ascii_lowercase();
            domain::arabic_styles::STYLES
                .contains(&style.as_str())
                .then_some(SettingValue::ArabicStyle(style))
                .ok_or("invalid arabic_style")
        }
        "toolbar_items" => {
            let raw = value.trim().to_ascii_lowercase();
            let mut out: Vec<&str> = Vec::new();
            for part in raw.split(',') {
                let id = part.trim();
                if id.is_empty() {
                    continue;
                }
                if !domain::config::TOOLBAR_IDS.contains(&id) {
                    return Err("invalid toolbar_items");
                }
                if !out.contains(&id) {
                    out.push(id);
                }
            }
            if out.is_empty() {
                Err("invalid toolbar_items")
            } else {
                Ok(SettingValue::ToolbarItems(out.join(",")))
            }
        }
        "digit_style" => match value {
            DIGIT_STYLE_LATIN | DIGIT_STYLE_ARABIC => Ok(SettingValue::Text(
                TextSetting::DigitStyle,
                value.to_string(),
            )),
            _ => Err("invalid digit_style"),
        },
        "newline_key" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::NewlineKey, v))
            .ok_or("invalid newline_key"),
        "emoji_button" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::EmojiButton, v))
            .ok_or("invalid emoji_button"),
        "arabic_style_button" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::ArabicStyleButton, v))
            .ok_or("invalid arabic_style_button"),
        "language_beside_space" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::LanguageBesideSpace, v))
            .ok_or("invalid language_beside_space"),
        "key_text_color" => parse_key_text_color(value)
            .map(SettingValue::KeyTextColor)
            .ok_or("invalid key_text_color"),
        "input_languages" => parse_input_languages(value)
            .map(SettingValue::InputLanguages)
            .ok_or("invalid input_languages"),
        "position_mode" => match value {
            POSITION_FREE | POSITION_CENTER | POSITION_CUSTOM => Ok(SettingValue::Text(
                TextSetting::PositionMode,
                value.to_string(),
            )),
            _ => Err("invalid position_mode"),
        },
        "position" => parse_position(value)
            .map(|(x, y)| SettingValue::Position(x, y))
            .ok_or("invalid position"),
        "position_x" => parse_u32(value, 0, 100)
            .map(|v| SettingValue::Number(NumberSetting::PositionX, v))
            .ok_or("invalid position_x"),
        "position_y" => parse_u32(value, 0, 100)
            .map(|v| SettingValue::Number(NumberSetting::PositionY, v))
            .ok_or("invalid position_y"),
        "letter_layout" => {
            let layout = value.trim();
            domain::config::LETTER_LAYOUTS
                .contains(&layout)
                .then(|| SettingValue::Text(TextSetting::LetterLayout, layout.to_string()))
                .ok_or("invalid letter_layout")
        }
        "show_on_input" => {
            let mode = value.trim();
            domain::config::SHOW_ON_INPUT_MODES
                .contains(&mode)
                .then(|| SettingValue::Text(TextSetting::ShowOnInput, mode.to_string()))
                .ok_or("invalid show_on_input")
        }
        "gif_provider" => {
            let provider = value.trim().to_ascii_lowercase();
            domain::config::GIF_PROVIDERS
                .contains(&provider.as_str())
                .then_some(SettingValue::Text(TextSetting::GifProvider, provider))
                .ok_or("invalid gif_provider")
        }
        "gif_enabled" => parse_bool(value)
            .map(|v| SettingValue::Flag(FlagSetting::GifEnabled, v))
            .ok_or("invalid gif_enabled"),
        "gif_key" => {
            let key = value.trim();
            let ok =
                key.is_empty() || (key.len() <= 128 && key.chars().all(|c| c.is_ascii_graphic()));
            ok.then(|| SettingValue::GifKey(key.to_string()))
                .ok_or("invalid gif_key")
        }
        "gif_endpoint" => {
            let endpoint = value.trim();
            if endpoint.is_empty() {
                return Ok(SettingValue::GifEndpoint(String::new()));
            }
            domain::gif::validate_endpoint(endpoint)
                .map(|()| SettingValue::GifEndpoint(endpoint.to_string()))
                .map_err(|_| "invalid gif_endpoint")
        }
        "voice_model" => {
            let id = value.trim().to_ascii_lowercase();
            domain::voice::model(&id)
                .map(|entry| SettingValue::VoiceModel(entry.id.to_string()))
                .ok_or("invalid voice_model")
        }
        _ => Err("unknown setting"),
    }
}
