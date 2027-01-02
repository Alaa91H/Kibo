//! Focusable settings window (completion plan Phase 1).
//!
//! The keyboard window never takes focus; this separate window does, so it can
//! be used with the keyboard. Every change applies at once and is saved to
//! `config.json`.

use std::cell::RefCell;
use std::rc::Rc;

use domain::config::{
    CORNER_RADIUS_MAX, DIGIT_STYLE_ARABIC, DIGIT_STYLE_LATIN, FONT_SIZE_MAX, FONT_SIZE_MIN,
    HINT_SIZE_MAX, HINT_SIZE_MIN, INPUT_LAYOUTS, KEY_HEIGHT_MAX, KEY_HEIGHT_MIN, KEY_SPACING_MAX,
    KEY_SPACING_MIN, KEY_WIDTH_MAX, KEY_WIDTH_MIN, LONG_PRESS_DELAY_MAX_MS,
    LONG_PRESS_DELAY_MIN_MS, OPACITY_MIN, POSITION_CENTER, POSITION_CUSTOM, POSITION_FREE,
    WINDOW_HEIGHT_MAX, WINDOW_HEIGHT_MIN, WINDOW_WIDTH_MAX, WINDOW_WIDTH_MIN,
};
use gtk4::prelude::*;
#[cfg(target_os = "linux")]
use gtk4_layer_shell::LayerShell;
#[cfg(target_os = "linux")]
use platform::inject::BackendKind;

use crate::app::{
    AlternatesAction, KeyboardApp, alternates_changed_log, escape, redact_config_error,
    settings_changed_log,
};
use crate::i18n::{Lang, strings};
#[cfg(target_os = "linux")]
use crate::x11;
use crate::{assist, rows, ui};

mod alternates;
mod apply;
mod config_file;
mod lifecycle;
mod parse;
mod rules;
mod snippets;
mod visual;

#[allow(unused_imports)]
pub(crate) use alternates::*;
#[allow(unused_imports)]
pub(crate) use apply::*;
#[allow(unused_imports)]
pub(crate) use lifecycle::*;
#[allow(unused_imports)]
pub(crate) use parse::*;
#[allow(unused_imports)]
pub(crate) use rules::*;
#[allow(unused_imports)]
pub(crate) use snippets::*;
#[allow(unused_imports)]
pub(crate) use visual::*;

#[cfg(test)]
mod tests;
