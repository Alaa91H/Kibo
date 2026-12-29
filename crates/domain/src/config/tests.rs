use super::*;

fn temp_config_path(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("vk-config-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir.join("config.json")
}

mod io;
mod parse;
