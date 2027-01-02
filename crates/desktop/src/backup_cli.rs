//! `kibo backup`: export and import a bundle of local Kibo data.
//!
//! The bundle holds `config.json`, the personal dictionary, usage counts,
//! emoji favorites and user kaomoji. Encrypted clipboard files are included
//! only with `--clipboard`. Every file is checksummed with SHA-256. An import
//! validates the whole bundle, stages every file, and only then replaces the
//! target files; a failure before the commit stage leaves existing files
//! untouched, and a failed replacement rolls back earlier files.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Subcommand;
use domain::backup::{BackupBundle, create_bundle, write_atomic};
use domain::config::{Config, config_path};

#[derive(Debug, Subcommand)]
pub(crate) enum BackupCommand {
    /// Write a backup file with configuration and local data
    Export {
        /// Backup file to write
        file: PathBuf,
        /// Include the encrypted clipboard history and its local key
        #[arg(long)]
        clipboard: bool,
    },
    /// Restore a backup file (verified and staged before replacing files)
    Import {
        /// Backup file to read
        file: PathBuf,
        /// Restore encrypted clipboard files when the backup has them
        #[arg(long)]
        clipboard: bool,
    },
}

struct PlannedFile {
    path: PathBuf,
    bytes: Vec<u8>,
    private: bool,
}

pub(crate) fn run(command: BackupCommand) -> ExitCode {
    match execute(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("vkbd: {message}");
            ExitCode::from(1)
        }
    }
}

fn logical_paths() -> Result<Vec<(&'static str, PathBuf)>, String> {
    let config =
        config_path().ok_or_else(|| "no config directory (HOME is not set)".to_string())?;
    let clipboard = domain::clipboard_store::clipboard_path()
        .ok_or_else(|| "no data directory (HOME is not set)".to_string())?;
    let mut out = vec![("config", config)];
    if let Some(path) = domain::dictionary::dictionary_path() {
        out.push(("dictionary", path));
    }
    if let Some(path) = domain::usage::usage_path() {
        out.push(("usage", path));
    }
    if let Some(path) = domain::emoji::prefs_path() {
        out.push(("emoji_prefs", path));
    }
    if let Some(path) = domain::emoji_ext::user_kaomoji_path() {
        out.push(("kaomoji", path));
    }
    out.push(("clipboard", clipboard));
    Ok(out)
}

fn clipboard_key_path(clipboard: &Path) -> PathBuf {
    clipboard.with_file_name("clipboard.key")
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(bytes) => {
            if bytes.len() > domain::backup::MAX_FILE_BYTES {
                return Err(format!("file is too large: {}", path.display()));
            }
            Ok(Some(bytes))
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(format!("read {}: {err}", path.display())),
    }
}

/// The config must be valid JSON; Kibo still accepts a file with rejected
/// fields by falling back to defaults, so warnings are not fatal here.
fn validate_config(bytes: &[u8]) -> Result<(), String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "config is not UTF-8".to_string())?;
    Config::from_json_report(text)
        .map(|_| ())
        .map_err(|err| format!("{err:#}"))
}

fn validate_json(bytes: &[u8], name: &str) -> Result<(), String> {
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{name} is not UTF-8"))?;
    serde_json::from_str::<serde_json::Value>(text)
        .map(|_| ())
        .map_err(|err| format!("invalid {name} JSON: {err}"))
}

fn validate_files(files: &BTreeMap<String, Vec<u8>>) -> Result<(), String> {
    for (key, bytes) in files {
        match key.as_str() {
            "config" => validate_config(bytes)?,
            "dictionary" => {
                let text = std::str::from_utf8(bytes)
                    .map_err(|_| "dictionary is not UTF-8".to_string())?;
                domain::dictionary::Dictionary::from_text(text)
                    .map_err(|err| format!("invalid dictionary: {err:#}"))?;
            }
            "usage" => {
                std::str::from_utf8(bytes).map_err(|_| "usage file is not UTF-8".to_string())?;
            }
            "emoji_prefs" => validate_json(bytes, "emoji preferences")?,
            "kaomoji" => validate_json(bytes, "kaomoji file")?,
            "clipboard" => {
                validate_json(bytes, "clipboard")?;
                if !files.contains_key("clipboard_key") {
                    return Err("backup clipboard data has no key file".into());
                }
            }
            "clipboard_key" => {
                if bytes.len() != 32 {
                    return Err("clipboard key must be 32 bytes".into());
                }
                if !files.contains_key("clipboard") {
                    return Err("backup clipboard key has no clipboard data".into());
                }
            }
            other => return Err(format!("unknown backup file '{other}'")),
        }
    }
    Ok(())
}

fn build_import_plan(
    mut files: BTreeMap<String, Vec<u8>>,
    paths: &[(&'static str, PathBuf)],
    clipboard: bool,
) -> Result<(Vec<PlannedFile>, bool), String> {
    let mut targets: BTreeMap<&str, PathBuf> = paths
        .iter()
        .map(|(key, path)| (*key, path.clone()))
        .collect();
    let mut plan = Vec::new();
    if let Some(bytes) = files.remove("config") {
        let path = targets
            .remove("config")
            .ok_or_else(|| "no target path for backup file 'config'".to_string())?;
        plan.push(PlannedFile {
            path,
            bytes,
            private: false,
        });
    }
    for (key, private) in [
        ("dictionary", true),
        ("usage", true),
        ("emoji_prefs", true),
        ("kaomoji", true),
    ] {
        if let Some(bytes) = files.remove(key) {
            let path = targets
                .remove(key)
                .ok_or_else(|| format!("no target path for backup file '{key}'"))?;
            plan.push(PlannedFile {
                path,
                bytes,
                private,
            });
        }
    }
    let store = files.remove("clipboard");
    let key_bytes = files.remove("clipboard_key");
    let mut skipped_clipboard = false;
    match (store, key_bytes) {
        (Some(store), Some(key_bytes)) => {
            if clipboard {
                let clipboard_path = targets
                    .remove("clipboard")
                    .ok_or_else(|| "no target path for backup file 'clipboard'".to_string())?;
                plan.push(PlannedFile {
                    path: clipboard_key_path(&clipboard_path),
                    bytes: key_bytes,
                    private: true,
                });
                plan.push(PlannedFile {
                    path: clipboard_path,
                    bytes: store,
                    private: true,
                });
            } else {
                skipped_clipboard = true;
            }
        }
        (None, None) => {}
        _ => return Err("backup clipboard data and key must be present together".into()),
    }
    if !files.is_empty() {
        return Err(format!(
            "backup has unsupported files: {}",
            files.keys().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    Ok((plan, skipped_clipboard))
}

fn staging_path(target: &Path, index: usize) -> PathBuf {
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    target.with_file_name(format!(
        ".{name}.kibo-backup-{}-{index}.tmp",
        std::process::id()
    ))
}

fn stage_write(target: &Path, tmp: &Path, bytes: &[u8], private: bool) -> std::io::Result<()> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut file = options.open(tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

fn cleanup_staged(staged: &[(&PlannedFile, PathBuf)]) {
    for (_, tmp) in staged {
        let _ = fs::remove_file(tmp);
    }
}

/// Stage every planned file next to its target, read the previous contents,
/// then rename all staged files into place. Any failure before the first
/// rename leaves every target untouched; a failure during renames restores
/// the files already replaced.
fn commit_plan(plan: &[PlannedFile]) -> Result<(), String> {
    let mut staged: Vec<(&PlannedFile, PathBuf)> = Vec::with_capacity(plan.len());
    for (index, item) in plan.iter().enumerate() {
        let tmp = staging_path(&item.path, index);
        if let Err(err) = stage_write(&item.path, &tmp, &item.bytes, item.private) {
            let _ = fs::remove_file(&tmp);
            cleanup_staged(&staged);
            return Err(format!("write {}: {err}", item.path.display()));
        }
        staged.push((item, tmp));
    }
    let mut previous: Vec<Option<Vec<u8>>> = Vec::with_capacity(staged.len());
    for (item, _) in &staged {
        match fs::read(&item.path) {
            Ok(bytes) => previous.push(Some(bytes)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => previous.push(None),
            Err(err) => {
                cleanup_staged(&staged);
                return Err(format!("read {}: {err}", item.path.display()));
            }
        }
    }
    for (index, (item, tmp)) in staged.iter().enumerate() {
        if let Err(err) = fs::rename(tmp, &item.path) {
            let _ = fs::remove_file(tmp);
            for (_, remaining) in &staged[index + 1..] {
                let _ = fs::remove_file(remaining);
            }
            for (done, (done_item, _)) in staged[..index].iter().enumerate().rev() {
                match &previous[done] {
                    Some(bytes) => {
                        let _ = write_atomic(&done_item.path, bytes, done_item.private);
                    }
                    None => {
                        let _ = fs::remove_file(&done_item.path);
                    }
                }
            }
            return Err(format!("replace {}: {err}", item.path.display()));
        }
    }
    Ok(())
}

fn export_bundle(file: &Path, clipboard: bool) -> Result<(), String> {
    let mut files = BTreeMap::new();
    let config_file =
        config_path().ok_or_else(|| "no config directory (HOME is not set)".to_string())?;
    let config_bytes = match fs::read(&config_file) {
        Ok(bytes) => {
            if bytes.len() > domain::backup::MAX_FILE_BYTES {
                return Err(format!("file is too large: {}", config_file.display()));
            }
            validate_config(&bytes)?;
            bytes
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            let text = Config::default()
                .to_json()
                .map_err(|err| format!("{err:#}"))?;
            format!("{text}\n").into_bytes()
        }
        Err(err) => return Err(format!("read {}: {err}", config_file.display())),
    };
    files.insert("config".into(), config_bytes);
    let paths = logical_paths()?;
    for (key, path) in &paths {
        if *key == "config" || *key == "clipboard" {
            continue;
        }
        if let Some(bytes) = read_optional(path)? {
            files.insert((*key).into(), bytes);
        }
    }
    if clipboard {
        let clipboard_path = paths
            .iter()
            .find(|(key, _)| *key == "clipboard")
            .map(|(_, path)| path.clone())
            .ok_or_else(|| "no clipboard path".to_string())?;
        let key_bytes = read_optional(&clipboard_key_path(&clipboard_path))?;
        let store_bytes = read_optional(&clipboard_path)?;
        if let Some(bytes) = store_bytes {
            let key_bytes = key_bytes.ok_or_else(|| {
                "clipboard history exists but its key file is missing".to_string()
            })?;
            files.insert("clipboard".into(), bytes);
            files.insert("clipboard_key".into(), key_bytes);
        }
    }
    validate_files(&files)?;
    let bundle = create_bundle(files, domain::clipboard_store::now_secs())?;
    let text = bundle.to_json()?;
    write_atomic(file, format!("{text}\n").as_bytes(), true)
        .map_err(|err| format!("write {}: {err}", file.display()))?;
    println!(
        "VKBD backup exported=true files={} clipboard={}",
        bundle.files.len(),
        u8::from(bundle.files.contains_key("clipboard"))
    );
    Ok(())
}

fn import_bundle(file: &Path, clipboard: bool) -> Result<(), String> {
    let meta = fs::metadata(file).map_err(|err| format!("read {}: {err}", file.display()))?;
    if !meta.is_file() {
        return Err(format!("not a file: {}", file.display()));
    }
    if meta.len() > domain::backup::MAX_BUNDLE_JSON_BYTES {
        return Err("backup file is too large".into());
    }
    let text = fs::read_to_string(file).map_err(|err| format!("read {}: {err}", file.display()))?;
    let bundle = BackupBundle::from_json(&text)?;
    let files = bundle.decode_files()?;
    validate_files(&files)?;
    let paths = logical_paths()?;
    let (plan, skipped_clipboard) = build_import_plan(files, &paths, clipboard)?;
    commit_plan(&plan)?;
    println!(
        "VKBD backup imported=true files={} clipboard_skipped={}",
        plan.len(),
        u8::from(skipped_clipboard)
    );
    Ok(())
}

fn execute(command: BackupCommand) -> Result<(), String> {
    match command {
        BackupCommand::Export { file, clipboard } => export_bundle(&file, clipboard),
        BackupCommand::Import { file, clipboard } => import_bundle(&file, clipboard),
    }
}
