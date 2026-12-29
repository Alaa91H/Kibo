// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
// SPDX-FileCopyrightText: KBoard contributors (https://github.com/DevL0rd/KBoard)
// Source: KBoard data/emoji/emoji.json, data/emoji/kaomoji.json and
// src/emoji/* behavior, commit 5988781c8ad207cbcb4b1868e92897cb771ff18c
// (GPL-3.0-only; Unicode/CLDR and KBoard data licenses in
// THIRD_PARTY_NOTICES.md). Search and prefs written in Rust for Kibo.
//! Emoji and kaomoji data (KBoard port Phase K5).
//!
//! `data/emoji.json` and `data/kaomoji.json` are ported from KBoard commit
//! `5988781c8ad207cbcb4b1868e92897cb771ff18c` (see `THIRD_PARTY_NOTICES.md`
//! and the source notes in `data/`). Emoji groups, names, order and skin
//! tones come from Unicode `emoji-test.txt` and CLDR English annotations
//! (Unicode License v3); the kaomoji list and popularity ranking are from
//! KBoard (GPL-3.0-only).
//!
//! English search uses the Unicode names and keywords; a small built-in
//! Arabic keyword table and the Arabic group names make search work in
//! Arabic too. Recents, favorites and chosen skin tones are stored in
//! `$XDG_DATA_HOME/kibo/emoji-user.json` (owner-only 0600, no network).

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::arabic::normalize_arabic;
use crate::translate::is_arabic_letter;

const EMOJI_EMBEDDED: &str = include_str!("../../../data/emoji.json");
const KAOMOJI_EMBEDDED: &str = include_str!("../../../data/kaomoji.json");
/// Most items returned by a search.
pub const SEARCH_LIMIT: usize = 60;
/// Most recent emoji remembered.
pub const RECENT_LIMIT: usize = 24;

mod data;
mod prefs;
mod query;

#[allow(unused_imports)]
pub(crate) use data::{
    ARABIC_KEYWORDS, EmojiData, group_name_arabic, load_all, parse_data, parse_kaomoji,
};
pub use data::{EmojiEntry, KaomojiCategory};
pub use prefs::{EmojiPrefs, needs_paste_fallback, prefs_path, resolve_skin};
#[allow(unused_imports)]
pub(crate) use query::without_variation_selector;
pub use query::{
    all, arabic_keywords, base_entry, base_glyph, by_group, groups, is_skin_variant,
    kaomoji_categories, len, popular, search, search_kaomoji, skins,
};

#[cfg(test)]
mod tests;
