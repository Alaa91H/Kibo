//! Keyboard application state, dynamic key rows, tray and test hooks.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};

#[cfg(target_os = "linux")]
use anyhow::bail;
use anyhow::{Context as _, Result, anyhow};
use domain::clipboard_chip::QuickChip;
use domain::config::Config;
use domain::layout::{KeyboardLayout, LayoutId};
use domain::settings_history::SettingsHistory;
use gtk4 as gtk;
use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, Button, Label};
#[cfg(target_os = "linux")]
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use platform::clipboard::{self, ClipboardBackend, ClipboardEvent};
use platform::inject::{BackendKind, ControlKey, InjectDone, InjectHandle, Modifier};
use platform::input_source::InputSource;
use platform::probe::Capabilities;
use platform::tray::{TrayCommand, TrayLabels, spawn as spawn_tray};

use crate::i18n::{Lang, Strings, strings};
pub use crate::specs::Page;
use crate::translator;
pub(crate) use crate::window::{hide_window, is_shown, show_window};
#[cfg(target_os = "linux")]
use crate::x11;
use crate::{assist, rows, ui, window};

mod buttons;
mod create;
mod log_lines;
mod methods;
mod model;
mod runtime;
mod session_text;
mod transient;

#[allow(unused_imports)]
pub(crate) use buttons::*;
#[allow(unused_imports)]
pub(crate) use create::*;
pub(crate) use log_lines::escape;
pub(crate) use log_lines::{
    AlternatesAction, alternates_changed_log, emoji_favorite_log, emoji_pick_log,
    redact_config_error, settings_changed_log,
};
#[allow(unused_imports)]
pub(crate) use methods::*;
pub use model::*;
#[allow(unused_imports)]
pub(crate) use runtime::*;
pub use session_text::SessionText;
pub(crate) use transient::TransientState;

#[cfg(test)]
mod tests;
