use super::*;

#[test]
fn links_detect_host_and_ignore_plain_sentences() {
    let d = detect("https://www.example.com/path?q=1");
    assert_eq!(d.kind, ClipKind::Link);
    assert_eq!(d.host.as_deref(), Some("example.com"));
    assert_eq!(badge(&d).as_deref(), Some("🔗 example.com"));
    assert_eq!(
        detect("http://sub.example.org:8080/x").host.as_deref(),
        Some("sub.example.org")
    );
    assert_eq!(detect("see https://example.com").kind, ClipKind::Text);
    assert_eq!(detect("example.com").kind, ClipKind::Text);
    assert_eq!(detect("https://localhost").kind, ClipKind::Text);
}

#[test]
fn otp_detection_accepts_four_to_eight_digits() {
    let d = detect("123456");
    assert_eq!(d.kind, ClipKind::Otp);
    assert_eq!(d.digits.as_deref(), Some("123456"));
    assert_eq!(detect(" 4821 ").kind, ClipKind::Otp);
    assert_eq!(detect("12-34-56").digits.as_deref(), Some("123456"));
    assert_eq!(detect("123").kind, ClipKind::Text);
    assert_eq!(detect("123456789").kind, ClipKind::Text);
    assert_eq!(detect("order 123456").kind, ClipKind::Text);
    assert_eq!(badge(&d).as_deref(), Some("🔑 OTP"));
}

#[test]
fn email_and_phone_are_classified() {
    let mail = detect("user@example.com");
    assert_eq!(mail.kind, ClipKind::Email);
    assert_eq!(mail.host.as_deref(), Some("example.com"));
    let phone = detect("+1 555 010 9999");
    assert_eq!(phone.kind, ClipKind::Phone);
    assert_eq!(phone.digits.as_deref(), Some("15550109999"));
    assert_eq!(detect("hello world").kind, ClipKind::Text);
    assert_eq!(detect("").kind, ClipKind::Text);
    assert_eq!(badge(&detect("hello world")), None);
}

#[test]
fn filters_select_matching_entries() {
    let texts: Vec<String> = [
        "hello",
        "https://example.com/a",
        "654321",
        "user@example.com",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(filter_texts(&texts, ClipFilter::All).len(), 4);
    assert_eq!(filter_texts(&texts, ClipFilter::Links).len(), 1);
    assert_eq!(filter_texts(&texts, ClipFilter::Otp).len(), 1);
    assert_eq!(filter_texts(&texts, ClipFilter::Text).len(), 2);
    assert_eq!(ClipFilter::from_name("Links"), Some(ClipFilter::Links));
    assert_eq!(ClipFilter::from_name("bad"), None);
    assert_eq!(ClipFilter::Otp.name(), "otp");
}

#[test]
fn link_cards_show_host_and_short_path() {
    let (host, path) = link_card("https://www.example.com/docs/page?x=1").expect("link card");
    assert_eq!(host, "example.com");
    assert_eq!(path, "/docs/page?x=1");
    assert_eq!(
        link_card("https://example.com"),
        Some(("example.com".into(), String::new()))
    );
    let long = format!("https://example.com/{}", "a".repeat(40));
    let (_, path) = link_card(&long).expect("long link");
    assert_eq!(path.chars().count(), 33);
    assert!(path.ends_with('…'));
    assert_eq!(link_card("plain text"), None);
    assert_eq!(link_card("654321"), None);
}

#[test]
fn otp_display_groups_six_digits_and_keeps_other_lengths() {
    assert_eq!(format_otp("654321"), "654 321");
    assert_eq!(format_otp(" 12-34-56 "), "123 456");
    assert_eq!(format_otp("4821"), "4821");
    assert_eq!(format_otp("12345678"), "12345678");
    assert_eq!(format_otp("٦٥٤٣٢١"), "654 321");
    assert_eq!(format_otp("no digits"), "");
}
