//! Pure state and editing operations for the custom key layout editor.
//!
//! The GTK layer in `layout_editor.rs` owns widgets, logging and file apply;
//! every mutation and limit lives here so it can be unit-tested without a
//! display. Key normalization is shared with `kibo_core::layout_json`.

use kibo_core::layout_json::{self, CustomKey, MAX_KEYS_PER_ROW, MAX_ROWS};

/// Why a layout editor action did not change the layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EditError {
    /// No key is selected.
    NeedKey,
    /// The edited fields failed `layout_json::normalize_key`.
    Invalid(String),
    /// The selected row already has `MAX_KEYS_PER_ROW` keys.
    MaxKey,
    /// The layout already has `MAX_ROWS` rows.
    MaxRow,
    /// The layout must keep at least one key.
    MinKey,
    /// The selected key no longer exists.
    OutOfRange,
}

/// Editable state of one editor window.
pub(crate) struct EditorData {
    pub name: String,
    pub rows: Vec<Vec<CustomKey>>,
    pub selected: Option<(usize, usize)>,
    pub dirty: bool,
}

/// Build the initial editor state from a name and rows.
pub(crate) fn new_data(name: String, rows: Vec<Vec<CustomKey>>) -> EditorData {
    EditorData {
        name,
        rows,
        selected: None,
        dirty: false,
    }
}

pub(crate) fn default_key(text: &str) -> CustomKey {
    CustomKey {
        label: text.to_string(),
        text: text.to_string(),
        shift: None,
    }
}

pub(crate) fn default_rows() -> Vec<Vec<CustomKey>> {
    vec![vec![default_key("a"), default_key("s"), default_key("d")]]
}

/// Rows and key totals, used for the open/save/reset log lines.
pub(crate) fn counts(rows: &[Vec<CustomKey>]) -> (usize, usize) {
    (rows.len(), rows.iter().map(Vec::len).sum())
}

/// Parse a drag-and-drop payload `row:col` (zero-based).
pub(crate) fn parse_payload(payload: &str) -> Option<(usize, usize)> {
    let (row, col) = payload.split_once(':')?;
    Some((row.parse().ok()?, col.parse().ok()?))
}

/// Safe file stem for `<config>/layouts/<stem>.json`.
pub(crate) fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || ch == '_' || ch == '-' {
                ch
            } else if ch.is_whitespace() {
                '-'
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "layout".to_string()
    } else {
        cleaned
    }
}

/// Record a new layout name and mark the editor dirty.
pub(crate) fn set_name(data: &mut EditorData, name: &str) {
    data.name = name.to_string();
    data.dirty = true;
}

/// Clear the selected key (and therefore the entry fields).
pub(crate) fn clear_selection(data: &mut EditorData) {
    data.selected = None;
}

/// Mark the current in-memory layout as matching the saved and applied file.
pub(crate) fn mark_saved(data: &mut EditorData) {
    data.dirty = false;
}

/// Swap two keys; the moved key becomes selected. Returns false when the
/// indices are equal or out of range.
pub(crate) fn swap_keys(
    data: &mut EditorData,
    from_row: usize,
    from_col: usize,
    to_row: usize,
    to_col: usize,
) -> bool {
    if (from_row, from_col) == (to_row, to_col) {
        return false;
    }
    let source = data
        .rows
        .get(from_row)
        .and_then(|keys| keys.get(from_col))
        .cloned();
    let target = data
        .rows
        .get(to_row)
        .and_then(|keys| keys.get(to_col))
        .cloned();
    match (source, target) {
        (Some(source_key), Some(target_key)) => {
            data.rows[from_row][from_col] = target_key;
            data.rows[to_row][to_col] = source_key;
            data.selected = Some((to_row, to_col));
            data.dirty = true;
            true
        }
        _ => false,
    }
}

/// Target of a keyboard swap inside the selected key's row, or `None` when
/// there is no selected key or no neighbor in that direction.
pub(crate) fn swap_neighbor_target(data: &EditorData, delta: i32) -> Option<(usize, usize, usize)> {
    let (row, col) = data.selected?;
    let len = data.rows.get(row).map_or(0, Vec::len);
    let target = col as isize + delta as isize;
    if target < 0 || target as usize >= len || target as usize == col {
        return None;
    }
    Some((row, col, target as usize))
}

/// Normalize the entry fields for the selected key and store them. Returns
/// the saved display text (`label`, `text`) for the log line.
pub(crate) fn apply_change(
    data: &mut EditorData,
    raw_label: &str,
    raw_text: &str,
    raw_shift: &str,
) -> Result<CustomKey, EditError> {
    let Some((row, col)) = data.selected else {
        return Err(EditError::NeedKey);
    };
    let label = raw_label.trim();
    let shift = raw_shift.trim();
    let position = format!("row {} key {}", row + 1, col + 1);
    let key = layout_json::normalize_key(
        (!label.is_empty()).then_some(raw_label),
        raw_text,
        (!shift.is_empty()).then_some(raw_shift),
        &position,
    )
    .map_err(EditError::Invalid)?;
    let Some(slot) = data.rows.get_mut(row).and_then(|keys| keys.get_mut(col)) else {
        return Err(EditError::OutOfRange);
    };
    *slot = key.clone();
    data.selected = Some((row, col));
    data.dirty = true;
    Ok(key)
}

/// Insert a new `a` key after the selected key (or at the end of the last
/// row when nothing is selected). Returns the new key's zero-based position.
pub(crate) fn add_key(data: &mut EditorData) -> Result<(usize, usize), EditError> {
    if data.rows.is_empty() {
        data.rows.push(Vec::new());
    }
    let selected = data.selected.filter(|(row, _)| *row < data.rows.len());
    let (row, col) = selected.unwrap_or_else(|| {
        let last = data.rows.len() - 1;
        (last, data.rows[last].len())
    });
    let len = data.rows[row].len();
    let col = col.min(len);
    if len >= MAX_KEYS_PER_ROW {
        return Err(EditError::MaxKey);
    }
    let insert_at = if selected.is_some() {
        (col + 1).min(len)
    } else {
        len
    };
    data.rows[row].insert(insert_at, default_key("a"));
    data.selected = Some((row, insert_at));
    data.dirty = true;
    Ok((row, insert_at))
}

/// Append a default `a s d` row and select its first key.
pub(crate) fn add_row(data: &mut EditorData) -> Result<usize, EditError> {
    if data.rows.len() >= MAX_ROWS {
        return Err(EditError::MaxRow);
    }
    data.rows
        .push(vec![default_key("a"), default_key("s"), default_key("d")]);
    let row = data.rows.len() - 1;
    data.selected = Some((row, 0));
    data.dirty = true;
    Ok(row)
}

/// Delete the selected key, removing its row when it becomes empty. The last
/// remaining key cannot be deleted. Selection is cleared afterwards.
pub(crate) fn delete_key(data: &mut EditorData) -> Result<(usize, usize), EditError> {
    let Some((row, col)) = data.selected else {
        return Err(EditError::NeedKey);
    };
    if data.rows.len() == 1 && data.rows[0].len() <= 1 {
        return Err(EditError::MinKey);
    }
    let Some(keys) = data.rows.get_mut(row) else {
        return Err(EditError::OutOfRange);
    };
    if col >= keys.len() {
        return Err(EditError::OutOfRange);
    }
    keys.remove(col);
    if keys.is_empty() {
        data.rows.remove(row);
    }
    data.selected = None;
    data.dirty = true;
    Ok((row, col))
}

/// Replace the rows (from the keyboard layout or defaults) and clear the
/// selection, marking the editor dirty.
pub(crate) fn reset_rows(data: &mut EditorData, rows: Vec<Vec<CustomKey>>) {
    data.rows = if rows.is_empty() {
        default_rows()
    } else {
        rows
    };
    data.selected = None;
    data.dirty = true;
}

#[cfg(test)]
mod tests {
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
        assert!(
            matches!(long, Err(EditError::Invalid(message)) if message.contains("longer than 8"))
        );
        let empty = apply_change(&mut data, "", "   ", "");
        assert!(
            matches!(empty, Err(EditError::Invalid(message)) if message.contains("text is empty"))
        );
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
}
