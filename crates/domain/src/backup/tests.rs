use super::*;

fn sample() -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    files.insert("config".into(), b"{\"keyboard\":{}}\n".to_vec());
    files.insert("dictionary".into(), "كلمة\nword\n".as_bytes().to_vec());
    files.insert("clipboard_key".into(), vec![0, 1, 2, 250, 255]);
    files
}

#[test]
fn roundtrip_preserves_binary_and_text_files() {
    let files = sample();
    let bundle = create_bundle(files.clone(), 1_800_000_000).expect("bundle");
    let json = bundle.to_json().expect("json");
    let parsed = BackupBundle::from_json(&json).expect("parse");
    assert_eq!(parsed, bundle);
    assert_eq!(parsed.decode_files().expect("decode"), files);
    assert_eq!(sha256_hex(b"").len(), 64);
}

#[test]
fn tampered_data_or_checksum_is_rejected() {
    let bundle = create_bundle(sample(), 1).expect("bundle");
    let mut bad = bundle.clone();
    bad.files.get_mut("config").unwrap().data = "7b7d".into();
    assert!(bad.to_json().is_err());
    let mut bad_checksum = bundle.clone();
    bad_checksum.files.get_mut("config").unwrap().sha256 = "0".repeat(64);
    assert!(bad_checksum.to_json().is_err());
    let mut bad_hex = bundle.clone();
    bad_hex.files.get_mut("config").unwrap().data = "zz".into();
    assert!(bad_hex.to_json().is_err());
    assert!(BackupBundle::from_json("{\"backup_version\":99}").is_err());
    assert!(BackupBundle::from_json("not json").is_err());
}

#[test]
fn unknown_files_versions_and_oversize_are_rejected() {
    let mut files = sample();
    files.insert("secret".into(), b"x".to_vec());
    assert!(create_bundle(files, 1).is_err());
    let mut bundle = create_bundle(sample(), 1).expect("bundle");
    bundle.backup_version = 2;
    assert!(bundle.to_json().is_err());
    let big = vec![0u8; MAX_FILE_BYTES + 1];
    assert!(encode_entry(&big).is_err());
    assert!(
        decode_entry(
            "config",
            &BackupEntry {
                sha256: sha256_hex(&big),
                data: "00".repeat(big.len()),
            }
        )
        .is_err()
    );
}
