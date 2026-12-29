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
