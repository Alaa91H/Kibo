//! User home directory lookup shared by the config and data path helpers.

use std::ffi::OsString;

/// `$HOME`, or `%USERPROFILE%` on Windows when `HOME` is not set.
pub(crate) fn home_dir() -> Option<OsString> {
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
