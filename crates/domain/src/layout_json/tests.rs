use super::*;
use std::io::Write as _;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vk-layout-test-{}-{name}", std::process::id()));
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

#[test]
fn accepts_maximum_dimensions_and_rejects_one_past_each_limit() {
    let max_keys = (0..MAX_KEYS_PER_ROW)
        .map(|_| r#"{"text":"a"}"#)
        .collect::<Vec<_>>()
        .join(",");
    let max_rows = (0..MAX_ROWS)
        .map(|_| format!("[{max_keys}]"))
        .collect::<Vec<_>>()
        .join(",");
    let max_name = "n".repeat(MAX_NAME_CHARS);
    let max_text = "t".repeat(MAX_TEXT_CHARS);
    let doc = format!(r#"{{"name":"{max_name}","rows":[{max_rows}]}}"#);
    let layout = parse_layout(&doc).expect("maximum dimensions accepted");
    assert_eq!(layout.rows.len(), MAX_ROWS);
    assert_eq!(layout.rows[0].len(), MAX_KEYS_PER_ROW);
    assert_eq!(layout.rows[0][0].text, "a");

    let key = format!(r#"{{"label":"{max_text}","text":"{max_text}"}}"#);
    let doc = format!(r#"{{"name":"x","rows":[[{key}]]}}"#);
    assert_eq!(
        parse_layout(&doc).expect("max key accepted").rows[0][0].text,
        max_text
    );

    let long_name = format!(
        r#"{{"name":"{}","rows":[[{{"text":"a"}}]]}}"#,
        "n".repeat(MAX_NAME_CHARS + 1)
    );
    assert!(
        parse_layout(&long_name)
            .expect_err("name too long")
            .contains("longer than")
    );
    let long_text = format!("t{}", "t".repeat(MAX_TEXT_CHARS));
    let doc = format!(r#"{{"name":"x","rows":[[{{"text":"{long_text}"}}]]}}"#);
    assert!(
        parse_layout(&doc)
            .expect_err("text too long")
            .contains("longer than")
    );
    let rows = (0..=MAX_ROWS)
        .map(|_| r#"[{"text":"a"}]"#)
        .collect::<Vec<_>>()
        .join(",");
    let doc = format!(r#"{{"name":"x","rows":[{rows}]}}"#);
    assert!(
        parse_layout(&doc)
            .expect_err("too many rows")
            .contains("more than")
    );
}

#[test]
fn truncated_and_mutated_documents_never_panic() {
    let valid =
        r#"{"name":"ar-custom","rows":[[{"text":"ض","shift":"َ"},{"label":"Q","text":"q"}]]}"#;
    for end in valid
        .char_indices()
        .map(|(index, _)| index)
        .chain(std::iter::once(valid.len()))
    {
        if let Ok(layout) = parse_layout(&valid[..end]) {
            assert!(!layout.rows.is_empty());
        }
    }
    let nested = format!(
        r#"{{"name":"x","rows":{}{}}}"#,
        "[".repeat(256),
        "]".repeat(256)
    );
    assert!(parse_layout(&nested).is_err());
    let mut state = 0x9e37_79b9u64;
    for _ in 0..512 {
        state = state
            .wrapping_mul(2862933555777941757)
            .wrapping_add(3037000493);
        let alphabet = b"{}[],:0a tnr";
        let mut bytes = valid.as_bytes().to_vec();
        let pos = (state as usize) % bytes.len();
        bytes[pos] = alphabet[((state >> 32) as usize) % alphabet.len()];
        if let Ok(text) = std::str::from_utf8(&bytes) {
            let result = parse_layout(text);
            if let Ok(layout) = result {
                assert!(layout.rows.len() <= MAX_ROWS);
                assert!(layout.rows.iter().all(|row| row.len() <= MAX_KEYS_PER_ROW));
            }
        }
    }
}
