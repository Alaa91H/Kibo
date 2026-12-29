use super::*;

#[test]
fn input_text_joins_arguments() {
    let parts = vec!["hello".to_string(), "world".to_string()];
    assert_eq!(input_text(&parts).expect("text"), "hello world");
}

#[test]
fn provider_list_lines_name_all_ids_and_url_requirements() {
    let lines: Vec<String> = domain::translate::PROVIDERS
        .iter()
        .map(provider_list_line)
        .collect();
    assert_eq!(lines.len(), domain::translate::PROVIDER_IDS.len());
    assert!(lines.iter().any(|line| line == "google\tGoogle\tkeyless"));
    assert!(
        lines
            .iter()
            .any(|line| line == "libretranslate\tLibreTranslate\tneeds-url")
    );
    let mut ids: Vec<&str> = domain::translate::PROVIDERS
        .iter()
        .map(|info| info.id)
        .collect();
    ids.sort_unstable();
    let mut expected = domain::translate::PROVIDER_IDS.to_vec();
    expected.sort_unstable();
    assert_eq!(ids, expected);
}

#[test]
fn provider_arguments_are_trimmed_and_lowercased() {
    assert_eq!(normalize_provider("  GOOGLE "), "google");
    assert_eq!(normalize_provider("DuckDuckGo"), "duckduckgo");
}

#[test]
fn availability_lines_are_single_line_reports() {
    assert_eq!(availability_line("google", &Ok(())), "google\tavailable");
    let err = Err("network error: line1\nline2\tbad".to_string());
    assert_eq!(
        availability_line("deepl", &err),
        "deepl\tunavailable\tnetwork error: line1 line2 bad"
    );
    let long = Err("y".repeat(300));
    let line = availability_line("lingva", &long);
    assert_eq!(
        line.chars().count(),
        "lingva\tunavailable\t".chars().count() + 140
    );
    assert!(line.ends_with('…'));
}
