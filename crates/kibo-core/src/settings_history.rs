//! Bounded in-app undo history for saved settings snapshots.
//!
//! Each entry is the config that was in effect before a saved settings change.
//! The stack lives in memory only: it is capped at [`SETTINGS_UNDO_MAX`] entries
//! and resets when the app exits. Consecutive duplicate snapshots are ignored,
//! so repeating a no-op change never creates a dead undo step.

use crate::config::Config;

/// Maximum number of previous configs kept for settings undo.
pub const SETTINGS_UNDO_MAX: usize = 20;

/// In-memory undo stack of previous settings snapshots (oldest first).
#[derive(Debug, Default)]
pub struct SettingsHistory {
    entries: Vec<Config>,
}

impl SettingsHistory {
    /// Create an empty history.
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Push the config that was in effect before a change.
    ///
    /// When the stack is full the oldest entry is dropped. A snapshot equal to
    /// the newest entry is ignored.
    pub fn push(&mut self, previous: Config) {
        if self.entries.last() == Some(&previous) {
            return;
        }
        if self.entries.len() >= SETTINGS_UNDO_MAX {
            self.entries.remove(0);
        }
        self.entries.push(previous);
    }

    /// Remove and return the newest previous config, or `None` when empty.
    pub fn pop(&mut self) -> Option<Config> {
        self.entries.pop()
    }

    /// Number of snapshots currently kept.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when no undo snapshot is available.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_is_lifo_and_empty_pop_returns_none() {
        let mut history = SettingsHistory::new();
        assert!(history.is_empty());
        assert!(history.pop().is_none());
        let first = Config::default();
        let second = Config {
            keyboard: crate::config::KeyboardConfig {
                font_size: 21,
                ..first.keyboard.clone()
            },
            ..first.clone()
        };
        history.push(first.clone());
        history.push(second.clone());
        assert_eq!(history.len(), 2);
        assert_eq!(history.pop(), Some(second));
        assert_eq!(history.pop(), Some(first));
        assert!(history.pop().is_none());
        assert!(history.is_empty());
    }

    #[test]
    fn history_drops_oldest_at_cap_and_skips_duplicate_top() {
        let mut history = SettingsHistory::new();
        let base = Config::default();
        history.push(base.clone());
        history.push(base.clone());
        assert_eq!(history.len(), 1, "consecutive duplicate is ignored");
        for size in 1..=(SETTINGS_UNDO_MAX + 5) {
            let config = Config {
                keyboard: crate::config::KeyboardConfig {
                    font_size: 10 + (size as u32 % 23),
                    ..base.keyboard.clone()
                },
                ..base.clone()
            };
            history.push(config);
        }
        assert!(history.len() <= SETTINGS_UNDO_MAX);
        assert_eq!(history.len(), SETTINGS_UNDO_MAX);
        let mut popped = 0usize;
        while history.pop().is_some() {
            popped += 1;
        }
        assert_eq!(popped, SETTINGS_UNDO_MAX);
    }
}
