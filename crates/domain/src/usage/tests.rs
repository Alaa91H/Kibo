use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn forget_removes_usage_count_and_rewrites_file() {
    let dir = std::env::temp_dir().join(format!("vk-usage-forget-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("usage.txt");
    let mut usage = Usage::default();
    assert!(usage.record("Hello"));
    assert!(usage.record("world"));
    usage.save(&path).expect("save");
    assert!(!usage.forget("missing"));
    assert!(usage.forget("hello"));
    assert_eq!(usage.count("hello"), 0);
    assert_eq!(forget_from(&path, "missing").expect("missing"), 0);
    assert_eq!(forget_from(&path, "HELLO").expect("forget"), 1);
    let reloaded = Usage::load(&path).expect("reload");
    assert_eq!(reloaded.count("hello"), 0);
    assert_eq!(reloaded.count("world"), 1);
    assert_eq!(forget_from(&path, "world").expect("forget world"), 1);
    assert!(Usage::load(&path).expect("empty").is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn record_and_text_roundtrip() {
    let mut usage = Usage::default();
    assert!(usage.record("Hello"));
    assert!(usage.record("hello"));
    assert!(usage.record("مَرحبا"));
    assert!(!usage.record("two words"));
    assert_eq!(usage.count("hello"), 2);
    assert_eq!(usage.count("مَرْحَبَا"), 1);
    assert_eq!(usage.len(), 2);
    assert_eq!(usage.to_text(), "hello 2\nمرحبا 1\n");
    assert_eq!(Usage::from_text(&usage.to_text()), usage);
}

#[test]
fn parse_skips_bad_lines_and_caps_counts() {
    let usage = Usage::from_text(
        "hello 2\nHello 1\nbad word 3\njustaword\nx 4\n!!! 5\nworld 0\n\
         extra 2 more\nok 999999\nthe -1\n",
    );
    assert_eq!(usage.count("hello"), 3);
    assert_eq!(usage.count("ok"), MAX_COUNT);
    assert_eq!(usage.count("world"), 0);
    assert_eq!(usage.count("extra"), 0);
    assert_eq!(usage.count("the"), 0);
    assert_eq!(usage.len(), 2);
}

#[test]
fn record_respects_caps() {
    let mut usage = Usage::from_text("the 100000\n");
    assert!(!usage.record("the"));
    assert_eq!(usage.count("the"), MAX_COUNT);
    let mut text = String::new();
    for i in 0..MAX_WORDS {
        let a = char::from(b'a' + (i % 26) as u8);
        let b = char::from(b'a' + ((i / 26) % 26) as u8);
        let c = char::from(b'a' + ((i / 676) % 26) as u8);
        text.push_str(&format!("aa{a}{b}{c} 1\n"));
    }
    let mut full = Usage::from_text(&text);
    assert_eq!(full.len(), MAX_WORDS);
    assert!(!full.record("newone"));
    assert!(full.record("aaaaa"));
    assert_eq!(full.count("aaaaa"), 2);
}

#[test]
fn save_creates_owner_only_file() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("vk-usage-{}-{nanos}", std::process::id()));
    let path = dir.join("usage.txt");
    let mut usage = Usage::default();
    assert!(usage.record("hello"));
    assert!(usage.save(&path).is_ok());
    assert_eq!(Usage::load(&path).ok(), Some(usage));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let meta = std::fs::metadata(&path);
        assert!(meta.is_ok());
        if let Ok(meta) = meta {
            assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        }
    }
    assert_eq!(
        Usage::load(&dir.join("missing.txt")).ok(),
        Some(Usage::default())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn load_rejects_non_regular_oversized_and_non_utf8_files() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("vk-usage-bad-{}-{nanos}", std::process::id()));
    let as_dir = dir.join("usage_dir.txt");
    assert!(std::fs::create_dir_all(&as_dir).is_ok());
    assert!(Usage::load(&as_dir).is_err());
    let bad_utf8 = dir.join("bad_utf8.txt");
    assert!(std::fs::write(&bad_utf8, [0xff, 0xfe, 0x00]).is_ok());
    assert!(Usage::load(&bad_utf8).is_err());
    let big = dir.join("big.txt");
    let created = std::fs::File::create(&big);
    assert!(created.is_ok());
    if let Ok(file) = created {
        assert!(file.set_len(MAX_FILE_BYTES + 1).is_ok());
        assert!(Usage::load(&big).is_err());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
