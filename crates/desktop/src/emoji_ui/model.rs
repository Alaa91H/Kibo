use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmojiView {
    Favorites,
    Recent,
    Category(String),
    Search(String),
    /// Kaomoji tab: one category id (for example `classic`).
    Kaomoji(String),
    /// GIF tab with the last search query.
    Gif(String),
    /// Sticker gallery tab: local stickers and online trending/search stickers.
    Stickers,
}

impl EmojiView {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Favorites => "favorites",
            Self::Recent => "recent",
            Self::Category(_) => "category",
            Self::Search(_) => "search",
            Self::Kaomoji(_) => "kaomoji",
            Self::Gif(_) => "gif",
            Self::Stickers => "stickers",
        }
    }
}

/// True for the Gboard bottom-bar tabs (kaomoji and emoji).
pub fn is_bottom_tab(action: &EmojiAction) -> bool {
    matches!(
        action,
        EmojiAction::KaomojiTab
            | EmojiAction::EmojiTab
            | EmojiAction::GifTab
            | EmojiAction::StickerTab
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmojiAction {
    /// Open one Unicode emoji category directly (Gboard-style tab).
    Group(String),
    Favorites,
    Recent,
    Search,
    /// Skin-tone picking is handled by long-press on emoji keys; the variant
    /// is kept for the tab-state helpers and tests.
    #[allow(dead_code)]
    Skin,
    FavoriteMode,
    /// Bottom bar: switch to the kaomoji grid.
    KaomojiTab,
    /// Bottom bar: switch back to the colored emoji grid.
    EmojiTab,
    /// Bottom bar: open the GIF search view.
    GifTab,
    /// Bottom bar: open the local sticker gallery.
    StickerTab,
    /// Sticker gallery: start the online sticker search.
    StickerSearch,
    /// Sticker gallery: open the image picker.
    StickerAdd,
    /// Sticker gallery: add an image from the clipboard.
    StickerPaste,
    /// Sticker gallery card: copy the image file and paste it.
    StickerPick {
        path: String,
        name: String,
    },
    /// Online sticker card: download the image, copy it as a file and paste it.
    StickerOnlinePick {
        url: String,
        title: String,
    },
    /// A GIF result card: inserts (types) the GIF link.
    GifPick {
        url: String,
        title: String,
    },
    /// Suggested GIF search below the search bar.
    GifSuggestion(String),
    /// Kaomoji category chip: show that category.
    KaomojiCategory(String),
    #[allow(dead_code)]
    Prev,
    #[allow(dead_code)]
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
            | EmojiAction::GifTab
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
        EmojiAction::GifTab => matches!(view, EmojiView::Gif(_)),
        EmojiAction::StickerTab => matches!(view, EmojiView::Stickers),
        EmojiAction::KaomojiTab => matches!(view, EmojiView::Kaomoji(_)),
        EmojiAction::EmojiTab => !matches!(
            view,
            EmojiView::Kaomoji(_) | EmojiView::Gif(_) | EmojiView::Stickers
        ),
        EmojiAction::KaomojiCategory(id) => {
            matches!(view, EmojiView::Kaomoji(current) if current == id)
        }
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
pub(crate) fn known_emoji(glyph: &str) -> bool {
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

pub(crate) fn emoji_item(glyph: &str, prefs: &EmojiPrefs) -> EmojiItem {
    EmojiItem {
        glyph: prefs.resolve(glyph),
        base: glyph.to_string(),
        emoji: known_emoji(glyph),
    }
}

/// True for one of the popup options that is an emoji glyph (skin-tone
/// choices), false for Arabic letter alternates.
pub(crate) fn is_emoji_glyph(glyph: &str) -> bool {
    known_emoji(glyph)
}

/// Hide emoji glyphs the resolved color emoji font cannot draw (partial glyph
/// fallback, KBoard port K8). Coverage is checked against the bundled font or
/// the platform color emoji fallback, never against text fallback fonts such
/// as DejaVu, which would render monochrome symbols or tofu boxes instead of
/// color emoji. If no color emoji family is available the items are kept so
/// the emoji page never goes empty.
pub(crate) fn keep_supported(
    items: Vec<EmojiItem>,
    widget: &gtk4::ApplicationWindow,
) -> Vec<EmojiItem> {
    if !gtk4::is_initialized() {
        return items;
    }
    let Some(checker) = crate::emoji_font::Checker::new(widget) else {
        return items;
    };
    items
        .into_iter()
        .filter(|item| !item.emoji || checker.supports(&item.glyph))
        .collect()
}

/// Favorites and Recent keep emoji only and collapse skin variants to one
/// base emoji (older prefs may list a kaomoji or a skin form separately).
pub(crate) fn stored_items(glyphs: &[String], prefs: &EmojiPrefs) -> Vec<EmojiItem> {
    use std::collections::HashSet;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for glyph in glyphs {
        if glyph.is_empty() {
            continue;
        }
        let Some(entry) = emoji::base_entry(glyph) else {
            continue;
        };
        if !seen.insert(entry.glyph.clone()) || !known_emoji(&entry.glyph) {
            continue;
        }
        out.push(emoji_item(&entry.glyph, prefs));
    }
    out
}
