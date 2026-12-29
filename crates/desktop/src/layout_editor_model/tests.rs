use super::*;

fn data_with_keys() -> EditorData {
    new_data(
        "Test".into(),
        vec![
            vec![default_key("a"), default_key("s"), default_key("d")],
            vec![default_key("1"), default_key("2")],
        ],
    )
}

#[test]
fn swap_keys_moves_selection_and_replaces_both_slots() {
    let mut data = data_with_keys();
    assert!(swap_keys(&mut data, 0, 0, 0, 2));
    assert_eq!(data.rows[0][0].text, "d");
    assert_eq!(data.rows[0][2].text, "a");
    assert_eq!(data.selected, Some((0, 2)));
    assert!(data.dirty);
    assert!(!swap_keys(&mut data, 1, 1, 1, 9));
    assert!(!swap_keys(&mut data, 0, 0, 0, 0));
}

#[test]
fn swap_neighbor_target_stays_inside_the_row() {
    let mut data = data_with_keys();
    assert_eq!(swap_neighbor_target(&data, -1), None);
    data.selected = Some((0, 1));
    assert_eq!(swap_neighbor_target(&data, -1), Some((0, 1, 0)));
    assert_eq!(swap_neighbor_target(&data, 1), Some((0, 1, 2)));
    data.selected = Some((0, 2));
    assert_eq!(swap_neighbor_target(&data, 1), None);
    data.selected = None;
    assert_eq!(swap_neighbor_target(&data, 1), None);
}

#[test]
fn apply_change_normalizes_fields_and_rejects_invalid_input() {
    let mut data = data_with_keys();
    assert_eq!(
        apply_change(&mut data, "", "x", "",),
        Err(EditError::NeedKey)
    );
    data.selected = Some((0, 0));
    let key = apply_change(&mut data, "Q", " ١ ", "Q").expect("valid key");
    assert_eq!(key.label, "Q");
    assert_eq!(key.text, "1");
    assert_eq!(key.shift.as_deref(), Some("Q"));
    assert_eq!(data.rows[0][0], key);
    let mark = apply_change(&mut data, "  َ  ", "a", "  ").expect("mark label");
    assert_eq!(mark.label, "\u{25CC}\u{064E}");
    assert_eq!(mark.text, "a");
    assert!(mark.shift.is_none());
    let long = apply_change(&mut data, "", "abcdefghi", "");
    assert!(matches!(long, Err(EditError::Invalid(message)) if message.contains("longer than 8")));
    let empty = apply_change(&mut data, "", "   ", "");
    assert!(matches!(empty, Err(EditError::Invalid(message)) if message.contains("text is empty")));
    assert_eq!(data.rows[0][0].text, "a");
}

#[test]
fn add_key_inserts_after_selection_and_enforces_row_limit() {
    let mut data = data_with_keys();
    data.selected = Some((0, 0));
    assert_eq!(add_key(&mut data), Ok((0, 1)));
    assert_eq!(data.rows[0].len(), 4);
    assert_eq!(data.rows[0][1].text, "a");
    assert_eq!(data.selected, Some((0, 1)));

    let mut full = EditorData {
        name: "Full".into(),
        rows: vec![
            (0..MAX_KEYS_PER_ROW)
                .map(|_| default_key("a"))
                .collect::<Vec<_>>(),
        ],
        selected: Some((0, 0)),
        dirty: false,
    };
    assert_eq!(add_key(&mut full), Err(EditError::MaxKey));
    full.selected = None;
    full.rows[0].truncate(2);
    assert_eq!(add_key(&mut full), Ok((0, 2)));
    assert_eq!(full.selected, Some((0, 2)));
}

#[test]
fn add_key_with_stale_selection_never_panics() {
    let mut data = data_with_keys();
    data.selected = Some((5, 0));
    assert_eq!(add_key(&mut data), Ok((1, 2)));
    assert_eq!(add_key(&mut data), Ok((1, 3)));
}

#[test]
fn add_row_enforces_row_limit() {
    let mut data = EditorData {
        name: "Rows".into(),
        rows: (0..MAX_ROWS).map(|_| vec![default_key("a")]).collect(),
        selected: None,
        dirty: false,
    };
    assert_eq!(add_row(&mut data), Err(EditError::MaxRow));
    data.rows.pop();
    assert_eq!(add_row(&mut data), Ok(MAX_ROWS - 1));
    assert_eq!(data.selected, Some((MAX_ROWS - 1, 0)));
    assert_eq!(data.rows[MAX_ROWS - 1].len(), 3);
}

#[test]
fn delete_key_removes_empty_row_and_keeps_one_key() {
    let mut data = data_with_keys();
    assert_eq!(delete_key(&mut data), Err(EditError::NeedKey));
    data.selected = Some((1, 1));
    assert_eq!(delete_key(&mut data), Ok((1, 1)));
    assert_eq!(data.rows[1].len(), 1);
    data.selected = Some((1, 0));
    assert_eq!(delete_key(&mut data), Ok((1, 0)));
    assert_eq!(data.rows.len(), 1);
    assert_eq!(data.selected, None);

    let mut single = EditorData {
        name: "One".into(),
        rows: vec![vec![default_key("a")]],
        selected: Some((0, 0)),
        dirty: false,
    };
    assert_eq!(delete_key(&mut single), Err(EditError::MinKey));
    assert_eq!(single.rows[0].len(), 1);
}

#[test]
fn selection_and_saved_transitions_are_model_ops() {
    let mut data = data_with_keys();
    data.selected = Some((0, 1));
    data.dirty = true;
    clear_selection(&mut data);
    assert_eq!(data.selected, None);
    assert!(data.dirty);
    mark_saved(&mut data);
    assert!(!data.dirty);
}

#[test]
fn reset_rows_falls_back_to_defaults_and_payloads_parse() {
    let mut data = data_with_keys();
    data.selected = Some((0, 0));
    reset_rows(&mut data, Vec::new());
    assert_eq!(data.rows, default_rows());
    assert_eq!(data.selected, None);
    let rows = vec![vec![default_key("q")]];
    reset_rows(&mut data, rows.clone());
    assert_eq!(data.rows, rows);
    assert_eq!(parse_payload("1:12"), Some((1, 12)));
    assert_eq!(parse_payload("bad"), None);
    assert_eq!(sanitize_filename("  My layout!/x  "), "My-layout__x");
    assert_eq!(sanitize_filename("   "), "layout");
    assert_eq!(counts(&data.rows), (1, 1));
}
