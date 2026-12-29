use super::*;

#[test]
fn fresh_copy_detects_otp_and_builds_labels() {
    let plain = FreshCopy::from_text("  fresh\n 99 ").expect("plain copy");
    assert!(!plain.otp);
    assert_eq!(plain.text, "  fresh\n 99 ");
    assert_eq!(plain.label(), "⇩ fresh 99");
    assert_eq!(plain.chars(), 12);
    let otp = FreshCopy::from_text("654321").expect("otp");
    assert!(otp.otp);
    assert_eq!(otp.text, "654321");
    assert_eq!(otp.label(), "🔑 654 321");
    let arabic = FreshCopy::from_text("٦٥٤٣٢١").expect("arabic otp");
    assert!(arabic.otp);
    assert_eq!(arabic.text, "654321");
    assert!(FreshCopy::from_text("   ").is_none());
}

#[test]
fn refresh_replaces_and_resets_deadline_including_duplicates() {
    let start = Instant::now();
    let mut chip = QuickChip::with_lifetime(Duration::from_secs(20));
    assert!(chip.is_empty(start));
    assert!(chip.current(start).is_none());
    assert!(chip.refresh("hello", start).is_some());
    assert_eq!(chip.current(start).map(|c| c.text.as_str()), Some("hello"));
    let later = start + Duration::from_secs(15);
    // A duplicate copy before expiry refreshes the deadline.
    assert!(chip.refresh("hello", later).is_some());
    let after_original = start + Duration::from_secs(25);
    assert!(chip.current(after_original).is_some());
    // Empty copies do not clear the current chip.
    assert!(chip.refresh("  ", after_original).is_none());
    assert!(chip.current(after_original).is_some());
    let expired = later + Duration::from_secs(21);
    assert!(chip.expire(expired).is_some());
    assert!(chip.current(expired).is_none());
}

#[test]
fn take_and_dismiss_clear_the_chip_and_expired_take_fails() {
    let start = Instant::now();
    let mut chip = QuickChip::with_lifetime(Duration::from_secs(20));
    chip.refresh("first", start);
    assert_eq!(chip.take(start).map(|c| c.text), Some("first".to_string()));
    assert!(chip.take(start).is_none());
    chip.refresh("second", start);
    assert_eq!(
        chip.dismiss(start).map(|c| c.text),
        Some("second".to_string())
    );
    assert!(chip.dismiss(start).is_none());
    chip.refresh("third", start);
    let expired = start + Duration::from_secs(21);
    assert!(chip.is_empty(expired));
    assert!(chip.take(expired).is_none());
    assert!(chip.is_empty(expired));
}
