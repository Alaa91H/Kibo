//! Strict configuration reads shared by settings editors.
//!
//! The settings window may not narrow a hand-edited config file: invalid JSON
//! or invalid fields are refused and the file stays unchanged. Error messages
//! are redacted for the settings path so the log never exposes the user's
//! config directory.

use std::fs;
use std::path::Path;

use domain::config::Config;

/// Remove the resolved config path from an error message.
pub(crate) fn redact(message: String, path: &Path) -> String {
    crate::app::redact_config_error(&message, path)
}

/// Read the config at `path`, refusing invalid JSON or invalid fields. A
/// missing file is the default config. Errors never include the path.
pub(crate) fn load_strict(path: &Path) -> Result<Config, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
        Err(err) => return Err(redact(format!("read {}: {err}", path.display()), path)),
    };
    let (config, warnings) =
        Config::from_json_report(&text).map_err(|err| redact(format!("{err:#}"), path))?;
    if !warnings.is_empty() {
        return Err(format!(
            "configuration has invalid fields: {} (file not changed)",
            warnings.join(", ")
        ));
    }
    Ok(config)
}
