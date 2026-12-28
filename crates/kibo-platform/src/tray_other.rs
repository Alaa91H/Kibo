//! System tray for non-Linux platforms (not implemented in this build).

use std::sync::mpsc;

/// Commands sent from the tray to the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    Toggle,
    Quit,
}

/// Localized tray texts supplied by the app for the active interface language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayLabels {
    pub description: &'static str,
    pub toggle: &'static str,
    pub quit: &'static str,
}

/// No tray host is available in this build; callers fall back to the window.
pub fn spawn(_tx: mpsc::Sender<TrayCommand>, _code: String, _labels: TrayLabels) -> bool {
    false
}

pub fn set_labels(_labels: TrayLabels) {}

/// Remove any tray icon before the process exits.
pub fn shutdown() {}
