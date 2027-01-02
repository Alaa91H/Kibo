//! Pointer gesture classification (KBoard port Phase K4 and K6).
//!
//! Pure geometry helpers shared by the GTK gesture handlers: dragging on the
//! space bar moves the cursor, dragging left on Backspace deletes words, a
//! downward swipe hides the keyboard and a left swipe on a clipboard entry
//! deletes it. Callers pass the total drag offset in pixels from the press
//! point; nothing here touches GTK, so every threshold is unit-tested.

/// Horizontal drag on the space bar that moves the cursor by one character.
pub const CURSOR_STEP_PX: f64 = 18.0;
/// Horizontal drag on the space bar that switches the input language when
/// `keyboard.space_swipe_language` is on.
pub const LANGUAGE_SWIPE_PX: f64 = 48.0;
/// Leftward drag on Backspace that deletes one word.
pub const WORDS_STEP_PX: f64 = 60.0;
/// Downward swipe that hides the keyboard.
pub const HIDE_SWIPE_PX: f64 = 60.0;
/// Leftward swipe on a clipboard entry that deletes it.
pub const DELETE_SWIPE_PX: f64 = 80.0;
/// Maximum vertical drift allowed during a clipboard delete swipe.
pub const DELETE_SWIPE_SLOP_PX: f64 = 40.0;
/// Movement below this distance is a tap, not a drag.
pub const TAP_PX: f64 = 6.0;
/// Cursor steps one drag can produce.
pub const MAX_CURSOR_STEPS: i32 = 20;
/// Words one Backspace swipe can delete.
pub const MAX_WORD_STEPS: u32 = 10;

/// What a finished pointer gesture means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureIntent {
    /// Short press without movement: normal key click.
    Tap,
    /// Downward swipe: hide the keyboard.
    Hide,
    /// Leftward swipe on a clipboard entry: delete it.
    Delete,
    /// Cursor movement by this many characters (negative is left).
    Cursor(i32),
    /// Delete this many words before the cursor.
    WordDelete(u32),
    /// No action.
    None,
}

/// The key a gesture started on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceOrBackspace {
    Space,
    Backspace,
}

/// Cursor steps for a horizontal drag on the space bar. Positive `dx` moves
/// right; a drag shorter than [`CURSOR_STEP_PX`] or a non-finite value gives
/// zero.
pub fn space_drag_steps(dx: f64) -> i32 {
    if !dx.is_finite() || dx.abs() < CURSOR_STEP_PX {
        return 0;
    }
    let steps = (dx / CURSOR_STEP_PX).trunc();
    let limit = f64::from(MAX_CURSOR_STEPS);
    steps.clamp(-limit, limit) as i32
}

/// Direction of a horizontal Space-bar drag used for language switching:
/// `Some(1)` for a rightward swipe (forward to the next language), `Some(-1)`
/// for a leftward swipe (backward to the previous language), and `None` below
/// [`LANGUAGE_SWIPE_PX`], when the drag is more vertical than horizontal, or
/// for non-finite values. The direction is physical and does not depend on
/// the interface direction.
pub fn language_swipe_direction(dx: f64, dy: f64) -> Option<i8> {
    if !dx.is_finite() || !dy.is_finite() {
        return None;
    }
    if dx.abs() < LANGUAGE_SWIPE_PX || dx.abs() <= dy.abs() {
        return None;
    }
    Some(if dx > 0.0 { 1 } else { -1 })
}

/// Next input language in a configured cycle: `forward` moves to the next
/// entry and `false` to the previous one, wrapping around both ends. Returns
/// `None` when fewer than two languages are configured (nothing to switch).
/// A `current` code that is not in the list starts from the first entry, the
/// same way the language key picks its starting point.
pub fn cycle_input_language(selected: &[String], current: &str, forward: bool) -> Option<String> {
    if selected.len() < 2 {
        return None;
    }
    let index = selected
        .iter()
        .position(|code| code == current)
        .unwrap_or(0);
    let step = if forward { 1 } else { selected.len() - 1 };
    Some(selected[(index + step) % selected.len()].clone())
}

/// Words deleted by a leftward drag on Backspace. Dragging right never
/// deletes; each started [`WORDS_STEP_PX`] deletes one word, up to
/// [`MAX_WORD_STEPS`].
pub fn backspace_swipe_words(dx: f64) -> u32 {
    if !dx.is_finite() || dx > -WORDS_STEP_PX {
        return 0;
    }
    let steps = (dx.abs() / WORDS_STEP_PX).floor();
    if steps < 1.0 {
        return 0;
    }
    steps.min(f64::from(MAX_WORD_STEPS)) as u32
}

/// True for a downward swipe long enough to hide the keyboard. The swipe must
/// stay roughly vertical: horizontal drift may not exceed half the drop.
pub fn is_hide_swipe(dx: f64, dy: f64) -> bool {
    dx.is_finite() && dy.is_finite() && dy >= HIDE_SWIPE_PX && dx.abs() <= dy / 2.0
}

/// True for a leftward swipe on a clipboard entry long enough to delete it.
pub fn is_delete_swipe(dx: f64, dy: f64) -> bool {
    dx.is_finite() && dy.is_finite() && dx <= -DELETE_SWIPE_PX && dy.abs() <= DELETE_SWIPE_SLOP_PX
}

/// True when the pointer stayed within [`TAP_PX`] of the press point.
pub fn is_tap(dx: f64, dy: f64) -> bool {
    dx.is_finite() && dy.is_finite() && dx.abs() <= TAP_PX && dy.abs() <= TAP_PX
}

/// Classify a gesture on a clipboard entry: tap, delete swipe or nothing.
pub fn classify_clip(dx: f64, dy: f64) -> GestureIntent {
    if is_tap(dx, dy) {
        GestureIntent::Tap
    } else if is_delete_swipe(dx, dy) {
        GestureIntent::Delete
    } else {
        GestureIntent::None
    }
}

/// Classify a gesture on the space bar or Backspace key.
///
/// * Space: a mostly horizontal drag moves the cursor
///   ([`GestureIntent::Cursor`]), a short press is a tap, a downward swipe
///   hides the keyboard.
/// * Backspace: a leftward drag deletes words
///   ([`GestureIntent::WordDelete`]), a short press is a tap.
///
/// Anything else (including non-finite values) gives [`GestureIntent::None`].
pub fn classify_key(kind: SpaceOrBackspace, dx: f64, dy: f64) -> GestureIntent {
    if !dx.is_finite() || !dy.is_finite() {
        return GestureIntent::None;
    }
    match kind {
        SpaceOrBackspace::Space => {
            let steps = space_drag_steps(dx);
            if steps != 0 && dx.abs() > dy.abs() {
                return GestureIntent::Cursor(steps);
            }
            if is_tap(dx, dy) {
                GestureIntent::Tap
            } else if is_hide_swipe(dx, dy) {
                GestureIntent::Hide
            } else {
                GestureIntent::None
            }
        }
        SpaceOrBackspace::Backspace => {
            let words = backspace_swipe_words(dx);
            if words > 0 {
                GestureIntent::WordDelete(words)
            } else if is_tap(dx, dy) {
                GestureIntent::Tap
            } else {
                GestureIntent::None
            }
        }
    }
}

#[cfg(test)]
mod tests;
