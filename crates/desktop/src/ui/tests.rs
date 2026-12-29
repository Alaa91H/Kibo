use super::*;

#[test]
fn dynamic_css_applies_clamped_hint_size_and_validated_color() {
    let mut config = KeyboardConfig::default();
    let css = dynamic_css(&config);
    assert!(
        css.contains(".vk-alt-hint { font-size: 10px; color: #e0a030; }"),
        "{css}"
    );
    assert!(
        css.contains("font-family: \"Color Emoji Font\";"),
        "emoji glyphs must use only the bundled color emoji family: {css}"
    );
    config.hint_size = 99;
    config.hint_color = "#12ab34".into();
    let css = dynamic_css(&config);
    assert!(
        css.contains(".vk-alt-hint { font-size: 28px; color: #12ab34; }"),
        "{css}"
    );
    config.hint_size = 1;
    config.hint_color = "red".into();
    let css = dynamic_css(&config);
    assert!(
        css.contains(".vk-alt-hint { font-size: 7px; color: #e0a030; }"),
        "{css}"
    );
}

#[test]
fn dynamic_css_scales_and_clamps_language_key_font() {
    let mut config = KeyboardConfig::default();
    let css = dynamic_css(&config);
    // Default 17 px * 0.62 = 10.54 -> clamped to 11 px.
    assert!(
        css.contains(".vk-key.vk-lang-key { font-size: 11px; padding: 0 4px; }"),
        "{css}"
    );
    config.font_size = 32;
    let css = dynamic_css(&config);
    // 32 px * 0.62 = 19.84 -> 20 px.
    assert!(
        css.contains(".vk-key.vk-lang-key { font-size: 20px; padding: 0 4px; }"),
        "{css}"
    );
}
