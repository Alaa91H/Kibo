//! Custom keyboard layouts loaded from JSON files (KBoard port Phase K3).
//!
//! A layout file is a small JSON document:
//!
//! ```json
//! {
//!   "name": "my-layout",
//!   "rows": [
//!     [{"label": "ض", "text": "ض", "shift": "َ"}, {"text": "ص"}],
//!     [{"label": "Shift", "text": "Shift"}, {"text": "ا"}]
//!   ]
//! }
//! ```
//!
//! Each key needs a non-empty `text`; `label` defaults to the text (or the
//! dotted-circle display label for a lone haraka) and `shift` is the optional
//! Shift-level text. Unknown fields are ignored. Every text passes through
//! [`crate::digits::latin_digits`] so the fixed digits rule (ADR-0015) also
//! holds for custom layouts. The app re-reads the file when its modification
//! time or size changes ([`LayoutWatcher`]) and keeps the XKB layout when the
//! file is missing or invalid.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

use crate::digits::latin_digits;
use crate::keys::display_label;

/// Largest accepted layout row count.
pub const MAX_ROWS: usize = 8;
/// Largest accepted key count in one row.
pub const MAX_KEYS_PER_ROW: usize = 16;
/// Largest accepted key label length in characters.
pub const MAX_LABEL_CHARS: usize = 8;
/// Largest accepted key text (or shift text) length in characters.
pub const MAX_TEXT_CHARS: usize = 8;
/// Largest accepted layout name length in characters.
pub const MAX_NAME_CHARS: usize = 32;
/// Largest accepted layout file size in bytes.
pub const MAX_FILE_BYTES: u64 = 64 * 1024;

/// One key of a custom layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomKey {
    /// Label shown on the key button.
    pub label: String,
    /// Text typed at the base (unshifted) level.
    pub text: String,
    /// Text typed while Shift is active, when the key defines one.
    pub shift: Option<String>,
}

/// A validated custom layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomLayout {
    /// Layout name (`my-layout`).
    pub name: String,
    /// Key rows in display order.
    pub rows: Vec<Vec<CustomKey>>,
}

fn clean_raw(
    raw: &str,
    what: &str,
    max_chars: usize,
    allow_empty: bool,
) -> Result<Option<String>, String> {
    let cleaned = latin_digits(raw.trim());
    if cleaned.chars().any(char::is_control) {
        return Err(format!("{what} contains control characters"));
    }
    if cleaned.is_empty() {
        return if allow_empty {
            Ok(None)
        } else {
            Err(format!("{what} is empty"))
        };
    }
    if cleaned.chars().count() > max_chars {
        return Err(format!("{what} is longer than {max_chars} characters"));
    }
    Ok(Some(cleaned))
}

fn clean_field(
    value: &Value,
    what: &str,
    max_chars: usize,
    allow_empty: bool,
) -> Result<Option<String>, String> {
    let Some(raw) = value.as_str() else {
        return Err(format!("{what} must be a string"));
    };
    clean_raw(raw, what, max_chars, allow_empty)
}

/// Normalize and validate one key from raw editor or JSON fields. Fields are
/// trimmed and digits converted to Latin. `label = None` derives the display
/// label from the text (a lone haraka gets the dotted circle); an explicit
/// label must be non-empty. `shift = None` (or empty text when `Some`) means
/// the key has no Shift level. Errors name `position` (for example
/// `row 1 key 2 text is empty`).
pub fn normalize_key(
    label: Option<&str>,
    text: &str,
    shift: Option<&str>,
    position: &str,
) -> Result<CustomKey, String> {
    let text =
        clean_raw(text, &format!("{position} text"), MAX_TEXT_CHARS, false)?.unwrap_or_default();
    let label = match label {
        Some(raw) => clean_raw(raw, &format!("{position} label"), MAX_LABEL_CHARS, false)?
            .map(|label| {
                if label.chars().all(is_mark) {
                    display_label(&label)
                } else {
                    label
                }
            })
            .unwrap_or_else(|| display_label(&text)),
        None => display_label(&text),
    };
    let shift = match shift {
        Some(raw) => clean_raw(raw, &format!("{position} shift"), MAX_TEXT_CHARS, true)?,
        None => None,
    };
    Ok(CustomKey { label, text, shift })
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && name
            .chars()
            .all(|ch| ch.is_alphanumeric() || matches!(ch, ' ' | '_' | '-'))
        && name.chars().any(char::is_alphanumeric)
}

fn parse_key(value: &Value, row: usize, col: usize) -> Result<CustomKey, String> {
    let position = format!("row {} key {}", row + 1, col + 1);
    let object = value
        .as_object()
        .ok_or_else(|| format!("{position}: key must be an object"))?;
    let text_value = object
        .get("text")
        .ok_or_else(|| format!("{position}: missing text"))?;
    let raw_text = text_value
        .as_str()
        .ok_or_else(|| format!("{position} text must be a string"))?;
    let raw_label = match object.get("label") {
        None => None,
        Some(value) => Some(
            value
                .as_str()
                .ok_or_else(|| format!("{position} label must be a string"))?,
        ),
    };
    let raw_shift = match object.get("shift") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_str()
                .ok_or_else(|| format!("{position} shift must be a string"))?,
        ),
    };
    normalize_key(raw_label, raw_text, raw_shift, &position)
}

fn is_mark(ch: char) -> bool {
    let cp = ch as u32;
    (0x064B..=0x065F).contains(&cp) || (0x0610..=0x061A).contains(&cp) || cp == 0x0670
}

/// Parse and validate a layout JSON document.
pub fn parse_layout(text: &str) -> Result<CustomLayout, String> {
    let root: Value = serde_json::from_str(text).map_err(|err| format!("invalid JSON: {err}"))?;
    let object = root
        .as_object()
        .ok_or_else(|| "layout root must be a JSON object".to_string())?;
    let name = match object.get("name") {
        Some(value) => clean_field(value, "name", MAX_NAME_CHARS, false)?
            .ok_or_else(|| "name is empty".to_string())?,
        None => return Err("layout has no name".to_string()),
    };
    if !valid_name(&name) {
        return Err(
            "name may contain only letters, digits, spaces, '_' and '-' (max 32 characters)"
                .to_string(),
        );
    }
    let rows_value = object
        .get("rows")
        .and_then(Value::as_array)
        .ok_or_else(|| "layout needs a rows array".to_string())?;
    if rows_value.is_empty() {
        return Err("layout has no rows".to_string());
    }
    if rows_value.len() > MAX_ROWS {
        return Err(format!("layout has more than {MAX_ROWS} rows"));
    }
    let mut rows = Vec::with_capacity(rows_value.len());
    for (row_index, row_value) in rows_value.iter().enumerate() {
        let keys_value = row_value
            .as_array()
            .ok_or_else(|| format!("row {} must be an array of keys", row_index + 1))?;
        if keys_value.is_empty() {
            return Err(format!("row {} is empty", row_index + 1));
        }
        if keys_value.len() > MAX_KEYS_PER_ROW {
            return Err(format!(
                "row {} has more than {MAX_KEYS_PER_ROW} keys",
                row_index + 1
            ));
        }
        let mut row = Vec::with_capacity(keys_value.len());
        for (col_index, key_value) in keys_value.iter().enumerate() {
            row.push(parse_key(key_value, row_index, col_index)?);
        }
        rows.push(row);
    }
    Ok(CustomLayout { name, rows })
}

/// Load and validate a layout file. Only regular UTF-8 files up to
/// [`MAX_FILE_BYTES`] are accepted.
pub fn load_layout(path: &Path) -> Result<CustomLayout, String> {
    let meta = fs::metadata(path).map_err(|err| format!("cannot read layout file: {err}"))?;
    if !meta.is_file() {
        return Err("layout path is not a regular file".to_string());
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(format!("layout file is larger than {MAX_FILE_BYTES} bytes"));
    }
    let text = fs::read_to_string(path).map_err(|err| format!("cannot read layout file: {err}"))?;
    parse_layout(&text)
}

/// Rows of `(label, text)` pairs for the current Shift state. A key without
/// a `shift` text keeps its base text and label when Shift is active.
pub fn key_rows(layout: &CustomLayout, shifted: bool) -> Vec<Vec<(String, String)>> {
    layout
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|key| match (shifted, &key.shift) {
                    (true, Some(shift)) => (display_label(shift), shift.clone()),
                    _ => (key.label.clone(), key.text.clone()),
                })
                .collect()
        })
        .collect()
}

/// Serialize a custom layout to pretty JSON that [`parse_layout`] accepts.
/// `shift` is written only when the key defines one.
pub fn to_json(layout: &CustomLayout) -> Result<String, String> {
    let rows: Vec<Vec<Value>> = layout
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|key| {
                    let mut object = serde_json::Map::new();
                    object.insert("label".into(), Value::String(key.label.clone()));
                    object.insert("text".into(), Value::String(key.text.clone()));
                    if let Some(shift) = &key.shift {
                        object.insert("shift".into(), Value::String(shift.clone()));
                    }
                    Value::Object(object)
                })
                .collect()
        })
        .collect();
    let mut root = serde_json::Map::new();
    root.insert("name".into(), Value::String(layout.name.clone()));
    root.insert(
        "rows".into(),
        Value::Array(rows.into_iter().map(Value::Array).collect()),
    );
    serde_json::to_string_pretty(&Value::Object(root))
        .map_err(|err| format!("cannot serialize layout: {err}"))
}

/// Validate and save a custom layout JSON file, creating parent directories.
/// The written document is re-parsed first so an invalid layout is never saved.
pub fn save_layout(path: &Path, layout: &CustomLayout) -> Result<(), String> {
    let json = to_json(layout)?;
    let parsed = parse_layout(&json)?;
    let written = to_json(&parsed)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("cannot create layout folder: {err}"))?;
    }
    fs::write(path, written).map_err(|err| format!("cannot write layout file: {err}"))
}

/// Re-reads a layout file whenever its modification time or size changes, so
/// manual edits apply without restarting Kibo.
#[derive(Debug, Clone)]
pub struct LayoutWatcher {
    path: PathBuf,
    stamp: Option<(SystemTime, u64)>,
    layout: Option<CustomLayout>,
    error: Option<String>,
}

impl LayoutWatcher {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            stamp: None,
            layout: None,
            error: None,
        }
    }

    /// Last successfully loaded layout (kept until the file changes again).
    pub fn current(&self) -> Option<&CustomLayout> {
        self.layout.as_ref()
    }

    /// Last load or parse error, cleared by a successful reload.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reload the file when its modification time or size changed. Returns
    /// true when the state changed (file created, edited or removed).
    pub fn reload_if_changed(&mut self) -> bool {
        let meta = fs::metadata(&self.path);
        match meta {
            Ok(meta) if meta.is_file() => {
                let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                let stamp = (modified, meta.len());
                if self.stamp == Some(stamp) {
                    return false;
                }
                self.stamp = Some(stamp);
                match load_layout(&self.path) {
                    Ok(layout) => {
                        self.layout = Some(layout);
                        self.error = None;
                    }
                    Err(err) => {
                        self.layout = None;
                        self.error = Some(err);
                    }
                }
                true
            }
            _ => {
                let had_state =
                    self.stamp.is_some() || self.layout.is_some() || self.error.is_some();
                if !had_state {
                    return false;
                }
                self.stamp = None;
                self.layout = None;
                self.error = None;
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("kibo-layout-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn parses_a_two_row_layout_with_defaults_and_digits() {
        let text = r#"{
            "name": "ar-custom",
            "extra": true,
            "rows": [
                [{"text": "ض", "shift": "َ"}, {"label": "1", "text": "١"}],
                [{"label": "Enter", "text": "⏎"}]
            ]
        }"#;
        let layout = parse_layout(text).expect("layout");
        assert_eq!(layout.name, "ar-custom");
        assert_eq!(layout.rows.len(), 2);
        let first = &layout.rows[0][0];
        assert_eq!(first.label, "ض");
        assert_eq!(first.text, "ض");
        assert_eq!(first.shift.as_deref(), Some("َ"));
        // Fixed digits rule: Arabic-Indic digit becomes Latin.
        assert_eq!(layout.rows[0][1].text, "1");
        assert_eq!(layout.rows[0][1].label, "1");
        assert_eq!(layout.rows[1][0].text, "⏎");

        let base = key_rows(&layout, false);
        assert_eq!(base[0][0], ("ض".to_string(), "ض".to_string()));
        assert_eq!(base[1][0], ("Enter".to_string(), "⏎".to_string()));
        let shifted = key_rows(&layout, true);
        assert_eq!(shifted[0][0].1, "َ");
        assert_eq!(shifted[0][0].0, "\u{25CC}\u{064E}");
        // A key without a shift text keeps its base text.
        assert_eq!(shifted[1][0], ("Enter".to_string(), "⏎".to_string()));
    }

    #[test]
    fn to_json_and_save_layout_round_trip() {
        let layout = CustomLayout {
            name: "round trip".into(),
            rows: vec![
                vec![
                    CustomKey {
                        label: "Q".into(),
                        text: "q".into(),
                        shift: Some("Q".into()),
                    },
                    CustomKey {
                        label: "ض".into(),
                        text: "ض".into(),
                        shift: None,
                    },
                ],
                vec![CustomKey {
                    label: "1".into(),
                    text: "١".into(),
                    shift: None,
                }],
            ],
        };
        let json = to_json(&layout).expect("serialize");
        let parsed = parse_layout(&json).expect("round trip");
        assert_eq!(parsed.name, "round trip");
        assert_eq!(parsed.rows[0][0], layout.rows[0][0]);
        assert_eq!(parsed.rows[0][1], layout.rows[0][1]);
        // Digits are normalized to Latin on save and parse.
        assert_eq!(parsed.rows[1][0].text, "1");
        let dir = temp_dir("roundtrip");
        let path = dir.join("layouts").join("round-trip.json");
        save_layout(&path, &layout).expect("save");
        let loaded = load_layout(&path).expect("load");
        assert_eq!(loaded, parsed);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalize_key_defaults_labels_and_validates_fields() {
        let key = normalize_key(None, " ١ ", None, "row 1 key 1").expect("valid");
        assert_eq!(key.text, "1");
        assert_eq!(key.label, "1");
        assert_eq!(key.shift, None);
        let mark = normalize_key(Some("َ"), "a", Some(" "), "row 1 key 2").expect("valid");
        assert_eq!(mark.label, "\u{25CC}\u{064E}");
        assert_eq!(mark.shift, None);
        let explicit = normalize_key(Some("Q"), "q", Some("Q"), "row 1 key 3").expect("valid");
        assert_eq!(explicit.shift.as_deref(), Some("Q"));
        for (label, text, shift, needle) in [
            (Some(""), "a", None, "label is empty"),
            (None, "  ", None, "text is empty"),
            (None, "abcdefghi", None, "longer than 8"),
            (None, "a\tb", None, "control characters"),
            (None, "a", Some("abcdefghi"), "longer than 8"),
        ] {
            let err = normalize_key(label, text, shift, "row 2 key 1").expect_err("invalid");
            assert!(
                err.contains(needle) && err.starts_with("row 2 key 1"),
                "unexpected error for {label:?}/{text:?}/{shift:?}: {err}"
            );
        }
    }

    #[test]
    fn rejects_invalid_layouts_with_clear_errors() {
        let cases = [
            ("not json", "invalid JSON"),
            ("[]", "root must be a JSON object"),
            (r#"{"rows":[]}"#, "no name"),
            (r#"{"name":"x","rows":[]}"#, "no rows"),
            (r#"{"name":"","rows":[[{"text":"a"}]]}"#, "name is empty"),
            (
                r#"{"name":"bad/name","rows":[[{"text":"a"}]]}"#,
                "letters, digits",
            ),
            (r#"{"name":"x","rows":[{}]}"#, "must be an array"),
            (r#"{"name":"x","rows":[[]]}"#, "row 1 is empty"),
            (r#"{"name":"x","rows":[["a"]]}"#, "key must be an object"),
            (r#"{"name":"x","rows":[[{"label":"a"}]]}"#, "missing text"),
            (r#"{"name":"x","rows":[[{"text":" "}]]}"#, "text is empty"),
            (
                r#"{"name":"x","rows":[[{"text":"abcdefghi"}]]}"#,
                "longer than 8",
            ),
            (
                r#"{"name":"x","rows":[[{"label":"abcdefghi","text":"a"}]]}"#,
                "longer than 8",
            ),
            (
                r#"{"name":"x","rows":[[{"text":"a\tb"}]]}"#,
                "control characters",
            ),
        ];
        for (text, needle) in cases {
            let err = parse_layout(text).expect_err("must fail");
            assert!(
                err.contains(needle),
                "error for {text} should mention '{needle}', got '{err}'"
            );
        }
        let too_many_rows = (0..=MAX_ROWS)
            .map(|_| r#"[{"text":"a"}]"#)
            .collect::<Vec<_>>()
            .join(",");
        let text = format!(r#"{{"name":"x","rows":[{too_many_rows}]}}"#);
        assert!(
            parse_layout(&text)
                .expect_err("too many rows")
                .contains("more than 8 rows")
        );
        let too_many_keys = (0..=MAX_KEYS_PER_ROW)
            .map(|_| r#"{"text":"a"}"#)
            .collect::<Vec<_>>()
            .join(",");
        let text = format!(r#"{{"name":"x","rows":[[{too_many_keys}]]}}"#);
        assert!(
            parse_layout(&text)
                .expect_err("too many keys")
                .contains("more than 16 keys")
        );
    }

    #[test]
    fn watcher_reloads_on_change_and_clears_on_removal() {
        let dir = temp_dir("watcher");
        let path = dir.join("layout.json");
        let mut watcher = LayoutWatcher::new(&path);
        // A missing file at start is not a change.
        assert!(!watcher.reload_if_changed());
        assert!(watcher.current().is_none());
        assert!(watcher.error().is_none());

        let first = r#"{"name":"one","rows":[[{"text":"a"}]]}"#;
        fs::write(&path, first).expect("write");
        assert!(watcher.reload_if_changed());
        assert_eq!(watcher.current().map(|l| l.name.as_str()), Some("one"));
        assert!(watcher.error().is_none());
        assert_eq!(watcher.path(), path.as_path());
        // Unchanged file: no reload.
        assert!(!watcher.reload_if_changed());

        let second = r#"{"name":"two","rows":[[{"text":"b"},{"text":"c"}]]}"#;
        let mut file = fs::File::create(&path).expect("create");
        file.write_all(second.as_bytes()).expect("write");
        drop(file);
        assert!(watcher.reload_if_changed());
        let layout = watcher.current().expect("layout");
        assert_eq!(layout.name, "two");
        assert_eq!(layout.rows[0].len(), 2);

        fs::write(&path, "{ broken").expect("write invalid");
        assert!(watcher.reload_if_changed());
        assert!(watcher.current().is_none());
        assert!(watcher.error().is_some_and(|e| e.contains("invalid JSON")));
        assert!(!watcher.reload_if_changed());

        fs::remove_file(&path).expect("remove");
        assert!(watcher.reload_if_changed());
        assert!(watcher.current().is_none());
        assert!(watcher.error().is_none());
        assert!(!watcher.reload_if_changed());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_layout_rejects_directories_and_oversized_files() {
        let dir = temp_dir("files");
        let missing = dir.join("missing.json");
        assert!(
            load_layout(&missing)
                .expect_err("missing")
                .contains("cannot read")
        );
        assert!(
            load_layout(&dir)
                .expect_err("dir")
                .contains("not a regular file")
        );

        let big = dir.join("big.json");
        let padding = " ".repeat(usize::try_from(MAX_FILE_BYTES).unwrap_or(0) + 1);
        fs::write(
            &big,
            format!(r#"{{"name":"x","rows":[[{{"text":"a"}}]]}}{padding}"#),
        )
        .expect("write big");
        assert!(load_layout(&big).expect_err("big").contains("larger than"));

        let good = dir.join("good.json");
        fs::write(&good, r#"{"name":"ok","rows":[[{"text":"a"}]]}"#).expect("write good");
        assert_eq!(load_layout(&good).expect("good").name, "ok");
        let _ = fs::remove_dir_all(&dir);
    }
}
