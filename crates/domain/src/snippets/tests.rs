use super::*;

fn snippet(trigger: &str, text: &str) -> Snippet {
    Snippet {
        trigger: trigger.to_string(),
        text: text.to_string(),
    }
}

#[test]
fn validation_accepts_unicode_triggers_and_rejects_bad_input() {
    assert!(validate_snippet(&snippet("sig", "Best regards")).is_ok());
    assert!(validate_snippet(&snippet("ع_ت-2", "عبارة")).is_ok());
    assert!(validate_snippet(&snippet("", "text")).is_err());
    assert!(validate_snippet(&snippet("two words", "text")).is_err());
    assert!(validate_snippet(&snippet("bad!", "text")).is_err());
    assert!(validate_snippet(&snippet("sig", "   ")).is_err());
    assert!(validate_snippet(&snippet("sig", "line\n\ttab")).is_ok());
    assert!(validate_snippet(&snippet("sig", "bad\u{0007}bell")).is_err());
    let long = "a".repeat(MAX_TRIGGER_CHARS + 1);
    assert!(validate_snippet(&snippet(&long, "text")).is_err());
    let big = "x".repeat(MAX_TEXT_CHARS + 1);
    assert!(validate_snippet(&snippet("sig", &big)).is_err());
}

#[test]
fn list_validation_limits_count_and_duplicates() {
    let dup = vec![snippet("Sig", "One"), snippet("sig", "Two")];
    assert!(validate_snippets(&dup).is_err());
    let arabic = vec![snippet("سلام", "عليكم"), snippet("سَلام", "آخر")];
    assert!(validate_snippets(&arabic).is_err());
    let list: Vec<Snippet> = (0..=MAX_SNIPPETS)
        .map(|index| snippet(&format!("s{index}"), "text"))
        .collect();
    assert!(validate_snippets(&list).is_err());
    let normalized = normalize_snippets(&[snippet("  Sig  ", "  text  "), snippet("sig", "later")]);
    assert_eq!(normalized, vec![snippet("Sig", "text")]);
}

#[test]
fn upsert_and_remove_keep_the_list_valid() {
    let mut list = vec![snippet("sig", "Old")];
    assert_eq!(
        upsert_snippet(&mut list, snippet("  SIG  ", "  New text  ")),
        Ok(true)
    );
    assert_eq!(list, vec![snippet("SIG", "New text")]);
    assert_eq!(
        upsert_snippet(&mut list, snippet("سلام", "عليكم")),
        Ok(false)
    );
    assert_eq!(list.len(), 2);
    assert!(upsert_snippet(&mut list, snippet("bad!", "text")).is_err());
    assert_eq!(list.len(), 2);
    let full: Vec<Snippet> = (0..MAX_SNIPPETS)
        .map(|index| snippet(&format!("s{index}"), "text"))
        .collect();
    let mut full = full;
    assert!(upsert_snippet(&mut full, snippet("extra", "text")).is_err());
    assert_eq!(full.len(), MAX_SNIPPETS);
    assert_eq!(
        upsert_snippet(&mut full, snippet("S0", "changed")),
        Ok(true)
    );
    assert_eq!(full.len(), MAX_SNIPPETS);
    assert!(remove_snippet(&mut list, "سَلام"));
    assert!(!remove_snippet(&mut list, "سلام"));
    assert!(remove_snippet(&mut list, "sig"));
    assert!(list.is_empty());
}

#[test]
fn expansion_matches_latin_case_and_arabic_diacritics() {
    let list = vec![snippet("sig", "Best regards"), snippet("سلام", "عليكم")];
    assert_eq!(expansion_for(&list, "SIG"), Some("Best regards"));
    assert_eq!(expansion_for(&list, "sig"), Some("Best regards"));
    assert_eq!(expansion_for(&list, "سَلام"), Some("عليكم"));
    assert_eq!(expansion_for(&list, "missing"), None);
    assert_eq!(expansion_for(&list, ""), None);
}

#[test]
fn variables_expand_dates_times_and_keep_unknown_placeholders() {
    let vars = SnippetVariables {
        date: "2027-01-01",
        time: "14:30",
        datetime: "2027-01-01 14:30",
    };
    assert_eq!(expand_variables("%date% %time%", &vars), "2027-01-01 14:30");
    assert_eq!(expand_variables("%datetime%!", &vars), "2027-01-01 14:30!");
    assert_eq!(expand_variables("%DATE%", &vars), "2027-01-01");
    assert_eq!(expand_variables("100%% ready", &vars), "100% ready");
    assert_eq!(expand_variables("%unknown% %", &vars), "%unknown% %");
    assert_eq!(expand_variables("plain text", &vars), "plain text");
}
