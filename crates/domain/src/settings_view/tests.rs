use super::*;

#[test]
fn pages_have_stable_names_and_group_keys() {
    assert_eq!(SettingsPage::ALL.len(), 4);
    assert_eq!(
        SettingsPage::from_name("layout"),
        Some(SettingsPage::Layout)
    );
    assert_eq!(page_for_key("digit_style"), Some(SettingsPage::Layout));
    assert_eq!(
        page_for_key("language_beside_space"),
        Some(SettingsPage::Keyboard)
    );
    assert_eq!(
        page_for_key("key_text_color"),
        Some(SettingsPage::Appearance)
    );
    assert_eq!(page_for_key("position"), Some(SettingsPage::Layout));
    assert_eq!(
        SettingsPage::from_name("typing"),
        Some(SettingsPage::Typing)
    );
    assert_eq!(SettingsPage::from_name("nope"), None);
    assert_eq!(page_for_key("font_size"), Some(SettingsPage::Appearance));
    assert_eq!(page_for_key("language"), Some(SettingsPage::Appearance));
    assert_eq!(page_for_key("theme"), Some(SettingsPage::Appearance));
    assert_eq!(page_for_key("hint_size"), Some(SettingsPage::Appearance));
    assert_eq!(page_for_key("hint_color"), Some(SettingsPage::Appearance));
    assert_eq!(page_for_key("extra_keys"), Some(SettingsPage::Keyboard));
    assert_eq!(page_for_key("shortcuts"), Some(SettingsPage::Typing));
    assert_eq!(page_for_key("swipe_typing"), Some(SettingsPage::Keyboard));
    assert_eq!(page_for_key("haptics"), Some(SettingsPage::Keyboard));
    assert_eq!(page_for_key("gamepad"), Some(SettingsPage::Keyboard));
    assert_eq!(page_for_key("mozhi_url"), None);
    assert_eq!(
        page_for_key("long_press_delay"),
        Some(SettingsPage::Keyboard)
    );
    assert_eq!(page_for_key("provider"), None);
}

#[test]
fn modified_marker_lists_changed_keys_against_defaults() {
    let mut config = Config::default();
    assert!(!is_modified(&config));
    assert!(modified_keys(&config).is_empty());
    config.keyboard.font_size = 21;
    config.typing.punctuation_spacing = false;
    config.long_press.delay_ms = 300;
    assert!(is_modified(&config));
    let keys = modified_keys(&config);
    assert_eq!(
        keys,
        vec!["font_size", "long_press_delay", "punctuation_spacing"]
    );
    config.keyboard.swipe_typing = false;
    config.keyboard.haptics = true;
    config.keyboard.gamepad = true;
    config.keyboard.language_beside_space = true;
    config.translation.mozhi_url = Some("https://mozhi.example".into());
    let keys = modified_keys(&config);
    assert!(keys.contains(&"language_beside_space"));
    assert!(keys.contains(&"swipe_typing"));
    assert!(keys.contains(&"haptics"));
    assert!(keys.contains(&"gamepad"));
    assert!(keys.contains(&"mozhi_url"));
    config.typing.snippets.push(crate::snippets::Snippet {
        trigger: "greet".into(),
        text: "hello".into(),
    });
    assert!(modified_keys(&config).contains(&"snippets"));
    config.typing.snippets.clear();
    config.keyboard.swipe_typing = true;
    config.keyboard.haptics = false;
    config.keyboard.gamepad = false;
    config.keyboard.language_beside_space = false;
    config.translation.mozhi_url = None;
    config.keyboard.font_size = 22;
    config.typing.punctuation_spacing = true;
    config.long_press.delay_ms = 400;
    assert!(!is_modified(&config));
}

#[test]
fn search_matches_terms_case_insensitively_and_by_key() {
    assert!(matches_query("", "anything"));
    assert!(matches_query("  ", "anything"));
    assert!(matches_query("theme", "المظهر theme"));
    assert!(matches_query("THEME", "Theme"));
    assert!(matches_query("font size", "Font size font_size"));
    assert!(!matches_query("font ناقص", "font_size"));
    assert!(matches_query("خط حجم", "حجم الخط font_size"));
    assert!(!matches_query("font missing", "font_size"));
    assert!(!matches_query("zzzz", "font_size"));
}
