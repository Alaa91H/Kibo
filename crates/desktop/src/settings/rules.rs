//! Per-application rule editing from the settings window.
//!
//! Reads `config.json` strictly (invalid fields are refused, not narrowed),
//! validates through `domain::app_rules` and saves atomically. On success only
//! `apps` is applied to the running config, so an external edit to another
//! section stays for the config watcher to apply. The previous config goes on
//! the settings undo stack, and the rule for the focused application is
//! reapplied immediately.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use domain::app_rules::{self, RulePatch};
use domain::config::{Config, config_path};

use super::config_file::{load_strict, redact};
use crate::app::{KeyboardApp, escape};

/// The four boolean rule options as shown in the tri-state controls.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RuleOptions {
    pub suggestions: Option<bool>,
    pub autocorrect: Option<bool>,
    pub learning: Option<bool>,
    pub clipboard: Option<bool>,
}

/// One rule edit applied to a config file; shared by the settings window and
/// its unit tests so validation and persistence stay in one place.
pub(crate) enum RuleEdit {
    Save {
        app: String,
        layout: String,
        options: RuleOptions,
        /// Normalized id of the rule opened with Edit. Saving a new rule for
        /// an app id that already has a rule is refused unless it was opened
        /// with Edit, so a blank form cannot overwrite an existing rule.
        editing: Option<String>,
    },
    Remove {
        app: String,
    },
}

impl RuleEdit {
    fn action(&self) -> &'static str {
        match self {
            Self::Save { .. } => "save",
            Self::Remove { .. } => "remove",
        }
    }
}

/// Parse a `default`, `on` or `off` command token into a tri-state value.
pub(crate) fn parse_toggle(token: &str) -> Result<Option<bool>, String> {
    match token {
        "default" => Ok(None),
        "on" => Ok(Some(true)),
        "off" => Ok(Some(false)),
        other => Err(format!("rule option '{other}' must be default, on or off")),
    }
}

fn layout_value(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("default") {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn rule_name(edit: &RuleEdit) -> String {
    match edit {
        RuleEdit::Save { app, .. } | RuleEdit::Remove { app } => app_rules::normalize_app_id(app),
    }
}

/// Apply one rule edit to the config at `path`: read, validate, save
/// atomically. The file is unchanged on error.
pub(crate) fn edit_rule_at(path: &Path, edit: &RuleEdit) -> Result<Config, String> {
    let mut config = load_strict(path)?;
    match edit {
        RuleEdit::Save {
            app,
            layout,
            options,
            editing,
        } => {
            let key = app_rules::normalize_app_id(app);
            let existing = config
                .apps
                .iter()
                .find(|rule| app_rules::normalize_app_id(&rule.app) == key);
            let opened_with_edit = editing
                .as_deref()
                .map(app_rules::normalize_app_id)
                .is_some_and(|edited| edited == key);
            if existing.is_some() && !opened_with_edit {
                return Err(format!(
                    "app rule '{key}' already exists; press Edit to change it"
                ));
            }
            let layout = layout_value(layout);
            let patch = RulePatch {
                layout: Some(layout),
                suggestions: Some(options.suggestions),
                autocorrect: Some(options.autocorrect),
                learning: Some(options.learning),
                clipboard: Some(options.clipboard),
            };
            let candidate = app_rules::merge_rule(existing, app, &patch);
            app_rules::upsert_rule(&mut config.apps, candidate)?;
        }
        RuleEdit::Remove { app } => {
            if !app_rules::remove_rule(&mut config.apps, app) {
                return Err(format!("app rule '{}' not found", app.trim()));
            }
        }
    }
    config
        .save_to(path)
        .map_err(|err| redact(format!("{err:#}"), path))?;
    Ok(config)
}

/// Save a rule and apply it live. `editing` is the normalized id of the rule
/// opened with Edit, or `None` when adding a new rule. Returns the error
/// message without changing the running config when validation or saving
/// fails.
pub(crate) fn save_rule(
    state: &Rc<RefCell<KeyboardApp>>,
    app: &str,
    layout: &str,
    options: RuleOptions,
    editing: Option<&str>,
) -> Result<(), String> {
    apply_edit(
        state,
        RuleEdit::Save {
            app: app.to_string(),
            layout: layout.to_string(),
            options,
            editing: editing.map(str::to_string),
        },
    )
}

/// Remove a rule and apply the new list live.
pub(crate) fn remove_rule(state: &Rc<RefCell<KeyboardApp>>, app: &str) -> Result<(), String> {
    apply_edit(
        state,
        RuleEdit::Remove {
            app: app.trim().to_string(),
        },
    )
}

fn apply_edit(state: &Rc<RefCell<KeyboardApp>>, edit: RuleEdit) -> Result<(), String> {
    let path = config_path().ok_or_else(|| "no config directory (HOME is not set)".to_string())?;
    let fresh = edit_rule_at(&path, &edit)?;
    let action = edit.action();
    let app = rule_name(&edit);
    {
        let mut st = state.borrow_mut();
        if st.config.apps != fresh.apps {
            let previous = st.config.clone();
            st.config.apps = fresh.apps.clone();
            st.settings_undo.push(previous);
        }
        let count = st.config.apps.len();
        st.emit(&format!(
            "VKBD settings app_rule action={action} app=\"{}\" count={count}",
            escape(&app)
        ));
    }
    crate::watch::refresh_app_rule_live(state);
    crate::settings_ui::refresh_status(state);
    Ok(())
}

fn test_error(state: &Rc<RefCell<KeyboardApp>>, action: &str, err: &str) {
    state.borrow().emit(&format!(
        "VKBD settings app_rule action={action} applied=false error=\"{}\"",
        escape(err)
    ));
}

/// Parse `APP LAYOUT SUGGESTIONS AUTOCORRECT LEARNING CLIPBOARD` from a
/// hidden `--test-io` command line.
fn parse_test_fields(rest: &str) -> Result<(&str, &str, RuleOptions), String> {
    let parts: Vec<&str> = rest.split_whitespace().collect();
    if parts.len() != 6 {
        return Err("expected: APP LAYOUT default|on|off x4".into());
    }
    Ok((
        parts[0],
        parts[1],
        RuleOptions {
            suggestions: parse_toggle(parts[2])?,
            autocorrect: parse_toggle(parts[3])?,
            learning: parse_toggle(parts[4])?,
            clipboard: parse_toggle(parts[5])?,
        },
    ))
}

/// Hidden `--test-io` `settings app-rule save|edit|remove` handler. Returns
/// false when the command name is unknown.
pub(crate) fn handle_app_rule_test_command(
    state: &Rc<RefCell<KeyboardApp>>,
    command: &str,
) -> bool {
    if let Some(rest) = command.strip_prefix("save ") {
        let result = parse_test_fields(rest)
            .and_then(|(app, layout, options)| save_rule(state, app, layout, options, None));
        if let Err(err) = result {
            test_error(state, "save", &err);
        }
        true
    } else if let Some(rest) = command.strip_prefix("edit ") {
        let result = parse_test_fields(rest)
            .and_then(|(app, layout, options)| save_rule(state, app, layout, options, Some(app)));
        if let Err(err) = result {
            test_error(state, "save", &err);
        }
        true
    } else if let Some(rest) = command.strip_prefix("remove ") {
        if let Err(err) = remove_rule(state, rest.trim()) {
            test_error(state, "remove", &err);
        }
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_path(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "vk-app-rule-settings-{tag}-{}-{:?}.json",
            std::process::id(),
            std::thread::current().id()
        ))
    }

    #[test]
    fn edit_rule_at_saves_replaces_and_removes() {
        let path = temp_path("edit");
        let _ = fs::remove_file(&path);
        Config::default().save_to(&path).expect("write config");

        let saved = edit_rule_at(
            &path,
            &RuleEdit::Save {
                app: " Firefox.Desktop ".into(),
                layout: " ara ".into(),
                options: RuleOptions {
                    suggestions: Some(false),
                    autocorrect: Some(true),
                    learning: Some(false),
                    clipboard: Some(false),
                },
                editing: None,
            },
        )
        .expect("save rule");
        assert_eq!(saved.apps.len(), 1);
        assert_eq!(saved.apps[0].app, "firefox");
        assert_eq!(saved.apps[0].layout.as_deref(), Some("ara"));
        assert_eq!(saved.apps[0].suggestions, Some(false));
        assert_eq!(saved.apps[0].learning, Some(false));
        assert_eq!(Config::read_from(&path).unwrap().apps, saved.apps);

        let replaced = edit_rule_at(
            &path,
            &RuleEdit::Save {
                app: "FIREFOX".into(),
                layout: "default".into(),
                options: RuleOptions {
                    learning: Some(false),
                    ..RuleOptions::default()
                },
                editing: Some("firefox".into()),
            },
        )
        .expect("replace rule");
        assert_eq!(replaced.apps.len(), 1);
        assert_eq!(replaced.apps[0].app, "firefox");
        assert_eq!(replaced.apps[0].layout, None);
        assert_eq!(replaced.apps[0].suggestions, None);
        assert_eq!(replaced.apps[0].learning, Some(false));

        let removed = edit_rule_at(
            &path,
            &RuleEdit::Remove {
                app: "Firefox".into(),
            },
        )
        .expect("remove rule");
        assert!(removed.apps.is_empty());
        assert!(Config::read_from(&path).unwrap().apps.is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn edit_rule_at_requires_edit_to_overwrite_an_existing_rule() {
        let path = temp_path("overwrite");
        let _ = fs::remove_file(&path);
        Config::default().save_to(&path).expect("write config");
        edit_rule_at(
            &path,
            &RuleEdit::Save {
                app: "firefox".into(),
                layout: "ara".into(),
                options: RuleOptions {
                    learning: Some(false),
                    ..RuleOptions::default()
                },
                editing: None,
            },
        )
        .expect("save first rule");
        let before = fs::read_to_string(&path).unwrap();

        let err = edit_rule_at(
            &path,
            &RuleEdit::Save {
                app: "Firefox.Desktop".into(),
                layout: String::new(),
                options: RuleOptions {
                    clipboard: Some(false),
                    ..RuleOptions::default()
                },
                editing: None,
            },
        )
        .expect_err("blank form must not overwrite an existing rule");
        assert!(err.contains("already exists"), "unexpected error: {err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), before);

        // Editing a rule into a different new app id is allowed.
        let moved = edit_rule_at(
            &path,
            &RuleEdit::Save {
                app: "chrome".into(),
                layout: String::new(),
                options: RuleOptions {
                    clipboard: Some(false),
                    ..RuleOptions::default()
                },
                editing: Some("firefox".into()),
            },
        )
        .expect("new id while editing");
        assert_eq!(moved.apps.len(), 2);
        assert!(moved.apps.iter().any(|rule| rule.app == "firefox"));
        assert!(moved.apps.iter().any(|rule| rule.app == "chrome"));

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn edit_rule_at_rejects_invalid_edits_without_writing() {
        let path = temp_path("invalid");
        let _ = fs::remove_file(&path);
        Config::default().save_to(&path).expect("write config");

        assert!(
            edit_rule_at(
                &path,
                &RuleEdit::Save {
                    app: "bad app".into(),
                    layout: String::new(),
                    options: RuleOptions {
                        learning: Some(false),
                        ..RuleOptions::default()
                    },
                    editing: None,
                },
            )
            .is_err()
        );
        assert!(
            edit_rule_at(
                &path,
                &RuleEdit::Save {
                    app: "firefox".into(),
                    layout: String::new(),
                    options: RuleOptions::default(),
                    editing: None,
                },
            )
            .is_err()
        );
        assert!(
            edit_rule_at(
                &path,
                &RuleEdit::Save {
                    app: "firefox".into(),
                    layout: "bad layout!".into(),
                    options: RuleOptions {
                        learning: Some(false),
                        ..RuleOptions::default()
                    },
                    editing: None,
                },
            )
            .is_err()
        );
        assert!(
            edit_rule_at(
                &path,
                &RuleEdit::Remove {
                    app: "missing".into(),
                },
            )
            .is_err()
        );
        assert!(Config::read_from(&path).unwrap().apps.is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn edit_rule_at_refuses_invalid_fields_and_keeps_file() {
        let path = temp_path("fields");
        let _ = fs::remove_file(&path);
        fs::write(
            &path,
            r#"{"keyboard":{"font_size":9999,"theme":"dark"},"custom":"kept"}"#,
        )
        .expect("write invalid config");
        let before = fs::read_to_string(&path).unwrap();
        let err = edit_rule_at(
            &path,
            &RuleEdit::Save {
                app: "firefox".into(),
                layout: String::new(),
                options: RuleOptions {
                    learning: Some(false),
                    ..RuleOptions::default()
                },
                editing: None,
            },
        )
        .expect_err("invalid field must refuse the edit");
        assert!(err.contains("font_size"), "unexpected error: {err}");
        assert!(
            !err.contains("vk-app-rule-settings"),
            "error leaks path: {err}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_fields_parse_tri_state_options() {
        let (app, layout, options) =
            parse_test_fields("Firefox desktop off on off default").expect("parse fields");
        assert_eq!(app, "Firefox");
        assert_eq!(layout, "desktop");
        assert_eq!(options.suggestions, Some(false));
        assert_eq!(options.autocorrect, Some(true));
        assert_eq!(options.learning, Some(false));
        assert_eq!(options.clipboard, None);
        assert!(parse_test_fields("firefox default default").is_err());
        assert!(parse_test_fields("firefox default default maybe on off").is_err());
    }
}
