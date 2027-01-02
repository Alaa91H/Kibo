//! `kibo app-rule`: manage per-application rules in `config.json`.
//!
//! Rules switch the layout or typing aids for a focused application and can
//! turn learning or clipboard history capture off for privacy. `set` merges
//! with an existing rule for the same normalized app id; use `default` to
//! clear an option and `remove` to delete the whole rule.

use std::process::ExitCode;

use clap::{Subcommand, ValueEnum};
use domain::app_rules::{self, AppRule, RulePatch};
use domain::config::{Config, config_path};

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum Toggle {
    On,
    Off,
    Default,
}

impl Toggle {
    fn value(self) -> Option<bool> {
        match self {
            Self::On => Some(true),
            Self::Off => Some(false),
            Self::Default => None,
        }
    }
}

#[derive(Debug, Subcommand)]
pub(crate) enum AppRuleCommand {
    /// List per-application rules
    List {
        /// Print a JSON array
        #[arg(long)]
        json: bool,
    },
    /// Add or update a per-application rule (omitted options are kept)
    Set {
        /// Application id (for example firefox or org.gnome.Nautilus; "*" = fallback)
        app: String,
        /// Layout override name; "default" clears it
        #[arg(long)]
        layout: Option<String>,
        /// Show or hide the suggestion bar: on, off or default
        #[arg(long, value_enum)]
        suggestions: Option<Toggle>,
        /// Turn optional autocorrect on or off: on, off or default
        #[arg(long, value_enum)]
        autocorrect: Option<Toggle>,
        /// Allow or block learning new words: on, off or default
        #[arg(long, value_enum)]
        learning: Option<Toggle>,
        /// Allow or ignore clipboard history capture: on, off or default
        #[arg(long, value_enum)]
        clipboard: Option<Toggle>,
    },
    /// Remove the rule for an application
    Remove {
        /// Application id to remove
        app: String,
    },
}

pub(crate) fn run(command: AppRuleCommand) -> ExitCode {
    match execute(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("vkbd: {message}");
            ExitCode::from(1)
        }
    }
}

fn flag(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "on",
        Some(false) => "off",
        None => "default",
    }
}

fn describe_rule(rule: &AppRule) -> String {
    format!(
        "layout={} suggestions={} autocorrect={} learning={} clipboard={}",
        rule.layout.as_deref().unwrap_or("default"),
        flag(rule.suggestions),
        flag(rule.autocorrect),
        flag(rule.learning),
        flag(rule.clipboard)
    )
}

fn layout_patch(value: Option<String>) -> Option<Option<String>> {
    value.map(|layout| {
        let layout = layout.trim();
        if layout.is_empty() || layout.eq_ignore_ascii_case("default") {
            None
        } else {
            Some(layout.to_string())
        }
    })
}

fn toggle_patch(value: Option<Toggle>) -> Option<Option<bool>> {
    value.map(Toggle::value)
}

fn execute(command: AppRuleCommand) -> Result<(), String> {
    let path = config_path().ok_or_else(|| "no config directory (HOME is not set)".to_string())?;
    let mut config = Config::read_from(&path).map_err(|err| format!("{err:#}"))?;
    match command {
        AppRuleCommand::List { json } => {
            if json {
                let text =
                    serde_json::to_string_pretty(&config.apps).map_err(|err| format!("{err:#}"))?;
                println!("{text}");
            } else {
                for rule in &config.apps {
                    println!("{}\t{}", rule.app, describe_rule(rule));
                }
            }
        }
        AppRuleCommand::Set {
            app,
            layout,
            suggestions,
            autocorrect,
            learning,
            clipboard,
        } => {
            let key = app_rules::normalize_app_id(&app);
            let existing = config
                .apps
                .iter()
                .find(|rule| app_rules::normalize_app_id(&rule.app) == key);
            let patch = RulePatch {
                layout: layout_patch(layout),
                suggestions: toggle_patch(suggestions),
                autocorrect: toggle_patch(autocorrect),
                learning: toggle_patch(learning),
                clipboard: toggle_patch(clipboard),
            };
            let rule = app_rules::merge_rule(existing, &app, &patch);
            let replaced = app_rules::upsert_rule(&mut config.apps, rule)?;
            config.save_to(&path).map_err(|err| format!("{err:#}"))?;
            let saved = config
                .apps
                .iter()
                .find(|rule| app_rules::normalize_app_id(&rule.app) == key);
            let Some(saved) = saved else {
                return Err("app rule was not saved".into());
            };
            println!(
                "VKBD app_rule saved app=\"{}\" replaced={} {} count={}",
                saved.app,
                u8::from(replaced),
                describe_rule(saved),
                config.apps.len()
            );
        }
        AppRuleCommand::Remove { app } => {
            if !app_rules::remove_rule(&mut config.apps, &app) {
                return Err(format!("app rule '{}' not found", app.trim()));
            }
            config.save_to(&path).map_err(|err| format!("{err:#}"))?;
            println!(
                "VKBD app_rule removed app=\"{}\" count={}",
                app_rules::normalize_app_id(&app),
                config.apps.len()
            );
        }
    }
    Ok(())
}
