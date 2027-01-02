//! Kibo domain logic.
//!
//! * [`digits`]: fixed digits rule (ADR-0015): only Latin digits `0`–`9`.
//! * [`keys`]: keysym -> text resolution (KB-02, KB-04) and physical key rows.
//! * [`layout`]: keyboard rows built from the system XKB layout (KB-01).
//! * [`config`]: user configuration (`$XDG_CONFIG_HOME/kibo/config.json`).
//! * [`pages`]: static numbers/symbols and emoji pages.
//! * [`history`]: clipboard history helpers.
//! * [`clipboard_chip`]: fresh-copy quick-paste chip state and lifetime.
//! * [`settings_view`]: settings window pages, search and modified marker.
//! * [`translate`]: languages, local detection, text limits and the provider trait.
//! * [`suggest`]: local word-completion suggestions (small word lists from `data/`).
//! * `worddata`: word-list data files with embedded fallback (ADR-0018).
//! * [`dictionary`]: personal dictionary for the suggestion bar (WA-08).
//! * [`usage`]: optional learned counts of accepted suggestions (ADR-0018).
//! * [`autocorrect`]: optional autocorrect from a curated typo table (ADR-0018).
//! * [`profanity`]: local stem filter for suggestions and personal words.
//! * [`settings_history`]: bounded in-memory undo stack for saved settings.

pub mod alternates;
pub mod app_rules;
mod arabic;
pub mod arabic_styles;
pub mod autocorrect;
pub mod backup;
pub mod clipboard_chip;
mod clipboard_crypto;
pub mod clipboard_detect;
pub mod clipboard_store;
pub mod config;
pub mod dictionary;
pub mod digits;
pub mod emoji;
pub mod emoji_ext;
pub mod freq;
pub mod gamepad;
pub mod gesture;
pub mod gif;
pub mod grammar;
pub mod history;
pub mod hunspell;
pub mod input_layouts;
pub mod keys;
pub mod layout;
pub mod layout_json;
#[cfg(not(target_os = "linux"))]
mod layout_table;
pub mod pages;
pub mod paths;
pub mod placement;
pub mod profanity;
pub mod settings_history;
pub mod settings_view;
pub mod snippets;
pub mod suggest;
pub mod swipe;
pub mod translate;
mod translate_detect;
pub mod translate_ext;
pub mod translate_languages;
pub mod typing;
pub mod usage;
pub mod voice;
pub(crate) mod worddata;

#[cfg(test)]
mod tests;
