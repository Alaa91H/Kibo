use super::*;

/// CSS applied on top of the base style for the chosen theme, font size, key height and corner radius.
pub(crate) fn dynamic_css(config: &KeyboardConfig) -> String {
    let font = config.font_size;
    let radius = config.corner_radius;
    let hint_size = config.hint_size.clamp(HINT_SIZE_MIN, HINT_SIZE_MAX);
    let hint_color = if domain::config::valid_hex_color(&config.hint_color) {
        config.hint_color.as_str()
    } else {
        HINT_COLOR_DEFAULT
    };
    let emoji_font = (font + 8).clamp(18, 40);
    let lang_font = ((font as f32) * 0.62).round() as i32;
    let lang_font = lang_font.clamp(11, 20);
    let two_line_font = ((font as f32) * 0.68).round() as i32;
    let two_line_font = two_line_font.clamp(10, 20);
    let glyph_font = (font + 5).clamp(20, 32);
    // A single family is required: GTK CSS does not parse a comma-separated
    // font-family list and silently fell back to the text font, which drew
    // monochrome DejaVu symbols for emoji it knew. The bundled Noto Color
    // Emoji font is registered at startup (`emoji_font::register`).
    let emoji_families = format!("\"{}\"", crate::emoji_font::EMOJI_FONT_FAMILY);
    let mut css = format!(
        ".vk-key {{ font-size: {font}px; padding: 0 4px; }}\n.vk-key.vk-lang-key {{ font-size: {lang_font}px; padding: 0 2px; }}\n.vk-key, .vk-chip, .vk-suggest {{ border-radius: {radius}px; }}\n.vk-key.vk-key-pill, .vk-key.vk-alt, .vk-key.vk-alt-selected {{ border-radius: 999px; }}\n.vk-key.vk-key-two-line {{ font-size: {two_line_font}px; line-height: 0.92; padding: 0 2px; }}\n.vk-key.vk-key-special {{ background: #3d5a63; color: #f2f7f8; }}\n.vk-key.vk-key-glyph {{ font-size: {glyph_font}px; }}\n.vk-key.vk-key-special:hover {{ background: #4b6c76; }}\n.vk-key.vk-key-special:active {{ background: #5d828e; }}\n.vk-key.vk-key-special.vk-key-active {{ background: #9ad9f7; color: #0b0c0e; }}\n.vk-key, .vk-chip, .vk-suggest {{ transition-property: background, color; transition-duration: 120ms; transition-timing-function: ease-out; }}\n.vk-key.vk-emoji-key, .vk-key.vk-emoji-tab, .vk-chip.vk-emoji-chip, .vk-emoji-glyph {{ font-family: {emoji_families}; }}\n.vk-chip.vk-emoji-chip {{ font-size: 17px; }}\n.vk-suggest.vk-emoji-glyph {{ font-size: 20px; }}\n.vk-key.vk-alt.vk-emoji-glyph {{ font-size: {emoji_font}px; padding: 2px 6px; }}\n.vk-key.vk-emoji-key {{ font-size: {emoji_font}px; padding: 0 2px; background: transparent; box-shadow: none; }}\n.vk-key.vk-emoji-key:hover {{ background: rgba(255, 255, 255, 0.09); }}\n.vk-key.vk-emoji-key:active {{ background: rgba(224, 160, 48, 0.35); }}\n.vk-key.vk-emoji-tab {{ font-size: {tab_font}px; padding: 0 2px; background: transparent; box-shadow: none; }}\n.vk-key.vk-emoji-tab:hover {{ background: rgba(255, 255, 255, 0.09); }}\n.vk-key.vk-emoji-tab.vk-tab-active {{ background: rgba(224, 160, 48, 0.24); box-shadow: inset 0 -3px 0 #e0a030; }}\n.vk-alt-hint {{ font-size: {hint_size}px; color: {hint_color}; }}\n",
        tab_font = (font + 3).clamp(16, 28)
    );
    let light = theme_is_light(config);
    if light {
        css.push_str(
            "window.vk-window { background-color: #eef3f5; }\n\
             .vk-toolbar { background: #dbe9ef; color: #14323d; }\n\
             window.vk-suggest-window { background-color: #dbe9ef; }\n\
             .vk-suggest-window .vk-suggest { background: #cfe3ea; color: #14323d; }\n\
             .vk-suggest-window .vk-suggest:hover { background: #b9d6e0; }\n\
             .vk-title { color: #14323d; }\n\
             .vk-key { background: #cfe3ea; color: #0e232b; }\n\
             .vk-key:hover { background: #b9d6e0; }\n\
             .vk-key:active { background: #9cc4d2; }\n\
             .vk-key.vk-key-special { background: #9cc4d2; color: #0e232b; }\n\
             .vk-key.vk-key-special:hover { background: #8ab7c7; }\n\
             .vk-key.vk-key-special.vk-key-active { background: #e0a030; color: #14323d; }\n\
             .vk-key-active { background: #e0a030; color: #14323d; }\n\
             .vk-key-swiping { background: #9cc4d2; box-shadow: 0 0 0 2px #e0a030 inset; }\n\
             .vk-key-long-press { background: #b9d6e0; box-shadow: 0 0 0 2px #e0a030 inset; }\n\
             .vk-key-ripple { animation-name: vk-ripple-light; animation-duration: 180ms; }\n\
             .vk-correct-flash { animation-name: vk-correct-flash-light; animation-duration: 260ms; }\n\
             .vk-chip { background: #cfe3ea; color: #0e232b; }\n\
             .vk-chip:hover { background: #b9d6e0; }\n\
             .vk-chip-active { background: #e0a030; color: #14323d; }\n\
             .vk-status { color: #8a4b00; }\n\
             .vk-translate { background: #dde9ee; }\n\
             .vk-translate-target { background: #cfe3ea; color: #0e232b; }\n\
             .vk-translate-target:hover { background: #b9d6e0; }\n\
             .vk-translate-run { background: #e0a030; color: #14323d; }\n\
             .vk-translate-run:hover { background: #efb64f; }\n\
             .vk-translate-entry { background: #ffffff; color: #0e232b; border-color: #b9d6e0; }\n\
             .vk-translate-entry:focus { border-color: #e0a030; }\n\
             .vk-consent { background: #f0d9a8; color: #6b552f; }\n\
             .vk-key.vk-emoji-key:hover, .vk-key.vk-emoji-tab:hover { background: rgba(14, 35, 43, 0.08); }\n\
             .vk-key.vk-emoji-tab.vk-tab-active { background: rgba(224, 160, 48, 0.3); color: #14323d; box-shadow: inset 0 -3px 0 #e0a030; }\n\
             .vk-bubble { background: #eef3f5; border-color: #9cc4d2; }\n\
             .vk-bubble .vk-alt { background: transparent; color: #0e232b; }\n\
             .vk-bubble .vk-alt-selected { background: #14323d; color: #eef3f5; }\n\
             .vk-chip.vk-icon-chip.vk-chip-active { background: rgba(14, 35, 43, 0.12); color: #14323d; }\n\
             .vk-alt { background: #e0a030; color: #14323d; }\n\
             .vk-alt-selected { background: #fff1c9; color: #0b1c23; box-shadow: 0 0 0 2px #e0a030, 0 0 0 4px #14323d; }\n\
             .vk-suggest { background: #dde9ee; color: #14323d; }\n\
             .vk-suggest:hover { background: #cfe3ea; }\n\
             .vk-provider-row { color: #0e232b; }\n\
             .vk-provider-row:hover { background: #cfe3ea; }\n\
             .vk-provider-row.vk-provider-active { background: #e0a030; color: #14323d; }\n\
             .vk-provider-title { color: #14323d; }\n\
             .vk-provider-status { color: #8a4b00; }\n\
             popover.vk-provider-popover > contents { background: #eef3f5; color: #14323d; border-color: #9cc4d2; }\n\
",
        );
    }
    // Key letter/digit accent color: appended last so it overrides the theme
    // text color. Active modifier keys keep their dark-on-accent contrast.
    if let Some(color) = config
        .key_text_color
        .as_deref()
        .filter(|color| domain::config::valid_hex_color(color))
    {
        css.push_str(&format!(
            ".vk-key {{ color: {color}; }}\n.vk-key.vk-key-active {{ color: #14323d; }}\n"
        ));
    }
    css
}

pub(crate) const CSS: &str = r#"
window.vk-window { background-color: #000000; }
window.vk-suggest-window { background-color: #0b0b0d; border: 1px solid #2b2b30; }
.vk-suggest-window .vk-suggest { background: #1e1e22; }
.vk-suggest-window .vk-suggest:hover { background: #2c2c31; }
.vk-toolbar { background: #000000; color: #f2f2f2; border-radius: 0; padding: 2px 4px 4px 4px; }
.vk-title { font-weight: bold; color: #f2f2f2; font-size: 15px; }
.vk-key {
    background: #1e1e22; color: #f2f2f2; border: none; border-radius: 8px;
    min-width: 0; min-height: 0; padding: 0 4px; font-size: 17px; box-shadow: none;
}
.vk-key:hover { background: #2c2c32; }
.vk-key:active { background: #3b3b44; }
.vk-key-active { background: #9ad9f7; color: #0b0c0e; }
.vk-key-swiping { background: #3b3b44; box-shadow: 0 0 0 2px #9ad9f7 inset; }
.vk-key-long-press { background: #2e2e35; box-shadow: 0 0 0 2px #9ad9f7 inset; }
.vk-correct-flash { animation-name: vk-correct-flash; animation-duration: 260ms; }
.vk-key-ripple { animation-name: vk-ripple; animation-duration: 180ms; }
@keyframes vk-ripple {
    from { background-color: #4a4a55; }
    to { background-color: #1e1e22; }
}
@keyframes vk-ripple-light {
    from { background-color: #5fb7cf; }
    to { background-color: #cfe3ea; }
}
@keyframes vk-correct-flash {
    from { background-color: #9ad9f7; color: #0b0c0e; }
    to { background-color: #1e1e22; color: #f2f2f2; }
}
@keyframes vk-correct-flash-light {
    from { background-color: #f2c46d; color: #14323d; }
    to { background-color: #eef3f5; color: #14323d; }
}
.vk-chip {
    background: #1f5d70; color: #ffffff; border: none; border-radius: 12px;
    padding: 4px 12px; min-height: 28px; box-shadow: none; font-size: 13px;
}
.vk-chip:hover { background: #2a7389; }
.vk-chip-active { background: #e0a030; color: #14323d; }
.vk-chip.vk-icon-chip {
    background: transparent; color: inherit; border-radius: 8px;
    padding: 0; min-width: 24px; min-height: 24px;
}
.vk-chip.vk-icon-chip:hover { background: rgba(255, 255, 255, 0.10); }
.vk-chip.vk-icon-chip.vk-chip-active,
.vk-chip.vk-icon-chip.vk-input-app-active { background: rgba(154, 217, 247, 0.16); color: #9ad9f7; }
.vk-chip.vk-input-app-active { background: #2f6b4f; color: #ffffff; }
.vk-chip.vk-quick-chip { padding: 2px 8px; min-height: 24px; font-size: 12px; }
.vk-quick-label { font-size: 12px; }
.vk-chip.vk-translate-compact { padding: 0 6px; min-width: 26px; min-height: 28px; font-size: 13px; }
.vk-chip.vk-input-target { padding: 0 6px; min-height: 30px; font-size: 12px; font-weight: bold; }
.vk-quick { background: #2f6b4f; color: #ffffff; }
.vk-quick:hover { background: #3c8562; }
.vk-key-otp {
    background: #4a355f; color: #ffd27d; font-family: monospace; font-weight: bold;
}
.vk-key-otp:hover { background: #5b4275; }
.vk-key-paused { background: #6b552f; color: #ffd27d; }
.vk-status { color: #ffd27d; font-size: 12px; }
.vk-translate-window { background-color: #14323d; }
.vk-translate-target {
    background: #1f5d70; color: #e6f4f8; border: none; border-radius: 10px;
    font-weight: bold; font-size: 14px; padding: 6px 10px; min-height: 28px; box-shadow: none;
}
.vk-translate-target:hover { background: #2a7389; }
.vk-translate-run { background: #e0a030; color: #14323d; font-weight: bold; }
.vk-translate-run:hover { background: #efb64f; }
.vk-consent { background: #6b552f; color: #ffd27d; }
.vk-translate-entry {
    background: #0e232b; color: #e6f4f8; border: 1px solid #1f5d70; border-radius: 10px;
    padding: 8px 12px; min-height: 28px; font-size: 16px; box-shadow: none;
}
.vk-translate-entry:focus { border-color: #e0a030; }
.vk-translate-entry placeholder { color: #7fa3ad; }
.vk-translate-entry > text > placeholder { color: #7fa3ad; }
.vk-translate-input { font-size: 16px; min-height: 36px; }
.vk-suggest {
    background: #0e232b; color: #e6f4f8; border: none; border-radius: 8px;
    padding: 4px 10px; font-size: 14px; min-height: 34px; box-shadow: none;
}
.vk-suggest:hover { background: #1f5d70; }
.vk-suggest:disabled { background: #0e232b; color: #0e232b; }
.vk-bubble {
    background: #151517; border: none; border-radius: 24px; padding: 14px 16px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.55);
}
popover.vk-bubble-popover { background: transparent; }
popover.vk-bubble-popover > contents {
    background: transparent; box-shadow: none; border: none; margin: 0; padding: 0;
}
popover.vk-bubble-popover arrow { background: transparent; border: none; }
.vk-alt {
    background: transparent; color: #f2f2f2; font-weight: normal; font-size: 21px;
    min-width: 34px; min-height: 34px; padding: 0; border-radius: 999px; box-shadow: none;
}
.vk-bubble .vk-alt { background: transparent; color: #f2f2f2; box-shadow: none; }
.vk-bubble .vk-alt:hover { background: rgba(255, 255, 255, 0.10); }
.vk-alt-hint { font-size: 9px; color: #9ad9f7; padding: 0 5px 0 3px; }
.vk-alt-selected { background: #9ad9f7; color: #0b0c0e; box-shadow: none; }
.vk-bubble .vk-alt-selected { background: #9ad9f7; color: #0b0c0e; }
.vk-toolbar-drag { color: inherit; opacity: 0.55; padding: 0; min-width: 0; }
.vk-settings-title { font-size: 18px; font-weight: bold; }
.vk-settings-section { font-weight: 600; color: #2a7389; margin-top: 6px; }
.vk-mod-active { background: #e0a030; color: #14323d; }
.vk-settings-preview {
    background: #cfe3ea; color: #0e232b; padding: 8px 12px;
}
.vk-provider-title { font-weight: bold; font-size: 12px; color: #e6f4f8; }
.vk-provider-row {
    background: transparent; color: #e6f4f8; border: none; box-shadow: none;
    padding: 2px 8px; min-height: 20px; font-size: 13px; border-radius: 6px;
}
.vk-provider-row:hover { background: #1f5d70; }
.vk-provider-row.vk-provider-active { background: #e0a030; color: #14323d; font-weight: bold; }
.vk-provider-status { font-size: 11px; color: #ffd27d; }
popover.vk-provider-popover > contents {
    background: #0e232b; color: #e6f4f8; border: 1px solid #2a7389; padding: 4px;
}
.vk-provider-popover .vk-chip { min-height: 24px; padding: 1px 10px; }
.vk-settings-marker { color: #7fa3ad; font-size: 12px; }
.vk-settings-marker-modified { color: #e0a030; font-weight: bold; }
.vk-settings-note { font-size: 12px; opacity: 0.78; }
.vk-position-preview { border-radius: 8px; background: alpha(currentColor, 0.06); }
.vk-layout-editor-key {
    min-width: 34px; min-height: 32px; padding: 2px 6px; font-size: 14px; border-radius: 6px;
}
.vk-layout-editor-key.vk-editor-selected { background: #e0a030; color: #14323d; }
.vk-layout-editor-key.vk-editor-drop { box-shadow: 0 0 0 2px #e0a030 inset; }
.vk-layout-row { border-radius: 6px; padding: 2px; }
"#;

pub(crate) fn install_css() {
    let provider = CssProvider::new();
    provider.load_from_string(CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

pub(crate) fn install_dynamic_css() -> CssProvider {
    let provider = CssProvider::new();
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
    }
    provider
}
