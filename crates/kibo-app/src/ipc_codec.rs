//! Binary framing for Windows single-instance command forwarding.
//!
//! A payload is a little-endian `u32` argument count followed by one
//! little-endian `u32` length and UTF-8 bytes per argument. The named pipe
//! adds a `u32` payload length prefix in `win_instance`.

pub(crate) const MAX_PAYLOAD: usize = 64 * 1024;

pub(crate) fn encode_argv(argv: &[String]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    out.extend_from_slice(&u32::try_from(argv.len()).ok()?.to_le_bytes());
    for arg in argv {
        out.extend_from_slice(&u32::try_from(arg.len()).ok()?.to_le_bytes());
        out.extend_from_slice(arg.as_bytes());
        if out.len() > MAX_PAYLOAD {
            return None;
        }
    }
    Some(out)
}

pub(crate) fn decode_argv(bytes: &[u8]) -> Option<Vec<String>> {
    if bytes.len() > MAX_PAYLOAD {
        return None;
    }
    let mut offset = 0usize;
    let count = read_u32(bytes, &mut offset)? as usize;
    if count > 256 {
        return None;
    }
    let mut argv = Vec::with_capacity(count);
    for _ in 0..count {
        let len = read_u32(bytes, &mut offset)? as usize;
        let end = offset.checked_add(len)?;
        let slice = bytes.get(offset..end)?;
        argv.push(std::str::from_utf8(slice).ok()?.to_string());
        offset = end;
    }
    if offset != bytes.len() {
        return None;
    }
    Some(argv)
}

fn read_u32(bytes: &[u8], offset: &mut usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let chunk: [u8; 4] = bytes.get(*offset..end)?.try_into().ok()?;
    *offset = end;
    Some(u32::from_le_bytes(chunk))
}

#[cfg(test)]
mod tests {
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
}
