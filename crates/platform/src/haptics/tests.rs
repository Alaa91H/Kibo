use super::*;

#[test]
fn args_use_the_short_quiet_event() {
    let args = fbcli_args();
    assert!(args.contains(&EVENT));
    assert!(args.contains(&"--profile"));
    assert!(args.contains(&"quiet"));
    assert!(args.windows(2).any(|w| w == ["--timeout", "1"]));
    // `--quiet` keeps fbcli from waiting for a key press on stdin.
    assert!(args.contains(&"--quiet"));
}

#[test]
fn missing_binary_is_detected() {
    assert!(in_path("definitely-not-a-vk-binary-xyz").is_none());
    // /bin/sh exists on every Unix system; the helper only checks files.
    #[cfg(unix)]
    assert!(in_path("sh").is_some());
}
