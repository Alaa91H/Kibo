//! Dynamic key rows, key-click handling and test geometry reports.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use domain::history::summarize;
use domain::keys::display_label;
use gtk4 as gtk;
use gtk4::Button;
use gtk4::gdk::prelude::PopupExt as _;
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
use platform::inject::{ControlKey, InjectAction, InjectDone, Modifier};

use crate::app::{KeyKind, KeySpec, KeyWidget, KeyboardApp, Page, escape};

/// Hold time before a held key starts repeating (space, Backspace, Delete,
/// arrows only; alternates use the configured long-press delay instead).
const REPEAT_DELAY_MS: u64 = 450;
/// Interval between repeated key taps.
const REPEAT_INTERVAL_MS: u64 = 70;
/// Extra gap in the middle of each key row for the split layout (KBoard K3).
pub(crate) const SPLIT_GAP_PX: i32 = 36;

fn is_repeatable(kind: &KeyKind) -> bool {
    matches!(kind, KeyKind::Text(text) if text == " ")
        || matches!(
            kind,
            KeyKind::Control(
                ControlKey::Backspace
                    | ControlKey::Delete
                    | ControlKey::Left
                    | ControlKey::Right
                    | ControlKey::Up
                    | ControlKey::Down
            )
        )
}

pub(crate) fn request_rebuild(state: &Rc<RefCell<KeyboardApp>>) {
    let st = Rc::clone(state);
    glib::idle_add_local_once(move || rebuild_rows(&st));
}

mod bubble;
mod build;
mod clipboard;
mod clipboard_actions;
mod geometry;
mod gestures;
mod injection;
mod keys;
mod style_menu;
mod toolbar_state;
mod typing;

pub(crate) use bubble::*;
pub(crate) use build::*;
pub(crate) use clipboard::*;
pub(crate) use clipboard_actions::*;
pub(crate) use geometry::*;
pub(crate) use gestures::*;
pub(crate) use injection::*;
pub(crate) use keys::*;
pub(crate) use style_menu::*;
pub(crate) use toolbar_state::*;
pub(crate) use typing::*;

#[cfg(test)]
mod tests;
