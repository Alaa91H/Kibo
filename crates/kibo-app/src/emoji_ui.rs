// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
// SPDX-FileCopyrightText: KBoard contributors (https://github.com/DevL0rd/KBoard)
// Source: KBoard emoji picker behavior (`src/emoji/` and emoji UI), commit
// 5988781c8ad207cbcb4b1868e92897cb771ff18c (GPL-3.0-only; see
// THIRD_PARTY_NOTICES.md). Rust UI state for Kibo; no KBoard code copied.
//! In-keyboard emoji browser (KBoard port Phase K5 UI).
//!
//! The emoji page stays inside the non-focusable keyboard window and follows
//! the Gboard layout: one row of emoji icon tabs (Recent, the nine Unicode
//! groups, Search, Favorites, global skin tone and favorite mode) above an
//! emoji-only grid (no kaomoji or text symbols):
//! - Each category tab opens its Unicode group directly, 32 per page;
//! - Recent and Favorites come from `emoji-user.json` and keep emoji only;
//! - Search switches temporarily to the letters page to type a query (no
//!   keystroke content is logged), then shows English/Arabic emoji results;
//!   kaomoji stay available through the `kibo emoji` CLI.
//!
//! The skin key cycles the default tone (0..=5). Picking an emoji stores the
//! chosen tone for that emoji (tone 0 clears its saved tone) and remembers it
//! as recent. Holding an emoji that has skin tones opens `skin_options` in the
//! popup (default glyph plus the five tones); releasing on an option calls
//! `pick_skin`, which stores or clears that emoji's tone and types it. The
//! favorite-mode key toggles favorite mode; while it is on (highlighted ⭐
//! tab), picks toggle favorites instead of typing, and leaving the emoji page
//! or hiding the keyboard turns it off.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::WidgetExt as _;

use kibo_core::emoji::{self, EmojiPrefs};

use crate::app::{KeyboardApp, Page, escape};

/// Emoji shown per page (eight columns, four rows).
pub(crate) const PAGE_SIZE: usize = 32;
/// Longest search query accepted in the in-keyboard search.
const MAX_QUERY_CHARS: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmojiView {
    Favorites,
    Recent,
    Category(String),
    Search(String),
}

impl EmojiView {
    fn name(&self) -> &'static str {
        match self {
            Self::Favorites => "favorites",
            Self::Recent => "recent",
            Self::Category(_) => "category",
            Self::Search(_) => "search",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmojiAction {
    /// Open one Unicode emoji category directly (Gboard-style tab).
    Group(String),
    Favorites,
    Recent,
    Search,
    Skin,
    FavoriteMode,
    Prev,
    Next,
    Pick {
        glyph: String,
        emoji: bool,
    },
}

/// True for the Gboard-style icon tabs on the emoji page.
pub fn is_tab_action(action: &EmojiAction) -> bool {
    matches!(
        action,
        EmojiAction::Group(_)
            | EmojiAction::Recent
            | EmojiAction::Favorites
            | EmojiAction::Search
            | EmojiAction::Skin
            | EmojiAction::FavoriteMode
    )
}

/// True when a tab matches the active emoji view or toggle state.
pub fn is_active_tab(
    action: &EmojiAction,
    view: &EmojiView,
    skin_tone: u8,
    favorite_mode: bool,
) -> bool {
    match action {
        EmojiAction::Group(id) => matches!(view, EmojiView::Category(current) if current == id),
        EmojiAction::Recent => matches!(view, EmojiView::Recent),
        EmojiAction::Favorites => matches!(view, EmojiView::Favorites),
        EmojiAction::Search => matches!(view, EmojiView::Search(_)),
        EmojiAction::Skin => skin_tone > 0,
        EmojiAction::FavoriteMode => favorite_mode,
        _ => false,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmojiItem {
    /// Glyph or kaomoji text stored in prefs and shown on the key.
    pub glyph: String,
    /// Base glyph used for skin lookup (same as `glyph` for kaomoji).
    pub base: String,
    pub emoji: bool,
}

/// True when `glyph` belongs to the emoji data (base glyph or skin variant,
/// ignoring a trailing variation selector). Older favorites/recent files may
/// hold kaomoji or text symbols; the Gboard-style grid hides all of them.
fn known_emoji(glyph: &str) -> bool {
    use std::collections::HashSet;
    use std::sync::OnceLock;
    static KNOWN: OnceLock<HashSet<&'static str>> = OnceLock::new();
    let known = KNOWN.get_or_init(|| {
        let mut set = HashSet::new();
        for entry in emoji::all() {
            set.insert(entry.glyph.trim_end_matches('\u{fe0f}'));
            for skin in &entry.skins {
                set.insert(skin.trim_end_matches('\u{fe0f}'));
            }
        }
        set
    });
    known.contains(glyph.trim_end_matches('\u{fe0f}'))
}

fn emoji_item(glyph: &str, prefs: &EmojiPrefs) -> EmojiItem {
    EmojiItem {
        glyph: prefs.resolve(glyph),
        base: glyph.to_string(),
        emoji: known_emoji(glyph),
    }
}

/// Hide emoji glyphs the current font cannot draw (partial glyph fallback,
/// KBoard port K8); unknown-font cases are kept as they are.
/// Coverage uses the window's Pango context so fallback fonts (emoji fonts)
/// count; a bare `pango::Context::default()` has no font map and makes
/// `load_font` fail with a critical warning.
fn keep_supported(items: Vec<EmojiItem>, widget: &gtk4::ApplicationWindow) -> Vec<EmojiItem> {
    if !gtk4::is_initialized() {
        return items;
    }
    let context = widget.create_pango_context();
    let layout = gtk4::pango::Layout::new(&context);
    items
        .into_iter()
        .filter(|item| {
            !item.emoji
                || kibo_core::emoji_ext::glyph_supported_text(&item.glyph, |ch| {
                    let mut buf = [0u8; 4];
                    layout.set_text(ch.encode_utf8(&mut buf));
                    layout.unknown_glyphs_count() == 0
                })
        })
        .collect()
}

/// All items for the active view, in display order.
pub fn view_items(st: &KeyboardApp) -> Vec<EmojiItem> {
    let prefs = EmojiPrefs::load();
    let items: Vec<EmojiItem> = match &st.emoji_view {
        // Favorites and Recent keep emoji only (older prefs may list a
        // kaomoji; the Gboard-style grid never shows text symbols).
        EmojiView::Favorites => prefs
            .favorites
            .iter()
            .filter(|glyph| !glyph.is_empty())
            .map(|glyph| emoji_item(glyph, &prefs))
            .filter(|item| item.emoji)
            .collect(),
        EmojiView::Recent => prefs
            .recent
            .iter()
            .filter(|glyph| !glyph.is_empty())
            .map(|glyph| emoji_item(glyph, &prefs))
            .filter(|item| item.emoji)
            .collect(),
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
    out.push(glyph.to_string());
    out.extend(skins.iter().cloned());
    out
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
        // A non-default global tone overrides the saved tone. Tone 0 keeps a
        // per-emoji tone chosen from the long-press popup (or no saved tone).
        if tone > 0 {
            let _ = prefs.set_skin(glyph, usize::from(tone));
        }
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
    state.borrow().emit(&format!(
        "KIBO emoji pick glyph=\"{}\" resolved=\"{}\" skin={} kaomoji=0 saved={} skin_popup=1",
        escape(base),
        escape(&resolved),
        tone,
        u8::from(saved)
    ));
    if emoji::needs_paste_fallback(&resolved) {
        crate::edit::paste_long(state, &resolved);
    } else {
        crate::rows::press_text(state, &resolved);
    }
    crate::rows::request_rebuild(state);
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
                set_view(&mut st, EmojiView::Category("smileys".into()));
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
    fn skin_options_include_default_and_five_tones() {
        let options = skin_options("👍");
        assert_eq!(options.len(), 6);
        assert_eq!(options[0], "👍");
        assert_eq!(options[1], "👍🏻");
        assert_eq!(options[5], "👍🏿");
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
}
