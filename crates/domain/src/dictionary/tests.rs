use super::*;

#[test]
fn normalize_accepts_only_matchable_letters() {
    assert_eq!(normalize_word("  Kibology ").unwrap(), "kibology");
    assert_eq!(normalize_word("مَرحبا").unwrap(), "مرحبا");
    assert_eq!(normalize_word("مــرحبا").unwrap(), "مرحبا");
    assert!(normalize_word("k").is_err());
    assert!(normalize_word("two words").is_err());
    assert!(normalize_word("😀").is_err());
    assert!(normalize_word("Привет").is_err());
    assert!(normalize_word("").is_err());
    // Words the suggestion matcher could never reach are rejected:
    // accented Latin, digits, apostrophe and hyphen.
    assert!(normalize_word("über").is_err());
    assert!(normalize_word("café").is_err());
    assert!(normalize_word("O'Brien").is_err());
    assert!(normalize_word("covid19").is_err());
    assert!(normalize_word("well-known").is_err());
}

#[test]
fn filtered_words_are_refused_on_add_and_import() {
    let mut dict = Dictionary::default();
    assert!(dict.add("fuck").is_err());
    assert!(dict.add("Fucking").is_err());
    assert!(dict.add("شرموطة").is_err());
    assert!(dict.add("fuckش").is_err());
    assert!(dict.add("شرموطa").is_err());
    assert!(normalize_word("abcشر").is_err());
    assert!(dict.is_empty());
    assert!(dict.add("hello").is_ok());
    assert!(dict.import("fine\nfucking\n").is_err());
    assert_eq!(dict.words(), ["hello"]);
}

#[test]
fn add_remove_and_clear() {
    let mut dict = Dictionary::default();
    assert_eq!(dict.add("Kibology").unwrap(), ("kibology".into(), true));
    assert_eq!(dict.add("kibology").unwrap(), ("kibology".into(), false));
    assert_eq!(dict.add("مرحبا").unwrap(), ("مرحبا".into(), true));
    assert_eq!(dict.words(), ["kibology", "مرحبا"]);
    assert_eq!(dict.remove("KIBOLOGY").unwrap(), ("kibology".into(), true));
    assert_eq!(dict.remove("missing").unwrap(), ("missing".into(), false));
    assert_eq!(dict.clear(), 1);
    assert!(dict.is_empty());
}

#[test]
fn text_roundtrip_and_import_validation() {
    let dict = Dictionary::from_text("# comment\nKibology\n\nمرحبا\nkibology\n").unwrap();
    assert_eq!(dict.words(), ["kibology", "مرحبا"]);
    assert_eq!(dict.to_text(), "kibology\nمرحبا\n");
    let reparsed = Dictionary::from_text(&dict.to_text()).unwrap();
    assert_eq!(reparsed, dict);
    assert!(Dictionary::from_text("okword\nbad word\n").is_err());

    let mut target = Dictionary::default();
    target.add("alpha").unwrap();
    let added = target.import("beta\nalpha\ngamma\n").unwrap();
    assert_eq!(added, 2);
    assert_eq!(target.words(), ["alpha", "beta", "gamma"]);
    // A bad import changes nothing.
    assert!(target.import("delta\nno good\n").is_err());
    assert_eq!(target.words(), ["alpha", "beta", "gamma"]);
}

#[test]
fn normalize_word_converts_then_rejects_arabic_digits() {
    // Fixed digits rule (ADR-0015): the input passes through latin_digits
    // first, then the digit is rejected like any other non-letter.
    let err = normalize_word("مر١").expect_err("Arabic digit is not a letter");
    assert!(err.to_string().contains("'1'"), "{err}");
    assert!(normalize_word("٤٥٦").is_err());
    assert_eq!(normalize_word("مرحبا").expect("letters only"), "مرحبا");
}

#[test]
fn save_and_load_roundtrip_and_missing_file() {
    let dir = std::env::temp_dir().join(format!("vk-dict-test-{}", std::process::id()));
    let path = dir.join("dictionary.txt");
    let _ = std::fs::remove_file(&path);
    assert_eq!(Dictionary::load(&path).unwrap().len(), 0);
    let mut dict = Dictionary::default();
    dict.add("Kibology").unwrap();
    dict.add("مرحبا").unwrap();
    dict.save(&path).unwrap();
    let loaded = Dictionary::load(&path).unwrap();
    assert_eq!(loaded, dict);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    assert!(!forget_from(&path, "missing").unwrap());
    assert!(forget_from(&path, "KIBOLOGY").unwrap());
    let after = Dictionary::load(&path).unwrap();
    assert_eq!(after.words(), ["مرحبا"]);
    assert!(forget_from(&path, "مرحبا").unwrap());
    assert!(Dictionary::load(&path).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
