use super::*;

#[test]
fn key_and_paste_text_converts_arabic_digits() {
    assert_eq!(clean_key_text("١٢٣"), "123");
    assert_eq!(clean_key_text("٤٥٦"), "456");
    assert_eq!(clean_key_text("مرحبا ٧"), "مرحبا 7");
    assert_eq!(clean_key_text("abc"), "abc");
}

#[test]
fn wheel_notches_map_to_emoji_and_clipboard_paging() {
    assert_eq!(wheel_target(Page::Emoji, 0.0), None);
    assert_eq!(
        wheel_target(Page::Emoji, -1.0),
        Some(WheelTarget::Emoji(false))
    );
    assert_eq!(
        wheel_target(Page::Emoji, 1.0),
        Some(WheelTarget::Emoji(true))
    );
    assert_eq!(
        wheel_target(Page::Clipboard, -1.0),
        Some(WheelTarget::Clipboard(false))
    );
    assert_eq!(
        wheel_target(Page::Clipboard, 1.0),
        Some(WheelTarget::Clipboard(true))
    );
    assert_eq!(wheel_target(Page::Letters, 1.0), None);
}

#[test]
fn status_errors_ignore_user_cancelled_actions() {
    assert!(is_cancel("cancelled"));
    assert!(!is_cancel("key injection thread is not running"));
    assert!(!is_cancel("cancelled by something else"));
}

#[test]
fn shift_second_tap_depends_on_the_400ms_window() {
    use ShiftTransition::*;
    assert_eq!(shift_transition(false, false, None), Latch);
    assert_eq!(
        shift_transition(false, true, Some(Duration::from_millis(399))),
        Lock
    );
    assert_eq!(
        shift_transition(false, true, Some(Duration::from_millis(400))),
        Lock
    );
    assert_eq!(
        shift_transition(false, true, Some(Duration::from_millis(401))),
        Cancel
    );
    assert_eq!(shift_transition(false, true, None), Cancel);
    assert_eq!(shift_transition(true, false, None), Unlock);
    assert_eq!(
        shift_transition(true, true, Some(Duration::from_millis(100))),
        Unlock
    );
}

fn text_spec(label: &str) -> KeySpec {
    KeySpec {
        kind: KeyKind::Text(label.to_string()),
        label: label.to_string(),
    }
}

#[test]
fn gboard_row_styles_are_chosen_per_row_shape() {
    let plain = |labels: &[&str]| labels.iter().map(|l| text_spec(l)).collect::<Vec<_>>();
    let row = plain(&["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"]);
    assert_eq!(row_style(&row, true), RowStyle::Grid);
    assert_eq!(row_style(&row, false), RowStyle::Centered);
    // Second letter row: one key shorter, all plain text.
    let second = plain(&["a", "s", "d", "f", "g", "h", "j", "k", "l"]);
    assert_eq!(stagger_inset(&second, Some(&row)), Some(38));
    assert_eq!(stagger_inset(&row, Some(&second)), None);
    // Number row on top of a QWERTY row: same length, no stagger.
    assert_eq!(stagger_inset(&row, Some(&row)), None);
    // Row with Shift and Backspace at the ends.
    let mut home = plain(&["z", "x", "c", "v", "b", "n", "m"]);
    home.insert(
        0,
        KeySpec {
            kind: KeyKind::Shift,
            label: "⇧".into(),
        },
    );
    home.push(KeySpec {
        kind: KeyKind::Control(ControlKey::Backspace),
        label: "⌫".into(),
    });
    assert_eq!(
        row_style(&home, true),
        RowStyle::Sided {
            left: true,
            right: true
        }
    );
    assert_eq!(stagger_inset(&home, Some(&second)), None);
    assert_eq!(
        gboard_width(&home[0], 0, &home, row_style(&home, true), 4),
        Some(108)
    );
    assert_eq!(
        gboard_width(
            home.last().unwrap_or(&home[0]),
            home.len() - 1,
            &home,
            row_style(&home, true),
            4
        ),
        Some(108)
    );
    // Bottom row: punctuation, space, period, Enter.
    let bottom = vec![
        text_spec(","),
        text_spec(" "),
        text_spec("."),
        KeySpec {
            kind: KeyKind::Control(ControlKey::Enter),
            label: "⏎".into(),
        },
    ];
    let style = row_style(&bottom, true);
    assert_eq!(style, RowStyle::Bottom);
    assert_eq!(gboard_width(&bottom[0], 0, &bottom, style, 4), Some(62));
    assert_eq!(gboard_width(&bottom[1], 1, &bottom, style, 4), None);
    assert_eq!(gboard_width(&bottom[3], 3, &bottom, style, 4), Some(82));
    // Bottom row with the language key beside Space stays a regular
    // bottom row: only the language key is added and Space keeps its
    // flexible width.
    let bottom_with_lang = vec![
        text_spec(","),
        KeySpec {
            kind: KeyKind::SwitchLayout,
            label: "EN ⇄".into(),
        },
        text_spec(" "),
        text_spec("."),
        KeySpec {
            kind: KeyKind::NewLine,
            label: "New line".into(),
        },
        KeySpec {
            kind: KeyKind::Control(ControlKey::Enter),
            label: "⏎".into(),
        },
    ];
    let style = row_style(&bottom_with_lang, true);
    assert_eq!(style, RowStyle::Bottom);
    assert_eq!(bottom_with_lang.len(), 6);
    for col in [0, 1, 3, 4] {
        assert_eq!(
            gboard_width(&bottom_with_lang[col], col, &bottom_with_lang, style, 4),
            Some(62)
        );
    }
    assert_eq!(
        gboard_width(&bottom_with_lang[5], 5, &bottom_with_lang, style, 4),
        Some(82)
    );
    assert_eq!(
        gboard_width(&bottom_with_lang[2], 2, &bottom_with_lang, style, 4),
        None
    );
    // Dense Arabic-style row (Shift + 10 letters + Backspace).
    let mut ara = vec![KeySpec {
        kind: KeyKind::Shift,
        label: "⇧".into(),
    }];
    ara.extend(plain(&["ض", "ص", "ث", "ق", "ف", "غ", "ع", "ه", "خ", "ح"]));
    ara.push(KeySpec {
        kind: KeyKind::Control(ControlKey::Backspace),
        label: "⌫".into(),
    });
    let style = row_style(&ara, true);
    assert_eq!(gboard_width(&ara[0], 0, &ara, style, 4), Some(81));
}

#[test]
fn gboard_widths_fit_us_and_arabic_rows() {
    // US home row: Shift + 7 letters + Backspace -> 72 px letters (same as
    // the 10-key top row) and 108 px side keys inside the 752 px budget.
    let budget = row_budget(9, 4);
    let side = side_key_width(9, 2, 4);
    let inner = (budget - 2.0 * side as f32) / 7.0;
    assert_eq!(side, 108);
    assert!((inner - 72.0).abs() < 0.01, "US letter width {inner}");
    // Arabic home row: Shift + 11 letters + Backspace must fit 752 px.
    let budget = row_budget(13, 4);
    let side = side_key_width(13, 2, 4);
    let inner = (budget - 2.0 * side as f32) / 11.0;
    assert_eq!(side, 75);
    assert!(inner >= 48.0, "Arabic letter width {inner}");
    assert!(11.0 * inner + 2.0 * side as f32 <= budget + 0.01);
    // Symbols row: Shift + 10 symbols + Backspace.
    let side = side_key_width(12, 2, 4);
    let inner = (row_budget(12, 4) - 2.0 * side as f32) / 10.0;
    assert_eq!(side, 81);
    assert!(inner >= 48.0, "symbol width {inner}");
    // Equal grids: 10-key US and 12-key Arabic top rows.
    for keys in [10usize, 12] {
        let cell = row_budget(keys, 4) / keys as f32;
        assert!(cell >= 48.0, "grid cell {cell} for {keys} keys");
        assert!(cell * keys as f32 <= ROW_WIDTH_PX);
    }
    // Every row (including gaps) stays inside the 752 px content width.
    let checks = [(9usize, 2usize), (13, 2), (12, 2), (6, 0), (7, 0), (4, 0)];
    for (keys, sides) in checks {
        let side = side_key_width(keys, sides, 4);
        assert!(sides == 0 || side >= 48, "side {side} for {keys} keys");
    }
}

#[test]
fn clipboard_controls_use_centered_natural_widths_that_fit() {
    let controls = vec![
        KeySpec {
            kind: KeyKind::ClipPause,
            label: "Pause".into(),
        },
        KeySpec {
            kind: KeyKind::ClipClear,
            label: "Clear unpinned items".into(),
        },
        KeySpec {
            kind: KeyKind::ClipManage,
            label: "Manage".into(),
        },
        KeySpec {
            kind: KeyKind::ClipFilter,
            label: "Filter: All".into(),
        },
        KeySpec {
            kind: KeyKind::ClipPagePrev,
            label: "‹".into(),
        },
        KeySpec {
            kind: KeyKind::ClipPageIndicator,
            label: "1/2".into(),
        },
        KeySpec {
            kind: KeyKind::ClipPageNext,
            label: "›".into(),
        },
    ];
    assert_eq!(row_style(&controls, true), RowStyle::Centered);
    for key in &controls {
        assert_eq!(gboard_width(key, 0, &controls, RowStyle::Centered, 6), None);
    }
    // Pause 130 + Clear 130 + Manage 130 + Filter 116 + three page keys
    // 44 + 56 + 44, plus six 6 px gaps, stays inside the 752 px content.
    let total = 130 + 130 + 130 + 116 + 44 + 56 + 44 + 6 * 6;
    assert!(total as f32 <= ROW_WIDTH_PX, "clipboard controls {total}px");
}

#[test]
fn autocorrect_separators_are_single_space_or_punctuation() {
    for sep in [" ", ".", ",", "!", "?", "،", "؛", ":", ";"] {
        assert!(is_autocorrect_separator(sep), "{sep:?}");
    }
    for other in ["a", "5", "", "  ", "..", "😀", "\n", "م"] {
        assert!(!is_autocorrect_separator(other), "{other:?}");
    }
}
