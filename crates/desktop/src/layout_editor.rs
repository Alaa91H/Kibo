//! Drag-and-drop custom keyboard layout editor.
//!
//! Opened from the Layout (Customize) settings page. It loads the active
//! custom layout when one exists, otherwise the current XKB layout rows. Keys
//! can be selected and edited (label, typed text, optional Shift text),
//! reordered by dragging a key onto another key, added, deleted, or reloaded
//! from the XKB layout. `Save and apply` validates the JSON through
//! `domain::layout_json::save_layout`, writes
//! `<config>/layouts/<name>.json`, and applies it with `layout_file`.

use std::cell::RefCell;
use std::rc::Rc;

use domain::layout_json::{self, CustomKey, CustomLayout, MAX_LABEL_CHARS, MAX_TEXT_CHARS};
use gtk4 as gtk;
use gtk4::glib::Propagation;
use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Entry, Label, Orientation, Window};

use crate::app::{KeyboardApp, escape};
use crate::i18n::Strings;
use crate::layout_editor_model::{self as model, EditError, EditorData};

mod editor;
mod ui;

#[allow(unused_imports)]
pub(crate) use editor::*;
#[allow(unused_imports)]
pub(crate) use ui::*;
