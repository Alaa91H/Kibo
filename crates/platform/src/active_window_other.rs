//! Focused application identity on macOS (not exposed in this build).

/// Identity of the focused application window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveWindow {
    pub app_id: String,
    pub title: Option<String>,
}

/// Returns `None`: this build does not read the frontmost application.
pub fn active_window() -> Option<ActiveWindow> {
    None
}
