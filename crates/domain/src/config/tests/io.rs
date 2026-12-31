use super::*;

#[test]
fn save_to_updates_known_sections_and_keeps_unknown_fields() {
    let path = temp_config_path("keep");
    std::fs::write(
        &path,
        r#"{"keyboard":{"side_margin":10},"translation":{"target":"fr"},"future":{"x":1}}"#,
    )
    .expect("seed config");
    let mut config = Config::default();
    config.translation.source = "en".into();
    config.translation.target = "de".into();
    config.translation.network_consent = true;
    config.save_to(&path).expect("save");
    let raw: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
    assert_eq!(raw["future"]["x"], 1);
    assert_eq!(raw["keyboard"]["side_margin"], 24);
    assert_eq!(raw["translation"]["provider"], "mymemory");
    assert_eq!(raw["translation"]["source"], "en");
    assert_eq!(raw["translation"]["target"], "de");
    assert_eq!(raw["translation"]["network_consent"], true);
    let loaded = Config::from_json(&std::fs::read_to_string(&path).expect("read")).expect("reload");
    assert_eq!(loaded.translation.target, "de");
    assert!(!path.with_extension("json.tmp").exists());
    let _ = std::fs::remove_dir_all(path.parent().expect("dir"));
}

#[test]
fn save_to_creates_missing_file_and_never_overwrites_corrupt_one() {
    let path = temp_config_path("fresh");
    let config = Config::default();
    config.save_to(&path).expect("create");
    let loaded = Config::from_json(&std::fs::read_to_string(&path).expect("read")).expect("reload");
    assert_eq!(loaded, config);
    let _ = std::fs::remove_dir_all(path.parent().expect("dir"));

    let path = temp_config_path("corrupt");
    std::fs::write(&path, "{not json").expect("seed corrupt");
    let mut changed = Config::default();
    changed.translation.target = "fr".into();
    assert!(changed.save_to(&path).is_err());
    assert_eq!(std::fs::read_to_string(&path).expect("read"), "{not json");
    assert!(!path.with_extension("json.tmp").exists());
    let _ = std::fs::remove_dir_all(path.parent().expect("dir"));
}

#[test]
fn read_from_keeps_manual_edits_for_the_next_save() {
    let path = temp_config_path("manual");
    std::fs::write(&path, r#"{"keyboard":{"theme":"light","font_size":22}}"#)
        .expect("seed manual edit");
    // The running app re-reads the file, changes one value and saves.
    let mut fresh = Config::read_from(&path).expect("read manual edit");
    assert_eq!(fresh.keyboard.theme, "light");
    assert_eq!(fresh.keyboard.font_size, 22);
    fresh.keyboard.opacity = 80;
    fresh.save_to(&path).expect("save merged config");
    let saved = Config::read_from(&path).expect("reload");
    assert_eq!(saved.keyboard.theme, "light");
    assert_eq!(saved.keyboard.font_size, 22);
    assert_eq!(saved.keyboard.opacity, 80);
    // A missing file reads as defaults; invalid JSON is an error.
    let missing = temp_config_path("manual-missing");
    assert_eq!(
        Config::read_from(&missing).expect("defaults"),
        Config::default()
    );
    std::fs::write(&path, "{not json").expect("seed corrupt");
    assert!(Config::read_from(&path).is_err());
    assert_eq!(
        Config::from_json(r#"{"keyboard":{"key_height":20}}"#)
            .expect("lenient")
            .keyboard
            .key_height,
        20
    );
    assert_eq!(
        Config::from_json(r#"{"keyboard":{"key_height":1,"window_width":99999,"window_height":1,"key_width":1,"emoji_button":"maybe"}}"#)
            .expect("lenient clamping")
            .keyboard,
        KeyboardConfig::default()
    );
    let _ = std::fs::remove_dir_all(path.parent().expect("dir"));
    let _ = std::fs::remove_dir_all(missing.parent().expect("dir"));
}

#[test]
fn phase1_settings_defaults_and_lenient_values() {
    let config = Config::default();
    assert!(config.keyboard.number_row);
    assert_eq!(config.keyboard.theme, "system");
    assert_eq!(config.keyboard.language, "system");
    assert_eq!(config.keyboard.font_size, 22);
    assert_eq!(config.keyboard.key_height, 34);
    assert_eq!(config.keyboard.window_width, 461);
    assert_eq!(config.keyboard.window_height, 350);
    assert_eq!(config.keyboard.key_width, 100);
    assert!(config.keyboard.emoji_button);
    assert_eq!(config.keyboard.opacity, 100);
    assert!(config.long_press.enabled);
    assert_eq!(config.long_press.delay_ms, 400);

    let ok = Config::from_json(
        r#"{"keyboard":{"number_row":true,"theme":"light","font_size":22,"opacity":80,"side_margin":12,"bottom_margin":8,"always_on_top":false},"long_press":{"enabled":false,"delay_ms":150}}"#,
    )
    .expect("valid phase 1 settings");
    assert!(ok.keyboard.number_row);
    assert_eq!(ok.keyboard.theme, "light");
    assert_eq!(ok.keyboard.font_size, 22);
    assert_eq!(ok.keyboard.opacity, 80);
    assert_eq!(ok.keyboard.side_margin, 12);
    assert_eq!(ok.keyboard.bottom_margin, 8);
    assert!(!ok.keyboard.always_on_top);
    assert!(!ok.long_press.enabled);
    assert_eq!(ok.long_press.delay_ms, 150);
    let json = ok.to_json().expect("encode");
    assert_eq!(Config::from_json(&json).expect("decode"), ok);

    let (fallback, warnings) = Config::from_json_report(
        r#"{"keyboard":{"number_row":"yes","theme":"neon","font_size":99,"opacity":5},"long_press":{"enabled":1,"delay_ms":99}}"#,
    )
    .expect("lenient parse");
    assert_eq!(fallback, Config::default());
    assert_eq!(
        warnings,
        vec![
            "keyboard.number_row",
            "keyboard.theme",
            "keyboard.font_size",
            "keyboard.opacity",
            "long_press.enabled",
            "long_press.delay_ms",
        ]
    );
    let (_, section) = Config::from_json_report(r#"{"long_press":true}"#).expect("bad section");
    assert_eq!(section, vec!["long_press".to_string()]);
}

#[test]
fn alternates_are_parsed_leniently_and_digits_are_converted() {
    let config = Config::from_json(r#"{"keyboard":{"alternates":{"q":["١","@"],"x":[]}}}"#)
        .expect("valid alternates");
    assert_eq!(config.keyboard.alternates["q"], vec!["1", "@"]);
    assert!(config.keyboard.alternates["x"].is_empty());
    let (fallback, warnings) =
        Config::from_json_report(r#"{"keyboard":{"alternates":{"":["a"]}}}"#)
            .expect("bad alternates fall back");
    assert!(fallback.keyboard.alternates.is_empty());
    assert_eq!(warnings, vec!["keyboard.alternates".to_string()]);
    let (bad_type, warnings) = Config::from_json_report(r#"{"keyboard":{"alternates":["q"]}}"#)
        .expect("wrong type falls back");
    assert!(bad_type.keyboard.alternates.is_empty());
    assert_eq!(warnings, vec!["keyboard.alternates".to_string()]);
}

#[test]
fn invalid_values_fall_back_and_bad_roots_are_rejected() {
    let negative = Config::from_json(r#"{"keyboard":{"side_margin":-5}}"#)
        .expect("negative margin falls back");
    assert_eq!(negative.keyboard.side_margin, 24);
    let bad_layout = Config::from_json(r#"{"keyboard":{"layout_override":"../ar"}}"#)
        .expect("bad layout name falls back");
    assert_eq!(bad_layout.keyboard.layout_override, None);
    assert!(Config::from_json("not json").is_err());
    assert!(Config::from_json("[1,2]").is_err());
    assert!(Config::from_json("null").is_err());
}
#[test]
fn typing_defaults_roundtrip_and_lenient_parse() {
    let config = Config::default();
    assert!(config.typing.double_space_period);
    assert!(config.typing.punctuation_spacing);
    assert!(!config.typing.capitalize_sentences);
    assert!(config.typing.shortcuts);
    assert!(!config.typing.next_word);
    assert!(config.typing.middle_correction);
    assert!(config.typing.nearby_correction);
    let json = config.to_json().expect("encode");
    assert_eq!(Config::from_json(&json).expect("decode"), config);
    let (parsed, warnings) = Config::from_json_report(
        r#"{"typing":{"next_word":true,"shortcuts":false,"capitalize_sentences":"yes","punctuation_spacing":false}}"#,
    )
    .expect("lenient");
    assert!(parsed.typing.next_word);
    assert!(!parsed.typing.shortcuts);
    assert!(!parsed.typing.capitalize_sentences);
    assert!(!parsed.typing.punctuation_spacing);
    assert_eq!(warnings, vec!["typing.capitalize_sentences".to_string()]);
}

#[test]
fn corner_radius_and_system_theme_are_validated() {
    let (parsed, warnings) =
        Config::from_json_report(r#"{"keyboard":{"corner_radius":16,"theme":"system"}}"#)
            .expect("valid");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(parsed.keyboard.corner_radius, 16);
    assert_eq!(parsed.keyboard.theme, "system");
    let (parsed, warnings) =
        Config::from_json_report(r#"{"keyboard":{"corner_radius":99,"theme":"neon"}}"#)
            .expect("lenient");
    assert_eq!(parsed, Config::default());
    assert_eq!(
        warnings,
        vec![
            "keyboard.theme".to_string(),
            "keyboard.corner_radius".to_string()
        ]
    );
    let mut bad = Config::default();
    bad.keyboard.corner_radius = 25;
    assert!(bad.to_json().is_ok());
    assert!(bad.validate().is_err());
}

#[test]
fn language_and_theme_defaults_follow_system_and_validate_codes() {
    let config = Config::default();
    assert_eq!(config.keyboard.theme, "system");
    assert_eq!(config.keyboard.language, "system");
    let (parsed, warnings) =
        Config::from_json_report(r#"{"keyboard":{"language":"ar","theme":"dark"}}"#)
            .expect("valid");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(parsed.keyboard.language, "ar");
    assert_eq!(parsed.keyboard.theme, "dark");
    let (parsed, warnings) =
        Config::from_json_report(r#"{"keyboard":{"language":"xx"}}"#).expect("lenient");
    assert_eq!(parsed.keyboard.language, "system");
    assert_eq!(warnings, vec!["keyboard.language".to_string()]);
    let (parsed_fr, fr_warnings) =
        Config::from_json_report(r#"{"keyboard":{"language":"fr","theme":"system"}}"#)
            .expect("fr valid");
    assert!(fr_warnings.is_empty());
    assert_eq!(parsed_fr.keyboard.language, "fr");
    let mut bad = Config::default();
    bad.keyboard.language = "xx".into();
    assert!(bad.validate().is_err());
    let roundtrip = Config::from_json(&parsed.to_json().expect("encode")).expect("decode");
    assert_eq!(roundtrip.keyboard.language, "system");
}

#[test]
fn customization_fields_default_and_validate() {
    let config = Config::default();
    assert_eq!(config.keyboard.digit_style, "latin");
    assert!(!config.keyboard.newline_key);
    assert!(!config.keyboard.language_beside_space);
    assert!(config.keyboard.key_text_color.is_none());
    assert!(config.keyboard.input_languages.is_empty());
    assert_eq!(config.keyboard.position_mode, "free");
    assert_eq!(config.keyboard.position_x, 50);
    assert_eq!(config.keyboard.position_y, 80);
    let (parsed, warnings) = Config::from_json_report(
        r##"{"keyboard":{"digit_style":"arabic","newline_key":true,"language_beside_space":true,"key_text_color":"#FFCC00","input_languages":["ara","us","ara"],"position_mode":"custom","position_x":25,"position_y":75}}"##,
    )
    .expect("valid customization");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(parsed.keyboard.digit_style, "arabic");
    assert!(parsed.keyboard.newline_key);
    assert!(parsed.keyboard.language_beside_space);
    assert_eq!(parsed.keyboard.key_text_color.as_deref(), Some("#ffcc00"));
    assert_eq!(parsed.keyboard.input_languages, vec!["ara", "us"]);
    assert_eq!(parsed.keyboard.position_mode, "custom");
    assert_eq!(
        (parsed.keyboard.position_x, parsed.keyboard.position_y),
        (25, 75)
    );
    let roundtrip = Config::from_json(&parsed.to_json().expect("encode")).expect("decode");
    assert_eq!(roundtrip, parsed);
    let (bad, warnings) = Config::from_json_report(
        r#"{"keyboard":{"digit_style":"roman","key_text_color":"red","input_languages":["xx"],"position_mode":"floating","position_x":101,"position_y":200}}"#,
    )
    .expect("lenient");
    assert_eq!(bad, Config::default());
    assert_eq!(
        warnings,
        vec![
            "keyboard.key_text_color".to_string(),
            "keyboard.digit_style".to_string(),
            "keyboard.input_languages".to_string(),
            "keyboard.position_mode".to_string(),
            "keyboard.position_x".to_string(),
            "keyboard.position_y".to_string(),
        ]
    );
    let mut bad = Config::default();
    bad.keyboard.position_y = 101;
    assert!(bad.validate().is_err());
    bad.keyboard.position_y = 50;
    bad.keyboard.input_languages = vec!["xx".into()];
    assert!(bad.validate().is_err());
}

#[test]
fn key_spacing_is_validated_and_defaults_to_four() {
    assert_eq!(Config::default().keyboard.key_spacing, 4);
    let (parsed, warnings) =
        Config::from_json_report(r#"{"keyboard":{"key_spacing":12}}"#).expect("valid");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(parsed.keyboard.key_spacing, 12);
    let (parsed, warnings) =
        Config::from_json_report(r#"{"keyboard":{"key_spacing":40,"side_margin":8}}"#)
            .expect("lenient");
    assert_eq!(parsed.keyboard.key_spacing, 4);
    assert_eq!(parsed.keyboard.side_margin, 8);
    assert_eq!(warnings, vec!["keyboard.key_spacing".to_string()]);
    let mut bad = Config::default();
    bad.keyboard.key_spacing = 17;
    assert!(bad.validate().is_err());
    let auto = Config::from_json(r#"{"keyboard":{"number_row":true}}"#).expect("default");
    assert_eq!(auto.keyboard.key_spacing, 4);
}

#[test]
fn completion_plan_extensions_parse_leniently_and_roundtrip() {
    let config = Config::default();
    assert!(!config.keyboard.key_sounds);
    assert!(!config.keyboard.split_keyboard);
    assert!(config.keyboard.rtl_ui);
    assert!(config.keyboard.gestures);
    assert_eq!(config.keyboard.layout_file, None);
    assert!(config.typing.grammar_hints);
    assert!(config.gifs.enabled);
    assert!(config.gifs.network_consent);
    assert_eq!(config.voice.model, "base");
    assert!(config.apps.is_empty());

    let json = r#"{
        "keyboard": {"key_sounds": true, "split_keyboard": true, "rtl_ui": false,
                     "gestures": false, "layout_file": "/tmp/layout.json"},
        "typing": {"grammar_hints": false},
        "gifs": {"enabled": true, "network_consent": true, "api_key": "key-123",
                 "endpoint": "http://127.0.0.1:9000"},
        "voice": {"model": "small", "network_consent": true},
        "apps": [{"app": "Org.Example.Editor", "layout": "ara", "suggestions": false}]
    }"#;
    let (parsed, warnings) = Config::from_json_report(json).expect("valid extensions");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(parsed.keyboard.key_sounds);
    assert!(parsed.keyboard.split_keyboard);
    assert!(!parsed.keyboard.rtl_ui);
    assert!(!parsed.keyboard.gestures);
    assert_eq!(
        parsed.keyboard.layout_file.as_deref(),
        Some("/tmp/layout.json")
    );
    assert!(!parsed.typing.grammar_hints);
    assert!(parsed.gifs.enabled);
    assert!(parsed.gifs.network_consent);
    assert_eq!(parsed.gifs.api_key.as_deref(), Some("key-123"));
    assert_eq!(parsed.voice.model, "small");
    assert!(parsed.voice.network_consent);
    assert_eq!(parsed.apps.len(), 1);
    assert_eq!(parsed.apps[0].app, "org.example.editor");
    assert_eq!(parsed.apps[0].layout.as_deref(), Some("ara"));
    assert_eq!(parsed.apps[0].suggestions, Some(false));
    let round = Config::from_json(&parsed.to_json().expect("encode")).expect("decode");
    assert_eq!(round, parsed);
    assert!(!config.keyboard.extra_keys);
    assert_eq!(config.keyboard.hint_size, HINT_SIZE_DEFAULT);
    assert_eq!(config.keyboard.hint_color, HINT_COLOR_DEFAULT);

    let styled = r##"{
        "keyboard": {"extra_keys": true, "hint_size": 14, "hint_color": "#FFCC00"},
        "typing": {},
        "gifs": {},
        "voice": {},
        "apps": []
    }"##;
    let (parsed_style, style_warnings) = Config::from_json_report(styled).expect("styled");
    assert!(style_warnings.is_empty(), "{style_warnings:?}");
    assert!(parsed_style.keyboard.extra_keys);
    assert_eq!(parsed_style.keyboard.hint_size, 14);
    assert_eq!(parsed_style.keyboard.hint_color, "#ffcc00");
    let bad = r#"{
        "keyboard": {"key_sounds": "loud", "layout_file": 5,
                     "extra_keys": 1, "language_beside_space": 1,
                     "hint_size": 99, "hint_color": "orange"},
        "typing": {"grammar_hints": 1},
        "gifs": {"enabled": "yes", "api_key": "has space"},
        "voice": {"model": "huge"},
        "apps": [{"app": ""}]
    }"#;
    let (fallback, warnings) = Config::from_json_report(bad).expect("lenient");
    assert_eq!(fallback, Config::default());
    for expected in [
        "keyboard.key_sounds",
        "keyboard.layout_file",
        "keyboard.extra_keys",
        "keyboard.language_beside_space",
        "keyboard.hint_size",
        "keyboard.hint_color",
        "typing.grammar_hints",
        "gifs.enabled",
        "gifs.api_key",
        "voice.model",
        "apps",
    ] {
        assert!(warnings.iter().any(|w| w == expected), "{warnings:?}");
    }
}

#[test]
fn hex_colors_are_validated_strictly() {
    assert!(valid_hex_color("#e0a030"));
    assert!(valid_hex_color("#FFFFFF"));
    assert!(!valid_hex_color("e0a030"));
    assert!(!valid_hex_color("#e0a03"));
    assert!(!valid_hex_color("#e0a0300"));
    assert!(!valid_hex_color("#gggggg"));
    assert!(!valid_hex_color(""));
    let mut config = Config::default();
    config.keyboard.hint_color = "red".into();
    assert!(config.validate().is_err());
    config.keyboard.hint_color = "#ffcc00".into();
    config.keyboard.hint_size = HINT_SIZE_MAX + 1;
    assert!(config.validate().is_err());
    config.keyboard.hint_size = HINT_SIZE_MIN;
    assert!(config.validate().is_ok());
}
#[test]
fn swipe_haptics_gamepad_and_mozhi_keys_are_validated() {
    let d = Config::default();
    assert!(d.keyboard.swipe_typing);
    assert!(!d.keyboard.haptics);
    assert!(!d.keyboard.gamepad);
    assert!(d.translation.mozhi_url.is_none());
    let json = r#"{"keyboard":{"swipe_typing":false,"haptics":true,"gamepad":true},"translation":{"provider":"mozhi","mozhi_url":"https://mozhi.example"}}"#;
    let (parsed, warnings) = Config::from_json_report(json).expect("valid");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(!parsed.keyboard.swipe_typing);
    assert!(parsed.keyboard.haptics);
    assert!(parsed.keyboard.gamepad);
    assert_eq!(parsed.translation.provider.as_deref(), Some("mozhi"));
    assert_eq!(
        parsed.translation.mozhi_url.as_deref(),
        Some("https://mozhi.example")
    );
    let round = Config::from_json(&parsed.to_json().expect("encode")).expect("decode");
    assert_eq!(round, parsed);
    let bad = r#"{"keyboard":{"swipe_typing":1,"haptics":"yes","gamepad":0},"translation":{"mozhi_url":"ftp://bad host"}}"#;
    let (fallback, warnings) = Config::from_json_report(bad).expect("lenient");
    assert_eq!(fallback, Config::default());
    for expected in [
        "keyboard.swipe_typing",
        "keyboard.haptics",
        "keyboard.gamepad",
        "translation.mozhi_url",
    ] {
        assert!(warnings.iter().any(|w| w == expected), "{warnings:?}");
    }
    let mut invalid = Config::default();
    invalid.translation.mozhi_url = Some("notaurl".into());
    assert!(invalid.validate().is_err());
    invalid.translation.mozhi_url = Some("https://mozhi.example".into());
    assert!(invalid.validate().is_ok());
}
