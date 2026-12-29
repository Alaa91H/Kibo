use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmojiView {
    Favorites,
    Recent,
    Category(String),
    Search(String),
}

impl EmojiView {
    pub(crate) fn name(&self) -> &'static str {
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

/// Hide emoji glyphs the bundled color emoji font cannot draw (partial glyph
/// fallback, KBoard port K8). The emoji font is registered before GTK starts;
/// coverage is checked against that font itself, never against text fallback
/// fonts such as DejaVu, which would render monochrome symbols or tofu boxes
/// instead of color emoji. When the emoji font is unavailable the emoji items
/// are hidden rather than shown as symbols.
pub(crate) fn keep_supported(
    items: Vec<EmojiItem>,
    widget: &gtk4::ApplicationWindow,
) -> Vec<EmojiItem> {
    if !gtk4::is_initialized() {
        return items;
    }
    let Some(checker) = crate::emoji_font::Checker::new(widget) else {
        return items.into_iter().filter(|item| !item.emoji).collect();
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
