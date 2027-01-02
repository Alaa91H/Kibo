//! Window lifecycle, drag, tray poller and test stdin commands.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::Result;
#[cfg(target_os = "linux")]
use anyhow::anyhow;
use gtk4 as gtk;
use gtk4::Application;
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
#[cfg(target_os = "linux")]
use gtk4_layer_shell::{Edge, LayerShell};
#[cfg(target_os = "linux")]
use platform::inject::BackendKind;
use platform::tray::TrayCommand;

use crate::app::{KeyboardApp, escape};
#[cfg(target_os = "linux")]
use crate::x11;
use domain::config::POSITION_FREE;
use domain::placement::{self, MonitorRect};

mod auto_show;
mod drag;
mod height;
mod lifecycle;
mod position;
mod resize;
mod theme;

#[allow(unused_imports)]
pub(crate) use auto_show::*;
#[allow(unused_imports)]
pub(crate) use drag::*;
#[allow(unused_imports)]
pub(crate) use height::*;
#[allow(unused_imports)]
pub(crate) use lifecycle::*;
#[allow(unused_imports)]
pub(crate) use position::*;
pub(crate) use resize::*;
pub(crate) use theme::*;

#[cfg(test)]
mod tests;
