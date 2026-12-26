//! User configuration stored in `$XDG_CONFIG_HOME/kibo/config.json`.

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

/// Root of the config file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub keyboard: KeyboardConfig,
    pub translation: TranslationConfig,
}

/// Keyboard window settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardConfig {
    /// Distance from the left screen edge (Wayland layer-shell margin).
    pub side_margin: i32,
    /// Distance from the bottom screen edge (Wayland margin / X11 placement).
    pub bottom_margin: i32,
    /// Keep the keyboard above other windows (X11 `_NET_WM_STATE_ABOVE`; on
    /// Wayland the layer-shell `top` layer is always used).
    pub always_on_top: bool,
    /// Force an XKB layout name (for example `ara`) instead of the system layout.
    pub layout_override: Option<String>,
    /// Show local word-completion suggestions above the keys (WA-01).
    pub suggestions: bool,
}

/// Translation CLI settings (`kibo translate`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TranslationConfig {
    /// Provider id: `libretranslate` or `mymemory` (default: the free online
    /// service MyMemory); `None` means no provider is selected.
    pub provider: Option<String>,
    /// Base URL of a self-hosted LibreTranslate server.
    pub libretranslate_url: Option<String>,
    /// Source language code, or `auto` for local detection.
    pub source: String,
    /// Default target language code.
    pub target: String,
    /// Persistent consent for network providers (TL-17); default is `false`.
    pub network_consent: bool,
}

impl Default for TranslationConfig {
    fn default() -> Self {
        Self {
            // Free online service by default; still needs explicit consent.
            provider: Some("mymemory".into()),
            libretranslate_url: None,
            source: "auto".into(),
            target: "en".into(),
            network_consent: false,
        }
    }
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        Self {
            side_margin: 24,
            bottom_margin: 24,
            always_on_top: true,
            layout_override: None,
            suggestions: true,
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

    /// Save to the user config path, keeping unknown fields from an existing
    /// file (only `keyboard` and `translation` are rewritten).
    pub fn save(&self) -> Result<()> {
        let path = config_path().context("no config directory (HOME is not set)")?;
        self.save_to(&path)
    }

    /// Save to `path` (used by `save` and by tests).
    ///
    /// An existing file that is not a valid JSON object is never overwritten
    /// (the error says so), an unreadable file is an error, and a missing file
    /// is created. The write goes to a temporary file that is renamed into
    /// place, so a failed write cannot truncate the existing config.
    pub fn save_to(&self, path: &std::path::Path) -> Result<()> {
        let mut root: serde_json::Value = match std::fs::read_to_string(path) {
            Ok(text) => {
                let value: serde_json::Value = serde_json::from_str(&text).with_context(|| {
                    format!("existing config {} is not valid JSON", path.display())
                })?;
                if !value.is_object() {
                    anyhow::bail!("existing config {} is not a JSON object", path.display());
                }
                value
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => serde_json::json!({}),
            Err(err) => return Err(err).with_context(|| format!("read {}", path.display())),
        };
        let object = root
            .as_object_mut()
            .context("config root is not an object")?;
        object.insert(
            "keyboard".into(),
            serde_json::to_value(&self.keyboard).context("encode keyboard config")?,
        );
        object.insert(
            "translation".into(),
            serde_json::to_value(&self.translation).context("encode translation config")?,
        );
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create config directory {}", parent.display()))?;
        }
        let mut text = serde_json::to_string_pretty(&root).context("encode config")?;
        text.push('\n');
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text).with_context(|| format!("write {}", tmp.display()))?;
        if let Err(err) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(err).with_context(|| format!("replace {}", path.display()));
        }
        Ok(())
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
        let tr = &self.translation;
        if let Some(provider) = &tr.provider
            && !crate::translate::PROVIDER_IDS.contains(&provider.as_str())
        {
            anyhow::bail!(
                "translation.provider '{provider}' is not one of: {}",
                crate::translate::PROVIDER_IDS.join(", ")
            );
        }
        for (field, value) in [("source", &tr.source), ("target", &tr.target)] {
            let ok = if field == "source" && value == "auto" {
                true
            } else {
                crate::translate::language(value).is_some()
            };
            if !ok {
                anyhow::bail!("translation.{field} '{value}' is not a supported language");
            }
        }
        if let Some(url) = &tr.libretranslate_url {
            let trimmed = url.trim();
            let scheme_ok = trimmed.starts_with("https://") || trimmed.starts_with("http://");
            if !scheme_ok || trimmed.len() > 300 || trimmed.chars().any(char::is_whitespace) {
                anyhow::bail!(
                    "translation.libretranslate_url must be an http(s) URL without spaces"
                );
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
        assert!(config.keyboard.suggestions);
        let off = Config::from_json(r#"{"keyboard":{"suggestions":false}}"#).expect("decode");
        assert!(!off.keyboard.suggestions);
    }

    #[test]
    fn unknown_fields_are_ignored_and_missing_fields_default() {
        let config = Config::from_json(r#"{"keyboard":{"side_margin":10},"future":true}"#)
            .expect("unknown fields tolerated");
        assert_eq!(config.keyboard.side_margin, 10);
        assert_eq!(config.keyboard.bottom_margin, 24);
    }

    #[test]
    fn translation_defaults_roundtrip() {
        let config = Config::default();
        assert_eq!(config.translation.provider.as_deref(), Some("mymemory"));
        assert_eq!(config.translation.source, "auto");
        assert_eq!(config.translation.target, "en");
        assert!(!config.translation.network_consent);
        let json = config.to_json().expect("encode");
        assert_eq!(Config::from_json(&json).expect("decode"), config);
    }

    #[test]
    fn translation_config_is_validated() {
        let ok = Config::from_json(
            r#"{"translation":{"provider":"libretranslate","libretranslate_url":"http://127.0.0.1:5000","source":"auto","target":"ar","network_consent":true}}"#,
        )
        .expect("valid translation config");
        assert_eq!(ok.translation.provider.as_deref(), Some("libretranslate"));
        assert_eq!(ok.translation.target, "ar");
        assert!(ok.translation.network_consent);
        let bad_provider = Config::from_json(r#"{"translation":{"provider":"google"}}"#);
        assert!(bad_provider.is_err());
        let bad_lang = Config::from_json(r#"{"translation":{"target":"xx"}}"#);
        assert!(bad_lang.is_err());
        let bad_url = Config::from_json(r#"{"translation":{"libretranslate_url":"ftp://host"}}"#);
        assert!(bad_url.is_err());
        let auto_target = Config::from_json(r#"{"translation":{"target":"auto"}}"#);
        assert!(auto_target.is_err());
    }

    fn temp_config_path(tag: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("kibo-config-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir.join("config.json")
    }

    #[test]
    fn save_to_updates_known_sections_and_keeps_unknown_fields() {
        let path = temp_config_path("keep");
        std::fs::write(
            &path,
            r#"{"keyboard":{"side_margin":10},"translation":{"target":"fr"},"future":{"x":1}}"#,
        )
        .expect("seed config");
        let mut config = Config::default();
        config.translation.source = "en".into();
        config.translation.target = "de".into();
        config.translation.network_consent = true;
        config.save_to(&path).expect("save");
        let raw: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
        assert_eq!(raw["future"]["x"], 1);
        assert_eq!(raw["keyboard"]["side_margin"], 24);
        assert_eq!(raw["translation"]["provider"], "mymemory");
        assert_eq!(raw["translation"]["source"], "en");
        assert_eq!(raw["translation"]["target"], "de");
        assert_eq!(raw["translation"]["network_consent"], true);
        let loaded =
            Config::from_json(&std::fs::read_to_string(&path).expect("read")).expect("reload");
        assert_eq!(loaded.translation.target, "de");
        assert!(!path.with_extension("json.tmp").exists());
        let _ = std::fs::remove_dir_all(path.parent().expect("dir"));
    }

    #[test]
    fn save_to_creates_missing_file_and_never_overwrites_corrupt_one() {
        let path = temp_config_path("fresh");
        let config = Config::default();
        config.save_to(&path).expect("create");
        let loaded =
            Config::from_json(&std::fs::read_to_string(&path).expect("read")).expect("reload");
        assert_eq!(loaded, config);
        let _ = std::fs::remove_dir_all(path.parent().expect("dir"));

        let path = temp_config_path("corrupt");
        std::fs::write(&path, "{not json").expect("seed corrupt");
        let mut changed = Config::default();
        changed.translation.target = "fr".into();
        assert!(changed.save_to(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "{not json");
        assert!(!path.with_extension("json.tmp").exists());
        let _ = std::fs::remove_dir_all(path.parent().expect("dir"));
    }

    #[test]
    fn invalid_values_are_rejected() {
        assert!(Config::from_json(r#"{"keyboard":{"side_margin":-5}}"#).is_err());
        assert!(Config::from_json(r#"{"keyboard":{"layout_override":"../ar"}}"#).is_err());
        assert!(Config::from_json("not json").is_err());
    }
}
