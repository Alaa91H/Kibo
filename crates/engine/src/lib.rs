//! Host-free synchronous keyboard engine.
//!
//! The engine owns keyboard session state (page, Shift and modifiers, word
//! buffer, suggestions, undo and privacy policy). It has no OS, GTK, file,
//! network, thread, clock or screen calls. Time enters through event fields.
//!
//! Views send [`Event`] values and render [`Output`] values. Platform hosts
//! execute [`Action`] and [`ServiceRequest`] values on their own threads.

mod buffer;
mod contract;
mod modifiers;
mod page;
mod policy;
mod session;
mod suggestions;
pub mod test_host;
mod types;
mod undo;

#[cfg(test)]
mod tests;

pub use buffer::WordBuffer;
pub use contract::*;
pub use modifiers::{
    Modifier, ModifierState, Modifiers, SHIFT_DOUBLE_TAP, ShiftToggle, ShiftTransition,
    shift_transition,
};
pub use page::Page;
pub use policy::{LearningPolicy, PrivacyAction, PrivacyPolicy};
pub use session::Session;
pub use suggestions::Suggestion;
pub use types::*;
pub use undo::UndoRecord;
