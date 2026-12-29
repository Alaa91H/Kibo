//! Key rows per page: letters (system layout), numbers/symbols, emoji and
//! clipboard history.

use domain::history::summarize;
use domain::keys::display_label;
use domain::pages::{GBOARD_SYMBOLS_PAGE1, GBOARD_SYMBOLS_PAGE2, PHONE_ROWS};
use platform::inject::{ControlKey, Modifier};

use crate::app::{KeyKind, KeySpec, KeyboardApp};
use crate::emoji_ui::{self, EmojiAction};

/// Longest label shown on a clipboard history button.
const CLIPBOARD_LABEL_CHARS: usize = 28;

/// Language-neutral labels for the control row.
const TAB_LABEL: &str = "⇥";
const LEFT_LABEL: &str = "←";
const RIGHT_LABEL: &str = "→";
const DELETE_LABEL: &str = "⌦";
const UP_LABEL: &str = "↑";
const DOWN_LABEL: &str = "↓";
const HOME_LABEL: &str = "Home";
const END_LABEL: &str = "End";
const PAGE_UP_LABEL: &str = "PgUp";
const PAGE_DOWN_LABEL: &str = "PgDn";
const CTRL_LABEL: &str = "Ctrl";
const ALT_LABEL: &str = "Alt";
const SUPER_LABEL: &str = "Super";
const ESC_LABEL: &str = "Esc";

pub use engine::Page;

/// Pages whose bottom row gains the language-switch key beside Space when
/// `keyboard.language_beside_space` is on. Utility pages (emoji, clipboard,
/// function, edit, phone) keep their own tailored rows and the toolbar
/// language chip.
pub(crate) fn uses_bottom_language_key(page: Page, _language_beside_space: bool) -> bool {
    matches!(page, Page::Letters | Page::Symbols)
}

/// Visibility of the toolbar language chip: the Gboard-style toolbar keeps
/// the language switch on the bottom row's globe key, never in the top bar.
pub(crate) fn shows_toolbar_language_key(page: Page, _language_beside_space: bool) -> bool {
    !uses_bottom_language_key(page, false)
}

mod builders;
mod emoji_clipboard;
mod languages;

#[allow(unused_imports)]
pub(crate) use builders::*;
#[allow(unused_imports)]
pub(crate) use emoji_clipboard::*;
#[allow(unused_imports)]
pub(crate) use languages::*;

#[cfg(test)]
mod tests;
