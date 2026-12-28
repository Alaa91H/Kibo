//! Settings window view model (KBoard port Phase K7): page grouping, search
//! matching and the modified marker. Pure data, no GTK, so it is unit-tested.

use crate::config::Config;

/// Pages shown in the settings window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    Appearance,
    Typing,
    Keyboard,
    Layout,
}

impl SettingsPage {
    /// All pages in display order.
    pub const ALL: [SettingsPage; 4] = [
        SettingsPage::Appearance,
        SettingsPage::Typing,
        SettingsPage::Keyboard,
        SettingsPage::Layout,
    ];

    /// Stable page name used in stack child names and logs.
    pub fn name(self) -> &'static str {
        match self {
            SettingsPage::Appearance => "appearance",
            SettingsPage::Typing => "typing",
            SettingsPage::Keyboard => "keyboard",
            SettingsPage::Layout => "layout",
        }
    }

    /// Parse a page name (`appearance`, `typing`, `keyboard`).
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|page| page.name() == name)
    }
}

/// Settings page for a `kibo set` key, or `None` for keys shown outside the
/// page grids (translation settings, reset/undo actions).
pub fn page_for_key(key: &str) -> Option<SettingsPage> {
    match key {
        "side_margin" | "bottom_margin" | "always_on_top" | "theme" | "language" | "font_size"
        | "key_height" | "key_spacing" | "corner_radius" | "opacity" | "hint_size"
        | "hint_color" | "key_text_color" => Some(SettingsPage::Appearance),
        "suggestions"
        | "learning"
        | "autocorrect"
        | "double_space"
        | "punctuation_spacing"
        | "shortcuts"
        | "next_word"
        | "capitalize"
        | "middle_correction"
        | "nearby_correction"
        | "grammar_hints" => Some(SettingsPage::Typing),
        "number_row"
        | "long_press"
        | "long_press_delay"
        | "alternates"
        | "key_sounds"
        | "split_keyboard"
        | "rtl_ui"
        | "gestures"
        | "extra_keys"
        | "language_beside_space"
        | "swipe_typing"
        | "haptics"
        | "gamepad" => Some(SettingsPage::Keyboard),
        "digit_style" | "newline_key" | "input_languages" | "position_mode" | "position_x"
        | "position_y" | "position" | "layout_file" => Some(SettingsPage::Layout),
        _ => None,
    }
}

/// Keys whose value differs from the default config, in stable order. An
/// empty list means the config is still at its defaults.
pub fn modified_keys(config: &Config) -> Vec<&'static str> {
    let d = Config::default();
    let kb = &config.keyboard;
    let dk = &d.keyboard;
    let mut keys = Vec::new();
    if kb.side_margin != dk.side_margin {
        keys.push("side_margin");
    }
    if kb.bottom_margin != dk.bottom_margin {
        keys.push("bottom_margin");
    }
    if kb.always_on_top != dk.always_on_top {
        keys.push("always_on_top");
    }
    if kb.layout_override != dk.layout_override {
        keys.push("layout_override");
    }
    if kb.suggestions != dk.suggestions {
        keys.push("suggestions");
    }
    if kb.learning != dk.learning {
        keys.push("learning");
    }
    if kb.autocorrect != dk.autocorrect {
        keys.push("autocorrect");
    }
    if kb.number_row != dk.number_row {
        keys.push("number_row");
    }
    if kb.theme != dk.theme {
        keys.push("theme");
    }
    if kb.language != dk.language {
        keys.push("language");
    }
    if kb.font_size != dk.font_size {
        keys.push("font_size");
    }
    if kb.key_height != dk.key_height {
        keys.push("key_height");
    }
    if kb.key_spacing != dk.key_spacing {
        keys.push("key_spacing");
    }
    if kb.corner_radius != dk.corner_radius {
        keys.push("corner_radius");
    }
    if kb.opacity != dk.opacity {
        keys.push("opacity");
    }
    if kb.hint_size != dk.hint_size {
        keys.push("hint_size");
    }
    if kb.hint_color != dk.hint_color {
        keys.push("hint_color");
    }
    if kb.key_text_color != dk.key_text_color {
        keys.push("key_text_color");
    }
    if kb.digit_style != dk.digit_style {
        keys.push("digit_style");
    }
    if kb.newline_key != dk.newline_key {
        keys.push("newline_key");
    }
    if kb.language_beside_space != dk.language_beside_space {
        keys.push("language_beside_space");
    }
    if kb.input_languages != dk.input_languages {
        keys.push("input_languages");
    }
    if kb.position_mode != dk.position_mode {
        keys.push("position_mode");
    }
    if kb.position_x != dk.position_x {
        keys.push("position_x");
    }
    if kb.position_y != dk.position_y {
        keys.push("position_y");
    }
    if kb.extra_keys != dk.extra_keys {
        keys.push("extra_keys");
    }
    if kb.alternates != dk.alternates {
        keys.push("alternates");
    }
    if kb.key_sounds != dk.key_sounds {
        keys.push("key_sounds");
    }
    if kb.split_keyboard != dk.split_keyboard {
        keys.push("split_keyboard");
    }
    if kb.rtl_ui != dk.rtl_ui {
        keys.push("rtl_ui");
    }
    if kb.layout_file != dk.layout_file {
        keys.push("layout_file");
    }
    if kb.gestures != dk.gestures {
        keys.push("gestures");
    }
    if kb.swipe_typing != dk.swipe_typing {
        keys.push("swipe_typing");
    }
    if kb.haptics != dk.haptics {
        keys.push("haptics");
    }
    if kb.gamepad != dk.gamepad {
        keys.push("gamepad");
    }
    let tr = &config.translation;
    let dt = &d.translation;
    if tr.provider != dt.provider {
        keys.push("provider");
    }
    if tr.libretranslate_url != dt.libretranslate_url {
        keys.push("libretranslate_url");
    }
    if tr.lingva_url != dt.lingva_url {
        keys.push("lingva_url");
    }
    if tr.mozhi_url != dt.mozhi_url {
        keys.push("mozhi_url");
    }
    if tr.source != dt.source {
        keys.push("source");
    }
    if tr.target != dt.target {
        keys.push("target");
    }
    if tr.network_consent != dt.network_consent {
        keys.push("network_consent");
    }
    if config.long_press.enabled != d.long_press.enabled {
        keys.push("long_press");
    }
    if config.long_press.delay_ms != d.long_press.delay_ms {
        keys.push("long_press_delay");
    }
    let ty = &config.typing;
    let dy = &d.typing;
    if ty.double_space_period != dy.double_space_period {
        keys.push("double_space");
    }
    if ty.punctuation_spacing != dy.punctuation_spacing {
        keys.push("punctuation_spacing");
    }
    if ty.capitalize_sentences != dy.capitalize_sentences {
        keys.push("capitalize");
    }
    if ty.shortcuts != dy.shortcuts {
        keys.push("shortcuts");
    }
    if ty.next_word != dy.next_word {
        keys.push("next_word");
    }
    if ty.middle_correction != dy.middle_correction {
        keys.push("middle_correction");
    }
    if ty.nearby_correction != dy.nearby_correction {
        keys.push("nearby_correction");
    }
    if ty.grammar_hints != dy.grammar_hints {
        keys.push("grammar_hints");
    }
    if config.gifs != d.gifs {
        keys.push("gifs");
    }
    if config.voice != d.voice {
        keys.push("voice");
    }
    if config.apps != d.apps {
        keys.push("apps");
    }
    keys
}

/// True when at least one known setting differs from the default config.
pub fn is_modified(config: &Config) -> bool {
    !modified_keys(config).is_empty()
}

/// Search match: an empty query matches everything; otherwise every
/// whitespace-separated term must appear in `haystack` (case-insensitive).
pub fn matches_query(query: &str, haystack: &str) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    let haystack = haystack.to_lowercase();
    query.split_whitespace().all(|term| haystack.contains(term))
}

#[cfg(test)]
mod tests {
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
        config.keyboard.swipe_typing = true;
        config.keyboard.haptics = false;
        config.keyboard.gamepad = false;
        config.keyboard.language_beside_space = false;
        config.translation.mozhi_url = None;
        config.keyboard.font_size = 17;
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
}
