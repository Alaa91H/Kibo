//! User configuration stored in `$XDG_CONFIG_HOME/kibo/config.json`.

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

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

fn field<T: DeserializeOwned>(object: &Map<String, Value>, key: &str) -> Option<T> {
    object
        .get(key)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
}

fn valid_layout_override(name: Option<&str>) -> bool {
    match name {
        None => true,
        Some(name) => {
            !name.is_empty()
                && name.len() <= 16
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        }
    }
}

fn valid_language_field(field_name: &str, value: &str) -> bool {
    if field_name == "source" && value == "auto" {
        true
    } else {
        crate::translate::language(value).is_some()
    }
}

fn valid_url(url: &str) -> bool {
    let trimmed = url.trim();
    let scheme_ok = trimmed.starts_with("https://") || trimmed.starts_with("http://");
    scheme_ok && trimmed.len() <= 300 && !trimmed.chars().any(char::is_whitespace)
}

impl Config {
    /// Parse JSON into a validated configuration. Unknown fields are ignored.
    ///
    /// Malformed JSON or a non-object root is an error. A single invalid value
    /// (for example `"target": "arabic"` or a negative margin) falls back to
    /// that field's default instead of discarding the rest of the file, so
    /// valid provider, URL, consent and keyboard settings are kept. Use
    /// [`Config::from_json_report`] to learn which values were rejected.
    pub fn from_json(text: &str) -> Result<Self> {
        Ok(Self::from_json_report(text)?.0)
    }

    /// Like [`Config::from_json`], also returning the path of every rejected
    /// value (for example `translation.target`). Each rejected value falls back
    /// to its own default; the rest of the file is kept.
    pub fn from_json_report(text: &str) -> Result<(Self, Vec<String>)> {
        let value: Value = serde_json::from_str(text).context("invalid config JSON")?;
        let root = value
            .as_object()
            .context("invalid config JSON: root is not an object")?;
        let mut config = Self::default();
        let mut warnings: Vec<String> = Vec::new();
        for section in ["keyboard", "translation"] {
            if root.contains_key(section) && !root.get(section).is_some_and(Value::is_object) {
                warnings.push(section.to_string());
            }
        }
        if let Some(keyboard) = root.get("keyboard").and_then(Value::as_object) {
            if keyboard.contains_key("side_margin") {
                match field::<i32>(keyboard, "side_margin") {
                    Some(value) if value >= 0 => config.keyboard.side_margin = value,
                    _ => warnings.push("keyboard.side_margin".to_string()),
                }
            }
            if keyboard.contains_key("bottom_margin") {
                match field::<i32>(keyboard, "bottom_margin") {
                    Some(value) if value >= 0 => config.keyboard.bottom_margin = value,
                    _ => warnings.push("keyboard.bottom_margin".to_string()),
                }
            }
            if keyboard.contains_key("always_on_top") {
                match field::<bool>(keyboard, "always_on_top") {
                    Some(value) => config.keyboard.always_on_top = value,
                    None => warnings.push("keyboard.always_on_top".to_string()),
                }
            }
            if keyboard.contains_key("layout_override") {
                match field::<Option<String>>(keyboard, "layout_override") {
                    Some(value) if valid_layout_override(value.as_deref()) => {
                        config.keyboard.layout_override = value;
                    }
                    _ => warnings.push("keyboard.layout_override".to_string()),
                }
            }
            if keyboard.contains_key("suggestions") {
                match field::<bool>(keyboard, "suggestions") {
                    Some(value) => config.keyboard.suggestions = value,
                    None => warnings.push("keyboard.suggestions".to_string()),
                }
            }
        }
        if let Some(translation) = root.get("translation").and_then(Value::as_object) {
            if translation.contains_key("provider") {
                match field::<Option<String>>(translation, "provider") {
                    Some(value)
                        if value
                            .as_deref()
                            .is_none_or(|id| crate::translate::PROVIDER_IDS.contains(&id)) =>
                    {
                        config.translation.provider = value;
                    }
                    _ => warnings.push("translation.provider".to_string()),
                }
            }
            if translation.contains_key("libretranslate_url") {
                match field::<Option<String>>(translation, "libretranslate_url") {
                    Some(value) if value.as_deref().is_none_or(valid_url) => {
                        config.translation.libretranslate_url = value;
                    }
                    _ => warnings.push("translation.libretranslate_url".to_string()),
                }
            }
            if translation.contains_key("source") {
                match field::<String>(translation, "source") {
                    Some(value) if valid_language_field("source", &value) => {
                        config.translation.source = value;
                    }
                    _ => warnings.push("translation.source".to_string()),
                }
            }
            if translation.contains_key("target") {
                match field::<String>(translation, "target") {
                    Some(value) if valid_language_field("target", &value) => {
                        config.translation.target = value;
                    }
                    _ => warnings.push("translation.target".to_string()),
                }
            }
            if translation.contains_key("network_consent") {
                match field::<bool>(translation, "network_consent") {
                    Some(value) => config.translation.network_consent = value,
                    None => warnings.push("translation.network_consent".to_string()),
                }
            }
        }
        config.validate()?;
        Ok((config, warnings))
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
        self.validate()?;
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

    /// Load from disk; a missing or invalid file yields the defaults. Rejected
    /// single values are reported on stderr; the GUI shows them in the status
    /// line and test-io log instead ([`Config::load_report`]).
    pub fn load() -> Self {
        let (config, warnings) = Self::load_report();
        for field in &warnings {
            eprintln!("kibo: config: invalid value for {field} ignored (using default)");
        }
        config
    }

    /// Load from disk like [`Config::load`], also returning the path of every
    /// rejected value so the caller can show a warning.
    pub fn load_report() -> (Self, Vec<String>) {
        let Some(path) = config_path() else {
            return (Self::default(), Vec::new());
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => match Self::from_json_report(&text) {
                Ok((config, warnings)) => (config, warnings),
                Err(err) => {
                    eprintln!("kibo: ignoring invalid config {}: {err:#}", path.display());
                    (Self::default(), Vec::new())
                }
            },
            Err(_) => (Self::default(), Vec::new()),
        }
    }

    fn validate(&self) -> Result<()> {
        if self.keyboard.side_margin < 0 || self.keyboard.bottom_margin < 0 {
            anyhow::bail!("margins must not be negative");
        }
        if let Some(name) = &self.keyboard.layout_override
            && !valid_layout_override(Some(name.as_str()))
        {
            anyhow::bail!("layout_override '{name}' is not a valid layout name");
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
        for (field_name, value) in [("source", &tr.source), ("target", &tr.target)] {
            if !valid_language_field(field_name, value) {
                anyhow::bail!("translation.{field_name} '{value}' is not a supported language");
            }
        }
        if let Some(url) = &tr.libretranslate_url
            && !valid_url(url)
        {
            anyhow::bail!("translation.libretranslate_url must be an http(s) URL without spaces");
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
    fn translation_config_is_validated_per_field() {
        let ok = Config::from_json(
            r#"{"translation":{"provider":"libretranslate","libretranslate_url":"http://127.0.0.1:5000","source":"auto","target":"ar","network_consent":true}}"#,
        )
        .expect("valid translation config");
        assert_eq!(ok.translation.provider.as_deref(), Some("libretranslate"));
        assert_eq!(ok.translation.target, "ar");
        assert!(ok.translation.network_consent);
        // Each invalid value falls back to its own default only.
        let bad_provider = Config::from_json(r#"{"translation":{"provider":"google"}}"#)
            .expect("invalid provider falls back");
        assert_eq!(
            bad_provider.translation.provider.as_deref(),
            Some("mymemory")
        );
        let bad_lang = Config::from_json(r#"{"translation":{"target":"xx"}}"#)
            .expect("invalid target falls back");
        assert_eq!(bad_lang.translation.target, "en");
        let bad_url = Config::from_json(r#"{"translation":{"libretranslate_url":"ftp://host"}}"#)
            .expect("invalid URL falls back");
        assert_eq!(bad_url.translation.libretranslate_url, None);
        let auto_target = Config::from_json(r#"{"translation":{"target":"auto"}}"#)
            .expect("auto target falls back");
        assert_eq!(auto_target.translation.target, "en");
    }

    #[test]
    fn invalid_single_field_keeps_other_fields_and_save_keeps_them() {
        let json = r#"{"keyboard":{"side_margin":10,"suggestions":false},"translation":{"provider":"libretranslate","libretranslate_url":"http://127.0.0.1:5000","source":"auto","target":"arabic","network_consent":true}}"#;
        let (parsed, warnings) = Config::from_json_report(json).expect("lenient parse");
        assert_eq!(warnings, vec!["translation.target".to_string()]);
        assert_eq!(parsed.translation.target, "en");
        assert_eq!(
            parsed.translation.provider.as_deref(),
            Some("libretranslate")
        );
        assert_eq!(
            parsed.translation.libretranslate_url.as_deref(),
            Some("http://127.0.0.1:5000")
        );
        assert!(parsed.translation.network_consent);
        assert_eq!(parsed.keyboard.side_margin, 10);
        assert!(!parsed.keyboard.suggestions);

        let path = temp_config_path("lenient");
        std::fs::write(&path, json).expect("seed");
        let mut config = parsed;
        config.translation.target = "fr".into();
        config.save_to(&path).expect("save");
        let saved =
            Config::from_json(&std::fs::read_to_string(&path).expect("read")).expect("reload");
        assert_eq!(saved.translation.target, "fr");
        assert_eq!(
            saved.translation.provider.as_deref(),
            Some("libretranslate")
        );
        assert_eq!(
            saved.translation.libretranslate_url.as_deref(),
            Some("http://127.0.0.1:5000")
        );
        assert!(saved.translation.network_consent);
        assert_eq!(saved.keyboard.side_margin, 10);
        assert!(!saved.keyboard.suggestions);
        let _ = std::fs::remove_dir_all(path.parent().expect("dir"));
    }

    #[test]
    fn report_lists_each_rejected_field_and_keeps_the_rest() {
        let clean = r#"{"keyboard":{"side_margin":10},"translation":{"provider":"libretranslate","libretranslate_url":"http://127.0.0.1:5000","source":"auto","target":"ar","network_consent":true}}"#;
        let (_, warnings) = Config::from_json_report(clean).expect("valid config");
        assert!(warnings.is_empty(), "{warnings:?}");

        let json = r#"{"keyboard":{"side_margin":"big","bottom_margin":-1,"always_on_top":"yes","layout_override":"../ar","suggestions":1},"translation":{"provider":"google","libretranslate_url":"ftp://x","source":"xx","target":"arabic","network_consent":"yes"}}"#;
        let (config, warnings) = Config::from_json_report(json).expect("lenient parse");
        assert_eq!(
            warnings,
            vec![
                "keyboard.side_margin",
                "keyboard.bottom_margin",
                "keyboard.always_on_top",
                "keyboard.layout_override",
                "keyboard.suggestions",
                "translation.provider",
                "translation.libretranslate_url",
                "translation.source",
                "translation.target",
                "translation.network_consent",
            ]
        );
        assert_eq!(config, Config::default());

        let (_, section_warning) =
            Config::from_json_report(r#"{"keyboard":[]}"#).expect("bad section");
        assert_eq!(section_warning, vec!["keyboard".to_string()]);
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
    fn invalid_values_fall_back_and_bad_roots_are_rejected() {
        let negative = Config::from_json(r#"{"keyboard":{"side_margin":-5}}"#)
            .expect("negative margin falls back");
        assert_eq!(negative.keyboard.side_margin, 24);
        let bad_layout = Config::from_json(r#"{"keyboard":{"layout_override":"../ar"}}"#)
            .expect("bad layout name falls back");
        assert_eq!(bad_layout.keyboard.layout_override, None);
        assert!(Config::from_json("not json").is_err());
        assert!(Config::from_json("[1,2]").is_err());
        assert!(Config::from_json("null").is_err());
    }
}
