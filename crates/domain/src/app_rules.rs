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
    /// Allow or block learning new words while this application is focused.
    pub learning: Option<bool>,
    /// Allow or ignore clipboard history capture while this application is focused.
    pub clipboard: Option<bool>,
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
    if rule.layout.is_none()
        && rule.suggestions.is_none()
        && rule.autocorrect.is_none()
        && rule.learning.is_none()
        && rule.clipboard.is_none()
    {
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

/// Partial update for a per-application rule. Each outer `Some` names an
/// option to change; an inner `None` clears that option and an inner `Some`
/// sets it. Unmentioned options keep the existing rule values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RulePatch {
    pub layout: Option<Option<String>>,
    pub suggestions: Option<Option<bool>>,
    pub autocorrect: Option<Option<bool>>,
    pub learning: Option<Option<bool>>,
    pub clipboard: Option<Option<bool>>,
}

/// Merge a patch with an existing rule (or a new empty rule) and set the app
/// id. The result still needs [`validate_rule`]; [`upsert_rule`] validates and
/// stores it.
pub fn merge_rule(existing: Option<&AppRule>, app: &str, patch: &RulePatch) -> AppRule {
    let mut rule = existing.cloned().unwrap_or_default();
    rule.app = app.trim().to_string();
    if let Some(layout) = &patch.layout {
        rule.layout = layout.clone();
    }
    if let Some(value) = patch.suggestions {
        rule.suggestions = value;
    }
    if let Some(value) = patch.autocorrect {
        rule.autocorrect = value;
    }
    if let Some(value) = patch.learning {
        rule.learning = value;
    }
    if let Some(value) = patch.clipboard {
        rule.clipboard = value;
    }
    rule
}

/// Insert a rule or replace the rule for the same normalized application id.
/// Returns `true` when an existing rule was replaced. The list is unchanged
/// on error.
pub fn upsert_rule(rules: &mut Vec<AppRule>, candidate: AppRule) -> Result<bool, String> {
    validate_rule(&candidate)?;
    let key = normalize_app_id(&candidate.app);
    if key.is_empty() {
        return Err("app rule needs an app id".into());
    }
    let mut normalized = candidate;
    normalized.app = key.clone();
    let existing = rules
        .iter()
        .position(|rule| normalize_app_id(&rule.app) == key);
    let mut next = rules.clone();
    match existing {
        Some(index) => next[index] = normalized,
        None => next.push(normalized),
    }
    validate_rules(&next)?;
    *rules = next;
    Ok(existing.is_some())
}

/// Remove the rule for an application id. Returns `true` when a rule was
/// removed.
pub fn remove_rule(rules: &mut Vec<AppRule>, app: &str) -> bool {
    let key = normalize_app_id(app);
    if key.is_empty() {
        return false;
    }
    let before = rules.len();
    rules.retain(|rule| normalize_app_id(&rule.app) != key);
    rules.len() != before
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
mod tests;
