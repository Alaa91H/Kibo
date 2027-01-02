//! Cheap change stamp for data files (config, dictionary, learned usage).
//!
//! On Unix the stamp uses size, ctime and inode; on Windows it uses size,
//! mtime and creation time, because an atomic rename creates a new file.
//! Reading the metadata is cheap enough to run on every watcher tick or
//! keystroke without parsing the file.

use std::fs;
use std::path::Path;

pub(crate) fn of(path: &Path) -> Option<(u64, i64, i64, u64)> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some((meta.len(), meta.ctime(), meta.ctime_nsec(), meta.ino()))
    }
    #[cfg(not(unix))]
    {
        let modified = meta
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?;
        let created = meta
            .created()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|time| time.as_secs())
            .unwrap_or(0);
        Some((
            meta.len(),
            modified.as_secs() as i64,
            i64::from(modified.subsec_nanos()),
            created,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_stamp_tracks_writes_and_disappearance() {
        let path = std::env::temp_dir().join(format!(
            "vk-stamp-{}-{:?}.txt",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_file(&path);
        assert_eq!(of(&path), None);
        fs::write(&path, b"one").expect("write stamp file");
        let first = of(&path).expect("stamp after write");
        fs::write(&path, b"two words").expect("rewrite stamp file");
        let second = of(&path).expect("stamp after rewrite");
        assert_ne!(first, second);
        fs::remove_file(&path).expect("remove stamp file");
        assert_eq!(of(&path), None);
    }
}
