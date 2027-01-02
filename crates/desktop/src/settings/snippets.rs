//! Snippet editing from the settings window.
//!
//! Reads `config.json` strictly (invalid fields are refused, not narrowed),
//! validates through `domain::snippets` and saves atomically. On success only
//! `typing.snippets` is applied to the running config, so an external edit to
//! another section stays for the config watcher to apply instead of being
//! swallowed. The previous config goes on the settings undo stack, and errors
//! are redacted for the settings path like other settings saves.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use domain::config::{Config, config_path};
use domain::snippets::{self, Snippet};

use super::config_file::{load_strict, redact};
use crate::app::KeyboardApp;

/// One snippet edit applied to a config file; shared by the settings window
/// and its unit tests so validation and persistence stay in one place.
pub(crate) enum SnippetEdit {
    Add { trigger: String, text: String },
    Remove { trigger: String },
}

impl SnippetEdit {
    fn action(&self) -> &'static str {
        match self {
            Self::Add { .. } => "add",
            Self::Remove { .. } => "remove",
        }
    }
}

/// Apply one snippet edit to the config at `path`: read, validate, save
/// atomically. The file is unchanged on error.
pub(crate) fn edit_snippet_at(path: &Path, edit: &SnippetEdit) -> Result<Config, String> {
    let mut config = load_strict(path)?;
    match edit {
        SnippetEdit::Add { trigger, text } => {
            snippets::upsert_snippet(
                &mut config.typing.snippets,
                Snippet {
                    trigger: trigger.clone(),
                    text: text.clone(),
                },
            )?;
        }
        SnippetEdit::Remove { trigger } => {
            if !snippets::remove_snippet(&mut config.typing.snippets, trigger) {
                return Err(format!("snippet '{}' not found", trigger.trim()));
            }
        }
    }
    config
        .save_to(path)
        .map_err(|err| redact(format!("{err:#}"), path))?;
    Ok(config)
}

/// Add or replace a snippet and apply it live. Returns the error message
/// without changing the running config when validation or saving fails.
pub(crate) fn add_snippet(
    state: &Rc<RefCell<KeyboardApp>>,
    trigger: &str,
    text: &str,
) -> Result<(), String> {
    apply_edit(
        state,
        SnippetEdit::Add {
            trigger: trigger.to_string(),
            text: text.to_string(),
        },
    )
}

/// Remove a snippet and apply the new list live.
pub(crate) fn remove_snippet(
    state: &Rc<RefCell<KeyboardApp>>,
    trigger: &str,
) -> Result<(), String> {
    apply_edit(
        state,
        SnippetEdit::Remove {
            trigger: trigger.trim().to_string(),
        },
    )
}

fn apply_edit(state: &Rc<RefCell<KeyboardApp>>, edit: SnippetEdit) -> Result<(), String> {
    let path = config_path().ok_or_else(|| "no config directory (HOME is not set)".to_string())?;
    let fresh = edit_snippet_at(&path, &edit)?;
    let count = fresh.typing.snippets.len();
    {
        let mut st = state.borrow_mut();
        if st.config.typing.snippets != fresh.typing.snippets {
            let previous = st.config.clone();
            st.config.typing.snippets = fresh.typing.snippets;
            st.settings_undo.push(previous);
            crate::assist::refresh(&mut st);
        }
        st.emit(&format!(
            "VKBD settings snippet action={} count={count}",
            edit.action()
        ));
    }
    crate::settings_ui::refresh_status(state);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_path(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "vk-snippet-settings-{tag}-{}-{:?}.json",
            std::process::id(),
            std::thread::current().id()
        ))
    }

    #[test]
    fn edit_snippet_at_adds_replaces_and_removes() {
        let path = temp_path("edit");
        let _ = fs::remove_file(&path);
        Config::default().save_to(&path).expect("write config");

        let added = edit_snippet_at(
            &path,
            &SnippetEdit::Add {
                trigger: " salam ".into(),
                text: " hello ".into(),
            },
        )
        .expect("add snippet");
        assert_eq!(added.typing.snippets.len(), 1);
        assert_eq!(added.typing.snippets[0].trigger, "salam");
        assert_eq!(added.typing.snippets[0].text, "hello");
        assert_eq!(
            Config::read_from(&path).unwrap().typing.snippets,
            added.typing.snippets
        );

        let replaced = edit_snippet_at(
            &path,
            &SnippetEdit::Add {
                trigger: "SALAM".into(),
                text: "updated".into(),
            },
        )
        .expect("replace snippet");
        assert_eq!(replaced.typing.snippets.len(), 1);
        assert_eq!(replaced.typing.snippets[0].trigger, "SALAM");
        assert_eq!(replaced.typing.snippets[0].text, "updated");

        let removed = edit_snippet_at(
            &path,
            &SnippetEdit::Remove {
                trigger: "Salam".into(),
            },
        )
        .expect("remove snippet");
        assert!(removed.typing.snippets.is_empty());
        assert!(Config::read_from(&path).unwrap().typing.snippets.is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn edit_snippet_at_rejects_invalid_edits_without_writing() {
        let path = temp_path("invalid");
        let _ = fs::remove_file(&path);
        Config::default().save_to(&path).expect("write config");

        assert!(
            edit_snippet_at(
                &path,
                &SnippetEdit::Add {
                    trigger: "bad trigger".into(),
                    text: "text".into(),
                },
            )
            .is_err()
        );
        assert!(
            edit_snippet_at(
                &path,
                &SnippetEdit::Add {
                    trigger: "ok".into(),
                    text: "   ".into(),
                },
            )
            .is_err()
        );
        assert!(
            edit_snippet_at(
                &path,
                &SnippetEdit::Remove {
                    trigger: "missing".into(),
                },
            )
            .is_err()
        );
        assert!(Config::read_from(&path).unwrap().typing.snippets.is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn edit_snippet_at_refuses_invalid_fields_and_keeps_file() {
        let path = temp_path("fields");
        let _ = fs::remove_file(&path);
        fs::write(
            &path,
            r#"{"keyboard":{"font_size":9999,"theme":"dark"},"custom":"kept"}"#,
        )
        .expect("write invalid config");
        let before = fs::read_to_string(&path).unwrap();
        let err = edit_snippet_at(
            &path,
            &SnippetEdit::Add {
                trigger: "greet".into(),
                text: "hello".into(),
            },
        )
        .expect_err("invalid field must refuse the edit");
        assert!(err.contains("font_size"), "unexpected error: {err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
        let _ = fs::remove_file(&path);
    }
}
