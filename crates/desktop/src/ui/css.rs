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
    let fit_font = ((font as f32) * 0.76).round() as i32;
    let fit_font = fit_font.clamp(11, 26);
    let glyph_font = (font + 5).clamp(20, 32);
    // A single family is required: GTK CSS does not parse a comma-separated
    // font-family list and silently fell back to the text font, which drew
    // monochrome DejaVu symbols for emoji it knew. The bundled Noto Color
    // Emoji font is registered at startup (`emoji_font::register`).
    let emoji_families = format!("\"{}\"", crate::emoji_font::EMOJI_FONT_FAMILY);
    let clip_font = (font - 5).clamp(12, 18);
    let search_font = (font - 6).clamp(12, 16);
    let kaomoji_font = (font - 7).clamp(11, 16);
    let utility_font = (font - 8).clamp(10, 14);
    let bottom_tab_font = (font - 4).clamp(13, 17);
    let mut css = format!(
        ".vk-key {{ font-size: {font}px; padding: 0 4px; }}\n.vk-key.vk-key-fit {{ font-size: {fit_font}px; padding: 0 2px; }}\n.vk-key label {{ padding: 0; min-height: 0; }}\n.vk-key-hint {{ font-size: {hint_size}px; padding: 0; margin: 0; min-height: 0; opacity: 0.72; }}\n.vk-key.vk-lang-key {{ font-size: {lang_font}px; padding: 0 2px; }}\n.vk-key, .vk-chip, .vk-suggest {{ border-radius: {radius}px; }}\n.vk-key.vk-key-pill, .vk-key.vk-alt, .vk-key.vk-alt-selected {{ border-radius: 999px; }}\n.vk-key.vk-key-two-line {{ font-size: {two_line_font}px; line-height: 0.92; padding: 0 2px; }}\n.vk-key.vk-key-special {{ background: #3d5a63; color: #f2f7f8; }}\n.vk-key.vk-key-glyph {{ font-size: {glyph_font}px; }}\n.vk-key.vk-key-special:hover {{ background: #4b6c76; }}\n.vk-key.vk-key-special:active {{ background: #5d828e; }}\n.vk-key.vk-key-special.vk-key-active {{ background: #9ad9f7; color: #0b0c0e; }}\n.vk-key, .vk-chip, .vk-suggest {{ transition-property: background, color; transition-duration: 120ms; transition-timing-function: ease-out; }}\n.vk-key.vk-emoji-key, .vk-key.vk-emoji-tab, .vk-emoji-glyph {{ font-family: {emoji_families}; }}\n.vk-suggest.vk-emoji-glyph {{ font-size: 20px; }}\n.vk-key.vk-alt.vk-emoji-glyph {{ font-size: {emoji_font}px; padding: 2px 6px; }}\n.vk-key.vk-emoji-key {{ font-size: {emoji_font}px; padding: 0 2px; background: transparent; box-shadow: none; }}\n.vk-key.vk-emoji-key:hover {{ background: rgba(255, 255, 255, 0.09); }}\n.vk-key.vk-emoji-key:active {{ background: rgba(224, 160, 48, 0.35); }}\n.vk-key.vk-emoji-tab {{ font-size: {tab_font}px; padding: 0; background: transparent; box-shadow: none; }}\n.vk-key.vk-emoji-tab:hover {{ background: rgba(255, 255, 255, 0.09); }}\n.vk-key.vk-emoji-tab.vk-tab-active {{ background: rgba(255, 255, 255, 0.10); box-shadow: inset 0 -3px 0 #9ad9f7; }}\n.vk-key.vk-clip-card {{ font-size: {clip_font}px; }}\n.vk-key.vk-search-bar {{ font-size: {search_font}px; }}\n.vk-key.vk-kaomoji-key {{ font-size: {kaomoji_font}px; }}\n.vk-key.vk-emoji-bottom-tab {{ font-size: {bottom_tab_font}px; }}\n.vk-key.vk-emoji-bottom-tab.vk-emoji-glyph {{ font-size: {emoji_font}px; }}\n.vk-key.vk-edit-utility {{ font-size: {utility_font}px; }}\n.vk-alt-hint {{ font-size: {hint_size}px; color: {hint_color}; }}\n",
        tab_font = (font - 3).clamp(14, 20)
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
             .vk-translate-window { background-color: #eef3f5; }\n\
             .vk-translate-pill { background: #22768d; color: #ffffff; }\n\
             .vk-translate-pill:hover { background: #2b88a2; }\n\
             .vk-translate-swap { background: transparent; color: #14323d; }\n\
             .vk-translate-swap:hover { background: rgba(14, 35, 43, 0.08); }\n\
             .vk-translate-round { background: #14323d; color: #ffffff; }\n\
             .vk-translate-round:hover { background: #1f4a5a; }\n\
             .vk-translate-ghost { background: transparent; color: #14323d; }\n\
             .vk-translate-ghost:hover { background: rgba(14, 35, 43, 0.08); }\n\
             .vk-translate-meta-chip { background: #dbe9ef; color: #14323d; }\n\
             .vk-translate-meta-chip:hover { background: #cfe3ea; }\n\
             .vk-translate { background: #dde9ee; }\n\
             .vk-translate-target { background: #cfe3ea; color: #0e232b; }\n\
             .vk-translate-target:hover { background: #b9d6e0; }\n\
             .vk-translate-run { background: #e0a030; color: #14323d; }\n\
             .vk-translate-run:hover { background: #efb64f; }\n\
             .vk-translate-entry { background: #ffffff; color: #0e232b; border-color: #b9d6e0; }\n\
             .vk-translate-entry:focus { border-color: #e0a030; }\n\
             .vk-consent { background: #f0d9a8; color: #6b552f; }\n\
             .vk-key.vk-emoji-key:hover, .vk-key.vk-emoji-tab:hover { background: rgba(14, 35, 43, 0.08); }\n\
             .vk-key.vk-emoji-tab.vk-tab-active { background: rgba(14, 35, 43, 0.08); color: #14323d; box-shadow: inset 0 -3px 0 #e0a030; }\n\
             .vk-key.vk-emoji-tab:hover { background: rgba(14, 35, 43, 0.06); }\n\
             .vk-key.vk-page-title, .vk-key.vk-section-label, .vk-key.vk-clip-spacer,\n\
             .vk-key.vk-clip-empty, .vk-key.vk-page-title:hover, .vk-key.vk-section-label:hover,\n\
             .vk-key.vk-clip-spacer:hover, .vk-key.vk-clip-empty:hover,\n\
             .vk-key.vk-emoji-letter-tab, .vk-key.vk-emoji-letter-tab:hover,\n\
             .vk-key.vk-emoji-page-key, .vk-key.vk-emoji-page-key:hover,\n\
             .vk-key.vk-kaomoji-key, .vk-key.vk-kaomoji-key:hover,\n\
             .vk-key.vk-edit-utility, .vk-key.vk-edit-utility:hover { background: transparent; color: #14323d; }\n\
             .vk-key.vk-section-label, .vk-key.vk-clip-empty, .vk-key.vk-clip-chip,\n\
             .vk-key.vk-page-chip, .vk-key.vk-search-bar, .vk-key.vk-kaomoji-chip,\n\
             .vk-key.vk-edit-utility { color: #14323d; }\n\
             .vk-key.vk-clip-chip, .vk-key.vk-search-bar, .vk-key.vk-kaomoji-chip,\n\
             .vk-key.vk-emoji-bottom-tab, .vk-key.vk-emoji-clock, .vk-key.vk-clip-icon,\n\
             .vk-key.vk-edit-arrow, .vk-key.vk-edit-big { background: #cfe3ea; color: #0e232b; }\n\
             .vk-key.vk-clip-chip:hover, .vk-key.vk-search-bar:hover,\n\
             .vk-key.vk-kaomoji-chip:hover, .vk-key.vk-emoji-bottom-tab:hover,\n\
             .vk-key.vk-emoji-clock:hover, .vk-key.vk-clip-icon:hover,\n\
             .vk-key.vk-edit-arrow:hover, .vk-key.vk-edit-big:hover { background: #b9d6e0; }\n\
             .vk-key.vk-kaomoji-chip.vk-tab-active, .vk-key.vk-emoji-bottom-tab.vk-tab-active,\n\
             .vk-key.vk-emoji-clock.vk-tab-active { background: #e0a030; color: #14323d; }\n\
             .vk-key.vk-clip-menu-item { background: transparent; color: #0e232b; }\n\
             .vk-key.vk-clip-menu-item:hover { background: rgba(14, 35, 43, 0.08); }\n\
             .vk-key.vk-clip-card { background: #dbe9ef; color: #0e232b; }\n\
             .vk-key.vk-clip-card:hover { background: #cfe3ea; }\n\
             .vk-key.vk-clip-card.vk-key-otp { background: #f0d9a8; color: #6b552f; }\n\
             .vk-key.vk-clip-card.vk-key-otp:hover { background: #e6cb8e; }\n\
             .vk-key.vk-key-paused { background: #f0d9a8; color: #6b552f; }\n\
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
    if light {
        css.push_str(
            ".vk-style-title { color: rgba(14, 35, 43, 0.70); }\n\
             .vk-key.vk-style-item.vk-style-active { background: rgba(224, 160, 48, 0.20); color: #14323d; }\n\
             .vk-style-check { color: #8a4b00; }\n",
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
.vk-key.vk-clip-card { background: #1e1e22; color: #f2f2f2; padding: 6px 12px; }
.vk-key.vk-clip-card:hover { background: #2c2c32; }
.vk-key.vk-clip-card.vk-key-otp { background: #4a355f; color: #ffd27d; }
.vk-key.vk-clip-card.vk-key-otp:hover { background: #5b4275; }
.vk-key.vk-clip-spacer, .vk-key.vk-page-title, .vk-key.vk-section-label,
.vk-key.vk-clip-empty, .vk-key.vk-clip-spacer:hover, .vk-key.vk-page-title:hover,
.vk-key.vk-section-label:hover, .vk-key.vk-clip-empty:hover { background: transparent; box-shadow: none; }
.vk-key.vk-page-title { color: #f2f2f2; font-weight: 700; padding: 0 10px; }
.vk-key.vk-section-label { color: rgba(242, 242, 242, 0.68); padding: 0 12px; }
.vk-key.vk-clip-empty { color: rgba(242, 242, 242, 0.72); padding: 12px 18px; }
.vk-key.vk-clip-chip { background: #1e1e22; color: #f2f2f2; border-radius: 999px; padding: 0 12px; font-size: 12px; }
.vk-key.vk-clip-chip:hover { background: #2c2c32; }
.vk-key.vk-clip-icon { background: #1e1e22; color: #f2f2f2; border-radius: 999px; padding: 0; }
.vk-key.vk-clip-icon:hover { background: #2c2c32; }
.vk-key.vk-clip-menu-item { background: transparent; color: #f2f2f2; border-radius: 12px; padding: 0 12px; }
.vk-key.vk-clip-menu-item:hover { background: rgba(255, 255, 255, 0.10); }
.vk-bubble.vk-clip-menu { padding: 8px; border-radius: 20px; }
.vk-style-title { font-size: 13px; font-weight: 600; color: rgba(242, 242, 242, 0.72); padding: 0 10px 2px 10px; }
.vk-key.vk-style-item { font-size: 15px; min-height: 0; }
.vk-key.vk-style-item.vk-style-active { background: rgba(154, 217, 247, 0.14); color: #9ad9f7; }
.vk-style-check { color: #9ad9f7; font-weight: 700; }
.vk-key.vk-search-bar { background: #1e1e22; color: rgba(242, 242, 242, 0.78); border-radius: 999px; padding: 0 16px; }
.vk-key.vk-search-bar:hover { background: #25252a; }
.vk-key.vk-emoji-clock { background: #1e1e22; color: #f2f2f2; border-radius: 999px; padding: 0; }
.vk-key.vk-emoji-clock:hover { background: #2c2c32; }
.vk-key.vk-emoji-clock.vk-tab-active { background: #9ad9f7; color: #0b0c0e; }
.vk-key.vk-emoji-bottom-tab { background: #1e1e22; color: #f2f2f2; border-radius: 999px; padding: 0; }
.vk-key.vk-emoji-bottom-tab:hover { background: #2c2c32; }
.vk-key.vk-emoji-bottom-tab.vk-tab-active { background: #9ad9f7; color: #0b0c0e; }
.vk-key.vk-emoji-letter-tab { background: transparent; color: #f2f2f2; padding: 0 6px; }
.vk-key.vk-emoji-letter-tab:hover { background: rgba(255, 255, 255, 0.08); }
.vk-key.vk-emoji-page-key { background: transparent; color: #f2f2f2; font-size: 20px; padding: 0; }
.vk-key.vk-emoji-page-key:hover { background: rgba(255, 255, 255, 0.08); }
.vk-key.vk-kaomoji-chip { background: #1e1e22; color: #f2f2f2; border-radius: 999px; padding: 0 12px; font-size: 13px; }
.vk-key.vk-kaomoji-chip:hover { background: #2c2c32; }
.vk-key.vk-kaomoji-chip.vk-tab-active { background: #9ad9f7; color: #0b0c0e; }
.vk-key.vk-kaomoji-key { background: transparent; padding: 0 2px; }
.vk-key.vk-kaomoji-key:hover { background: rgba(255, 255, 255, 0.08); }
.vk-key.vk-page-chip { background: transparent; color: rgba(242, 242, 242, 0.72); padding: 0; font-size: 13px; }
.vk-key.vk-page-chip:hover { background: rgba(255, 255, 255, 0.08); }
.vk-key.vk-edit-big, .vk-key.vk-edit-arrow { background: #1e1e22; color: #f2f2f2; padding: 0; }
.vk-key.vk-edit-big:hover, .vk-key.vk-edit-arrow:hover { background: #2c2c32; }
.vk-key.vk-edit-utility { background: transparent; color: rgba(242, 242, 242, 0.72); border-radius: 999px; padding: 0 6px; }
.vk-key.vk-edit-utility:hover { background: rgba(255, 255, 255, 0.08); }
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
.vk-translate-window { background-color: #070b0d; }
.vk-translate-pill {
    background: #256b80; color: #f2fbfd; border: none; border-radius: 999px;
    font-weight: 700; font-size: 13px; padding: 5px 12px; min-height: 20px; box-shadow: none;
}
.vk-translate-pill:hover { background: #2f7d94; }
.vk-translate-swap {
    background: transparent; color: #e6f4f8; border-radius: 999px; border: none;
    font-size: 16px; padding: 0 2px; min-width: 24px; min-height: 24px; box-shadow: none;
}
.vk-translate-swap:hover { background: rgba(255, 255, 255, 0.10); }
.vk-translate-round {
    background: #1a1d20; color: #ffffff; border: none; border-radius: 999px;
    padding: 0; font-size: 22px; font-weight: 400; min-width: 0; min-height: 0; box-shadow: none;
}
.vk-translate-round:hover { background: #2a2f33; }
.vk-translate-ghost {
    background: transparent; color: #cfe3ea; border: none; border-radius: 999px;
    padding: 0; min-width: 26px; min-height: 26px; font-size: 15px; box-shadow: none;
}
.vk-translate-ghost:hover { background: rgba(255, 255, 255, 0.10); }
.vk-translate-meta-chip {
    background: #14262d; color: #cfe3ea; border: none; border-radius: 999px;
    padding: 2px 8px; min-height: 24px; font-size: 11px; box-shadow: none;
}
.vk-translate-meta-chip:hover { background: #1c343d; }
.vk-translate-entry { background: transparent; }
.vk-page-scroll { background: transparent; border: none; }
.vk-page-scroll scrollbar slider { min-width: 5px; min-height: 24px; border-radius: 999px; background: rgba(255, 255, 255, 0.28); }
.vk-gif-card { font-size: 13px; font-weight: 600; }
.vk-sticker-card { background: #17171b; padding: 4px; border-radius: 12px; }
.vk-sticker-card:hover { background: #26262c; }
window.vk-window.vk-edit-window, window.vk-edit-window { background: transparent; }
.vk-edit-root { background: transparent; }
.vk-edit-card { background: #050607; border-radius: 24px; padding: 16px 18px 10px 18px; }
.vk-edit-title { color: #f2f2f2; font-size: 20px; font-weight: 500; }
.vk-edit-scroll { background: transparent; border: none; }
.vk-edit-scroll scrollbar { background: transparent; }
.vk-edit-scroll scrollbar slider { min-width: 4px; min-height: 20px; border-radius: 999px; background: rgba(255, 255, 255, 0.24); }
textview.vk-edit-input, textview.vk-edit-input text { background: transparent; color: #f2f2f2; font-size: 20px; caret-color: #7cc4ea; }
textview.vk-edit-input text selection { background: rgba(124, 196, 234, 0.35); color: #ffffff; }
.vk-edit-underline { background: #7cc4ea; border-radius: 1px; min-height: 2px; }
.vk-edit-action { background: transparent; color: #9ad9f7; border: none; box-shadow: none; font-size: 16px; padding: 6px 12px; min-height: 30px; border-radius: 999px; }
.vk-edit-action:hover { background: rgba(255, 255, 255, 0.08); }
.vk-edit-cancel { color: #9fb4bd; }
.vk-row-reset { background: transparent; border: none; box-shadow: none; padding: 2px; min-width: 24px; min-height: 24px; color: #9fb4bd; border-radius: 999px; }
.vk-row-reset:hover { background: rgba(255, 255, 255, 0.10); color: #ffffff; }
.vk-resize-handle { background: transparent; }
.vk-color-button { background: transparent; border: none; box-shadow: none; padding: 2px; min-width: 34px; min-height: 24px; }
.vk-color-swatch { border-radius: 6px; border: 1px solid rgba(255, 255, 255, 0.35); }
.vk-color-chip { background: transparent; border: none; box-shadow: none; padding: 2px; min-width: 26px; min-height: 26px; }
.vk-color-chip-fill { border-radius: 999px; border: 1px solid rgba(255, 255, 255, 0.25); }
.vk-color-apply { min-width: 30px; padding: 2px 8px; }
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
