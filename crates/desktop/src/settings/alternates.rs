use super::*;

/// Apply one validated setting to a config loaded from disk.
pub(crate) fn apply_to_config(config: &mut domain::config::Config, parsed: SettingValue) {
    let kb = &mut config.keyboard;
    match parsed {
        SettingValue::Margin(MarginSetting::Side, v) => kb.side_margin = v,
        SettingValue::Margin(MarginSetting::Bottom, v) => kb.bottom_margin = v,
        SettingValue::Flag(FlagSetting::AlwaysOnTop, v) => kb.always_on_top = v,
        SettingValue::Flag(FlagSetting::AboveTaskbar, v) => kb.above_taskbar = v,
        SettingValue::Flag(FlagSetting::NumberRow, v) => kb.number_row = v,
        SettingValue::Flag(FlagSetting::Suggestions, v) => kb.suggestions = v,
        SettingValue::Flag(FlagSetting::Learning, v) => kb.learning = v,
        SettingValue::Flag(FlagSetting::Autocorrect, v) => kb.autocorrect = v,
        SettingValue::Flag(FlagSetting::DoubleSpace, v) => config.typing.double_space_period = v,
        SettingValue::Flag(FlagSetting::PunctuationSpacing, v) => {
            config.typing.punctuation_spacing = v
        }
        SettingValue::Flag(FlagSetting::Shortcuts, v) => config.typing.shortcuts = v,
        SettingValue::Flag(FlagSetting::NextWord, v) => config.typing.next_word = v,
        SettingValue::Flag(FlagSetting::Capitalize, v) => config.typing.capitalize_sentences = v,
        SettingValue::Flag(FlagSetting::MiddleCorrection, v) => config.typing.middle_correction = v,
        SettingValue::Flag(FlagSetting::NearbyCorrection, v) => config.typing.nearby_correction = v,
        SettingValue::Flag(FlagSetting::GrammarHints, v) => config.typing.grammar_hints = v,
        SettingValue::Flag(FlagSetting::KeySounds, v) => kb.key_sounds = v,
        SettingValue::Flag(FlagSetting::SplitKeyboard, v) => kb.split_keyboard = v,
        SettingValue::Flag(FlagSetting::RtlUi, v) => kb.rtl_ui = v,
        SettingValue::Flag(FlagSetting::Gestures, v) => kb.gestures = v,
        SettingValue::Flag(FlagSetting::SpaceSwipeLanguage, v) => kb.space_swipe_language = v,
        SettingValue::Flag(FlagSetting::ExtraKeys, v) => kb.extra_keys = v,
        SettingValue::Flag(FlagSetting::SwipeTyping, v) => kb.swipe_typing = v,
        SettingValue::Flag(FlagSetting::Haptics, v) => kb.haptics = v,
        SettingValue::Flag(FlagSetting::Gamepad, v) => kb.gamepad = v,
        SettingValue::Flag(FlagSetting::NewlineKey, v) => kb.newline_key = v,
        SettingValue::Flag(FlagSetting::EmojiButton, v) => kb.emoji_button = v,
        SettingValue::Flag(FlagSetting::LanguageBesideSpace, v) => kb.language_beside_space = v,
        SettingValue::Flag(FlagSetting::HideOnPhysicalKey, v) => kb.hide_on_physical_key = v,
        SettingValue::Flag(FlagSetting::LongPressSymbols, v) => config.long_press.symbols = v,
        SettingValue::Flag(FlagSetting::ArabicStyleButton, v) => kb.arabic_style_button = v,
        SettingValue::ArabicStyle(v) => kb.arabic_style = v,
        SettingValue::ToolbarItems(v) => kb.toolbar_items = v,
        SettingValue::Text(TextSetting::Provider, v) => {
            config.translation.provider = (!v.is_empty()).then_some(v)
        }
        SettingValue::Url(v) => config.translation.mozhi_url = (!v.is_empty()).then_some(v),
        SettingValue::LayoutFile(v) => kb.layout_file = (!v.is_empty()).then_some(v),
        SettingValue::Text(TextSetting::HintColor, v) => kb.hint_color = v,
        SettingValue::Text(TextSetting::Theme, v) => kb.theme = v,
        SettingValue::Text(TextSetting::Language, v) => kb.language = v,
        SettingValue::Text(TextSetting::DigitStyle, v) => kb.digit_style = v,
        SettingValue::Text(TextSetting::PositionMode, v) => kb.position_mode = v,
        SettingValue::Text(TextSetting::LetterLayout, v) => kb.letter_layout = v,
        SettingValue::Text(TextSetting::ShowOnInput, v) => kb.show_on_input = v,
        SettingValue::Text(TextSetting::GifProvider, v) => config.gifs.provider = v,
        SettingValue::Flag(FlagSetting::GifEnabled, v) => config.gifs.enabled = v,
        SettingValue::GifKey(v) => config.gifs.api_key = (!v.is_empty()).then_some(v),
        SettingValue::GifEndpoint(v) => config.gifs.endpoint = (!v.is_empty()).then_some(v),
        SettingValue::VoiceModel(v) => config.voice.model = v,
        SettingValue::KeyTextColor(v) => kb.key_text_color = v,
        SettingValue::InputLanguages(v) => kb.input_languages = v,
        SettingValue::Position(x, y) => {
            kb.position_x = x;
            kb.position_y = y;
            kb.position_mode = POSITION_CUSTOM.to_string();
        }
        SettingValue::Number(NumberSetting::PositionX, v) => {
            kb.position_x = v;
            kb.position_mode = POSITION_CUSTOM.to_string();
        }
        SettingValue::Number(NumberSetting::PositionY, v) => {
            kb.position_y = v;
            kb.position_mode = POSITION_CUSTOM.to_string();
        }
        SettingValue::Number(NumberSetting::FontSize, v) => kb.font_size = v,
        SettingValue::Number(NumberSetting::WindowWidth, v) => kb.window_width = v,
        SettingValue::Number(NumberSetting::WindowHeight, v) => kb.window_height = v,
        SettingValue::Number(NumberSetting::KeyWidth, v) => kb.key_width = v,
        SettingValue::Number(NumberSetting::KeyHeight, v) => kb.key_height = v,
        SettingValue::Number(NumberSetting::KeySpacing, v) => kb.key_spacing = v,
        SettingValue::Number(NumberSetting::CornerRadius, v) => kb.corner_radius = v,
        SettingValue::Number(NumberSetting::HintSize, v) => kb.hint_size = v,
        SettingValue::Number(NumberSetting::Opacity, v) => {
            kb.opacity = u8::try_from(v).unwrap_or(100)
        }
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
        st.emit("VKBD alternates error=\"empty key\"");
        return;
    }
    // Re-read the file first so manual edits made while Kibo runs survive.
    let Some(path) = domain::config::config_path() else {
        let err = "no config directory (HOME is not set)";
        eprintln!("vkbd: cannot save alternates: {err}");
        let mut st = state.borrow_mut();
        let message = format!("{}: {err}", st.strings.settings_save_failed);
        st.set_status(&message);
        return;
    };
    let mut fresh = match domain::config::Config::read_from(&path) {
        Ok(fresh) => fresh,
        Err(err) => {
            let err = redact_config_error(&format!("{err:#}"), &path);
            eprintln!("vkbd: cannot save alternates: {err}");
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
            if let Err(message) = domain::alternates::set_list(custom, key, &list) {
                let mut st = state.borrow_mut();
                st.emit(&format!("VKBD alternates error=\"{}\"", escape(&message)));
                st.set_status(&message);
                return;
            }
        } else if key.is_empty() {
            domain::alternates::reset(custom, None);
        } else {
            domain::alternates::reset(custom, Some(key));
        }
    }
    if let Err(err) = fresh.save_to(&path) {
        let err = redact_config_error(&format!("{err:#}"), &path);
        eprintln!("vkbd: cannot save alternates: {err}");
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
        let action = if values.is_some() {
            AlternatesAction::Update
        } else if key.is_empty() {
            AlternatesAction::ResetAll
        } else {
            AlternatesAction::ResetKey
        };
        st.emit(&alternates_changed_log(action));
    }
    rows::rebuild_rows(state);
    crate::settings_ui::refresh_status(state);
}
