//! Configuration persistence and validation.

use anyhow::{Context as _, Result};

use super::validate::*;
use super::*;

impl Config {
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
        object.insert(
            "long_press".into(),
            serde_json::to_value(&self.long_press).context("encode long-press config")?,
        );
        object.insert(
            "typing".into(),
            serde_json::to_value(&self.typing).context("encode typing config")?,
        );
        object.insert(
            "gifs".into(),
            serde_json::to_value(&self.gifs).context("encode gif config")?,
        );
        object.insert(
            "voice".into(),
            serde_json::to_value(&self.voice).context("encode voice config")?,
        );
        object.insert(
            "apps".into(),
            serde_json::to_value(&self.apps).context("encode app rules")?,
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

    /// Read and validate the config file at `path`. A missing file gives the
    /// defaults; manual edits made while Kibo runs are read again before a
    /// save so the next save does not overwrite them (KBoard port Phase K0).
    pub fn read_from(path: &std::path::Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let (config, _warnings) = Self::from_json_report(&text)
                    .with_context(|| format!("invalid config {}", path.display()))?;
                Ok(config)
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err).with_context(|| format!("read {}", path.display())),
        }
    }

    /// Load from disk; a missing or invalid file yields the defaults. Rejected
    /// single values are reported on stderr; the GUI shows them in the status
    /// line and test-io log instead ([`Config::load_report`]).
    pub fn load() -> Self {
        let (config, warnings) = Self::load_report();
        for field in &warnings {
            eprintln!("vkbd: config: invalid value for {field} ignored (using default)");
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
                    eprintln!("vkbd: ignoring invalid config {}: {err:#}", path.display());
                    (Self::default(), Vec::new())
                }
            },
            Err(_) => (Self::default(), Vec::new()),
        }
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if self.keyboard.side_margin < 0 || self.keyboard.bottom_margin < 0 {
            anyhow::bail!("margins must not be negative");
        }
        if !valid_theme(&self.keyboard.theme) {
            anyhow::bail!("keyboard.theme must be 'dark', 'light' or 'system'");
        }
        if !valid_ui_language(&self.keyboard.language) {
            anyhow::bail!(
                "keyboard.language must be 'system' or one of: {}",
                UI_LANGUAGES.join(", ")
            );
        }
        if !(WINDOW_WIDTH_MIN..=WINDOW_WIDTH_MAX).contains(&self.keyboard.window_width) {
            anyhow::bail!(
                "keyboard.window_width must be between {WINDOW_WIDTH_MIN} and {WINDOW_WIDTH_MAX}"
            );
        }
        if !(WINDOW_HEIGHT_MIN..=WINDOW_HEIGHT_MAX).contains(&self.keyboard.window_height) {
            anyhow::bail!(
                "keyboard.window_height must be between {WINDOW_HEIGHT_MIN} and {WINDOW_HEIGHT_MAX}"
            );
        }
        if !(FONT_SIZE_MIN..=FONT_SIZE_MAX).contains(&self.keyboard.font_size) {
            anyhow::bail!("keyboard.font_size must be between {FONT_SIZE_MIN} and {FONT_SIZE_MAX}");
        }
        if !(KEY_WIDTH_MIN..=KEY_WIDTH_MAX).contains(&self.keyboard.key_width) {
            anyhow::bail!("keyboard.key_width must be between {KEY_WIDTH_MIN} and {KEY_WIDTH_MAX}");
        }
        if !(KEY_HEIGHT_MIN..=KEY_HEIGHT_MAX).contains(&self.keyboard.key_height) {
            anyhow::bail!(
                "keyboard.key_height must be between {KEY_HEIGHT_MIN} and {KEY_HEIGHT_MAX}"
            );
        }
        if !(KEY_SPACING_MIN..=KEY_SPACING_MAX).contains(&self.keyboard.key_spacing) {
            anyhow::bail!(
                "keyboard.key_spacing must be between {KEY_SPACING_MIN} and {KEY_SPACING_MAX}"
            );
        }
        if self.keyboard.corner_radius > CORNER_RADIUS_MAX {
            anyhow::bail!("keyboard.corner_radius must be at most {CORNER_RADIUS_MAX}");
        }
        if !(OPACITY_MIN..=100).contains(&self.keyboard.opacity) {
            anyhow::bail!("keyboard.opacity must be between {OPACITY_MIN} and 100");
        }
        if !(HINT_SIZE_MIN..=HINT_SIZE_MAX).contains(&self.keyboard.hint_size) {
            anyhow::bail!("keyboard.hint_size must be between {HINT_SIZE_MIN} and {HINT_SIZE_MAX}");
        }
        if !valid_hex_color(&self.keyboard.hint_color) {
            anyhow::bail!("keyboard.hint_color must be a #rrggbb color");
        }
        if let Some(color) = &self.keyboard.key_text_color
            && !valid_hex_color(color)
        {
            anyhow::bail!("keyboard.key_text_color must be null or a #rrggbb color");
        }
        if !valid_digit_style(&self.keyboard.digit_style) {
            anyhow::bail!("keyboard.digit_style must be 'latin' or 'arabic'");
        }
        if !valid_input_languages(&self.keyboard.input_languages) {
            anyhow::bail!(
                "keyboard.input_languages must use codes from: {}",
                INPUT_LAYOUTS.join(", ")
            );
        }
        if !valid_position_mode(&self.keyboard.position_mode) {
            anyhow::bail!("keyboard.position_mode must be 'free', 'center' or 'custom'");
        }
        if !valid_letter_layout(&self.keyboard.letter_layout) {
            anyhow::bail!(
                "keyboard.letter_layout must be one of: {}",
                LETTER_LAYOUTS.join(", ")
            );
        }
        if !valid_show_on_input(&self.keyboard.show_on_input) {
            anyhow::bail!(
                "keyboard.show_on_input must be one of: {}",
                SHOW_ON_INPUT_MODES.join(", ")
            );
        }
        if !valid_gif_provider(&self.gifs.provider) {
            anyhow::bail!("gifs.provider must be one of: {}", GIF_PROVIDERS.join(", "));
        }
        if !valid_arabic_style(&self.keyboard.arabic_style) {
            anyhow::bail!(
                "keyboard.arabic_style must be one of: {}",
                crate::arabic_styles::STYLES.join(", ")
            );
        }
        if !valid_toolbar_items(&self.keyboard.toolbar_items) {
            anyhow::bail!(
                "keyboard.toolbar_items must list known button ids from: {}",
                TOOLBAR_IDS.join(", ")
            );
        }
        if self.keyboard.position_x > 100 || self.keyboard.position_y > 100 {
            anyhow::bail!("keyboard.position_x and position_y must be between 0 and 100");
        }
        crate::snippets::validate_snippets(&self.typing.snippets)
            .map_err(|message| anyhow::anyhow!("typing.snippets: {message}"))?;
        if !(LONG_PRESS_DELAY_MIN_MS..=LONG_PRESS_DELAY_MAX_MS).contains(&self.long_press.delay_ms)
        {
            anyhow::bail!(
                "long_press.delay_ms must be between {LONG_PRESS_DELAY_MIN_MS} and {LONG_PRESS_DELAY_MAX_MS}"
            );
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
        if let Some(url) = &tr.lingva_url
            && !valid_url(url)
        {
            anyhow::bail!("translation.lingva_url must be an http(s) URL without spaces");
        }
        if let Some(url) = &tr.mozhi_url
            && !valid_url(url)
        {
            anyhow::bail!("translation.mozhi_url must be an http(s) URL without spaces");
        }
        if let Some(path) = &self.keyboard.layout_file
            && !valid_layout_file(path)
        {
            anyhow::bail!(
                "keyboard.layout_file must be a non-empty path without control characters"
            );
        }
        if let Some(key) = &self.gifs.api_key
            && !key.trim().is_empty()
            && !valid_api_key(key)
        {
            anyhow::bail!("gifs.api_key must be printable ASCII without spaces");
        }
        if let Some(endpoint) = &self.gifs.endpoint
            && let Err(err) = crate::gif::validate_endpoint(endpoint)
        {
            anyhow::bail!("gifs.endpoint: {err}");
        }
        if crate::voice::model(&self.voice.model).is_none() {
            anyhow::bail!(
                "voice.model '{}' is not one of: tiny, base, small",
                self.voice.model
            );
        }
        crate::app_rules::validate_rules(&self.apps)
            .map_err(|message| anyhow::anyhow!("apps: {message}"))?;
        Ok(())
    }
}
