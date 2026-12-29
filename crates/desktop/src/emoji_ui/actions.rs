use super::*;

/// Apply an emoji control/item action and rebuild the rows.
pub fn handle_action(state: &Rc<RefCell<KeyboardApp>>, action: EmojiAction) {
    if let EmojiAction::Pick { glyph, emoji } = action {
        pick(state, &glyph, emoji);
        return;
    }
    let mut st = state.borrow_mut();
    match action {
        EmojiAction::Group(group) => {
            if !emoji::groups().iter().any(|entry| entry.0 == group) {
                return;
            }
            set_view(&mut st, EmojiView::Category(group));
            st.set_status("");
            let items = view_items(&st);
            emit_view(&mut st, &items);
        }
        EmojiAction::Favorites => {
            set_view(&mut st, EmojiView::Favorites);
            st.set_status("");
            let items = view_items(&st);
            emit_view(&mut st, &items);
        }
        EmojiAction::Recent => {
            set_view(&mut st, EmojiView::Recent);
            st.set_status("");
            let items = view_items(&st);
            emit_view(&mut st, &items);
        }
        EmojiAction::Search => {
            start_search(&mut st);
        }
        EmojiAction::Skin => {
            st.emoji_skin_tone = (st.emoji_skin_tone + 1) % 6;
            let tone = st.emoji_skin_tone;
            st.emit(&format!(
                "VKBD emoji skin={} glyph=\"{}\"",
                tone,
                skin_badge(tone)
            ));
        }
        EmojiAction::FavoriteMode => {
            st.emoji_favorite_mode = !st.emoji_favorite_mode;
            let on = u8::from(st.emoji_favorite_mode);
            st.emit(&format!("VKBD emoji favorite_mode={on}"));
        }
        EmojiAction::Prev | EmojiAction::Next => {
            let items = view_items(&st);
            let pages = page_count(items.len());
            let current = st.emoji_page.min(pages - 1);
            st.emoji_page = if matches!(action, EmojiAction::Prev) {
                current.saturating_sub(1)
            } else {
                (current + 1).min(pages - 1)
            };
            emit_view(&mut st, &items);
        }
        EmojiAction::Pick { .. } => return,
    }
    drop(st);
    crate::rows::request_rebuild(state);
}

/// Remember one emoji pick: a non-zero global tone overrides the saved tone
/// (so cycling the skin key affects previously used emoji too), while tone 0
/// keeps the tone pinned from the long-press popup.
pub(crate) fn apply_pick_skin(prefs: &mut EmojiPrefs, glyph: &str, tone: u8) {
    if tone > 0 {
        let _ = prefs.set_skin(glyph, usize::from(tone));
    }
    prefs.add_recent(&emoji::base_glyph(glyph));
}

pub(crate) fn pick(state: &Rc<RefCell<KeyboardApp>>, glyph: &str, is_emoji: bool) {
    let mut prefs = EmojiPrefs::load();
    let mut rebuilt = false;
    let st = state.borrow();
    let tone = st.emoji_skin_tone;
    if st.emoji_favorite_mode {
        let favorited = prefs.toggle_favorite(glyph);
        let saved = prefs.save();
        st.emit(&emoji_favorite_log(favorited, prefs.favorites.len(), saved));
        drop(st);
        crate::rows::request_rebuild(state);
        return;
    }
    if is_emoji {
        apply_pick_skin(&mut prefs, glyph, tone);
    }
    let saved = prefs.save();
    let resolved = if is_emoji {
        prefs.resolve(glyph)
    } else {
        glyph.to_string()
    };
    st.emit(&emoji_pick_log(
        resolved.chars().count(),
        tone,
        !is_emoji,
        saved,
        false,
    ));
    if is_emoji && tone > 0 {
        // Grid keys show the resolved glyph, so a chosen tone updates the
        // current category, search, recents or favorites view.
        rebuilt = true;
    } else if !is_emoji {
        rebuilt = true;
    }
    drop(st);
    if is_emoji && emoji::needs_paste_fallback(&resolved) {
        // ZWJ sequences, subdivision flags and keycaps are pasted through the
        // clipboard so toolkits do not split or drop them (K5).
        crate::edit::paste_long(state, &resolved);
    } else {
        crate::rows::press_text(state, &resolved);
    }
    if rebuilt {
        crate::rows::request_rebuild(state);
    }
}

/// Pick a skin tone from the long-press popup: tone 0 clears the saved tone
/// (default glyph), 1..=5 stores that variant for the emoji, then the
/// resolved glyph is typed and the page is rebuilt so the key shows it.
pub(crate) fn pick_skin(state: &Rc<RefCell<KeyboardApp>>, base: &str, tone: u8) {
    let mut prefs = EmojiPrefs::load();
    let _ = prefs.set_skin(base, usize::from(tone));
    prefs.add_recent(base);
    let saved = prefs.save();
    let resolved = prefs.resolve(base);
    state.borrow().emit(&emoji_pick_log(
        resolved.chars().count(),
        tone,
        false,
        saved,
        true,
    ));
    if emoji::needs_paste_fallback(&resolved) {
        crate::edit::paste_long(state, &resolved);
    } else {
        crate::rows::press_text(state, &resolved);
    }
    crate::rows::request_rebuild(state);
}
