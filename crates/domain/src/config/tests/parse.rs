use super::*;

#[test]
fn defaults_roundtrip() {
    let config = Config::default();
    let json = config.to_json().expect("encode");
    assert_eq!(Config::from_json(&json).expect("decode"), config);
    assert_eq!(config.keyboard.side_margin, 24);
    assert_eq!(config.keyboard.bottom_margin, 24);
    assert!(config.keyboard.always_on_top);
    assert!(config.keyboard.suggestions);
    assert!(config.keyboard.learning);
    assert!(!config.keyboard.autocorrect);
    let off = Config::from_json(
        r#"{"keyboard":{"suggestions":false,"learning":false,"autocorrect":true}}"#,
    )
    .expect("decode");
    assert!(!off.keyboard.suggestions);
    assert!(!off.keyboard.learning);
    assert!(off.keyboard.autocorrect);
}

#[test]
fn unknown_fields_are_ignored_and_missing_fields_default() {
    let config = Config::from_json(r#"{"keyboard":{"side_margin":10},"future":true}"#)
        .expect("unknown fields tolerated");
    assert_eq!(config.keyboard.side_margin, 10);
    assert_eq!(config.keyboard.bottom_margin, 24);
}

#[test]
fn translation_defaults_roundtrip() {
    let config = Config::default();
    assert_eq!(config.translation.provider.as_deref(), Some("mymemory"));
    assert_eq!(config.translation.source, "auto");
    assert_eq!(config.translation.target, "en");
    assert!(config.translation.network_consent);
    let json = config.to_json().expect("encode");
    assert_eq!(Config::from_json(&json).expect("decode"), config);
}

#[test]
fn every_builtin_provider_id_is_accepted() {
    for id in crate::translate::PROVIDER_IDS {
        let json = format!(r#"{{"translation":{{"provider":"{id}"}}}}"#);
        let (config, warnings) = Config::from_json_report(&json).expect("valid provider");
        assert!(warnings.is_empty(), "{id}: {warnings:?}");
        assert_eq!(config.translation.provider.as_deref(), Some(*id));
        assert!(config.validate().is_ok(), "{id} must validate");
    }
    assert!(!crate::translate::PROVIDER_IDS.contains(&"notaprovider"));
}

#[test]
fn translation_config_is_validated_per_field() {
    let ok = Config::from_json(
        r#"{"translation":{"provider":"libretranslate","libretranslate_url":"http://127.0.0.1:5000","source":"auto","target":"ar","network_consent":true}}"#,
    )
    .expect("valid translation config");
    assert_eq!(ok.translation.provider.as_deref(), Some("libretranslate"));
    assert_eq!(ok.translation.target, "ar");
    assert!(ok.translation.network_consent);
    // Each invalid value falls back to its own default only.
    let bad_provider = Config::from_json(r#"{"translation":{"provider":"notaprovider"}}"#)
        .expect("invalid provider falls back");
    assert_eq!(
        bad_provider.translation.provider.as_deref(),
        Some("mymemory")
    );
    let bad_lang =
        Config::from_json(r#"{"translation":{"target":"xx"}}"#).expect("invalid target falls back");
    assert_eq!(bad_lang.translation.target, "en");
    let bad_url = Config::from_json(r#"{"translation":{"libretranslate_url":"ftp://host"}}"#)
        .expect("invalid URL falls back");
    assert_eq!(bad_url.translation.libretranslate_url, None);
    let auto_target =
        Config::from_json(r#"{"translation":{"target":"auto"}}"#).expect("auto target falls back");
    assert_eq!(auto_target.translation.target, "en");
}

#[test]
fn invalid_single_field_keeps_other_fields_and_save_keeps_them() {
    let json = r#"{"keyboard":{"side_margin":10,"suggestions":false},"translation":{"provider":"libretranslate","libretranslate_url":"http://127.0.0.1:5000","source":"auto","target":"arabic","network_consent":true}}"#;
    let (parsed, warnings) = Config::from_json_report(json).expect("lenient parse");
    assert_eq!(warnings, vec!["translation.target".to_string()]);
    assert_eq!(parsed.translation.target, "en");
    assert_eq!(
        parsed.translation.provider.as_deref(),
        Some("libretranslate")
    );
    assert_eq!(
        parsed.translation.libretranslate_url.as_deref(),
        Some("http://127.0.0.1:5000")
    );
    assert!(parsed.translation.network_consent);
    assert_eq!(parsed.keyboard.side_margin, 10);
    assert!(!parsed.keyboard.suggestions);

    let path = temp_config_path("lenient");
    std::fs::write(&path, json).expect("seed");
    let mut config = parsed;
    config.translation.target = "fr".into();
    config.save_to(&path).expect("save");
    let saved = Config::from_json(&std::fs::read_to_string(&path).expect("read")).expect("reload");
    assert_eq!(saved.translation.target, "fr");
    assert_eq!(
        saved.translation.provider.as_deref(),
        Some("libretranslate")
    );
    assert_eq!(
        saved.translation.libretranslate_url.as_deref(),
        Some("http://127.0.0.1:5000")
    );
    assert!(saved.translation.network_consent);
    assert_eq!(saved.keyboard.side_margin, 10);
    assert!(!saved.keyboard.suggestions);
    let _ = std::fs::remove_dir_all(path.parent().expect("dir"));
}

#[test]
fn report_lists_each_rejected_field_and_keeps_the_rest() {
    let clean = r#"{"keyboard":{"side_margin":10},"translation":{"provider":"libretranslate","libretranslate_url":"http://127.0.0.1:5000","source":"auto","target":"ar","network_consent":true}}"#;
    let (_, warnings) = Config::from_json_report(clean).expect("valid config");
    assert!(warnings.is_empty(), "{warnings:?}");

    let json = r#"{"keyboard":{"side_margin":"big","bottom_margin":-1,"always_on_top":"yes","layout_override":"../ar","suggestions":1,"learning":"yes","autocorrect":"yes"},"translation":{"provider":"notaprovider","libretranslate_url":"ftp://x","source":"xx","target":"arabic","network_consent":"yes"}}"#;
    let (config, warnings) = Config::from_json_report(json).expect("lenient parse");
    assert_eq!(
        warnings,
        vec![
            "keyboard.side_margin",
            "keyboard.bottom_margin",
            "keyboard.always_on_top",
            "keyboard.layout_override",
            "keyboard.suggestions",
            "keyboard.learning",
            "keyboard.autocorrect",
            "translation.provider",
            "translation.libretranslate_url",
            "translation.source",
            "translation.target",
            "translation.network_consent",
        ]
    );
    assert_eq!(config, Config::default());

    let (_, section_warning) = Config::from_json_report(r#"{"keyboard":[]}"#).expect("bad section");
    assert_eq!(section_warning, vec!["keyboard".to_string()]);
}

#[test]
fn toolbar_accepts_the_private_toggle_and_space_swipe_language() {
    let (config, warnings) = Config::from_json_report(
        r#"{"keyboard":{"toolbar_items":"keypad,private,settings","space_swipe_language":true}}"#,
    )
    .expect("config");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(config.keyboard.toolbar_items, "keypad,private,settings");
    assert!(config.keyboard.space_swipe_language);
    assert!(!Config::default().keyboard.space_swipe_language);
    assert!(TOOLBAR_IDS.contains(&"private"));
    // Unknown toolbar ids still fall back to the default with a warning.
    let (config, warnings) =
        Config::from_json_report(r#"{"keyboard":{"toolbar_items":"keypad,private,unknown"}}"#)
            .expect("lenient config");
    assert!(warnings.contains(&"keyboard.toolbar_items".to_string()));
    assert_eq!(config.keyboard.toolbar_items, DEFAULT_TOOLBAR_ITEMS);
}

#[test]
fn truncated_and_mutated_config_json_never_panics() {
    let valid = Config::default().to_json().expect("encode");
    for end in 0..valid.len() {
        if valid.is_char_boundary(end) {
            let _ = Config::from_json_report(&valid[..end]);
        }
    }
    for bad in ["", "{", "[]", "null"] {
        assert!(
            Config::from_json_report(bad).is_err(),
            "should reject {bad:?}"
        );
    }
    let (_, warnings) = Config::from_json_report(r#"{"keyboard":null}"#).expect("lenient");
    assert_eq!(warnings, vec!["keyboard".to_string()]);
    let alphabet = b"{}[],:\"0123456789-tfnul ";
    let mut state = 0x0c0f_fee0u64;
    for _ in 0..512 {
        let mut bytes = valid.as_bytes().to_vec();
        for _ in 0..3 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let pos = (state as usize) % bytes.len();
            bytes[pos] = alphabet[((state >> 32) as usize) % alphabet.len()];
        }
        let text = String::from_utf8_lossy(&bytes);
        if let Ok((config, warnings)) = Config::from_json_report(&text) {
            assert!(config.validate().is_ok());
            assert!(warnings.iter().all(|warning| !warning.is_empty()));
            let encoded = config.to_json().expect("encode accepted config");
            assert_eq!(
                Config::from_json(&encoded).expect("decode accepted config"),
                config
            );
        }
    }
}
