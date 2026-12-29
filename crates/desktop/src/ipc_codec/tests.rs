use super::*;

#[test]
fn round_trips_spaces_unicode_and_empty_arguments() {
    let argv = vec![
        "kibo".to_string(),
        "settings".to_string(),
        "--search".to_string(),
        "كيبورد virtual keyboard".to_string(),
        String::new(),
    ];
    let encoded = encode_argv(&argv).expect("argv encodes");
    assert_eq!(decode_argv(&encoded), Some(argv));
}

#[test]
fn rejects_malformed_payloads() {
    assert_eq!(decode_argv(&[0, 0, 0]), None);
    assert_eq!(decode_argv(&[1, 0, 0, 0, 5, 0, 0, 0, b'a']), None);
    assert_eq!(
        decode_argv(&[1, 0, 0, 0, 1, 0, 0, 0, 0xff]),
        None,
        "invalid UTF-8 is rejected"
    );
    assert_eq!(
        decode_argv(&[1, 0, 0, 0, 1, 0, 0, 0, b'a', 0]),
        None,
        "trailing bytes are rejected"
    );
    let mut too_many = Vec::new();
    too_many.extend_from_slice(&257u32.to_le_bytes());
    assert_eq!(decode_argv(&too_many), None);
}

#[test]
fn rejects_oversized_requests() {
    let huge = vec!["x".repeat(MAX_PAYLOAD)];
    assert!(encode_argv(&huge).is_none());
    assert!(decode_argv(&vec![0u8; MAX_PAYLOAD + 1]).is_none());
}

#[test]
fn accepts_exact_payload_boundary_and_rejects_one_more_byte() {
    let max_arg = "a".repeat(MAX_PAYLOAD - 8);
    let argv = vec![max_arg];
    let encoded = encode_argv(&argv).expect("exact maximum payload encodes");
    assert_eq!(encoded.len(), MAX_PAYLOAD);
    assert_eq!(decode_argv(&encoded), Some(argv));
    let too_big = vec!["a".repeat(MAX_PAYLOAD - 7)];
    assert!(encode_argv(&too_big).is_none());
    assert!(decode_argv(&vec![b'x'; MAX_PAYLOAD]).is_none());
}

#[test]
fn every_truncation_and_oversized_length_is_rejected_without_panic() {
    let valid = encode_argv(&[
        "kibo".to_string(),
        "settings".to_string(),
        "مرحبا".to_string(),
    ])
    .expect("encode");
    for cut in 0..valid.len() {
        assert_eq!(decode_argv(&valid[..cut]), None, "prefix {cut}");
    }
    let mut bad_count = valid.clone();
    bad_count[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(decode_argv(&bad_count), None);
    let mut bad_len = valid.clone();
    bad_len[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(decode_argv(&bad_len), None);
    let mut zero_len = valid.clone();
    zero_len[4..8].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(
        decode_argv(&zero_len),
        None,
        "zero length leaves trailing bytes"
    );
}

#[test]
fn deterministic_byte_mutations_are_rejected_or_round_trip() {
    let original = encode_argv(&["kibo".to_string(), "--flag".to_string()]).expect("encode");
    let mut state = 0x1234_5678u64;
    for case in 0..512 {
        let mut bytes = original.clone();
        let pos = (state as usize) % bytes.len();
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        bytes[pos] ^= (state >> 24) as u8 | 1;
        let result = decode_argv(&bytes);
        if let Some(argv) = result {
            let reencoded = encode_argv(&argv).expect("decoded argv re-encodes");
            assert_eq!(
                reencoded, bytes,
                "accepted mutation {case} must be canonical"
            );
        }
    }
}
