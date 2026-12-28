//! Pointer gesture classification (KBoard port Phase K4 and K6).
//!
//! Pure geometry helpers shared by the GTK gesture handlers: dragging on the
//! space bar moves the cursor, dragging left on Backspace deletes words, a
//! downward swipe hides the keyboard and a left swipe on a clipboard entry
//! deletes it. Callers pass the total drag offset in pixels from the press
//! point; nothing here touches GTK, so every threshold is unit-tested.

/// Horizontal drag on the space bar that moves the cursor by one character.
pub const CURSOR_STEP_PX: f64 = 18.0;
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
mod tests {
    use super::*;

    #[test]
    fn space_steps_need_the_threshold_and_clamp_both_ways() {
        assert_eq!(space_drag_steps(0.0), 0);
        assert_eq!(space_drag_steps(-0.0), 0);
        assert_eq!(space_drag_steps(17.99), 0);
        assert_eq!(space_drag_steps(-17.99), 0);
        assert_eq!(space_drag_steps(18.0), 1);
        assert_eq!(space_drag_steps(-18.0), -1);
        assert_eq!(space_drag_steps(35.9), 1);
        assert_eq!(space_drag_steps(36.0), 2);
        assert_eq!(space_drag_steps(1000.0), MAX_CURSOR_STEPS);
        assert_eq!(space_drag_steps(-1000.0), -MAX_CURSOR_STEPS);
        assert_eq!(space_drag_steps(f64::NAN), 0);
        assert_eq!(space_drag_steps(f64::INFINITY), 0);
        assert_eq!(space_drag_steps(f64::NEG_INFINITY), 0);
    }

    #[test]
    fn backspace_swipe_counts_whole_word_steps_left_only() {
        assert_eq!(backspace_swipe_words(0.0), 0);
        assert_eq!(backspace_swipe_words(60.0), 0);
        assert_eq!(backspace_swipe_words(-59.99), 0);
        assert_eq!(backspace_swipe_words(-60.0), 1);
        assert_eq!(backspace_swipe_words(-119.99), 1);
        assert_eq!(backspace_swipe_words(-120.0), 2);
        assert_eq!(backspace_swipe_words(-60_000.0), MAX_WORD_STEPS);
        assert_eq!(backspace_swipe_words(f64::NAN), 0);
        assert_eq!(backspace_swipe_words(f64::NEG_INFINITY), 0);
    }

    #[test]
    fn hide_swipe_is_downward_and_mostly_vertical() {
        assert!(is_hide_swipe(0.0, 60.0));
        assert!(is_hide_swipe(30.0, 60.0));
        assert!(is_hide_swipe(-30.0, 60.0));
        assert!(!is_hide_swipe(31.0, 60.0));
        assert!(!is_hide_swipe(0.0, 59.9));
        assert!(!is_hide_swipe(0.0, -60.0));
        assert!(!is_hide_swipe(f64::NAN, 60.0));
        assert!(!is_hide_swipe(0.0, f64::INFINITY));
    }

    #[test]
    fn delete_swipe_requires_a_long_leftward_drag() {
        assert!(is_delete_swipe(-80.0, 0.0));
        assert!(is_delete_swipe(-81.0, 40.0));
        assert!(is_delete_swipe(-81.0, -40.0));
        assert!(!is_delete_swipe(-79.9, 0.0));
        assert!(!is_delete_swipe(80.0, 0.0));
        assert!(!is_delete_swipe(-80.0, 40.1));
        assert!(!is_delete_swipe(f64::NAN, 0.0));
    }

    #[test]
    fn taps_allow_only_small_movement() {
        assert!(is_tap(0.0, 0.0));
        assert!(is_tap(6.0, -6.0));
        assert!(!is_tap(6.1, 0.0));
        assert!(!is_tap(0.0, 6.1));
        assert!(!is_tap(f64::NAN, 0.0));
        assert!(!is_tap(0.0, f64::NEG_INFINITY));
    }

    #[test]
    fn clipboard_gestures_classify_tap_delete_or_none() {
        assert_eq!(classify_clip(1.0, 1.0), GestureIntent::Tap);
        assert_eq!(classify_clip(-90.0, 5.0), GestureIntent::Delete);
        assert_eq!(classify_clip(90.0, 5.0), GestureIntent::None);
        assert_eq!(classify_clip(-40.0, 0.0), GestureIntent::None);
        assert_eq!(classify_clip(f64::NAN, 0.0), GestureIntent::None);
    }

    #[test]
    fn space_key_classifies_cursor_hide_and_tap() {
        assert_eq!(
            classify_key(SpaceOrBackspace::Space, 40.0, 2.0),
            GestureIntent::Cursor(2)
        );
        assert_eq!(
            classify_key(SpaceOrBackspace::Space, -20.0, 1.0),
            GestureIntent::Cursor(-1)
        );
        // Diagonal downward movement does not move the cursor; when it is
        // mostly vertical it counts as a hide swipe, otherwise nothing.
        assert_eq!(
            classify_key(SpaceOrBackspace::Space, 20.0, 80.0),
            GestureIntent::Hide
        );
        assert_eq!(
            classify_key(SpaceOrBackspace::Space, 60.0, 40.0),
            GestureIntent::Cursor(3)
        );
        assert_eq!(
            classify_key(SpaceOrBackspace::Space, 0.0, 70.0),
            GestureIntent::Hide
        );
        assert_eq!(
            classify_key(SpaceOrBackspace::Space, 2.0, -3.0),
            GestureIntent::Tap
        );
        // Equal drift is neither a horizontal drag, a tap nor a hide swipe.
        assert_eq!(
            classify_key(SpaceOrBackspace::Space, 30.0, 30.0),
            GestureIntent::None
        );
        assert_eq!(
            classify_key(SpaceOrBackspace::Space, f64::NAN, 0.0),
            GestureIntent::None
        );
    }

    #[test]
    fn backspace_classifies_word_delete_and_tap() {
        assert_eq!(
            classify_key(SpaceOrBackspace::Backspace, -130.0, 4.0),
            GestureIntent::WordDelete(2)
        );
        assert_eq!(
            classify_key(SpaceOrBackspace::Backspace, 1.0, 1.0),
            GestureIntent::Tap
        );
        assert_eq!(
            classify_key(SpaceOrBackspace::Backspace, 100.0, 0.0),
            GestureIntent::None
        );
        assert_eq!(
            classify_key(SpaceOrBackspace::Backspace, -40.0, 0.0),
            GestureIntent::None
        );
        assert_eq!(
            classify_key(SpaceOrBackspace::Backspace, 0.0, f64::INFINITY),
            GestureIntent::None
        );
    }
}
