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
mod arabic;
pub mod autocorrect;
pub mod clipboard_chip;
mod clipboard_crypto;
pub mod clipboard_detect;
pub mod clipboard_store;
pub mod config;
pub mod dictionary;
pub mod digits;
pub mod emoji;
pub mod freq;
pub mod history;
pub mod keys;
pub mod layout;
pub mod pages;
pub mod profanity;
pub mod settings_history;
pub mod settings_view;
pub mod suggest;
pub mod translate;
pub mod typing;
pub mod usage;
pub(crate) mod worddata;
