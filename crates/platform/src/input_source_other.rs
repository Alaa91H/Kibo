//! Input source adapter for non-Linux platforms (not implemented in this build).

use anyhow::{Result, bail};

/// Selected input-source adapter.
#[derive(Debug, Clone, Copy)]
pub struct InputSource;

impl InputSource {
    /// No keyboard-layout adapter is available on this platform.
    pub fn detect() -> Option<Self> {
        None
    }

    pub fn describe(&self) -> &'static str {
        "unavailable"
    }

    pub fn active_layout(&self) -> Result<String> {
        bail!("keyboard layout reading is not implemented on this platform")
    }

    pub fn next_layout(&self) -> Result<(String, String)> {
        bail!("keyboard layout switching is not implemented on this platform")
    }
}
