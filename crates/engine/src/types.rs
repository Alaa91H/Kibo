//! Contract identifiers, limits and boundary values.

use crate::{Modifier, Page};

/// Maximum text carried by one input or action (UTF-8 bytes).
pub const MAX_TEXT_BYTES: usize = 8 * 1024;
/// Maximum surrounding-text window held by the engine (UTF-8 bytes).
pub const MAX_SURROUNDING_BYTES: usize = 4 * 1024;
/// Maximum swipe points accepted in one event.
pub const MAX_SWIPE_POINTS: usize = 4 * 1024;
/// Maximum suggestions kept in one revision.
pub const MAX_SUGGESTIONS: usize = 8;

/// Opaque session identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct SessionId(pub u64);
/// Opaque action identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct ActionId(pub u64);
/// Opaque service-request identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct RequestId(pub u64);
/// Opaque suggestion identifier, valid only for its revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct SuggestionId(pub u64);
/// Monotonic suggestion revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Revision(pub u64);

/// Key identity sent by a view for the extracted session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyId {
    Text(String),
    Backspace,
    Shift,
    Modifier(Modifier),
    Enter,
    Break,
    Page(Page),
}

/// Press, repeat or release phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressPhase {
    Press,
    Repeat,
    Release,
}

/// Field purpose reported by the platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FieldKind {
    Text,
    Email,
    Url,
    Number,
    Phone,
    Search,
    #[default]
    Unknown,
}

/// Sensitivity reported by the platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sensitivity {
    #[default]
    Normal,
    Sensitive,
    Unknown,
}

/// Enter key action requested by the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EnterAction {
    #[default]
    Default,
    Done,
    Go,
    Search,
    Send,
    Next,
    Previous,
    None,
}

/// Field context supplied by the host.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputContext {
    pub field: FieldKind,
    pub sensitivity: Sensitivity,
    pub enter_action: EnterAction,
    pub no_personalized_learning: bool,
    /// Application identity for per-app rules; never a window title.
    pub app_id: Option<String>,
}

/// Bounded surrounding text window. Empty while D1 is not approved.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SurroundingText {
    pub before: String,
    pub after: String,
}

/// Swipe path point in view coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwipePoint {
    pub x: i32,
    pub y: i32,
}

/// Reason attached to a partial or unsupported capability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason(pub String);

impl Reason {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }
}

impl From<&str> for Reason {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

/// Capability support with a reason when unavailable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Support {
    Supported,
    Partial(Reason),
    Unsupported(Reason),
}

impl Default for Support {
    fn default() -> Self {
        Support::Unsupported(Reason::new("not detected"))
    }
}

impl Support {
    pub fn is_supported(&self) -> bool {
        matches!(self, Support::Supported)
    }
}

/// Runtime capabilities reported by the platform host.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub commit_unicode: Support,
    pub replace_text: Support,
    pub preedit: Support,
    pub surrounding_text: Support,
    pub field_info: Support,
    pub auto_show: Support,
    pub unfocusable_window: Support,
}

/// Platform operation without geometry or implementation detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogicalKey {
    Backspace,
    Enter,
    Tab,
    Escape,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Function(u8),
    Character(char),
}

/// Host error reported back to the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformError {
    pub code: String,
    pub message: String,
}

impl PlatformError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Engine-boundary text clamp. Returns a prefix at a UTF-8 char boundary.
pub fn clamp_text(mut text: String, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text
}
