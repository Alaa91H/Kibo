//! Shift and modifier state. Time comes from the host in milliseconds.

use core::time::Duration;

/// Time window for two Shift taps to become Caps Lock.
pub const SHIFT_DOUBLE_TAP: Duration = Duration::from_millis(400);

/// Logical modifier keys used by the engine contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Super,
}

impl Modifier {
    pub fn name(self) -> &'static str {
        match self {
            Modifier::Ctrl => "Ctrl",
            Modifier::Alt => "Alt",
            Modifier::Shift => "Shift",
            Modifier::Super => "Super",
        }
    }
}

/// Active modifiers for a chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_key: bool,
}

impl Modifiers {
    pub fn is_empty(self) -> bool {
        !self.ctrl && !self.alt && !self.shift && !self.super_key
    }
}

/// What a Shift tap does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShiftTransition {
    /// Caps Lock was on: turn every Shift state off.
    Unlock,
    /// Second tap within [`SHIFT_DOUBLE_TAP`]: lock Caps Lock.
    Lock,
    /// Second tap after the window: cancel the one-shot Shift.
    Cancel,
    /// Shift was off: latch one-shot Shift.
    Latch,
}

/// New Shift state after a tap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShiftToggle {
    pub latched: bool,
    pub locked: bool,
}

pub fn shift_transition(locked: bool, latched: bool, elapsed: Option<Duration>) -> ShiftTransition {
    if locked {
        ShiftTransition::Unlock
    } else if latched {
        if elapsed.is_some_and(|since| since <= SHIFT_DOUBLE_TAP) {
            ShiftTransition::Lock
        } else {
            ShiftTransition::Cancel
        }
    } else {
        ShiftTransition::Latch
    }
}

/// Engine-owned modifier state: latched/locked Shift and one-shot/locked
/// Ctrl, Alt and Super.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModifierState {
    shift_latched: bool,
    shift_locked: bool,
    shift_tap_ms: Option<u64>,
    once: [bool; 3],
    locked: [bool; 3],
}

fn command_slot(modifier: Modifier) -> Option<usize> {
    match modifier {
        Modifier::Ctrl => Some(0),
        Modifier::Alt => Some(1),
        Modifier::Super => Some(2),
        Modifier::Shift => None,
    }
}

impl ModifierState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn shift_latched(&self) -> bool {
        self.shift_latched
    }

    pub fn shift_locked(&self) -> bool {
        self.shift_locked
    }

    pub fn shift_active(&self) -> bool {
        self.shift_latched || self.shift_locked
    }

    /// 0 = off, 1 = one-shot, 2 = locked.
    pub fn modifier_state(&self, modifier: Modifier) -> u8 {
        match command_slot(modifier) {
            Some(slot) => {
                if self.locked[slot] {
                    2
                } else if self.once[slot] {
                    1
                } else {
                    0
                }
            }
            None => {
                if self.shift_locked {
                    2
                } else if self.shift_latched {
                    1
                } else {
                    0
                }
            }
        }
    }

    /// Toggle a command modifier. Shift is handled by [`Self::toggle_shift`].
    pub fn toggle_modifier(&mut self, modifier: Modifier) -> u8 {
        let Some(slot) = command_slot(modifier) else {
            return self.modifier_state(modifier);
        };
        if self.locked[slot] {
            self.locked[slot] = false;
            self.once[slot] = false;
        } else if self.once[slot] {
            self.once[slot] = false;
            self.locked[slot] = true;
        } else {
            self.once[slot] = true;
        }
        self.modifier_state(modifier)
    }

    /// Apply one Shift tap at host time `now_ms`.
    pub fn toggle_shift(&mut self, now_ms: u64) -> ShiftToggle {
        let elapsed = self
            .shift_tap_ms
            .map(|then| Duration::from_millis(now_ms.saturating_sub(then)));
        match shift_transition(self.shift_locked, self.shift_latched, elapsed) {
            ShiftTransition::Unlock | ShiftTransition::Cancel => {
                self.shift_locked = false;
                self.shift_latched = false;
                self.shift_tap_ms = None;
            }
            ShiftTransition::Lock => {
                self.shift_latched = false;
                self.shift_locked = true;
                self.shift_tap_ms = None;
            }
            ShiftTransition::Latch => {
                self.shift_latched = true;
                self.shift_locked = false;
                self.shift_tap_ms = Some(now_ms);
            }
        }
        ShiftToggle {
            latched: self.shift_latched,
            locked: self.shift_locked,
        }
    }

    /// Clear the one-shot Shift and command modifiers after one use.
    pub fn clear_oneshot(&mut self) {
        self.shift_latched = false;
        self.shift_tap_ms = None;
        self.once = [false; 3];
    }

    /// Clear one-shot Shift without touching locked Shift or command keys.
    pub fn clear_shift_latch(&mut self) {
        self.shift_latched = false;
        self.shift_tap_ms = None;
    }

    /// Clear every modifier.
    pub fn clear_all(&mut self) {
        self.shift_latched = false;
        self.shift_locked = false;
        self.shift_tap_ms = None;
        self.once = [false; 3];
        self.locked = [false; 3];
    }

    pub fn active(&self) -> Modifiers {
        Modifiers {
            ctrl: self.modifier_state(Modifier::Ctrl) > 0,
            alt: self.modifier_state(Modifier::Alt) > 0,
            shift: self.shift_active(),
            super_key: self.modifier_state(Modifier::Super) > 0,
        }
    }
}
