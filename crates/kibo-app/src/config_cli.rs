//! `kibo config`: export, import and reset `config.json` (KBoard port K7).

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Subcommand;
use kibo_core::config::{Config, config_path};

#[derive(Debug, Subcommand)]
pub(crate) enum ConfigCommand {
    /// Write the current configuration to a JSON file
    Export {
        /// File to write
        file: PathBuf,
    },
    /// Replace the configuration with a JSON file (invalid files are refused)
    Import {
        /// File to read
        file: PathBuf,
    },
    /// Reset the configuration to the default values
    Reset,
    /// Print the configuration file path
    Path,
}

pub(crate) fn run(command: ConfigCommand) -> ExitCode {
    match execute(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("kibo: {message}");
            ExitCode::from(1)
        }
    }
}

fn execute(command: ConfigCommand) -> Result<(), String> {
    let path = config_path().ok_or_else(|| "no config directory (HOME is not set)".to_string())?;
    match command {
        ConfigCommand::Path => {
            println!("{}", path.display());
        }
        ConfigCommand::Export { file } => {
            let config = Config::read_from(&path).map_err(|err| format!("{err:#}"))?;
            let text = config.to_json().map_err(|err| format!("{err:#}"))?;
            std::fs::write(&file, format!("{text}\n"))
                .map_err(|err| format!("write {}: {err}", file.display()))?;
            println!("KIBO config exported=true file=\"{}\"", file.display());
        }
        ConfigCommand::Import { file } => {
            let text = std::fs::read_to_string(&file)
                .map_err(|err| format!("read {}: {err}", file.display()))?;
            let (config, warnings) =
                Config::from_json_report(&text).map_err(|err| format!("{err:#}"))?;
            if !warnings.is_empty() {
                return Err(format!(
                    "invalid configuration fields: {} (file not imported)",
                    warnings.join(", ")
                ));
            }
            config.save_to(&path).map_err(|err| format!("{err:#}"))?;
            println!("KIBO config imported=true file=\"{}\"", file.display());
        }
        ConfigCommand::Reset => {
            Config::default()
                .save_to(&path)
                .map_err(|err| format!("{err:#}"))?;
            println!("KIBO config reset=true");
        }
    }
    Ok(())
}
