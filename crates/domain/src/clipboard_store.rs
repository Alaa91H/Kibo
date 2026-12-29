//! Local clipboard history (completion plan Phase 4, KBoard port Phase K0).
//!
//! Two layers:
//! - **Pinned items** are always saved to `$XDG_DATA_HOME/kibo/clipboard.json`
//!   with owner-only permissions (0600). They stay until the user unpins or
//!   deletes them.
//! - **Unpinned items** live in memory by default and expire after one hour
//!   ([`MEMORY_EXPIRY_SECS`]). The user can opt in to keep unpinned items on
//!   disk with no expiry (`persist_unpinned`, `kibo clipboard persist on`).
//!   When that option is off, a save writes pinned items only.
//!
//! The file is encrypted at rest with ChaCha20-Poly1305 (`ring`). The random
//! 256-bit key is stored next to it in `clipboard.key` (0600). A plain-text
//! store from an older Kibo version is read once and rewritten encrypted on
//! the next change. No network is used. Every text path converts
//! Arabic-Indic digits to Latin digits first (ADR-0015).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

use crate::clipboard_crypto::{Envelope, open, seal, write_private};

/// Rows shown on the clipboard page (pinned first, then newest unpinned).
pub const DISPLAY_LIMIT: usize = 12;
/// Lifetime of unpinned items in memory when persistence is off (one hour).
pub const MEMORY_EXPIRY_SECS: u64 = 3600;
/// Entries longer than this many characters are pasted through the system
/// clipboard with Ctrl+V (then the previous clipboard is restored) instead of
/// typing every character key by key.
pub const LONG_PASTE_CHARS: usize = 400;

mod io;
mod ops;
mod types;

pub use io::paste_via_clipboard;
pub(crate) use types::quarantine;
pub use types::{ClipItem, ClipboardStore, clipboard_path, now_secs};

#[cfg(test)]
mod tests;
