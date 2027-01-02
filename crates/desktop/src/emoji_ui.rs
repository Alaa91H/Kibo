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

use domain::emoji::{self, EmojiPrefs};

use crate::app::{KeyboardApp, Page, emoji_favorite_log, emoji_pick_log, escape};

/// Emoji shown per page (eight columns, four rows).
pub(crate) const PAGE_SIZE: usize = 32;
/// Longest search query accepted in the in-keyboard search.
const MAX_QUERY_CHARS: usize = 40;

mod actions;
mod feed;
mod model;
mod pages;
mod query;

#[allow(unused_imports)]
pub(crate) use actions::*;
pub(crate) use feed::*;
#[allow(unused_imports)]
pub(crate) use model::*;
#[allow(unused_imports)]
pub(crate) use pages::*;
#[allow(unused_imports)]
pub(crate) use query::*;

#[cfg(test)]
mod tests;
