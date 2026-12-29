use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = env::temp_dir().join(format!("vk-worddata-{tag}-{}-{nanos}", std::process::id()));
    assert!(fs::create_dir_all(&dir).is_ok(), "create temp dir");
    dir
}

#[test]
fn embedded_lists_are_valid_and_sorted() {
    for (name, text, min) in [("en", EN_EMBEDDED, 305), ("ar", AR_EMBEDDED, 280)] {
        let words = parse_words(text);
        assert!(words.len() >= min, "{name}: only {} words", words.len());
        for pair in words.windows(2) {
            assert!(pair[0] < pair[1], "{name}: not sorted/unique at {pair:?}");
        }
    }
}

#[test]
fn parse_words_skips_comments_blank_and_invalid_lines() {
    let words = parse_words(
        "# comment\n\nHello\nworld\r\n123\n!!!\nمرحبا\nHello world\nكلمة English\nzebra\nx\n",
    );
    // One-letter `x` is shorter than the minimum word length.
    assert_eq!(words, vec!["hello", "world", "zebra", "مرحبا"]);
}

#[test]
fn parse_words_enforces_word_length_limits() {
    let long = "a".repeat(MAX_WORD_CHARS + 1);
    let text = format!("ok\n{long}\n");
    assert_eq!(parse_words(&text), vec!["ok"]);
    let max = "b".repeat(MAX_WORD_CHARS);
    assert_eq!(parse_words(&max), vec![max]);
    let arabic_long = "م".repeat(MAX_WORD_CHARS + 1);
    assert!(parse_words(&arabic_long).is_empty());
}

#[test]
fn candidate_dirs_follow_the_documented_order() {
    let exe = Path::new("/opt/kibo/bin/kibo");
    let dirs = candidate_dirs_from(Some(OsStr::new("/custom/data")), Some(exe));
    assert_eq!(
        dirs,
        vec![
            PathBuf::from("/custom/data"),
            PathBuf::from("/opt/kibo/bin/data"),
            PathBuf::from("/opt/kibo/share/kibo/data"),
        ]
    );
    // An empty variable or missing executable adds nothing for that part.
    let dirs = candidate_dirs_from(Some(OsStr::new("")), None);
    assert!(dirs.is_empty());
    let dirs = candidate_dirs_from(None, Some(Path::new("kibo")));
    assert_eq!(dirs, vec![PathBuf::from("data")]);
    let dirs = candidate_dirs_from(None, Some(exe));
    assert_eq!(
        dirs,
        vec![
            PathBuf::from("/opt/kibo/bin/data"),
            PathBuf::from("/opt/kibo/share/kibo/data"),
        ]
    );
}

#[test]
fn data_file_overrides_embedded_with_fallback() {
    let dir = temp_dir("override");
    assert!(fs::write(dir.join(EN_FILE), "# custom\n\nZeta\nalpha\nalpha\n").is_ok());
    assert!(fs::write(dir.join(AR_FILE), "123\n!!!\n").is_ok());
    let dirs = vec![dir.clone()];
    assert_eq!(
        load_words_from(&dirs, EN_FILE, EN_EMBEDDED),
        vec!["alpha", "zeta"]
    );
    // An empty or invalid file falls back to the embedded list.
    assert_eq!(
        load_words_from(&dirs, AR_FILE, EN_EMBEDDED),
        parse_words(EN_EMBEDDED)
    );
    // A missing file falls back too.
    assert_eq!(
        load_words_from(&dirs, "missing.txt", EN_EMBEDDED),
        parse_words(EN_EMBEDDED)
    );
    // A directory with the data file name is skipped.
    let sub = dir.join("as_dir");
    assert!(fs::create_dir_all(sub.join(EN_FILE)).is_ok());
    assert_eq!(
        load_words_from(std::slice::from_ref(&sub), EN_FILE, EN_EMBEDDED),
        parse_words(EN_EMBEDDED)
    );
    // A file larger than the size cap is skipped.
    let big = temp_dir("big");
    let oversized = vec![b'a'; MAX_FILE_BYTES as usize + 1];
    assert!(fs::write(big.join(EN_FILE), &oversized).is_ok());
    assert_eq!(
        load_words_from(std::slice::from_ref(&big), EN_FILE, EN_EMBEDDED),
        parse_words(EN_EMBEDDED)
    );
    // More words than the count cap is skipped.
    let many = temp_dir("many");
    let mut text = String::new();
    for i in 0..=MAX_FILE_WORDS {
        text.push_str(&format!("w{i:05}\n"));
    }
    assert!(fs::write(many.join(EN_FILE), text).is_ok());
    assert_eq!(
        load_words_from(std::slice::from_ref(&many), EN_FILE, EN_EMBEDDED),
        parse_words(EN_EMBEDDED)
    );
    // The first directory with a valid file wins.
    let first = temp_dir("first");
    assert!(fs::write(first.join(EN_FILE), "First\n").is_ok());
    let second = temp_dir("second");
    assert!(fs::write(second.join(EN_FILE), "Second\n").is_ok());
    assert_eq!(
        load_words_from(&[first.clone(), second.clone()], EN_FILE, EN_EMBEDDED),
        vec!["first"]
    );
    for path in [dir, sub, big, many, first, second] {
        let _ = fs::remove_dir_all(path);
    }
}
