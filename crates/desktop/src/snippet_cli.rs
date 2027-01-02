//! `kibo snippet`: manage custom text snippets in `config.json`.

use std::process::ExitCode;

use clap::Subcommand;
use domain::config::{Config, config_path};
use domain::snippets::{self, Snippet};

#[derive(Debug, Subcommand)]
pub(crate) enum SnippetCommand {
    /// Add a snippet or replace the snippet with the same trigger
    Add {
        /// Trigger word typed before a separator (letters, digits, _ or -)
        trigger: String,
        /// Text inserted in place of the trigger (%date%, %time%, %datetime%)
        text: String,
    },
    /// List custom snippets
    List {
        /// Print a JSON array
        #[arg(long)]
        json: bool,
    },
    /// Remove a custom snippet
    Remove {
        /// Trigger word to remove
        trigger: String,
    },
}

pub(crate) fn run(command: SnippetCommand) -> ExitCode {
    match execute(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("vkbd: {message}");
            ExitCode::from(1)
        }
    }
}

fn execute(command: SnippetCommand) -> Result<(), String> {
    let path = config_path().ok_or_else(|| "no config directory (HOME is not set)".to_string())?;
    let mut config = Config::read_from(&path).map_err(|err| format!("{err:#}"))?;
    match command {
        SnippetCommand::Add { trigger, text } => {
            let saved_trigger = trigger.trim().to_string();
            let candidate = Snippet { trigger, text };
            let replaced = snippets::upsert_snippet(&mut config.typing.snippets, candidate)?;
            config.save_to(&path).map_err(|err| format!("{err:#}"))?;
            println!(
                "VKBD snippet saved trigger=\"{}\" replaced={} count={}",
                saved_trigger,
                u8::from(replaced),
                config.typing.snippets.len()
            );
        }
        SnippetCommand::List { json } => {
            if json {
                let text = serde_json::to_string_pretty(&config.typing.snippets)
                    .map_err(|err| format!("{err:#}"))?;
                println!("{text}");
            } else {
                for snippet in &config.typing.snippets {
                    println!("{}\t{}", snippet.trigger, snippet.text);
                }
            }
        }
        SnippetCommand::Remove { trigger } => {
            if !snippets::remove_snippet(&mut config.typing.snippets, &trigger) {
                return Err(format!("snippet '{}' not found", trigger.trim()));
            }
            config.save_to(&path).map_err(|err| format!("{err:#}"))?;
            println!(
                "VKBD snippet removed trigger=\"{}\" count={}",
                trigger.trim(),
                config.typing.snippets.len()
            );
        }
    }
    Ok(())
}
