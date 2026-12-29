use super::*;

/// All items for the active view, in display order.
pub fn view_items(st: &KeyboardApp) -> Vec<EmojiItem> {
    let prefs = EmojiPrefs::load();
    let items: Vec<EmojiItem> = match &st.emoji_view {
        EmojiView::Favorites => stored_items(&prefs.favorites, &prefs),
        EmojiView::Recent => stored_items(&prefs.recent, &prefs),
        EmojiView::Category(group) => emoji::by_group(group)
            .into_iter()
            .map(|entry| emoji_item(&entry.glyph, &prefs))
            .collect(),
        // Search returns emoji only; kaomoji stay available through the
        // `kibo emoji` CLI and are not mixed into the colored emoji grid.
        EmojiView::Search(query) => emoji::search(query, emoji::SEARCH_LIMIT)
            .into_iter()
            .map(|entry| emoji_item(&entry.glyph, &prefs))
            .collect(),
    };
    keep_supported(items, &st.window)
}

/// Total pages (at least one) for `total` items.
pub fn page_count(total: usize) -> usize {
    total.div_ceil(PAGE_SIZE).max(1)
}

/// Items for the current page, clamped to the valid range.
pub fn page_items(st: &KeyboardApp) -> Vec<EmojiItem> {
    let items = view_items(st);
    let pages = page_count(items.len());
    let page = st.emoji_page.min(pages - 1);
    let start = page * PAGE_SIZE;
    items.into_iter().skip(start).take(PAGE_SIZE).collect()
}

/// Tone glyph shown on the skin key (empty for the default tone).
pub fn skin_badge(tone: u8) -> &'static str {
    match tone {
        1 => "🏻",
        2 => "🏼",
        3 => "🏽",
        4 => "🏾",
        5 => "🏿",
        _ => "",
    }
}

/// Options for the long-press skin-tone popup of `glyph`: the default glyph
/// (clears a saved tone) followed by the five skin variants. Empty when the
/// emoji has no skin tones.
pub fn skin_options(glyph: &str) -> Vec<String> {
    let skins = emoji::skins(glyph);
    if skins.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(skins.len() + 1);
    out.push(emoji::base_glyph(glyph));
    out.extend(skins.iter().cloned());
    out
}

pub(crate) fn emit_view(st: &mut KeyboardApp, items: &[EmojiItem]) {
    let pages = page_count(items.len());
    let page = st.emoji_page.min(pages - 1);
    let mut line = format!(
        "VKBD emoji view={} items={} page={}/{}",
        st.emoji_view.name(),
        items.len(),
        page + 1,
        pages
    );
    match &st.emoji_view {
        EmojiView::Category(group) => {
            line.push_str(&format!(" group=\"{}\"", escape(group)));
        }
        EmojiView::Search(query) => {
            line.push_str(&format!(" query_chars={}", query.chars().count()));
        }
        _ => {}
    }
    st.emit(&line);
}

/// Localized display name of a category group id (for tooltips/logs).
pub fn group_name(strings: &crate::i18n::Strings, group: &str) -> String {
    let name = match group {
        "smileys" => strings.emoji_group_smileys,
        "people" => strings.emoji_group_people,
        "animals" => strings.emoji_group_animals,
        "food" => strings.emoji_group_food,
        "travel" => strings.emoji_group_travel,
        "activities" => strings.emoji_group_activities,
        "objects" => strings.emoji_group_objects,
        "symbols" => strings.emoji_group_symbols,
        "flags" => strings.emoji_group_flags,
        _ => group,
    };
    name.to_string()
}

pub(crate) fn set_view(st: &mut KeyboardApp, view: EmojiView) {
    st.emoji_view = view;
    st.emoji_page = 0;
}

pub(crate) fn start_search(st: &mut KeyboardApp) {
    st.transient.session_text_mut().start_emoji_query();
    let prompt = format!(
        "{}{}",
        st.strings.emoji_search_prompt,
        st.transient.session_text().emoji_query()
    );
    st.set_page(Page::Letters);
    st.set_status(&prompt);
    st.emit("VKBD emoji search_start");
}
