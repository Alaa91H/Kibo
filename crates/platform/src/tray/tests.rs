use super::*;

#[test]
fn icon_is_argb_pixmap_of_expected_size() {
    let icon = render_code_icon("AR");
    assert_eq!(icon.width, 22);
    assert_eq!(icon.height, 22);
    assert_eq!(icon.data.len(), 22 * 22 * 4);
    assert!(
        icon.data
            .as_chunks::<4>()
            .0
            .iter()
            .any(|px| px == &[0xFF, 0xFF, 0xFF, 0xFF])
    );
}
