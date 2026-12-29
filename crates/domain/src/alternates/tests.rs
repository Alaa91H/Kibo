use super::*;

#[test]
fn arabic_defaults_match_the_plan() {
    let map = defaults("ara", false);
    assert_eq!(map["ا"], vec!["أ", "إ", "آ", "ٱ"]);
    assert_eq!(map["ي"], vec!["ى", "ئ"]);
    assert_eq!(map["و"], vec!["ؤ"]);
    assert_eq!(map["."], vec!["،", "؟", "!"]);
    assert_eq!(map["ض"], vec!["1"]);
    assert_eq!(map["ح"], vec!["0"]);
    assert!(!map.contains_key("د"));
    assert!(!map.contains_key("q"));
    let us = defaults("us", false);
    assert_eq!(us["q"], vec!["1"]);
    assert_eq!(us["p"], vec!["0"]);
    assert_eq!(us["."], vec![",", "?", "!"]);
}

#[test]
fn similar_letters_merge_into_hold_to_choose_alternates() {
    let mut rows: Vec<Vec<String>> = vec![
        vec!["ض", "ص", "ث"],
        vec!["ش", "س", "ي", "ا"],
        vec!["ذ", "ئ", "ء", "ؤ", "ر", "ى", "ة", "و"],
    ]
    .into_iter()
    .map(|row| row.into_iter().map(str::to_string).collect())
    .collect();
    let map = defaults("ara", true);
    merge_similar_rows(&mut rows, &map);
    assert_eq!(rows[1], vec!["ش", "س", "ي", "ا"]);
    assert_eq!(rows[2], vec!["ذ", "ء", "ر", "ة", "و"]);
    assert!(map["ي"].contains(&"ى".to_string()));
    assert!(map["ي"].contains(&"ئ".to_string()));
    assert!(map["و"].contains(&"ؤ".to_string()));
    assert!(map["ا"].contains(&"أ".to_string()));
    assert_eq!(similar_base("ئ"), Some("ي"));
    assert_eq!(similar_base("ب"), None);
}

#[test]
fn similar_letters_stay_when_no_alternate_reaches_them() {
    let mut rows: Vec<Vec<String>> = vec![
        vec!["ي", "و", "ئ", "ؤ"]
            .into_iter()
            .map(str::to_string)
            .collect(),
    ];
    let mut custom = AlternateMap::new();
    custom.insert("ي".into(), Vec::new());
    let map = effective("ara", true, &custom);
    merge_similar_rows(&mut rows, &map);
    assert_eq!(rows[0], vec!["ي", "و", "ئ"]);
    assert!(!rows[0].contains(&"ؤ".to_string()));
}

#[test]
fn number_row_hides_digit_alternates() {
    let map = defaults("ara", true);
    assert!(!map.contains_key("ض"));
    assert!(!map.contains_key("q"));
    assert_eq!(map["ا"], vec!["أ", "إ", "آ", "ٱ"]);
    let us = defaults("us", true);
    assert!(!us.contains_key("q"));
    assert_eq!(us["."], vec![",", "?", "!"]);
}

#[test]
fn custom_overrides_add_remove_reorder_and_reset() {
    let mut custom = AlternateMap::new();
    add(&mut custom, "ara", false, "ا", "ء").expect("add");
    let list = effective("ara", false, &custom);
    assert_eq!(list["ا"], vec!["أ", "إ", "آ", "ٱ", "ء"]);
    assert_eq!(current(&custom, "ara", false, "ا").len(), 5);

    assert!(reorder(&mut custom, "ara", false, "ا", "ء", true).expect("move up"));
    assert_eq!(
        effective("ara", false, &custom)["ا"],
        vec!["أ", "إ", "آ", "ء", "ٱ"]
    );
    assert!(reorder(&mut custom, "ara", false, "ا", "أ", false).expect("move down"));
    assert_eq!(
        effective("ara", false, &custom)["ا"],
        vec!["إ", "أ", "آ", "ء", "ٱ"]
    );
    assert!(!reorder(&mut custom, "ara", false, "ا", "إ", true).expect("at front"));
    assert!(remove(&mut custom, "ara", false, "ا", "ء").expect("remove"));
    assert_eq!(
        effective("ara", false, &custom)["ا"],
        vec!["إ", "أ", "آ", "ٱ"]
    );
    assert!(!remove(&mut custom, "ara", false, "ا", "zz").expect("missing"));

    reset(&mut custom, Some("ا"));
    assert_eq!(
        effective("ara", false, &custom)["ا"],
        vec!["أ", "إ", "آ", "ٱ"]
    );

    add(&mut custom, "us", false, "a", "١").expect("digit converted");
    assert_eq!(effective("us", false, &custom)["a"], vec!["1"]);
    assert!(add(&mut custom, "us", false, "a", "1").is_err());

    let mut empty = AlternateMap::new();
    empty.insert(".".into(), Vec::new());
    assert!(!effective("us", false, &empty).contains_key("."));
    reset(&mut empty, None);
    assert!(effective("us", false, &empty).contains_key("."));
}

#[test]
fn set_list_cleans_digits_and_validates() {
    let mut custom = AlternateMap::new();
    let list = set_list(
        &mut custom,
        "x",
        &["١".to_string(), "2".to_string(), "1".to_string()],
    )
    .expect("valid list");
    assert_eq!(list, vec!["1", "2"]);
    assert!(set_list(&mut custom, "", &["1".into()]).is_err());
    assert!(set_list(&mut custom, "x", &["  ".into()]).is_err());
    assert!(validate_custom(&custom).is_ok());
    let bad = AlternateMap::from([("k".to_string(), vec!["\u{7}".to_string()])]);
    assert!(validate_custom(&bad).is_err());
}
