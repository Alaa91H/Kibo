//! Host-timed one-step autocorrect undo.

use core::time::Duration;
use domain::autocorrect::UNDO_TIMEOUT;

/// Pending autocorrect undo: the field holds `corrected` plus the separator
/// typed after it, so one Backspace can restore `original`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoRecord {
    pub corrected: String,
    pub original: String,
    pub created_ms: u64,
}

/// One-step undo with deterministic host time.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UndoState {
    record: Option<UndoRecord>,
}

impl UndoState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.record = None;
    }

    pub fn peek(&self) -> Option<&UndoRecord> {
        self.record.as_ref()
    }

    pub fn set(&mut self, corrected: &str, original: &str, created_ms: u64) {
        self.record = Some(UndoRecord {
            corrected: corrected.to_string(),
            original: original.to_string(),
            created_ms,
        });
    }

    /// Take the record when it is still within the undo timeout.
    pub fn take(&mut self, now_ms: u64) -> Option<UndoRecord> {
        let record = self.record.take()?;
        let elapsed = Duration::from_millis(now_ms.saturating_sub(record.created_ms));
        (elapsed <= UNDO_TIMEOUT).then_some(record)
    }
}
