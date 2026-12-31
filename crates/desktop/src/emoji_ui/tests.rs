use super::*;

#[test]
fn page_count_rounds_up_and_keeps_one_page_for_empty() {
    let emoji_view = EmojiView::Category("smileys".into());
    assert_eq!(view_page_count(&emoji_view, 0), 1);
    assert_eq!(view_page_count(&emoji_view, 1), 1);
    assert_eq!(view_page_count(&emoji_view, PAGE_SIZE), 1);
    assert_eq!(view_page_count(&emoji_view, PAGE_SIZE + 1), 2);
    assert_eq!(view_page_count(&emoji_view, 200), 7);
    let kaomoji_view = EmojiView::Kaomoji("classic".into());
    assert_eq!(view_page_count(&kaomoji_view, KAOMOJI_PAGE_SIZE), 1);
    assert_eq!(view_page_count(&kaomoji_view, KAOMOJI_PAGE_SIZE + 1), 2);
}

#[test]
fn skin_badges_cover_all_six_tones() {
    assert_eq!(skin_badge(0), "");
    assert_eq!(skin_badge(1), "🏻");
    assert_eq!(skin_badge(2), "🏼");
    assert_eq!(skin_badge(3), "🏽");
    assert_eq!(skin_badge(4), "🏾");
    assert_eq!(skin_badge(5), "🏿");
}

#[test]
fn global_tone_overrides_previous_pick_and_zero_keeps_pinned_tone() {
    let mut prefs = EmojiPrefs::default();
    apply_pick_skin(&mut prefs, "👍", 3);
    assert_eq!(prefs.resolve("👍"), "👍🏽");
    // Cycling the global skin key and picking again changes the stored tone.
    apply_pick_skin(&mut prefs, "👍", 1);
    assert_eq!(prefs.resolve("👍"), "👍🏻");
    // With the default global tone, a popup-pinned tone stays.
    assert!(prefs.set_skin("👍", 5));
    apply_pick_skin(&mut prefs, "👍", 0);
    assert_eq!(prefs.resolve("👍"), "👍🏿");
    // Skin options still start with the base glyph for grouped display.
    let options = skin_options("👍🏿");
    assert_eq!(options[0], "👍");
    assert_eq!(options.len(), 6);
}

#[test]
fn skin_options_include_default_and_five_tones() {
    let options = skin_options("👍");
    assert_eq!(options.len(), 6);
    assert_eq!(options[0], "👍");
    assert_eq!(options[1], "👍🏻");
    assert_eq!(options[5], "👍🏿");
    assert_eq!(skin_options("👍🏽")[0], "👍");
    assert_eq!(skin_options("👍🏽").len(), 6);
    assert!(skin_options("😀").is_empty());
    assert!(skin_options("not-an-emoji").is_empty());
}

#[test]
fn emoji_tabs_highlight_the_active_group_and_toggles() {
    let view = EmojiView::Category("smileys".into());
    assert!(is_tab_action(&EmojiAction::FavoriteMode));
    assert!(!is_tab_action(&EmojiAction::Pick {
        glyph: "😀".into(),
        emoji: true,
    }));
    assert!(is_active_tab(
        &EmojiAction::Group("smileys".into()),
        &view,
        0,
        false
    ));
    assert!(!is_active_tab(
        &EmojiAction::Group("food".into()),
        &view,
        0,
        false
    ));
    assert!(is_active_tab(
        &EmojiAction::Recent,
        &EmojiView::Recent,
        0,
        false
    ));
    assert!(is_active_tab(
        &EmojiAction::Search,
        &EmojiView::Search("cat".into()),
        0,
        false
    ));
    assert!(is_active_tab(&EmojiAction::Skin, &view, 2, false));
    assert!(!is_active_tab(&EmojiAction::Skin, &view, 0, false));
    assert!(is_active_tab(&EmojiAction::FavoriteMode, &view, 0, true));
}

#[test]
fn known_emoji_accepts_emoji_and_skins_and_rejects_symbols() {
    assert!(known_emoji("😀"));
    assert!(known_emoji("👋🏽"));
    assert!(known_emoji("👋"));
    assert!(!known_emoji("(╯°□°)╯︵ ┻━┻"));
    assert!(!known_emoji("ツ"));
    assert!(!known_emoji("★"));
}

#[test]
fn emoji_glyph_check_accepts_skin_popup_options_only() {
    assert!(is_emoji_glyph("👍"));
    assert!(is_emoji_glyph("👍🏽"));
    assert!(!is_emoji_glyph("ى"));
    assert!(!is_emoji_glyph("ئ"));
    assert!(!is_emoji_glyph("ٱ"));
}

#[test]
fn gif_copy_status_only_updates_the_current_gif_results() {
    let copied = gif_copy_status(true, false, true, true, "Copy GIF", "GIF copy failed");
    assert_eq!(copied.as_deref(), Some("Copy GIF"));
    let failed = gif_copy_status(true, false, true, false, "Copy GIF", "GIF copy failed");
    assert_eq!(failed.as_deref(), Some("GIF copy failed"));
    assert!(gif_copy_status(false, false, true, true, "Copy GIF", "GIF copy failed").is_none());
    assert!(gif_copy_status(true, true, true, true, "Copy GIF", "GIF copy failed").is_none());
    assert!(gif_copy_status(true, false, false, true, "Copy GIF", "GIF copy failed").is_none());
}
