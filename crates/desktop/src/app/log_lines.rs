//! GTK-free builders for runtime log lines that must not expose user text,
//! key labels, paths or private server URLs.

/// Escape a value for a `key="value"` log field.
pub(crate) fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\n', '\r'], " ")
}

/// Log line for one emoji pick: counts and flags only, never the glyph.
pub(crate) fn emoji_pick_log(
    chars: usize,
    skin: u8,
    kaomoji: bool,
    saved: bool,
    skin_popup: bool,
) -> String {
    let mut line = format!(
        "VKBD emoji pick chars={chars} skin={skin} kaomoji={} saved={}",
        u8::from(kaomoji),
        u8::from(saved)
    );
    if skin_popup {
        line.push_str(" skin_popup=1");
    }
    line
}

/// Log line for a favorite toggle: counts and flags only, never the glyph.
pub(crate) fn emoji_favorite_log(favorited: bool, entries: usize, saved: bool) -> String {
    format!(
        "VKBD emoji favorite favorited={} entries={entries} saved={}",
        u8::from(favorited),
        u8::from(saved)
    )
}

/// Action shape of an alternate edit or reset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlternatesAction {
    Update,
    ResetKey,
    ResetAll,
}

/// Log line for an alternate edit or reset: action shape only, no key label
/// or custom alternate values.
pub(crate) fn alternates_changed_log(action: AlternatesAction) -> String {
    let name = match action {
        AlternatesAction::Update => "update",
        AlternatesAction::ResetKey => "reset_key",
        AlternatesAction::ResetAll => "reset_all",
    };
    format!("VKBD alternates changed action={name} redacted=1")
}

/// Log line for an applied setting; private values are redacted by the
/// caller's classification beside the setting parser.
pub(crate) fn settings_changed_log(key: &str, value: &str, public: bool) -> String {
    if public {
        format!(
            "VKBD settings changed key=\"{}\" value=\"{}\"",
            escape(key),
            escape(value)
        )
    } else {
        format!(
            "VKBD settings changed key=\"{}\" value_redacted=1",
            escape(key)
        )
    }
}

/// Replace the user's Kibo config directory with `<config-dir>` in a log
/// message so config I/O errors do not leak the home path.
fn redact_config_dir(message: &str, dir: Option<&str>) -> String {
    match dir.filter(|dir| dir.len() > 1) {
        Some(dir) => message.replace(dir, "<config-dir>"),
        None => message.to_string(),
    }
}

/// Redact the Kibo config directory resolved from `config_path` out of an
/// error message.
pub(crate) fn redact_config_error(message: &str, config_path: &std::path::Path) -> String {
    let dir = config_path
        .parent()
        .map(|parent| parent.to_string_lossy().into_owned());
    redact_config_dir(message, dir.as_deref())
}

#[cfg(test)]
mod tests;
