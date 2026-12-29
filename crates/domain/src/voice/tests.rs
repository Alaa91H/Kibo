use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vk-voice-core-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn model_lookup_is_case_insensitive_and_lists_three_models() {
    assert_eq!(MODELS.len(), 3);
    assert_eq!(model("base").map(|m| m.file), Some("ggml-base.bin"));
    assert_eq!(model("  TINY ").map(|m| m.id), Some("tiny"));
    assert_eq!(model("small").map(|m| m.approx_bytes), Some(488_000_000));
    assert!(model("large").is_none());
    assert!(model("").is_none());
    assert!(MODELS.iter().all(|m| m.file.ends_with(".bin")));
    assert_eq!(model(DEFAULT_MODEL).map(|m| m.id), Some("base"));
}

#[test]
fn installed_model_checks_regular_file_and_size_bounds() {
    let dir = temp_dir("installed");
    let base = model("tiny").expect("tiny");
    let path = dir.join("model.bin");
    assert!(!installed_model(&path, base), "missing file");
    std::fs::write(&path, b"").expect("write");
    assert!(!installed_model(&path, base), "empty file");
    // Half to double of approx_bytes is accepted.
    let low = base.approx_bytes / 2;
    let data = vec![0u8; usize::try_from(low).expect("size")];
    std::fs::write(&path, &data).expect("write");
    assert!(installed_model(&path, base));
    std::fs::write(
        &path,
        vec![0u8; usize::try_from(base.approx_bytes / 4).unwrap()],
    )
    .expect("write");
    assert!(!installed_model(&path, base), "truncated file");
    assert!(!installed_model(&dir, base), "directory is not a model");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn model_url_requires_consent_and_https() {
    let ok = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin";
    assert!(validate_model_url(ok, true).is_ok());
    assert!(validate_model_url(ok, false).is_err());
    assert!(
        validate_model_url(ok, false)
            .unwrap_err()
            .contains("consent")
    );
    for bad in [
        "http://example.com/model.bin",
        "ftp://example.com/model.bin",
        "https://",
        "https:///model.bin",
        "https://user:pass@example.com/model.bin",
        "https://example.com/model bin",
        "",
        "   ",
    ] {
        assert!(
            validate_model_url(bad, true).is_err(),
            "should reject {bad:?}"
        );
    }
    let long = format!("https://example.com/{}", "a".repeat(400));
    assert!(validate_model_url(&long, true).is_err());
}

#[test]
fn whisper_args_include_model_file_language_and_no_timestamps() {
    let args = build_whisper_args(
        Path::new("/m/base.bin"),
        Path::new("/tmp/a.wav"),
        Some("AR"),
    );
    assert_eq!(
        args,
        vec!["-m", "/m/base.bin", "-f", "/tmp/a.wav", "-l", "ar", "-nt"]
    );
    let auto = build_whisper_args(Path::new("m"), Path::new("w"), None);
    assert_eq!(auto[5], "auto");
    let bad = build_whisper_args(Path::new("m"), Path::new("w"), Some("english"));
    assert_eq!(bad[5], "auto");
    let digits = build_whisper_args(Path::new("m"), Path::new("w"), Some("ar1"));
    assert_eq!(digits[5], "auto");
}

#[test]
fn clean_transcript_strips_timestamps_markers_controls_and_digits() {
    let raw = "\n[00:00:00.000 --> 00:00:02.000]   مرحبا ١٢٣\n\
               [00:00:02.000 --> 00:00:03.000]   hello\u{0007} world\n\
               [BLANK_AUDIO]\n(silence)\nplain line\n";
    assert_eq!(clean_transcript(raw), "مرحبا 123 hello world plain line");
    assert_eq!(parse_transcript_output("  a\t b  "), "a b");
    assert_eq!(clean_transcript("[00:00:01.000 --> 00:00:02.000]\n"), "");
    assert_eq!(clean_transcript("(music)  song  [BLANK_AUDIO]"), "song");
    assert_eq!(clean_transcript("[unterminated"), "[unterminated");
    assert_eq!(clean_transcript("וק ۴۵"), "וק 45");
    let long = "word ".repeat(3000);
    let cleaned = clean_transcript(&long);
    assert!(cleaned.chars().count() <= MAX_TRANSCRIPT_CHARS);
    assert!(!cleaned.ends_with(' '));
    assert!(!crate::digits::has_forbidden_digit(&cleaned));
}

#[test]
fn push_to_talk_moves_only_through_valid_states() {
    let mut ptt = PushToTalk::default();
    assert_eq!(ptt, PushToTalk::Idle);
    assert_eq!(ptt.label(), "idle");
    assert!(!ptt.is_recording());
    assert!(!ptt.stop());
    assert!(!ptt.finish());
    assert!(ptt.start());
    assert_eq!(ptt.label(), "recording");
    assert!(ptt.is_recording());
    assert!(!ptt.start());
    assert!(ptt.stop());
    assert_eq!(ptt.label(), "transcribing");
    assert!(!ptt.stop());
    assert!(!ptt.start());
    assert!(ptt.finish());
    assert_eq!(ptt, PushToTalk::Idle);
    assert!(ptt.start());
    ptt.cancel();
    assert_eq!(ptt, PushToTalk::Idle);
    ptt.cancel();
    assert_eq!(ptt, PushToTalk::Idle);
}

#[test]
fn voice_status_reports_missing_tools_and_models_with_reasons() {
    let (status, detail) = voice_status(true, true);
    assert_eq!(status, "supported");
    assert!(detail.contains("whisper.cpp"));
    let (status, detail) = voice_status(false, false);
    assert_eq!(status, "unsupported");
    assert!(detail.contains("whisper.cpp CLI not found"));
    assert!(detail.contains("no local model bundled"));
    let (status, detail) = voice_status(true, false);
    assert_eq!(status, "unsupported");
    assert!(detail.contains("not found"));
    let (status, detail) = voice_status(false, true);
    assert_eq!(status, "partial");
    assert!(detail.contains("not downloaded"));
    assert!(detail.contains("fetch-model"));
}
