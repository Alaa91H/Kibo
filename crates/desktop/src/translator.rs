//! Translation bar shown in a separate non-focus window above the keyboard
//! (TL-01..TL-04).
//!
//! While the bar is open, clicked keys edit its buffer instead of being
//! injected; the wide read-only text box mirrors that buffer. Enter (or the
//! Translate button) sends the buffer to the configured online provider on a
//! worker thread; the cleaned result is typed into the focused app afterwards.
//! There is no local engine (product choice): sources are free online services
//! only (MyMemory, Google, Microsoft, DeepL, Yandex, Apertium, Lingva, five
//! Mozhi engines and a custom LibreTranslate server).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use domain::config::TranslationConfig;
use domain::translate::{PROVIDERS, language as find_language, provider_info, swap_direction};
use domain::translate_ext::{now_secs, parse_retry_after};
use gtk4::Button;
#[cfg(target_os = "linux")]
use gtk4::glib;
use gtk4::prelude::*;
#[cfg(target_os = "linux")]
use gtk4_layer_shell::LayerShell as _;
#[cfg(target_os = "linux")]
use platform::inject::BackendKind;
use platform::inject::{ControlKey, InjectAction};
use platform::translate::{self, Outcome, Request};

use crate::app::{KeyKind, KeyboardApp, Page, escape};
use crate::rows;
#[cfg(target_os = "linux")]
use crate::x11;

mod actions;
mod languages;
mod probe;
mod providers;
mod state;

#[allow(unused_imports)]
pub(crate) use actions::*;
#[allow(unused_imports)]
pub(crate) use languages::*;
#[allow(unused_imports)]
pub(crate) use probe::*;
#[allow(unused_imports)]
pub(crate) use providers::*;
#[allow(unused_imports)]
pub(crate) use state::*;

#[cfg(test)]
mod tests;
