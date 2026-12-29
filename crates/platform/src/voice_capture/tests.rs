use super::*;

#[test]
fn recorder_args_target_a_mono_16khz_wav() {
    let path = Path::new("/tmp/vk-test.wav");
    for tool in Recorder::all() {
        let args = tool.args(path);
        let joined = args.join(" ");
        assert!(joined.contains("16000"), "{tool:?}: {joined}");
        assert!(
            joined.contains('1') && (joined.contains("--channels") || joined.contains("-c")),
            "{tool:?}: {joined}"
        );
        assert!(
            args.last()
                .is_some_and(|last| last.ends_with("vk-test.wav"))
        );
        assert!(!tool.binary().is_empty());
    }
    let pw = Recorder::PwRecord.args(path).join(" ");
    assert!(pw.contains("--format s16"));
    let pa = Recorder::Parecord.args(path).join(" ");
    assert!(pa.contains("--file-format=wav") && pa.contains("--format=s16le"));
    let al = Recorder::Arecord.args(path).join(" ");
    assert!(al.contains("S16_LE") && al.contains("-t wav"));
}

#[test]
fn recorder_lookup_uses_the_given_path() {
    let dir = std::env::temp_dir().join(format!("vk-rec-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    fs::write(dir.join("arecord"), b"").expect("write fake");
    let path_var = std::ffi::OsString::from(dir.as_os_str());
    assert!(exists_in_path("arecord", Some(path_var.as_os_str())));
    assert!(!exists_in_path("pw-record", Some(path_var.as_os_str())));
    assert!(!exists_in_path("arecord", None));
    let _ = fs::remove_dir_all(&dir);
}
