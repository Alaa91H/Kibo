//! Event, action, view and service contract between views, engine and hosts.

use crate::{
    ActionId, Capabilities, EnterAction, InputContext, KeyId, LogicalKey, Modifiers, Page,
    PlatformError, PressPhase, PrivacyPolicy, RequestId, Revision, SessionId, Suggestion,
    SuggestionId, SurroundingText, SwipePoint,
};

/// Synchronous state machine: one event enters, outputs leave.
pub trait Engine {
    fn handle(&mut self, event: Event) -> Output;
}

/// Ordered outputs for one event. Only changed view fields are present.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Output {
    pub actions: Vec<Action>,
    pub view: Option<ViewUpdate>,
    pub requests: Vec<ServiceRequest>,
}

/// Ordered target-application actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Commit {
        id: ActionId,
        text: String,
    },
    /// Replace text before the caret; `expected` is checked by the host when
    /// surrounding text is available.
    Replace {
        id: ActionId,
        expected: String,
        with: String,
    },
    SetPreedit {
        text: String,
        caret: usize,
    },
    FinishPreedit,
    SendKey {
        id: ActionId,
        key: LogicalKey,
        modifiers: Modifiers,
    },
    PerformEnterAction(EnterAction),
}

/// Modifier and Shift view state after a change.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModifierView {
    pub active: Modifiers,
    pub shift_latched: bool,
    pub shift_locked: bool,
    pub ctrl: u8,
    pub alt: u8,
    pub super_key: u8,
}

/// State changes for the view.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ViewUpdate {
    pub page: Option<Page>,
    pub modifiers: Option<ModifierView>,
    pub word: Option<String>,
    pub suggestions: Option<Vec<Suggestion>>,
    pub selected_suggestion: Option<Option<SuggestionId>>,
    pub privacy: Option<PrivacyPolicy>,
    pub private_mode: Option<bool>,
    pub undo_available: Option<bool>,
    pub closed: Option<bool>,
}

/// Work the platform host runs on its own threads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceRequest {
    pub id: RequestId,
    pub kind: ServiceRequestKind,
}

/// Service request kinds available to the extracted session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceRequestKind {
    PersistWord {
        word: String,
    },
    ForgetWord {
        word: String,
    },
    CopyToClipboard {
        text: String,
    },
    Translate {
        text: String,
        source: Option<String>,
        target: String,
    },
    PlaySound {
        name: String,
    },
}

/// Result payload for a completed service request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceValue {
    Empty,
    Text(String),
    Count(u32),
}

/// Commands that are not keyboard key events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UserCommand {
    SetPage(Page),
    BreakWord,
    ClearModifiers,
    TogglePrivateMode,
}

/// All events accepted by the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    SessionStarted {
        session: SessionId,
        context: InputContext,
        caps: Box<Capabilities>,
    },
    ContextChanged {
        context: InputContext,
    },
    /// Accepted at the boundary but ignored while owner decision D1 is open.
    SurroundingText(Option<SurroundingText>),
    Key {
        key: KeyId,
        phase: PressPhase,
        at_ms: u64,
    },
    Swipe {
        path: Vec<SwipePoint>,
    },
    AcceptSuggestion {
        id: SuggestionId,
        revision: Revision,
    },
    Command(UserCommand),
    ActionFailed {
        action: ActionId,
        error: PlatformError,
    },
    ServiceResult {
        request: RequestId,
        result: Result<ServiceValue, PlatformError>,
    },
    FocusLost,
    SessionEnded,
}
