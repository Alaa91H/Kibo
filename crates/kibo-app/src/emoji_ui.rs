// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
// SPDX-FileCopyrightText: KBoard contributors (https://github.com/DevL0rd/KBoard)
// Source: KBoard emoji picker behavior (`src/emoji/` and emoji UI), commit
// 5988781c8ad207cbcb4b1868e92897cb771ff18c (GPL-3.0-only; see
// THIRD_PARTY_NOTICES.md). Rust UI state for Kibo; no KBoard code copied.
//! In-keyboard emoji browser (KBoard port Phase K5 UI).
//!
//! The emoji page stays inside the non-focusable keyboard window:
//! - Top: the 32 curated popular emoji (the original fixed grid);
//! - Category: cycles through the nine Unicode groups, 32 per page;
//! - Favorites and Recent come from `emoji-user.json`;
//! - Kaomoji lists the ported kaomoji collection;
//! - Search switches temporarily to the letters page to type a query (no
//!   keystroke content is logged), then shows English/Arabic results and
//!   falls back to kaomoji when no emoji matches.
//!
//! The skin key cycles the default tone (0..=5). Picking an emoji stores the
//! chosen tone for that emoji (tone 0 clears its saved tone) and remembers it
//! as recent. The favorite-mode key toggles favorite mode; while it is on
//! (`Fav✓`), picks toggle favorites instead of typing, and leaving the emoji
//! page or hiding the keyboard turns it off.

use std::cell::RefCell;
use std::rc::Rc;

use kibo_core::emoji::{self, EmojiPrefs};
use kibo_core::pages::EMOJI_ROWS;

use crate::app::{KeyboardApp, Page, escape};

/// Emoji shown per page (eight columns, four rows).
pub(crate) const PAGE_SIZE: usize = 32;
/// Longest search query accepted in the in-keyboard search.
const MAX_QUERY_CHARS: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmojiView {
    Top,
    Favorites,
    Recent,
    Kaomoji,
    Category(String),
    Search(String),
}

impl EmojiView {
    fn name(&self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Favorites => "favorites",
            Self::Recent => "recent",
            Self::Kaomoji => "kaomoji",
            Self::Category(_) => "category",
            Self::Search(_) => "search",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmojiAction {
    Top,
    Category,
    Favorites,
    Recent,
    Kaomoji,
    Search,
    Skin,
    FavoriteMode,
    Prev,
    Next,
    Pick { glyph: String, emoji: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmojiItem {
    /// Glyph or kaomoji text stored in prefs and shown on the key.
    pub glyph: String,
    /// Base glyph used for skin lookup (same as `glyph` for kaomoji).
    pub base: String,
    pub emoji: bool,
}

fn is_kaomoji_text(text: &str) -> bool {
    emoji::kaomoji_categories()
        .iter()
        .any(|cat| cat.items.iter().any(|(item, _)| item == text))
}

fn emoji_item(glyph: &str, prefs: &EmojiPrefs) -> EmojiItem {
    EmojiItem {
        glyph: prefs.resolve(glyph),
        base: glyph.to_string(),
        emoji: !is_kaomoji_text(glyph),
    }
}

fn kaomoji_item(text: &str) -> EmojiItem {
    EmojiItem {
        glyph: text.to_string(),
        base: text.to_string(),
        emoji: false,
    }
}

/// All items for the active view, in display order.
pub fn view_items(st: &KeyboardApp) -> Vec<EmojiItem> {
    let prefs = EmojiPrefs::load();
    match &st.emoji_view {
        EmojiView::Top => EMOJI_ROWS
            .iter()
            .flat_map(|row| row.iter())
            .map(|glyph| emoji_item(glyph, &prefs))
            .collect(),
        EmojiView::Favorites => prefs
            .favorites
            .iter()
            .filter(|glyph| !glyph.is_empty())
            .map(|glyph| emoji_item(glyph, &prefs))
            .collect(),
        EmojiView::Recent => prefs
            .recent
            .iter()
            .filter(|glyph| !glyph.is_empty())
            .map(|glyph| emoji_item(glyph, &prefs))
            .collect(),
        EmojiView::Kaomoji => emoji::kaomoji_categories()
            .iter()
            .flat_map(|cat| cat.items.iter().map(|(text, _)| kaomoji_item(text)))
            .collect(),
        EmojiView::Category(group) => emoji::by_group(group)
            .into_iter()
            .map(|entry| emoji_item(&entry.glyph, &prefs))
            .collect(),
        EmojiView::Search(query) => {
            let found = emoji::search(query, emoji::SEARCH_LIMIT);
            if !found.is_empty() {
                found
                    .into_iter()
                    .map(|entry| emoji_item(&entry.glyph, &prefs))
                    .collect()
            } else {
                emoji::search_kaomoji(query, emoji::SEARCH_LIMIT)
                    .into_iter()
                    .map(|(text, _)| kaomoji_item(text))
                    .collect()
            }
        }
    }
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

fn emit_view(st: &mut KeyboardApp, items: &[EmojiItem]) {
    let pages = page_count(items.len());
    let page = st.emoji_page.min(pages - 1);
    let mut line = format!(
        "KIBO emoji view={} items={} page={}/{}",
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

fn category_display(group: &str) -> String {
    emoji::groups()
        .iter()
        .find(|g| g.0 == group)
        .map(|g| match crate::i18n::Lang::detect() {
            crate::i18n::Lang::Ar => g.3.to_string(),
            crate::i18n::Lang::En => g.1.clone(),
        })
        .unwrap_or_else(|| group.to_string())
}

fn set_view(st: &mut KeyboardApp, view: EmojiView) {
    st.emoji_view = view;
    st.emoji_page = 0;
}

fn start_search(st: &mut KeyboardApp) {
    st.emoji_query_active = true;
    st.emoji_query.clear();
    let prompt = format!("{}{}", st.strings.emoji_search_prompt, st.emoji_query);
    st.set_page(Page::Letters);
    st.set_status(&prompt);
    st.emit("KIBO emoji search_start");
}

/// Apply an emoji control/item action and rebuild the rows.
pub fn handle_action(state: &Rc<RefCell<KeyboardApp>>, action: EmojiAction) {
    if let EmojiAction::Pick { glyph, emoji } = action {
        pick(state, &glyph, emoji);
        return;
    }
    let mut st = state.borrow_mut();
    match action {
        EmojiAction::Top => {
            set_view(&mut st, EmojiView::Top);
            st.set_status("");
            let items = view_items(&st);
            emit_view(&mut st, &items);
        }
        EmojiAction::Category => {
            let groups = emoji::groups();
            let next = match &st.emoji_view {
                EmojiView::Category(current) => groups
                    .iter()
                    .position(|g| &g.0 == current)
                    .map(|idx| (idx + 1) % groups.len())
                    .unwrap_or(0),
                _ => 0,
            };
            if let Some(group) = groups.get(next) {
                let group_id = group.0.clone();
                let msg = category_display(&group_id);
                set_view(&mut st, EmojiView::Category(group_id));
                let items = view_items(&st);
                emit_view(&mut st, &items);
                st.set_status(&msg);
            }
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
        EmojiAction::Kaomoji => {
            set_view(&mut st, EmojiView::Kaomoji);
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
                "KIBO emoji skin={} glyph=\"{}\"",
                tone,
                skin_badge(tone)
            ));
        }
        EmojiAction::FavoriteMode => {
            st.emoji_favorite_mode = !st.emoji_favorite_mode;
            let on = u8::from(st.emoji_favorite_mode);
            st.emit(&format!("KIBO emoji favorite_mode={on}"));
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

fn pick(state: &Rc<RefCell<KeyboardApp>>, glyph: &str, is_emoji: bool) {
    let mut prefs = EmojiPrefs::load();
    let mut rebuilt = false;
    let st = state.borrow();
    let tone = st.emoji_skin_tone;
    if st.emoji_favorite_mode {
        let favorited = prefs.toggle_favorite(glyph);
        let saved = prefs.save();
        st.emit(&format!(
            "KIBO emoji favorite glyph=\"{}\" favorited={} entries={} saved={}",
            escape(glyph),
            u8::from(favorited),
            prefs.favorites.len(),
            u8::from(saved)
        ));
        drop(st);
        crate::rows::request_rebuild(state);
        return;
    }
    if is_emoji {
        // Tone 0 removes a saved tone so picking with the default skin clears it.
        let _ = prefs.set_skin(glyph, usize::from(tone));
        prefs.add_recent(glyph);
    }
    let saved = prefs.save();
    let resolved = if is_emoji {
        prefs.resolve(glyph)
    } else {
        glyph.to_string()
    };
    st.emit(&format!(
        "KIBO emoji pick glyph=\"{}\" resolved=\"{}\" skin={} kaomoji={} saved={}",
        escape(glyph),
        escape(&resolved),
        tone,
        u8::from(!is_emoji),
        u8::from(saved)
    ));
    if st.emoji_view == EmojiView::Favorites || st.emoji_view == EmojiView::Recent {
        // Skin changes can change the displayed glyph in these views.
        rebuilt = tone > 0 || !is_emoji;
    }
    drop(st);
    crate::rows::press_text(state, &resolved);
    if rebuilt {
        crate::rows::request_rebuild(state);
    }
}

fn update_query_prompt(st: &mut KeyboardApp) {
    let prompt = format!("{}{}", st.strings.emoji_search_prompt, st.emoji_query);
    st.set_status(&prompt);
}

/// Handle a text key while the emoji search query is active. Returns true
/// when the key was consumed by the query.
pub fn handle_query_text(state: &Rc<RefCell<KeyboardApp>>, raw: &str) -> bool {
    let mut st = state.borrow_mut();
    if !st.emoji_query_active {
        return false;
    }
    let text = kibo_core::digits::latin_digits(&crate::rows::clean_key_text(raw));
    if text.is_empty() {
        return true;
    }
    if st.emoji_query.chars().count() + text.chars().count() > MAX_QUERY_CHARS {
        return true;
    }
    if text == " " && st.emoji_query.is_empty() {
        return true;
    }
    st.emoji_query.push_str(&text);
    update_query_prompt(&mut st);
    true
}

/// Handle a control key while the emoji search query is active. Returns true
/// when the key was consumed (all controls are consumed during a query).
pub fn handle_query_control(
    state: &Rc<RefCell<KeyboardApp>>,
    key: kibo_platform::inject::ControlKey,
) -> bool {
    use kibo_platform::inject::ControlKey;
    let mut st = state.borrow_mut();
    if !st.emoji_query_active {
        return false;
    }
    match key {
        ControlKey::Backspace => {
            st.emoji_query.pop();
            update_query_prompt(&mut st);
            true
        }
        ControlKey::Escape => {
            st.emoji_query_active = false;
            st.emoji_query.clear();
            st.set_page(Page::Emoji);
            st.emit("KIBO emoji search cancelled");
            drop(st);
            crate::rows::request_rebuild(state);
            true
        }
        ControlKey::Enter => {
            let query = st.emoji_query.trim().to_string();
            let chars = query.chars().count();
            st.emoji_query_active = false;
            st.emoji_query.clear();
            st.set_page(Page::Emoji);
            if query.is_empty() {
                set_view(&mut st, EmojiView::Top);
            } else {
                set_view(&mut st, EmojiView::Search(query));
            }
            let items = view_items(&st);
            st.emit(&format!(
                "KIBO emoji search query_chars={chars} results={}",
                items.len()
            ));
            emit_view(&mut st, &items);
            drop(st);
            crate::rows::request_rebuild(state);
            true
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_count_rounds_up_and_keeps_one_page_for_empty() {
        assert_eq!(page_count(0), 1);
        assert_eq!(page_count(1), 1);
        assert_eq!(page_count(PAGE_SIZE), 1);
        assert_eq!(page_count(PAGE_SIZE + 1), 2);
        assert_eq!(page_count(200), 7);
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
    fn kaomoji_detection_separates_kaomoji_from_emoji() {
        assert!(is_kaomoji_text("(╯°□°)╯︵ ┻━┻") || is_kaomoji_text("¯\\_(ツ)_/¯"));
        assert!(!is_kaomoji_text("😀"));
        assert!(!is_kaomoji_text("❤"));
    }
}
