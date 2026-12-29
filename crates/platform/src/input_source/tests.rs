use super::*;

const HYPR_DEVICES: &str = r#"{
    "mice": [],
    "keyboards": [
        {"name": "vk-virtual-keyboard", "layout": "us", "active_keymap": "English (US)"},
        {"name": "at-translated-set-2-keyboard", "layout": "us,ara", "active_keymap": "English (US)"},
        {"name": "hdmi-keyboard", "layout": "ara", "active_keymap": "Arabic"}
    ],
    "tablets": []
}"#;

#[test]
fn hyprland_devices_parse_prefers_a_real_keyboard() {
    let (name, active) = parse_hyprland_devices(HYPR_DEVICES).expect("parse");
    assert_eq!(name, "at-translated-set-2-keyboard");
    assert_eq!(active, "English (US)");
}

#[test]
fn hyprland_devices_fall_back_to_layout_and_skip_missing_fields() {
    let json = r#"{"keyboards": [
        {"name": "", "active_keymap": "X"},
        {"name": "vk-keyboard", "layout": "ara"}
    ]}"#;
    let (name, active) = parse_hyprland_devices(json).expect("parse");
    assert_eq!(name, "vk-keyboard");
    assert_eq!(active, "ara");
    assert!(parse_hyprland_devices(r#"{"keyboards": []}"#).is_err());
    assert!(parse_hyprland_devices(r#"{"mice": []}"#).is_err());
    assert!(parse_hyprland_devices("not json").is_err());
}

#[test]
fn truncated_and_mutated_hyprland_json_never_panics() {
    for end in 0..HYPR_DEVICES.len() {
        let _ = parse_hyprland_devices(&HYPR_DEVICES[..end]);
    }
    let alphabet = b"{}[]\",:0abn";
    let mut state = 0xfeed_beefu64;
    for _ in 0..256 {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let mut bytes = HYPR_DEVICES.as_bytes().to_vec();
        let pos = (state as usize) % bytes.len();
        bytes[pos] = alphabet[((state >> 32) as usize) % alphabet.len()];
        let text = String::from_utf8_lossy(&bytes);
        let _ = parse_hyprland_devices(&text);
    }
}
