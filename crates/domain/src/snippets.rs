//! Custom text snippets (text expander).
//!
//! A snippet has a short trigger word and an expansion text. Typing the
//! trigger and then a word separator replaces the trigger with the expanded
//! text. Expansion supports `%date%`, `%time%` and `%datetime%`; the desktop
//! app fills those variables from the local clock.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// Most snippets accepted in one configuration.
pub const MAX_SNIPPETS: usize = 200;
/// Longest snippet trigger in Unicode scalar values.
pub const MAX_TRIGGER_CHARS: usize = 32;
/// Longest snippet expansion in Unicode scalar values.
pub const MAX_TEXT_CHARS: usize = 1000;

/// One custom text snippet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snippet {
    /// Word typed before a separator (letters, digits, `_` or `-`).
    pub trigger: String,
    /// Text inserted in place of the trigger.
    pub text: String,
}

/// Values available to snippet variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnippetVariables<'a> {
    /// Local date, for example `2027-01-01` (`%date%`).
    pub date: &'a str,
    /// Local time, for example `14:30` (`%time%`).
    pub time: &'a str,
    /// Local date and time joined by a space (`%datetime%`).
    pub datetime: &'a str,
}

/// Matching key: trim, strip Arabic diacritics for Arabic triggers and lower
/// case Latin triggers. Two triggers with the same key conflict.
pub fn fold(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.chars().any(crate::translate::is_arabic_letter) {
        crate::arabic::normalize_arabic(trimmed)
    } else {
        trimmed.to_lowercase()
    }
}

/// Validate one snippet.
pub fn validate_snippet(snippet: &Snippet) -> Result<(), String> {
    let trigger = snippet.trigger.trim();
    if trigger.is_empty() {
        return Err("snippet trigger is empty".into());
    }
    if trigger.chars().count() > MAX_TRIGGER_CHARS {
        return Err(format!(
            "snippet trigger is longer than {MAX_TRIGGER_CHARS} characters"
        ));
    }
    if trigger
        .chars()
        .any(|ch| !(ch.is_alphanumeric() || ch == '_' || ch == '-'))
    {
        return Err(format!(
            "snippet trigger '{trigger}' must use letters, digits, '_' or '-' only"
        ));
    }
    let text = snippet.text.trim();
    if text.is_empty() {
        return Err(format!("snippet '{trigger}' has empty text"));
    }
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(format!(
            "snippet '{trigger}' text is longer than {MAX_TEXT_CHARS} characters"
        ));
    }
    if text
        .chars()
        .any(|ch| ch.is_control() && ch != '\n' && ch != '\t')
    {
        return Err(format!("snippet '{trigger}' contains a control character"));
    }
    Ok(())
}

/// Validate a full snippet list: count, each snippet, and unique triggers.
pub fn validate_snippets(list: &[Snippet]) -> Result<(), String> {
    if list.len() > MAX_SNIPPETS {
        return Err(format!(
            "too many snippets ({} given, at most {MAX_SNIPPETS} allowed)",
            list.len()
        ));
    }
    let mut seen = BTreeSet::new();
    for snippet in list {
        validate_snippet(snippet)?;
        let key = fold(&snippet.trigger);
        if !seen.insert(key) {
            return Err(format!(
                "duplicate snippet trigger '{}'",
                snippet.trigger.trim()
            ));
        }
    }
    Ok(())
}

/// Trim triggers and texts and drop duplicate triggers (first one wins).
pub fn normalize_snippets(list: &[Snippet]) -> Vec<Snippet> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(list.len());
    for snippet in list {
        let trigger = snippet.trigger.trim().to_string();
        let text = snippet.text.trim().to_string();
        let key = fold(&trigger);
        if !key.is_empty() && seen.insert(key) {
            out.push(Snippet { trigger, text });
        }
    }
    out
}

/// Insert a snippet or replace the snippet with the same folded trigger.
/// The list is left unchanged on error. Returns `true` when an existing
/// snippet was replaced.
pub fn upsert_snippet(list: &mut Vec<Snippet>, candidate: Snippet) -> Result<bool, String> {
    let normalized = Snippet {
        trigger: candidate.trigger.trim().to_string(),
        text: candidate.text.trim().to_string(),
    };
    validate_snippet(&normalized)?;
    let key = fold(&normalized.trigger);
    let existing = list.iter().position(|item| fold(&item.trigger) == key);
    let mut next = list.clone();
    match existing {
        Some(index) => next[index] = normalized,
        None => next.push(normalized),
    }
    validate_snippets(&next)?;
    *list = next;
    Ok(existing.is_some())
}

/// Remove the snippet with the same folded trigger. Returns `true` when one
/// snippet was removed.
pub fn remove_snippet(list: &mut Vec<Snippet>, trigger: &str) -> bool {
    let key = fold(trigger);
    if key.is_empty() {
        return false;
    }
    let before = list.len();
    list.retain(|item| fold(&item.trigger) != key);
    list.len() != before
}

/// Expansion template for the typed word, or `None` when no snippet matches.
/// Matching ignores Latin case and Arabic diacritics.
pub fn expansion_for<'a>(list: &'a [Snippet], word: &str) -> Option<&'a str> {
    let key = fold(word);
    if key.is_empty() {
        return None;
    }
    list.iter()
        .find(|snippet| fold(&snippet.trigger) == key)
        .map(|snippet| snippet.text.trim())
}

/// Replace `%date%`, `%time%` and `%datetime%` with the supplied values.
/// `%%` becomes a literal `%`; unknown placeholders stay unchanged.
pub fn expand_variables(text: &str, vars: &SnippetVariables<'_>) -> String {
    const NAMES: [(&str, usize); 3] = [("date", 0), ("time", 1), ("datetime", 2)];
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find('%') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 1..];
        let matched = NAMES.iter().find(|(name, _)| {
            after.len() > name.len()
                && after[..name.len()].eq_ignore_ascii_case(name)
                && after.as_bytes()[name.len()] == b'%'
        });
        if let Some((name, slot)) = matched {
            let value = match slot {
                0 => vars.date,
                1 => vars.time,
                _ => vars.datetime,
            };
            out.push_str(value);
            rest = &after[name.len() + 1..];
        } else if let Some(remaining) = after.strip_prefix('%') {
            out.push('%');
            rest = remaining;
        } else {
            out.push('%');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests;
