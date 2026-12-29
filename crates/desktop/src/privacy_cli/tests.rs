use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_root(tag: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("kibo-wipe-{tag}-{}-{nonce}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("create temp root");
    path
}

#[test]
fn roots_respect_xdg_and_home_fallbacks() {
    let base = temp_root("roots");
    let data_dir = base.join("data-xdg");
    let config_dir = base.join("config-xdg");
    let home_dir = base.join("home");
    let data = data_dir.as_os_str().to_os_string();
    let config = config_dir.as_os_str().to_os_string();
    let home = home_dir.as_os_str().to_os_string();
    let roots = roots_from(Some(&data), Some(&config), Some(&home));
    assert_eq!(roots, vec![data_dir.join("kibo"), config_dir.join("kibo")]);
    let fallback = vec![
        home_dir.join(".local/share").join("kibo"),
        home_dir.join(".config").join("kibo"),
    ];
    assert_eq!(roots_from(None, None, Some(&home)), fallback);
    let empty = roots_from(Some(OsStr::new("")), Some(OsStr::new("")), Some(&home));
    assert_eq!(fallback, empty);
    // Relative XDG paths are ignored like the shared domain path helpers.
    let relative = roots_from(
        Some(OsStr::new("data")),
        Some(OsStr::new("config")),
        Some(&home),
    );
    assert_eq!(fallback, relative);
    let expected_data = domain::paths::data_home().map(|base| base.join("kibo"));
    let expected_config = domain::paths::config_home().map(|base| base.join("kibo"));
    let mut expected = Vec::new();
    if let Some(path) = expected_data {
        expected.push(path);
    }
    if let Some(path) = expected_config
        && !expected.contains(&path)
    {
        expected.push(path);
    }
    assert_eq!(
        super::roots(),
        expected,
        "wipe roots must match shared path helpers"
    );
    assert!(roots_from(None, None, None).is_empty());
    std::fs::remove_dir_all(&base).expect("cleanup");
}

#[test]
fn unsafe_roots_are_rejected_before_any_removal() {
    assert!(!is_safe_root(Path::new("/")));
    assert!(!is_safe_root(Path::new("kibo")));
    let dir = temp_root("unsafe");
    let safe = dir.join("config").join("kibo");
    let other = dir.join("config").join("other");
    assert!(is_safe_root(&safe));
    assert!(!is_safe_root(&other));
    let keep = dir.join("keep.txt");
    std::fs::write(&keep, "x").expect("write keep");
    let err = wipe(&[other.clone(), dir.clone()]).expect_err("unsafe root");
    assert!(err.to_string().contains("refusing unsafe wipe path"));
    assert!(keep.exists());
    assert!(dir.exists());
    assert!(!other.exists());
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn wipe_removes_data_and_config_but_not_siblings_or_symlink_targets() {
    let base = temp_root("wipe");
    let data = base.join("data/kibo");
    let config = base.join("config/kibo");
    let sibling = base.join("data/keep");
    std::fs::create_dir_all(data.join("voice")).expect("data dir");
    std::fs::create_dir_all(config.join("layouts")).expect("config dir");
    std::fs::create_dir_all(&sibling).expect("sibling dir");
    std::fs::write(data.join("dictionary.txt"), "hello\n").expect("dict");
    std::fs::write(data.join("clipboard.key"), "secret").expect("key");
    std::fs::write(config.join("config.json"), "{}").expect("config");
    std::fs::write(sibling.join("file.txt"), "keep").expect("sibling file");

    let removed = wipe(&[data.clone(), config.clone()]).expect("wipe");
    assert_eq!(removed, vec![data.clone(), config.clone()]);
    assert!(!data.exists());
    assert!(!config.exists());
    assert!(sibling.join("file.txt").exists());

    // A symlink named kibo is removed as a link; its target stays intact.
    let target = base.join("target");
    std::fs::create_dir_all(&target).expect("target");
    std::fs::write(target.join("keep.txt"), "keep").expect("target file");
    let link = base.join("link-kibo/kibo");
    std::fs::create_dir_all(link.parent().expect("parent")).expect("link parent");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target, &link).expect("symlink");
    #[cfg(unix)]
    {
        wipe(std::slice::from_ref(&link)).expect("wipe link");
        assert!(link.symlink_metadata().is_err());
        assert!(target.join("keep.txt").exists());
    }
    // Missing roots are ignored.
    assert!(wipe(&[base.join("data/kibo")]).expect("missing").is_empty());
    std::fs::remove_dir_all(&base).expect("cleanup");
}
