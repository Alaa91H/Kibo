use super::*;

#[test]
fn font_lookup_prefers_the_first_root_that_contains_the_bundled_file() {
    let base = std::env::temp_dir().join(format!("vk-emoji-font-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let empty = base.join("empty");
    let data = base.join("data");
    let font = data.join(FONT_RELATIVE_PATH);
    std::fs::create_dir_all(font.parent().expect("font parent")).expect("create font dir");
    std::fs::write(&font, b"test").expect("write font placeholder");

    assert_eq!(find_font_in(&[empty.clone(), data.clone()]), Some(font));
    assert_eq!(find_font_in(&[empty]), None);

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn bundled_color_emoji_font_exists_and_has_the_bundled_family() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data")
        .join(FONT_RELATIVE_PATH);
    let bytes = std::fs::read(&path).unwrap_or_else(|err| {
        panic!(
            "bundled color emoji font missing at {}: {err}",
            path.display()
        )
    });
    assert!(
        bytes.len() > 10_000_000,
        "font is unexpectedly small: {} bytes",
        bytes.len()
    );
    assert!(
        bytes.starts_with(&[0x00, 0x01, 0x00, 0x00]) || bytes.starts_with(b"true"),
        "bundled emoji file is not a TrueType font"
    );
    let family: Vec<u8> = EMOJI_FONT_FAMILY
        .encode_utf16()
        .flat_map(u16::to_be_bytes)
        .collect();
    assert!(
        bytes
            .windows(family.len())
            .any(|window| window == family.as_slice()),
        "bundled emoji font name table lacks the {EMOJI_FONT_FAMILY} family"
    );
}

#[test]
fn emoji_ranges_keep_clusters_and_leave_text_alone() {
    assert_eq!(emoji_ranges("123"), Vec::<(usize, usize)>::new());
    assert_eq!(emoji_ranges("🔑 123"), vec![(0, 4)]);
    assert_eq!(emoji_ranges("📌 hi"), vec![(0, 4)]);
    assert_eq!(emoji_ranges("✋🏽 ok"), vec![(0, 7)]);
    assert_eq!(emoji_ranges("a👨‍👩‍👧b"), vec![(1, 19)]);
}
