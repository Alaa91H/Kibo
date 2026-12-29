use super::*;

fn rule(app: &str, layout: Option<&str>) -> AppRule {
    AppRule {
        app: app.into(),
        layout: layout.map(str::to_string),
        suggestions: None,
        autocorrect: None,
    }
}

#[test]
fn normalize_app_id_trims_lowercases_and_drops_desktop_suffix() {
    assert_eq!(normalize_app_id("  Firefox.Desktop "), "firefox");
    assert_eq!(normalize_app_id("org.gnome.Nautilus"), "org.gnome.nautilus");
    assert_eq!(normalize_app_id("*.desktop"), "*");
    assert_eq!(normalize_app_id(".desktop"), "");
    assert_eq!(normalize_app_id("  "), "");
}

#[test]
fn validate_rule_rejects_bad_ids_layouts_and_empty_rules() {
    assert!(validate_rule(&rule("firefox", Some("ara"))).is_ok());
    assert!(validate_rule(&rule("*", None)).is_err());
    assert!(validate_rule(&rule("", Some("ara"))).is_err());
    assert!(validate_rule(&rule("my app", Some("ara"))).is_err());
    assert!(validate_rule(&rule("app\nname", Some("ara"))).is_err());
    let long = "a".repeat(129);
    assert!(validate_rule(&rule(&long, Some("ara"))).is_err());
    assert!(validate_rule(&rule("firefox", Some(""))).is_err());
    assert!(validate_rule(&rule("firefox", Some("ара"))).is_err());
    assert!(validate_rule(&rule("firefox", Some("arabic_layout_1234"))).is_err());
    let empty = AppRule {
        app: "firefox".into(),
        ..Default::default()
    };
    assert!(validate_rule(&empty).is_err());
    let typing = AppRule {
        app: "firefox".into(),
        suggestions: Some(false),
        ..Default::default()
    };
    assert!(validate_rule(&typing).is_ok());
}

#[test]
fn validate_rules_limits_count_and_refuses_duplicates_after_normalizing() {
    let ok = vec![rule("firefox", Some("ara")), rule("*", Some("us"))];
    assert!(validate_rules(&ok).is_ok());
    let dup = vec![
        rule("Firefox", Some("ara")),
        rule("firefox.desktop", Some("us")),
    ];
    let err = validate_rules(&dup).expect_err("duplicate");
    assert!(err.contains("duplicate"), "{err}");
    let invalid = vec![rule("firefox", None)];
    assert!(validate_rules(&invalid).is_err());
    let too_many: Vec<AppRule> = (0..=MAX_RULES)
        .map(|i| rule(&format!("app{i}"), Some("ara")))
        .collect();
    assert!(validate_rules(&too_many).is_err());
}

#[test]
fn normalize_rules_keeps_first_duplicate_and_input_order() {
    let rules = vec![
        rule(" Firefox ", Some("us")),
        rule("firefox.desktop", Some("ara")),
        rule("Terminal", Some("ara")),
    ];
    let normalized = normalize_rules(&rules);
    assert_eq!(normalized.len(), 2);
    assert_eq!(normalized[0].app, "firefox");
    assert_eq!(normalized[0].layout.as_deref(), Some("us"));
    assert_eq!(normalized[1].app, "terminal");
}

#[test]
fn rule_for_prefers_exact_match_and_falls_back_to_wildcard() {
    let rules = vec![
        rule("*", Some("us")),
        rule("org.gnome.Nautilus", Some("ara")),
        rule("*", Some("ara")),
    ];
    let exact = rule_for(&rules, "ORG.GNOME.NAUTILUS.desktop").expect("exact");
    assert_eq!(exact.layout.as_deref(), Some("ara"));
    let fallback = rule_for(&rules, "firefox").expect("wildcard");
    assert_eq!(fallback.layout.as_deref(), Some("us"));
    assert!(rule_for(&rules[1..2], "firefox").is_none());
    assert!(rule_for(&rules, "  ").is_none());
}
