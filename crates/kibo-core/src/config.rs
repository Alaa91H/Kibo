//! User configuration stored in `$XDG_CONFIG_HOME/kibo/config.json`.

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

/// Root of the config file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub keyboard: KeyboardConfig,
}

/// Keyboard window settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardConfig {
    /// Distance from the left screen edge (Wayland layer-shell margin).
    pub side_margin: i32,
    /// Distance from the bottom screen edge (Wayland margin / X11 placement).
    pub bottom_margin: i32,
    /// Keep the keyboard above other windows where the platform allows it.
    pub always_on_top: bool,
    /// Force an XKB layout name (for example `ara`) instead of the system layout.
    pub layout_override: Option<String>,
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        Self {
            side_margin: 24,
            bottom_margin: 24,
            always_on_top: true,
            layout_override: None,
        }
    }
}

/// `$XDG_CONFIG_HOME/kibo/config.json`, falling back to `$HOME/.config`.
pub fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|home| PathBuf::from(home).join(".config"))
        })?;
    Some(base.join("kibo").join("config.json"))
}

impl Config {
    /// Parse JSON; unknown fields are ignored, invalid input is an error.
    pub fn from_json(text: &str) -> Result<Self> {
        let config: Config = serde_json::from_str(text).context("invalid config JSON")?;
        config.validate()?;
        Ok(config)
    }

    pub fn to_json(&self) -> Result<String> {
        serde_json::to_string_pretty(self).context("encode config")
    }

    /// Load from disk; a missing or invalid file yields the defaults.
    pub fn load() -> Self {
        let Some(path) = config_path() else {
            return Self::default();
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => match Self::from_json(&text) {
                Ok(config) => config,
                Err(err) => {
                    eprintln!("kibo: ignoring invalid config {}: {err:#}", path.display());
                    Self::default()
                }
            },
            Err(_) => Self::default(),
        }
    }

    /// Save to disk with private permissions (`0600`).
    pub fn save(&self) -> Result<()> {
        let path = config_path().context("no config directory (HOME is not set)")?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).context("create config directory")?;
        }
        let text = self.to_json()?;
        std::fs::write(&path, text).with_context(|| format!("write {}", path.display()))?;
        Ok(())
    }

    fn validate(&self) -> Result<()> {
        if self.keyboard.side_margin < 0 || self.keyboard.bottom_margin < 0 {
            anyhow::bail!("margins must not be negative");
        }
        if let Some(name) = &self.keyboard.layout_override {
            let valid = !name.is_empty()
                && name.len() <= 16
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            if !valid {
                anyhow::bail!("layout_override '{name}' is not a valid layout name");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_roundtrip() {
        let config = Config::default();
        let json = config.to_json().expect("encode");
        assert_eq!(Config::from_json(&json).expect("decode"), config);
        assert_eq!(config.keyboard.side_margin, 24);
        assert_eq!(config.keyboard.bottom_margin, 24);
        assert!(config.keyboard.always_on_top);
    }

    #[test]
    fn unknown_fields_are_ignored_and_missing_fields_default() {
        let config = Config::from_json(r#"{"keyboard":{"side_margin":10},"future":true}"#)
            .expect("unknown fields tolerated");
        assert_eq!(config.keyboard.side_margin, 10);
        assert_eq!(config.keyboard.bottom_margin, 24);
    }

    #[test]
    fn invalid_values_are_rejected() {
        assert!(Config::from_json(r#"{"keyboard":{"side_margin":-5}}"#).is_err());
        assert!(Config::from_json(r#"{"keyboard":{"layout_override":"../ar"}}"#).is_err());
        assert!(Config::from_json("not json").is_err());
    }
}
