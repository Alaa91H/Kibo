//! Per-application rules (completion plan K9): a small list in the config
//! that maps a focused application id to a layout override or typing switches.
//!
//! Rules are pure data and validation here; the app reads the focused window
//! id and asks [`rule_for`] which rule applies. Matching is exact on the
//! normalized id, with an optional `"*"` fallback rule.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// Most rules accepted in one configuration.
pub const MAX_RULES: usize = 64;

/// One per-application rule. `app` is a Wayland `app_id` or X11 `WM_CLASS`,
/// or `"*"` for the fallback rule.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppRule {
    /// Application id (`org.gnome.Nautilus`, `firefox`) or `"*"`.
    pub app: String,
    /// XKB layout name to use while this application is focused.
    pub layout: Option<String>,
    /// Show or hide the suggestion bar.
    pub suggestions: Option<bool>,
    /// Turn optional autocorrect on or off.
    pub autocorrect: Option<bool>,
}

/// Normalize an application id: trim, lowercase and drop a trailing
/// `.desktop` suffix. `Firefox.Desktop` becomes `firefox`.
pub fn normalize_app_id(raw: &str) -> String {
    let lowered = raw.trim().to_lowercase();
    lowered
        .strip_suffix(".desktop")
        .unwrap_or(&lowered)
        .to_string()
}

fn valid_layout_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 16
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Validate one rule. The app id must be a non-empty token (no spaces or
/// control characters, at most 128 characters), a layout name follows the
/// same rule as `keyboard.layout_override`, and the rule must set at least
/// one option.
pub fn validate_rule(rule: &AppRule) -> Result<(), String> {
    let app = rule.app.trim();
    if app.is_empty() {
        return Err("app rule needs an app id".into());
    }
    if app.chars().count() > 128 {
        return Err("app rule id is longer than 128 characters".into());
    }
    if app.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(format!(
            "app rule id '{app}' must not contain spaces or control characters"
        ));
    }
    if let Some(layout) = &rule.layout
        && !valid_layout_name(layout)
    {
        return Err(format!(
            "app rule '{app}' has an invalid layout name (use 1-16 letters, digits, '_' or '-')"
        ));
    }
    if rule.layout.is_none() && rule.suggestions.is_none() && rule.autocorrect.is_none() {
        return Err(format!("app rule '{app}' sets no option"));
    }
    Ok(())
}

/// Validate a whole rule list: at most [`MAX_RULES`] rules, each valid, and no
/// two rules for the same normalized application id.
pub fn validate_rules(rules: &[AppRule]) -> Result<(), String> {
    if rules.len() > MAX_RULES {
        return Err(format!(
            "too many app rules ({} given, at most {MAX_RULES} allowed)",
            rules.len()
        ));
    }
    let mut seen = BTreeSet::new();
    for rule in rules {
        validate_rule(rule)?;
        let key = normalize_app_id(&rule.app);
        if !seen.insert(key) {
            return Err(format!(
                "duplicate app rule for '{}'",
                rule.app.trim().to_lowercase()
            ));
        }
    }
    Ok(())
}

/// Normalize every rule's app id; the first rule for a duplicate id wins.
/// The input order is kept.
pub fn normalize_rules(rules: &[AppRule]) -> Vec<AppRule> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(rules.len());
    for rule in rules {
        let mut normalized = rule.clone();
        normalized.app = normalize_app_id(&rule.app);
        if seen.insert(normalized.app.clone()) {
            out.push(normalized);
        }
    }
    out
}

/// Rule for a focused application. An exact match wins over the `"*"`
/// fallback; `None` when no rule applies.
pub fn rule_for<'a>(rules: &'a [AppRule], app_id: &str) -> Option<&'a AppRule> {
    let wanted = normalize_app_id(app_id);
    if wanted.is_empty() {
        return None;
    }
    let mut wildcard = None;
    for rule in rules {
        let key = normalize_app_id(&rule.app);
        if key == wanted {
            return Some(rule);
        }
        if key == "*" && wildcard.is_none() {
            wildcard = Some(rule);
        }
    }
    wildcard
}

#[cfg(test)]
mod tests {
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
}
