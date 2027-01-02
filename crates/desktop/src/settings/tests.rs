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
    use domain::config::{Config, KeyboardConfig};
    let mut cfg = Config {
        keyboard: KeyboardConfig::default(),
        ..Config::default()
    };
    for value in [
        SettingValue::Text(TextSetting::DigitStyle, "arabic".into()),
        SettingValue::Flag(FlagSetting::NewlineKey, true),
        SettingValue::Flag(FlagSetting::EmojiButton, false),
        SettingValue::Number(NumberSetting::WindowWidth, 700),
        SettingValue::Number(NumberSetting::WindowHeight, 360),
        SettingValue::Number(NumberSetting::KeyWidth, 125),
        SettingValue::Number(NumberSetting::KeyHeight, 34),
        SettingValue::Number(NumberSetting::FontSize, 24),
        SettingValue::Flag(FlagSetting::LanguageBesideSpace, true),
        SettingValue::KeyTextColor(Some("#aabbcc".into())),
        SettingValue::InputLanguages(vec!["ara".into(), "us".into()]),
        SettingValue::Position(25, 80),
        SettingValue::Number(NumberSetting::PositionX, 40),
        SettingValue::KeyTextColor(None),
        SettingValue::Text(TextSetting::Provider, "google".into()),
        SettingValue::Url("https://mozhi.example".into()),
    ] {
        apply_to_config(&mut cfg, value);
    }
    assert_eq!(cfg.keyboard.digit_style, "arabic");
    assert!(cfg.keyboard.newline_key);
    assert!(cfg.keyboard.language_beside_space);
    assert!(!cfg.keyboard.emoji_button);
    assert_eq!(cfg.keyboard.window_width, 700);
    assert_eq!(cfg.keyboard.window_height, 360);
    assert_eq!(cfg.keyboard.key_width, 125);
    assert_eq!(cfg.keyboard.key_height, 34);
    assert_eq!(cfg.keyboard.font_size, 24);
    assert_eq!(cfg.keyboard.key_text_color, None);
    assert_eq!(cfg.keyboard.input_languages, vec!["ara", "us"]);
    assert_eq!(cfg.keyboard.position_mode, "custom");
    assert_eq!(cfg.keyboard.position_x, 40);
    assert_eq!(cfg.keyboard.position_y, 80);
    assert_eq!(cfg.translation.provider.as_deref(), Some("google"));
    assert_eq!(
        cfg.translation.mozhi_url.as_deref(),
        Some("https://mozhi.example")
    );
    apply_to_config(
        &mut cfg,
        SettingValue::Text(TextSetting::Provider, String::new()),
    );
    assert_eq!(cfg.translation.provider, None);
    apply_to_config(&mut cfg, SettingValue::Url(String::new()));
    assert_eq!(cfg.translation.mozhi_url, None);
}

#[test]
fn every_setting_key_parses_and_changes_config() {
    use domain::config::Config;
    let entries = [
        ("side_margin", "40"),
        ("bottom_margin", "40"),
        ("always_on_top", "off"),
        ("number_row", "off"),
        ("suggestions", "off"),
        ("learning", "off"),
        ("autocorrect", "on"),
        ("double_space", "off"),
        ("punctuation_spacing", "off"),
        ("shortcuts", "off"),
        ("next_word", "on"),
        ("capitalize", "on"),
        ("middle_correction", "off"),
        ("nearby_correction", "off"),
        ("grammar_hints", "off"),
        ("key_sounds", "on"),
        ("split_keyboard", "on"),
        ("rtl_ui", "off"),
        ("gestures", "off"),
        ("space_swipe_language", "on"),
        ("swipe_typing", "off"),
        ("haptics", "on"),
        ("gamepad", "on"),
        ("provider", "google"),
        ("mozhi_url", "https://mozhi.example"),
        ("extra_keys", "on"),
        ("hint_size", "12"),
        ("hint_color", "#112233"),
        ("layout_file", "/tmp/layout.json"),
        ("key_spacing", "8"),
        ("corner_radius", "12"),
        ("theme", "light"),
        ("language", "ar"),
        ("font_size", "20"),
        ("window_width", "700"),
        ("window_height", "360"),
        ("key_width", "120"),
        ("key_height", "50"),
        ("emoji_button", "off"),
        ("arabic_style_button", "off"),
        ("opacity", "90"),
        ("long_press", "off"),
        ("long_press_delay", "600"),
        ("digit_style", "arabic"),
        ("newline_key", "on"),
        ("language_beside_space", "on"),
        ("key_text_color", "#aabbcc"),
        ("input_languages", "ara,us"),
        ("position_mode", "center"),
        ("position", "25,60"),
        ("position_x", "40"),
        ("position_y", "60"),
        ("gif_endpoint", "http://127.0.0.1:8765"),
    ];
    assert_eq!(entries.len(), 53);
    for (key, value) in entries {
        let expected_position = matches!(
            key,
            "position_mode"
                | "position"
                | "position_x"
                | "position_y"
                | "bottom_margin"
                | "side_margin"
                | "window_width"
                | "window_height"
        );
        match parse_setting(key, value) {
            Ok(parsed) => {
                assert_eq!(
                    parsed.affects_position(),
                    expected_position,
                    "position effect mismatch: {key}"
                );
                assert_eq!(
                    parsed.is_always_on_top(),
                    key == "always_on_top",
                    "always-on-top effect mismatch: {key}"
                );
                let mut config = Config::default();
                apply_to_config(&mut config, parsed);
                assert_ne!(config, Config::default(), "setting changed nothing: {key}");
            }
            Err(err) => panic!("setting {key} did not parse: {err}"),
        }
    }
}

#[test]
fn toolbar_items_accept_the_private_toggle_and_space_swipe_roundtrips() {
    let parsed = parse_setting("toolbar_items", "keypad, private ,settings").expect("toolbar");
    let mut config = domain::config::Config::default();
    apply_to_config(&mut config, parsed);
    assert_eq!(config.keyboard.toolbar_items, "keypad,private,settings");
    assert!(parse_setting("toolbar_items", "keypad,private,bogus").is_err());
    let parsed = parse_setting("space_swipe_language", "on").expect("space swipe");
    apply_to_config(&mut config, parsed);
    assert!(config.keyboard.space_swipe_language);
    assert!(parse_setting("space_swipe_language", "sometimes").is_err());
    assert!(matches!(
        parse_setting("space_swipe_language", "off"),
        Ok(SettingValue::Flag(FlagSetting::SpaceSwipeLanguage, false))
    ));
    assert_eq!(domain::gif::provider_label("gifsso"), "gifs.so");
    for id in domain::gif::GIF_PROVIDERS {
        assert!(!domain::gif::provider_label(id).is_empty(), "{id}");
    }
}

#[test]
fn provider_setting_accepts_builtin_ids_and_none() {
    for id in domain::translate::PROVIDER_IDS {
        assert_eq!(parse_provider(id), Some((*id).to_string()));
        assert_eq!(parse_provider(&id.to_uppercase()), Some((*id).to_string()));
    }
    assert_eq!(parse_provider("none"), Some(String::new()));
    assert_eq!(parse_provider("off"), Some(String::new()));
    assert_eq!(parse_provider(""), Some(String::new()));
    assert_eq!(parse_provider("notaprovider"), None);
}

#[test]
fn setting_log_visibility_redacts_paths_and_urls() {
    assert!(matches!(
        parse_setting("layout_file", "/home/user/layout.json"),
        Ok(ref value) if !value.log_is_public()
    ));
    assert!(matches!(
        parse_setting("mozhi_url", "https://example.test/private"),
        Ok(ref value) if !value.log_is_public()
    ));
}

#[test]
fn setting_log_visibility_allows_public_values_and_rejects_unknown() {
    assert!(matches!(
        parse_setting("learning", "on"),
        Ok(ref value) if value.log_is_public()
    ));
    assert!(matches!(
        parse_setting("provider", "google"),
        Ok(ref value) if value.log_is_public()
    ));
    assert!(matches!(
        parse_setting("future_secret", "x"),
        Err("unknown setting")
    ));
}

#[test]
fn gif_endpoint_accepts_https_localhost_http_and_empty() {
    for value in [
        "https://gifs.example",
        "http://127.0.0.1:8765",
        "http://localhost:9000",
    ] {
        assert!(matches!(
            parse_setting("gif_endpoint", value),
            Ok(SettingValue::GifEndpoint(ref url)) if url == value
        ));
    }
    assert!(matches!(
        parse_setting("gif_endpoint", "  "),
        Ok(SettingValue::GifEndpoint(ref url)) if url.is_empty()
    ));
    for value in [
        "http://gifs.example",
        "ftp://x",
        "https://a b",
        "https://user@x",
    ] {
        assert_eq!(
            parse_setting("gif_endpoint", value).err(),
            Some("invalid gif_endpoint")
        );
    }
    assert!(matches!(
        parse_setting("gif_endpoint", "http://127.0.0.1:8765"),
        Ok(ref value) if !value.log_is_public()
    ));
}
