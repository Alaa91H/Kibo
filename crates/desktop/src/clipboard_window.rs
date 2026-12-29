//! Focusable clipboard manager window (completion plan Phase 4, ADR-0016).
//!
//! The keyboard window never takes focus; this separate window does, so the
//! user can search, edit, pin, delete and add pinned clipboard items with the
//! normal keyboard layout and clipboard shortcuts. Every action reloads the
//! store from disk first, saves it, and logs counts only (never content).
//!
//! Phase 8 additions: a Pause/Resume button (same state as the clipboard page
//! pause key), a short local-only privacy hint, multi-select delete (the list
//! uses `SelectionMode::Multiple`; Delete removes every selected row and falls
//! back to the editor item when nothing is selected) and Prev/Next paging
//! through `ClipboardStore::page` (100 rows per page).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use domain::clipboard_detect::ClipFilter;
use domain::clipboard_store::{ClipItem, ClipboardStore, clipboard_path};
use domain::history::summarize;
use gtk4 as gtk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, Entry, Label, ListBox, ListBoxRow, Orientation, ScrolledWindow,
    SelectionMode, TextView, Window,
};

use crate::app::{KeyboardApp, escape};

mod open;
mod ui;

#[allow(unused_imports)]
pub(crate) use open::*;
#[allow(unused_imports)]
pub(crate) use ui::*;
