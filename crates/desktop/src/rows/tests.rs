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

fn width_at(
    spec: &KeySpec,
    col: usize,
    row: &[KeySpec],
    style: RowStyle,
    spacing: i32,
    window_width: u32,
    percent: u32,
) -> Option<i32> {
    gboard_width(
        spec,
        col,
        row,
        style,
        RowMetrics {
            key_spacing: spacing,
            content_px: content_width(window_width),
            scale: key_scale(percent),
            split_keyboard: false,
        },
    )
}

fn row_total(
    row: &[KeySpec],
    style: RowStyle,
    spacing: i32,
    window_width: u32,
    percent: u32,
) -> i32 {
    let widths: i32 = row
        .iter()
        .enumerate()
        .map(|(col, spec)| {
            width_at(spec, col, row, style, spacing, window_width, percent).unwrap_or(0)
        })
        .sum();
    widths + row.len().saturating_sub(1) as i32 * spacing
}

#[test]
fn gboard_row_styles_are_chosen_per_row_shape() {
    let plain = |labels: &[&str]| labels.iter().map(|l| text_spec(l)).collect::<Vec<_>>();
    let row = plain(&["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"]);
    assert_eq!(row_style(&row, true), RowStyle::Grid);
    assert_eq!(row_style(&row, false), RowStyle::Centered);
    // Second letter row: one key shorter and all plain text; centered rows
    // create the stagger automatically through their own width.
    let second = plain(&["a", "s", "d", "f", "g", "h", "j", "k", "l"]);
    assert_eq!(row_style(&second, true), RowStyle::Grid);
    assert_eq!(
        row_total(&row, RowStyle::Grid, 4, 461, 100),
        row_total(&second, RowStyle::Grid, 4, 461, 100)
    );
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
    let style = row_style(&home, true);
    assert_eq!(
        style,
        RowStyle::Sided {
            left: true,
            right: true
        }
    );
    let side = width_at(&home[0], 0, &home, style, 4, 461, 100).unwrap_or(0);
    let inner = width_at(&home[1], 1, &home, style, 4, 461, 100).unwrap_or(0);
    assert!(side > inner, "side {side} must be wider than inner {inner}");
    assert_eq!(
        width_at(
            home.last().unwrap_or(&home[0]),
            home.len() - 1,
            &home,
            style,
            4,
            461,
            100
        ),
        Some(side)
    );
    // Bottom row: punctuation, wide space, period, Enter.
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
    let side_key = width_at(&bottom[0], 0, &bottom, style, 4, 461, 100).unwrap_or(0);
    let space = width_at(&bottom[1], 1, &bottom, style, 4, 461, 100).unwrap_or(0);
    let punct = width_at(&bottom[2], 2, &bottom, style, 4, 461, 100).unwrap_or(0);
    let enter = width_at(&bottom[3], 3, &bottom, style, 4, 461, 100).unwrap_or(0);
    assert!(space > enter && enter == side_key && side_key > punct && punct > 0);
    // Bottom row with the language and new-line keys stays one row with a
    // flexible space bar; the new-line key uses the compact return symbol.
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
            label: "↵".into(),
        },
        KeySpec {
            kind: KeyKind::Control(ControlKey::Enter),
            label: "⏎".into(),
        },
    ];
    let style = row_style(&bottom_with_lang, true);
    assert_eq!(style, RowStyle::Bottom);
    assert_eq!(
        width_at(
            &bottom_with_lang[1],
            1,
            &bottom_with_lang,
            style,
            4,
            461,
            100
        ),
        Some(punct)
    );
    assert_eq!(
        width_at(
            &bottom_with_lang[4],
            4,
            &bottom_with_lang,
            style,
            4,
            461,
            100
        ),
        Some(punct)
    );
    let space_lang = width_at(
        &bottom_with_lang[2],
        2,
        &bottom_with_lang,
        style,
        4,
        461,
        100,
    )
    .unwrap_or(0);
    assert!(space_lang > 100 && space_lang < space);
}

#[test]
fn gboard_widths_fit_configured_keyboard_and_scale_freely() {
    let plain = |labels: &[&str]| labels.iter().map(|l| text_spec(l)).collect::<Vec<_>>();
    let default_content = content_width(domain::config::WINDOW_WIDTH_DEFAULT).floor() as i32;
    // US home row: Shift + 7 letters + Backspace fills the content width.
    let mut home = vec![KeySpec {
        kind: KeyKind::Shift,
        label: "⇧".into(),
    }];
    home.extend(plain(&["z", "x", "c", "v", "b", "n", "m"]));
    home.push(KeySpec {
        kind: KeyKind::Control(ControlKey::Backspace),
        label: "⌫".into(),
    });
    let style = row_style(&home, true);
    assert_eq!(row_total(&home, style, 4, 461, 100), default_content);
    // Arabic home row (Shift + 11 letters + Backspace) also fits exactly.
    let mut ara = vec![KeySpec {
        kind: KeyKind::Shift,
        label: "⇧".into(),
    }];
    ara.extend(plain(&[
        "ض", "ص", "ث", "ق", "ف", "غ", "ع", "ه", "خ", "ح", "ج",
    ]));
    ara.push(KeySpec {
        kind: KeyKind::Control(ControlKey::Backspace),
        label: "⌫".into(),
    });
    let style = row_style(&ara, true);
    assert_eq!(row_total(&ara, style, 4, 461, 100), default_content);
    assert!(width_at(&ara[1], 1, &ara, style, 4, 461, 100).unwrap_or(0) > 0);
    // Bottom row with four and six keys fits the same width.
    let bottom = vec![
        text_spec(","),
        text_spec(" "),
        text_spec("."),
        KeySpec {
            kind: KeyKind::Control(ControlKey::Enter),
            label: "⏎".into(),
        },
    ];
    assert_eq!(
        row_total(&bottom, RowStyle::Bottom, 4, 461, 100),
        default_content
    );
    // Equal grids fit every custom keyboard width without overflow.
    for keys in [10usize, 12, 8] {
        let row = plain(&vec!["x"; keys]);
        let style = row_style(&row, true);
        for window_width in [120u32, 240, 461, 800, 1920] {
            let total = row_total(&row, style, 4, window_width, 100);
            let content = content_width(window_width).floor() as i32;
            assert_eq!(total, content, "{keys} keys at width {window_width}");
        }
    }
    // Key-width percentage shrinks and grows the boxes around the same
    // keyboard width, without an upper or lower layout cap.
    let row = plain(&["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"]);
    let style = row_style(&row, true);
    let at_50 = row_total(&row, style, 4, 461, 50);
    let at_100 = row_total(&row, style, 4, 461, 100);
    let at_250 = row_total(&row, style, 4, 461, 250);
    assert!(at_50 <= (content_width(461) * 0.5).floor() as i32);
    assert_eq!(at_100, default_content);
    assert!(at_250 <= (content_width(461) * 2.5).floor() as i32 && at_250 > at_100 * 2);
}

#[test]
fn clipboard_controls_share_the_keyboard_width() {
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
    let style = row_style(&controls, true);
    assert_eq!(style, RowStyle::Grid);
    // Seven controls fit the default compact width, each box stays visible.
    assert_eq!(
        row_total(&controls, style, 4, 461, 100),
        content_width(461).floor() as i32
    );
    for col in 0..controls.len() {
        let width = width_at(&controls[col], col, &controls, style, 4, 461, 100).unwrap_or(0);
        assert!(width > 0, "clipboard control {col} lost its width");
    }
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
