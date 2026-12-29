//! `kibo wipe`: delete all local Kibo personal data in one command.
//!
//! Removes the Kibo data directory (`$XDG_DATA_HOME/kibo`, fallback
//! `$HOME/.local/share/kibo`) and configuration directory
//! (`$XDG_CONFIG_HOME/kibo`, fallback `$HOME/.config/kibo`): dictionary,
//! usage counts, clipboard store and key, languages, voice models, emoji and
//! layout files, configuration and custom layouts.

use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Result, bail};

#[cfg(test)]
mod tests;

/// Resolve the two Kibo directories from XDG/HOME values without touching
/// the real process environment. Empty values are ignored.
pub(crate) fn roots_from(
    data_home: Option<&OsStr>,
    config_home: Option<&OsStr>,
    home: Option<&OsStr>,
) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let data = domain::paths::resolve_xdg_dir(data_home, home, ".local/share");
    if let Some(base) = data {
        roots.push(base.join("kibo"));
    }
    let config = domain::paths::resolve_xdg_dir(config_home, home, ".config");
    if let Some(base) = config {
        let path = base.join("kibo");
        if !roots.contains(&path) {
            roots.push(path);
        }
    }
    roots
}

/// Resolve the Kibo roots from the current process environment.
pub(crate) fn roots() -> Vec<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME");
    let config = std::env::var_os("XDG_CONFIG_HOME");
    let home = domain::paths::home_dir();
    roots_from(data.as_deref(), config.as_deref(), home.as_deref())
}

/// A root is safe only when it is an absolute path whose last component is
/// exactly `kibo` and whose parent exists as a path component. This prevents
/// an accidental removal of `/` or a home directory from a bad environment.
pub(crate) fn is_safe_root(path: &Path) -> bool {
    path.is_absolute()
        && path.file_name() == Some(OsStr::new("kibo"))
        && path
            .parent()
            .is_some_and(|parent| !parent.as_os_str().is_empty())
}

/// Remove every existing Kibo root. Missing roots are ignored. A symlink is
/// removed as a link, never followed. Returns the roots that existed.
pub(crate) fn wipe(roots: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut removed = Vec::new();
    for root in roots {
        if !is_safe_root(root) {
            bail!("refusing unsafe wipe path: {}", root.display());
        }
        let meta = match std::fs::symlink_metadata(root) {
            Ok(meta) => meta,
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            Err(err) => return Err(err.into()),
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            std::fs::remove_file(root)?;
        } else {
            std::fs::remove_dir_all(root)?;
        }
        removed.push(root.clone());
    }
    Ok(removed)
}

fn confirm(roots: &[PathBuf]) -> bool {
    println!("Kibo wipe will delete all local personal data:");
    for root in roots {
        let state = if root.exists() { "" } else { " (not present)" };
        println!("  {}{state}", root.display());
    }
    print!("Type yes to continue: ");
    let _ = io::stdout().flush();
    let mut answer = String::new();
    if io::stdin().read_line(&mut answer).is_err() {
        return false;
    }
    matches!(answer.trim().to_ascii_lowercase().as_str(), "yes" | "y")
}

/// Entry point for `kibo wipe [--yes]`.
pub(crate) fn run(yes: bool) -> ExitCode {
    match execute(yes) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("vkbd: {err:#}");
            ExitCode::from(1)
        }
    }
}

fn execute(yes: bool) -> Result<()> {
    let roots = roots();
    if roots.is_empty() {
        bail!("no data directory (HOME is not set)");
    }
    if !yes && !confirm(&roots) {
        println!("wipe cancelled");
        bail!("not confirmed");
    }
    let removed = wipe(&roots)?;
    if removed.is_empty() {
        println!("nothing to remove");
    } else {
        for path in removed {
            println!("removed: {}", path.display());
        }
    }
    Ok(())
}
