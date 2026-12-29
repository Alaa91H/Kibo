//! Key injection backend abstraction (ADR-0001).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
#[cfg(target_os = "linux")]
use std::time::Duration;

use anyhow::{Context as _, Result, bail};

#[cfg(target_os = "macos")]
use crate::inject_macos::MacosInjector;
#[cfg(target_os = "windows")]
use crate::inject_windows::WindowsInjector;
#[cfg(target_os = "linux")]
use crate::vkbd::Vkbd;
#[cfg(target_os = "linux")]
use crate::xtest::Xtest;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use std::marker::PhantomData;

mod driver;
mod handle;
mod keys;

pub use driver::Injector;
#[allow(unused_imports)]
pub(crate) use driver::Inner;
#[allow(unused_imports)]
pub(crate) use handle::{CANCELLED, job_cancelled};
pub use handle::{InjectAction, InjectDone, InjectHandle};
pub use keys::{BackendKind, ControlKey, Modifier};

#[cfg(all(test, target_os = "linux"))]
mod tests;
