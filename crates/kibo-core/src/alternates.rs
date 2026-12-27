//! Long-press alternate symbols (completion plan Phase 2, ADR-0017).
//!
//! Default alternates cover the Arabic letters named in the plan (`ا ← أ إ آ`,
//! `ي ← ى ئ`, `و ← ؤ`, `. ← ، ؟ !`), plus the fixed Latin digits on the top
//! letter row when the number row is hidden. Users can override any key; the
//! override list is stored in `keyboard.alternates` in `config.json`.

use std::collections::BTreeMap;

use crate::digits::latin_digits;

/// Map from a key label to its alternate symbols, in display order.
pub type AlternateMap = BTreeMap<String, Vec<String>>;

/// Top-row digit alternates for the English (US) layout.
const US_TOP_ROW: [&str; 10] = ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"];
/// Top-row digit alternates for the Arabic layout (`ara`).
const AR_TOP_ROW: [&str; 10] = ["ض", "ص", "ث", "ق", "ف", "غ", "ع", "ه", "خ", "ح"];
const DIGITS: [&str; 10] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];

/// Default alternate lists for a layout.
///
/// When `number_row` is true the top row already shows the digits, so the
/// digit alternates are left out.
pub fn defaults(layout: &str, number_row: bool) -> AlternateMap {
    let mut map = AlternateMap::new();
    map.insert("ا".into(), vec!["أ".into(), "إ".into(), "آ".into()]);
    map.insert("ي".into(), vec!["ى".into(), "ئ".into()]);
    map.insert("و".into(), vec!["ؤ".into()]);
    if layout == "ara" {
        map.insert(".".into(), vec!["،".into(), "؟".into(), "!".into()]);
    } else {
        map.insert(".".into(), vec![",".into(), "?".into(), "!".into()]);
    }
    if !number_row {
        let top = if layout == "ara" {
            &AR_TOP_ROW
        } else {
            &US_TOP_ROW
        };
        for (key, digit) in top.iter().zip(DIGITS) {
            map.insert((*key).into(), vec![digit.into()]);
        }
    }
    map
}

fn clean_list(values: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for value in values {
        let value = latin_digits(value.trim());
        if value.is_empty() || out.contains(&value) {
            continue;
        }
        out.push(value);
    }
    out
}

/// Effective alternates: defaults with the user overrides applied.
///
/// An override with an empty list removes the alternates of that key. Every
/// alternate passes through `latin_digits` (fixed digits rule).
pub fn effective(layout: &str, number_row: bool, custom: &AlternateMap) -> AlternateMap {
    let mut map = defaults(layout, number_row);
    for (key, values) in custom {
        let values = clean_list(values);
        if values.is_empty() {
            map.remove(key);
        } else {
            map.insert(key.clone(), values);
        }
    }
    map
}

/// Check a custom override map from config: keys and values must be non-empty
/// and contain no control characters.
pub fn validate_custom(custom: &AlternateMap) -> Result<(), String> {
    for (key, values) in custom {
        if key.trim().is_empty() || key.chars().any(char::is_control) {
            return Err(format!("invalid alternate key '{key}'"));
        }
        for value in values {
            if value.trim().is_empty() || value.chars().any(char::is_control) {
                return Err(format!("invalid alternate value for '{key}'"));
            }
        }
    }
    Ok(())
}

/// Normalize a custom override map (digits converted, duplicates removed).
pub fn normalize_custom(custom: &AlternateMap) -> AlternateMap {
    custom
        .iter()
        .map(|(key, values)| (key.clone(), clean_list(values)))
        .collect()
}

fn current(custom: &AlternateMap, layout: &str, number_row: bool, key: &str) -> Vec<String> {
    effective(layout, number_row, custom)
        .remove(key)
        .unwrap_or_default()
}

fn single_symbol(value: &str) -> Result<String, String> {
    let value = latin_digits(value.trim());
    if value.is_empty() {
        return Err("the alternate symbol is empty".into());
    }
    if value.chars().any(char::is_control) {
        return Err("the alternate symbol contains a control character".into());
    }
    Ok(value)
}

/// Add one alternate symbol at the end of `key`'s list.
pub fn add(
    custom: &mut AlternateMap,
    layout: &str,
    number_row: bool,
    key: &str,
    value: &str,
) -> Result<(), String> {
    if key.trim().is_empty() {
        return Err("the key is empty".into());
    }
    let value = single_symbol(value)?;
    let mut list = current(custom, layout, number_row, key);
    if list.contains(&value) {
        return Err(format!("'{value}' is already an alternate of '{key}'"));
    }
    list.push(value);
    custom.insert(key.to_string(), list);
    Ok(())
}

/// Remove one alternate symbol from `key`'s list. Returns true when removed.
pub fn remove(
    custom: &mut AlternateMap,
    layout: &str,
    number_row: bool,
    key: &str,
    value: &str,
) -> Result<bool, String> {
    let value = single_symbol(value)?;
    let mut list = current(custom, layout, number_row, key);
    let before = list.len();
    list.retain(|item| item != &value);
    if list.len() == before {
        return Ok(false);
    }
    custom.insert(key.to_string(), list);
    Ok(true)
}

/// Move one alternate symbol one step earlier (`up`) or later in the list.
pub fn reorder(
    custom: &mut AlternateMap,
    layout: &str,
    number_row: bool,
    key: &str,
    value: &str,
    up: bool,
) -> Result<bool, String> {
    let value = single_symbol(value)?;
    let mut list = current(custom, layout, number_row, key);
    let Some(index) = list.iter().position(|item| item == &value) else {
        return Ok(false);
    };
    let target = if up {
        index.checked_sub(1)
    } else if index + 1 < list.len() {
        Some(index + 1)
    } else {
        None
    };
    let Some(target) = target else {
        return Ok(false);
    };
    list.swap(index, target);
    custom.insert(key.to_string(), list);
    Ok(true)
}

/// Restore defaults for one key (or all keys when `key` is `None`).
pub fn reset(custom: &mut AlternateMap, key: Option<&str>) {
    match key {
        Some(key) => {
            custom.remove(key);
        }
        None => custom.clear(),
    }
}

/// Set the full alternate list of a key from a user edit (an empty list disables
/// the alternates of that key).
pub fn set_list(
    custom: &mut AlternateMap,
    key: &str,
    values: &[String],
) -> Result<Vec<String>, String> {
    if key.trim().is_empty() || key.chars().any(char::is_control) {
        return Err("the key is empty or invalid".into());
    }
    for value in values {
        single_symbol(value)?;
    }
    let list = clean_list(values);
    custom.insert(key.to_string(), list.clone());
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_defaults_match_the_plan() {
        let map = defaults("ara", false);
        assert_eq!(map["ا"], vec!["أ", "إ", "آ"]);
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
    fn number_row_hides_digit_alternates() {
        let map = defaults("ara", true);
        assert!(!map.contains_key("ض"));
        assert!(!map.contains_key("q"));
        assert_eq!(map["ا"], vec!["أ", "إ", "آ"]);
        let us = defaults("us", true);
        assert!(!us.contains_key("q"));
        assert_eq!(us["."], vec![",", "?", "!"]);
    }

    #[test]
    fn custom_overrides_add_remove_reorder_and_reset() {
        let mut custom = AlternateMap::new();
        add(&mut custom, "ara", false, "ا", "ٱ").expect("add");
        let list = effective("ara", false, &custom);
        assert_eq!(list["ا"], vec!["أ", "إ", "آ", "ٱ"]);
        assert_eq!(current(&custom, "ara", false, "ا").len(), 4);

        assert!(reorder(&mut custom, "ara", false, "ا", "ٱ", true).expect("move up"));
        assert_eq!(
            effective("ara", false, &custom)["ا"],
            vec!["أ", "إ", "ٱ", "آ"]
        );
        assert!(reorder(&mut custom, "ara", false, "ا", "أ", false).expect("move down"));
        assert_eq!(
            effective("ara", false, &custom)["ا"],
            vec!["إ", "أ", "ٱ", "آ"]
        );
        assert!(!reorder(&mut custom, "ara", false, "ا", "إ", true).expect("at front"));
        assert!(remove(&mut custom, "ara", false, "ا", "ٱ").expect("remove"));
        assert_eq!(effective("ara", false, &custom)["ا"], vec!["إ", "أ", "آ"]);
        assert!(!remove(&mut custom, "ara", false, "ا", "zz").expect("missing"));

        reset(&mut custom, Some("ا"));
        assert_eq!(effective("ara", false, &custom)["ا"], vec!["أ", "إ", "آ"]);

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
}
