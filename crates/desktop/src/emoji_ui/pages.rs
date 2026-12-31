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
        EmojiView::Kaomoji(category) => kaomoji_items(category),
        EmojiView::Gif(_) | EmojiView::Stickers => Vec::new(),
        // Search covers colored emoji and kaomoji; the glyph check keeps
        // kaomoji text while filtering unsupported emoji.
        EmojiView::Search(query) => {
            let mut found: Vec<EmojiItem> = emoji::search(query, emoji::SEARCH_LIMIT)
                .into_iter()
                .map(|entry| emoji_item(&entry.glyph, &prefs))
                .collect();
            found.extend(
                emoji::search_kaomoji(query, 20)
                    .into_iter()
                    .map(|(text, _)| EmojiItem {
                        glyph: text.clone(),
                        base: text.clone(),
                        emoji: false,
                    }),
            );
            found
        }
    };
    let items = keep_supported(items, &st.window);
    // Kaomoji are drawn with the UI text fonts; hide entries that contain
    // characters the installed fonts cannot draw so no tofu boxes appear.
    if matches!(&st.emoji_view, EmojiView::Kaomoji(_) | EmojiView::Search(_)) {
        items
            .into_iter()
            .filter(|item| item.emoji || crate::emoji_font::text_supported(&st.window, &item.glyph))
            .collect()
    } else {
        items
    }
}

/// Kaomoji items of one category id (falls back to the first category).
fn kaomoji_items(category: &str) -> Vec<EmojiItem> {
    let categories = emoji::kaomoji_categories();
    let selected = categories
        .iter()
        .find(|entry| entry.id == category)
        .or_else(|| categories.first());
    selected
        .map(|entry| {
            entry
                .items
                .iter()
                .map(|(text, _)| EmojiItem {
                    glyph: text.clone(),
                    base: text.clone(),
                    emoji: false,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Localized kaomoji category name used by the category chips and the
/// section label. Arabic has its own Gboard-style names; other locales use
/// the category name from the bundled data file.
pub fn kaomoji_category_name(lang: crate::i18n::Lang, id: &str) -> String {
    if lang == crate::i18n::Lang::Ar {
        let name = match id {
            "classic" => "كلاسيكي",
            "happy" => "ابتسام",
            "love" => "حب",
            "sad" => "حزين",
            "angry" => "غضب",
            "surprise" => "مفاجأة",
            "animals" => "حيوانات",
            "actions" => "أفعال",
            "emoticons" => "رموز كتابية",
            _ => "",
        };
        if !name.is_empty() {
            return name.to_string();
        }
    }
    emoji::kaomoji_categories()
        .iter()
        .find(|entry| entry.id == id)
        .map(|entry| entry.name.clone())
        .unwrap_or_else(|| id.to_string())
}

/// Placeholder label for the emoji search bar (Gboard wording in Arabic
/// and English, the localized search word elsewhere).
pub fn search_placeholder(st: &KeyboardApp) -> String {
    match st.lang {
        crate::i18n::Lang::Ar => "البحث عن رموز إيموجي".to_string(),
        crate::i18n::Lang::En => "Search emoji".to_string(),
        _ => st.strings.emoji_search.to_string(),
    }
}

/// Kaomoji use four columns, so one page shows 16 items (four rows) to keep
/// the page height close to the emoji grid.
pub(crate) const KAOMOJI_PAGE_SIZE: usize = 16;

/// Items per page for one emoji view.
pub(crate) fn page_size(view: &EmojiView) -> usize {
    if matches!(view, EmojiView::Kaomoji(_)) {
        KAOMOJI_PAGE_SIZE
    } else {
        PAGE_SIZE
    }
}

/// Total pages (at least one) for one view.
pub(crate) fn view_page_count(view: &EmojiView, total: usize) -> usize {
    total.div_ceil(page_size(view)).max(1)
}

/// Items for the current page, clamped to the valid range.
pub fn page_items(st: &KeyboardApp) -> Vec<EmojiItem> {
    let items = view_items(st);
    let size = page_size(&st.emoji_view);
    let pages = view_page_count(&st.emoji_view, items.len());
    let page = st.emoji_page.min(pages - 1);
    let start = page * size;
    items.into_iter().skip(start).take(size).collect()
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
    let pages = view_page_count(&st.emoji_view, items.len());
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
