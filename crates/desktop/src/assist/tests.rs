use super::*;

#[test]
fn suggestion_words_convert_arabic_digits() {
    assert_eq!(clean_word("سنة٢٠٢٦"), "سنة2026");
    assert_eq!(clean_word("٩٩"), "99");
    assert_eq!(clean_word("hello"), "hello");
}

#[test]
fn file_stamp_tracks_writes_and_disappearance() {
    let path = std::env::temp_dir().join(format!(
        "vk-stamp-{}-{:?}.txt",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = fs::remove_file(&path);
    assert_eq!(file_stamp(Some(&path)), None);
    assert_eq!(file_stamp(None), None);
    fs::write(&path, b"one").expect("write stamp file");
    let first = file_stamp(Some(&path)).expect("stamp after write");
    fs::write(&path, b"two words").expect("rewrite stamp file");
    let second = file_stamp(Some(&path)).expect("stamp after rewrite");
    assert_ne!(first, second);
    fs::remove_file(&path).expect("remove stamp file");
    assert_eq!(file_stamp(Some(&path)), None);
}
