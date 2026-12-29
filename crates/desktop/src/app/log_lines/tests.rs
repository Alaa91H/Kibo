use super::*;

#[test]
fn emoji_log_builders_report_counts_only() {
    assert_eq!(
        emoji_pick_log(5, 1, true, true, false),
        "VKBD emoji pick chars=5 skin=1 kaomoji=1 saved=1"
    );
    assert_eq!(
        emoji_pick_log(2, 0, false, true, true),
        "VKBD emoji pick chars=2 skin=0 kaomoji=0 saved=1 skin_popup=1"
    );
    assert_eq!(
        emoji_favorite_log(false, 0, true),
        "VKBD emoji favorite favorited=0 entries=0 saved=1"
    );
}

#[test]
fn settings_and_alternates_logs_redact_private_values() {
    let layout = settings_changed_log("layout_file", "/home/user/private/layout.json", false);
    assert_eq!(
        layout,
        "VKBD settings changed key=\"layout_file\" value_redacted=1"
    );
    assert!(!layout.contains("/home"));
    let url = settings_changed_log("mozhi_url", "https://token@example.test/private", false);
    assert!(url.contains("value_redacted=1"));
    assert!(!url.contains("token"));
    let unknown = settings_changed_log("future_secret", "/tmp/secret", false);
    assert!(unknown.contains("value_redacted=1"));
    assert!(!unknown.contains("/tmp"));
    assert_eq!(
        settings_changed_log("learning", "on", true),
        "VKBD settings changed key=\"learning\" value=\"on\""
    );
    assert_eq!(
        alternates_changed_log(AlternatesAction::Update),
        "VKBD alternates changed action=update redacted=1"
    );
    assert_eq!(
        alternates_changed_log(AlternatesAction::ResetKey),
        "VKBD alternates changed action=reset_key redacted=1"
    );
    assert_eq!(
        alternates_changed_log(AlternatesAction::ResetAll),
        "VKBD alternates changed action=reset_all redacted=1"
    );
    assert_eq!(
        redact_config_dir(
            "write /home/user/.config/kibo/config.json.tmp failed",
            Some("/home/user/.config/kibo")
        ),
        "write <config-dir>/config.json.tmp failed"
    );
    assert_eq!(redact_config_dir("decode failed", None), "decode failed");
    assert_eq!(
        redact_config_dir("decode failed", Some("")),
        "decode failed"
    );
    assert_eq!(
        redact_config_dir("read /config.json failed", Some("/")),
        "read /config.json failed"
    );
    assert_eq!(
        redact_config_dir("read /kibo/config.json failed", Some("/kibo")),
        "read <config-dir>/config.json failed"
    );
}

#[test]
fn escape_quotes_backslashes_and_newlines_for_log_fields() {
    assert_eq!(escape("a\\b\"c\nd\re"), "a\\\\b\\\"c d e");
    assert_eq!(escape("plain"), "plain");
}

#[test]
fn redact_config_error_uses_the_resolved_config_path() {
    let path = std::path::Path::new("/home/user/.config/kibo/config.json");
    assert_eq!(
        redact_config_error("read /home/user/.config/kibo/config.json failed", path),
        "read <config-dir>/config.json failed"
    );
    assert_eq!(
        redact_config_error("permission denied", path),
        "permission denied"
    );
}
