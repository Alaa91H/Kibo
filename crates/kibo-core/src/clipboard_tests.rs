use super::*;
use crate::clipboard_crypto::{KEY_LEN, key_path};

fn temp_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kibo-clip-test-{}-{}", std::process::id(), name));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    dir.join("clipboard.json")
}

fn cleanup(path: &Path) {
    let _ = fs::remove_dir_all(path.parent().unwrap_or(path));
}

#[test]
fn push_moves_existing_to_front_and_converts_digits() {
    let mut store = ClipboardStore::default();
    assert!(store.push("first ١٢"));
    assert!(store.push("second"));
    assert_eq!(store.items[0].text, "second");
    assert_eq!(store.items[1].text, "first 12");
    assert!(store.push("first ۱۲"));
    assert_eq!(store.items[0].text, "first 12");
    assert!(!store.push("first 12"));
    assert!(!store.push("   "));
    assert_eq!(store.len(), 2);
}

#[test]
fn pinned_items_survive_push_and_clear_unpinned() {
    let mut store = ClipboardStore::default();
    store.push("keep");
    assert_eq!(store.toggle_pin(0), Some(true));
    store.push("temp1");
    store.push("temp2");
    assert_eq!(store.clear_unpinned(), 2);
    assert_eq!(store.len(), 1);
    assert_eq!(store.items[0].text, "keep");
    assert!(store.items[0].pinned);
    assert_eq!(store.toggle_pin(0), Some(false));
    assert_eq!(store.clear_unpinned(), 1);
    assert!(store.is_empty());
}

#[test]
fn manual_pinned_text_and_search_and_visible_order() {
    let mut store = ClipboardStore::default();
    store.push("alpha beta");
    store.push("gamma");
    assert!(store.add_pinned("manual"));
    assert_eq!(store.items[0].text, "manual");
    assert!(store.items[0].pinned);
    assert_eq!(store.search("ALPHA"), vec![2]);
    assert_eq!(
        store.visible_texts(10),
        vec!["manual", "gamma", "alpha beta"]
    );
    assert_eq!(store.visible_texts(1), vec!["manual"]);
}

#[test]
fn unpinned_items_expire_after_one_hour_in_memory_but_pinned_never_expire() {
    let hour = 3600u64;
    let now = 100 * 24 * hour;
    let mut store = ClipboardStore {
        persist_unpinned: false,
        items: vec![
            ClipItem {
                text: "old".into(),
                pinned: false,
                added_at: now - hour - 1,
            },
            ClipItem {
                text: "recent".into(),
                pinned: false,
                added_at: now - 59 * 60,
            },
            ClipItem {
                text: "pin".into(),
                pinned: true,
                added_at: now - 99 * 24 * hour,
            },
            ClipItem {
                text: "legacy".into(),
                pinned: false,
                added_at: 0,
            },
        ],
        ..Default::default()
    };
    assert_eq!(store.prune_expired(now), 1);
    let texts: Vec<&str> = store.items.iter().map(|i| i.text.as_str()).collect();
    assert_eq!(texts, vec!["recent", "pin", "legacy"]);
}

#[test]
fn persisted_unpinned_uses_optional_expiry_days() {
    let day = 86_400u64;
    let now = 100 * day;
    let mut store = ClipboardStore {
        persist_unpinned: true,
        expiry_days: 7,
        items: vec![
            ClipItem {
                text: "old".into(),
                pinned: false,
                added_at: now - 8 * day,
            },
            ClipItem {
                text: "new".into(),
                pinned: false,
                added_at: now - 2 * day,
            },
            ClipItem {
                text: "pin".into(),
                pinned: true,
                added_at: now - 99 * day,
            },
        ],
        ..Default::default()
    };
    assert_eq!(store.prune_expired(now), 1);
    let texts: Vec<&str> = store.items.iter().map(|i| i.text.as_str()).collect();
    assert_eq!(texts, vec!["new", "pin"]);
    store.expiry_days = 0;
    assert_eq!(store.prune_expired(now + 1000 * day), 0);
}

#[test]
fn persistence_is_off_by_default_and_saves_pinned_items_only() {
    let path = temp_path("persist-off");
    let mut store = ClipboardStore::default();
    assert!(!store.persist_unpinned);
    store.push("secret copy");
    store.add_pinned("pinned keep");
    assert_eq!(store.disk_len(), 1);
    store.save(&path).expect("save");
    let loaded = ClipboardStore::load(&path);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded.items[0].text, "pinned keep");
    assert!(loaded.items[0].pinned);
    // The file on disk is encrypted and never shows the copied text.
    let raw = fs::read_to_string(&path).expect("read");
    assert!(!raw.contains("secret copy"));
    assert!(!raw.contains("pinned keep"));
    cleanup(&path);
}

#[test]
fn opt_in_persists_unpinned_items_on_disk() {
    let path = temp_path("persist-on");
    let mut store = ClipboardStore {
        persist_unpinned: true,
        ..Default::default()
    };
    store.push("kept on disk");
    store.add_pinned("pin");
    assert_eq!(store.disk_len(), 2);
    store.save(&path).expect("save");
    let loaded = ClipboardStore::load(&path);
    assert_eq!(loaded.len(), 2);
    assert!(loaded.items.iter().any(|item| item.text == "kept on disk"));
    // Turning persistence off writes pinned items only.
    let mut off = loaded.clone();
    off.persist_unpinned = false;
    off.save(&path).expect("save off");
    let loaded = ClipboardStore::load(&path);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded.items[0].text, "pin");
    cleanup(&path);
}

#[test]
fn legacy_plain_store_loads_and_is_rewritten_encrypted() {
    let path = temp_path("legacy");
    let now = now_secs();
    let hour = 3600u64;
    let raw = format!(
        r#"{{"paused":false,"expiry_days":7,"items":[
                {{"text":"old secret","pinned":false,"added_at":{old}}},
                {{"text":"pinned old","pinned":true,"added_at":{older}}},
                {{"text":"legacy","pinned":false}}
            ]}}"#,
        old = now.saturating_sub(10 * hour),
        older = now.saturating_sub(999 * hour)
    );
    fs::write(&path, raw).expect("write store");
    let loaded = ClipboardStore::load(&path);
    let texts: Vec<&str> = loaded.items.iter().map(|i| i.text.as_str()).collect();
    assert_eq!(texts, vec!["pinned old", "legacy"]);
    let legacy = loaded
        .items
        .iter()
        .find(|i| i.text == "legacy")
        .expect("legacy");
    assert!(legacy.added_at >= now);
    let on_disk = fs::read_to_string(&path).expect("read store");
    assert!(!on_disk.contains("old secret"));
    assert!(!on_disk.contains("legacy"));
    assert!(!on_disk.contains("\"items\""));
    // The rewritten file loads again with the same pinned item.
    let reloaded = ClipboardStore::load(&path);
    assert!(
        reloaded
            .items
            .iter()
            .any(|i| i.text == "pinned old" && i.pinned)
    );
    cleanup(&path);
}

#[test]
fn encryption_roundtrip_key_permissions_and_wrong_key_failure() {
    let path = temp_path("crypto");
    let mut store = ClipboardStore::default();
    store.add_pinned("top secret");
    store.save(&path).expect("save");
    let raw = fs::read_to_string(&path).expect("read");
    assert!(raw.contains("chacha20poly1305"));
    assert!(!raw.contains("top secret"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let key_mode = fs::metadata(key_path(&path))
            .expect("key meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(key_mode, 0o600);
    }
    assert_eq!(ClipboardStore::load(&path).items.len(), 1);
    // A different key cannot decrypt the store: it is quarantined, not
    // silently replaced or leaked.
    fs::write(key_path(&path), [7u8; KEY_LEN]).expect("wrong key");
    let failed = ClipboardStore::load(&path);
    assert!(failed.is_empty());
    assert!(path.with_extension("json.corrupt").exists());
    cleanup(&path);
}

#[test]
fn replace_text_keeps_order_and_pin_and_drops_duplicates() {
    let mut store = ClipboardStore::default();
    store.push("أول");
    store.push("ثاني");
    assert_eq!(store.toggle_pin_text("أول"), Some(true));
    assert!(store.replace_text("أول", "معدل ١٢"));
    assert_eq!(store.items[1].text, "معدل 12");
    assert!(store.items[1].pinned);
    assert!(!store.replace_text("مفقود", "x"));
    assert!(!store.replace_text("ثاني", "   "));
    assert!(store.replace_text("ثاني", "معدل 12"));
    assert_eq!(store.items.len(), 1);
    assert!(store.items[0].pinned);
}

#[test]
fn lookup_pin_and_delete_by_text() {
    let mut store = ClipboardStore::default();
    store.push("أول");
    store.push("ثاني");
    assert_eq!(store.toggle_pin_text("أول"), Some(true));
    assert!(store.is_pinned("أول"));
    assert!(!store.is_pinned("ثاني"));
    assert_eq!(store.toggle_pin_text("missing"), None);
    assert!(store.delete_text("ثاني").is_some());
    assert_eq!(store.len(), 1);
    assert!(store.delete_text("ثاني").is_none());
}

#[test]
fn corrupt_store_is_quarantined_before_an_empty_load() {
    let path = temp_path("corrupt");
    fs::write(&path, "not json").expect("write corrupt");
    let loaded = ClipboardStore::load(&path);
    assert!(loaded.is_empty());
    let backup = path.with_extension("json.corrupt");
    assert_eq!(fs::read_to_string(&backup).expect("backup"), "not json");
    cleanup(&path);
}

#[test]
fn save_load_roundtrip_and_reload_keeps_memory_items() {
    let path = temp_path("roundtrip");
    let mut store = ClipboardStore {
        paused: true,
        persist_unpinned: true,
        ..Default::default()
    };
    store.push("one");
    store.add_pinned("two");
    store.save(&path).expect("save");
    assert_eq!(ClipboardStore::load(&path), store);
    // With persistence off, unpinned items stay in memory through a
    // reload triggered by another save, while disk holds pinned items.
    let mut memory = ClipboardStore::default();
    memory.push("session only");
    memory.add_pinned("pin");
    memory.save(&path).expect("save");
    memory.reload_keep_session(&path);
    assert_eq!(memory.len(), 2);
    assert!(memory.items.iter().any(|i| i.text == "session only"));
    assert_eq!(ClipboardStore::load(&path).len(), 1);
    cleanup(&path);
}

#[test]
fn reload_keeps_session_items_and_applies_offline_changes() {
    let path = temp_path("reload");
    let mut app = ClipboardStore::default();
    app.push("memory item");
    app.add_pinned("pin");
    app.save(&path).expect("save");
    // Offline CLI adds another pinned item.
    let mut cli = ClipboardStore::load(&path);
    cli.add_pinned("offline pin");
    cli.save(&path).expect("cli save");
    app.reload_keep_session(&path);
    let texts: Vec<&str> = app.items.iter().map(|i| i.text.as_str()).collect();
    assert!(texts.contains(&"memory item"));
    assert!(texts.contains(&"pin"));
    assert!(texts.contains(&"offline pin"));
    cleanup(&path);
}

#[test]
fn export_import_merge_keeps_pins_and_plain_text_lines() {
    let path = temp_path("import");
    let mut store = ClipboardStore::default();
    store.add_pinned("pinned one");
    store.push("plain");
    let file = path.with_extension("export.json");
    store.export(&file).expect("export");
    let raw = fs::read_to_string(&file).expect("read export");
    assert!(raw.contains("\"pinned\": true"));
    let mut merged = ClipboardStore::default();
    merged.push("plain");
    assert!(merged.import(&file).expect("import") >= 1);
    assert!(
        merged
            .items
            .iter()
            .any(|item| item.text == "pinned one" && item.pinned)
    );
    let lines = path.with_extension("lines.txt");
    fs::write(&lines, "line a\nline b\n").expect("write lines");
    merged.import(&lines).expect("import lines");
    assert_eq!(merged.items[0].text, "line b");
    cleanup(&path);
}

#[test]
fn reload_drops_items_deleted_offline_when_persistence_is_on() {
    let path = temp_path("persist_reload_delete");
    cleanup(&path);
    let mut app = ClipboardStore {
        persist_unpinned: true,
        ..Default::default()
    };
    app.push("keep");
    app.push("gone");
    app.save(&path).expect("save");
    let mut disk = ClipboardStore::load(&path);
    disk.delete_text("gone");
    disk.save(&path).expect("cli save");
    app.reload_keep_session(&path);
    let texts: Vec<&str> = app.items.iter().map(|i| i.text.as_str()).collect();
    assert_eq!(texts, vec!["keep"]);
    assert!(app.persist_unpinned);
    cleanup(&path);
}

#[test]
fn reload_drops_unpinned_items_after_persist_off() {
    let path = temp_path("persist_off_reload");
    cleanup(&path);
    let mut app = ClipboardStore {
        persist_unpinned: true,
        ..Default::default()
    };
    app.push("memory");
    app.save(&path).expect("save");
    let off = ClipboardStore::default();
    off.save(&path).expect("off save");
    app.reload_keep_session(&path);
    assert!(app.items.is_empty());
    assert!(!app.persist_unpinned);
    cleanup(&path);
}

#[test]
fn wrong_size_key_is_replaced_and_store_stays_readable() {
    let path = temp_path("bad_key");
    cleanup(&path);
    fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    fs::write(path.with_file_name("clipboard.key"), b"short").expect("bad key");
    let mut store = ClipboardStore {
        persist_unpinned: true,
        ..Default::default()
    };
    store.push("secret");
    store.save(&path).expect("save with a fresh key");
    let key = fs::read(path.with_file_name("clipboard.key")).expect("key");
    assert_eq!(key.len(), 32);
    assert!(path.with_file_name("clipboard.key.bad").exists());
    let loaded = ClipboardStore::load(&path);
    assert_eq!(loaded.items[0].text, "secret");
    cleanup(&path);
}

#[test]
fn delete_many_ignores_bad_indices_and_removes_each_once() {
    let mut store = ClipboardStore::default();
    for text in ["one", "two", "three", "four"] {
        store.push(text);
    }
    // items: four(0), three(1), two(2), one(3)
    assert_eq!(store.delete_many(&[0, 2, 2, 99]), 2);
    let texts: Vec<&str> = store.items.iter().map(|i| i.text.as_str()).collect();
    assert_eq!(texts, vec!["three", "one"]);
    assert_eq!(store.delete_many(&[]), 0);
    assert_eq!(store.delete_many(&[0, 1, 5]), 2);
    assert!(store.is_empty());
}

#[test]
fn page_supports_filters_search_and_offsets_on_large_histories() {
    use crate::clipboard_detect::ClipFilter;
    let mut store = ClipboardStore::default();
    for i in 0..10_000 {
        store.push(&format!("note {i}"));
    }
    let (total, page) = store.page(ClipFilter::All, "", 20, 10);
    assert_eq!(total, 10_000);
    assert_eq!(page.len(), 10);
    assert_eq!(page[0].text, "note 9979");
    // Filter and search combine; the offset applies to matching items only.
    let mut mixed = ClipboardStore::default();
    mixed.push("hello world");
    mixed.push("https://example.com/a");
    mixed.push("654321");
    mixed.push("hello again");
    let (total, page) = mixed.page(ClipFilter::All, "hello", 1, 5);
    assert_eq!(total, 2);
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].text, "hello world");
    let (total, page) = mixed.page(ClipFilter::Links, "", 0, 10);
    assert_eq!(total, 1);
    assert_eq!(page[0].text, "https://example.com/a");
    let (total, page) = mixed.page(ClipFilter::Otp, "", 0, 0);
    assert_eq!(total, 1);
    assert!(page.is_empty());
    // Out-of-range offset still reports the total.
    let (total, page) = mixed.page(ClipFilter::All, "", 99, 5);
    assert_eq!(total, 4);
    assert!(page.is_empty());
}

#[test]
fn long_entries_use_clipboard_paste_and_short_ones_type_directly() {
    assert!(!paste_via_clipboard("short text"));
    assert!(!paste_via_clipboard(&"a".repeat(LONG_PASTE_CHARS)));
    assert!(paste_via_clipboard(&"a".repeat(LONG_PASTE_CHARS + 1)));
    assert!(paste_via_clipboard(&"مرحبا ".repeat(100)));
}
