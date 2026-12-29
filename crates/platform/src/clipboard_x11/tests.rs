use super::*;

#[test]
fn password_hint_target_is_detected() {
    let hint = 42u32;
    assert!(targets_have_password_hint(&[1, 2, hint, 3], hint));
    assert!(!targets_have_password_hint(&[1, 2, 3], hint));
    assert!(!targets_have_password_hint(&[], hint));
}
