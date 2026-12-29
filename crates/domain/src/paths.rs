//! Shared XDG and home directory resolution used by every data and config path
//! helper and by the desktop wipe command.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

/// `$HOME`, or `%USERPROFILE%` on Windows when `HOME` is not set.
pub fn home_dir() -> Option<OsString> {
    let home = std::env::var_os("HOME").filter(|value| !value.is_empty());
    #[cfg(target_os = "windows")]
    {
        home.or_else(|| std::env::var_os("USERPROFILE").filter(|value| !value.is_empty()))
    }
    #[cfg(not(target_os = "windows"))]
    {
        home
    }
}

/// Resolve one XDG base directory. Empty or relative XDG values are ignored
/// per the XDG base directory specification, then `home` is used with
/// `fallback` (for example `.local/share` or `.config`).
pub fn resolve_xdg_dir(
    xdg: Option<&OsStr>,
    home: Option<&OsStr>,
    fallback: &str,
) -> Option<PathBuf> {
    let from_xdg = xdg
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    from_xdg.or_else(|| {
        home.filter(|value| !value.is_empty())
            .map(|value| PathBuf::from(value).join(fallback))
    })
}

/// `$XDG_DATA_HOME`, falling back to `$HOME/.local/share`.
pub fn data_home() -> Option<PathBuf> {
    let xdg = std::env::var_os("XDG_DATA_HOME");
    let home = home_dir();
    resolve_xdg_dir(xdg.as_deref(), home.as_deref(), ".local/share")
}

/// `$XDG_CONFIG_HOME`, falling back to `$HOME/.config`.
pub fn config_home() -> Option<PathBuf> {
    let xdg = std::env::var_os("XDG_CONFIG_HOME");
    let home = home_dir();
    resolve_xdg_dir(xdg.as_deref(), home.as_deref(), ".config")
}
