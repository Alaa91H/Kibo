use super::*;
use std::sync::mpsc;

#[test]
fn backend_labels() {
    assert_eq!(ClipboardBackend::WlrDataControl.label(), "wlr-data-control");
    assert_eq!(ClipboardBackend::XFixes.label(), "x11-xfixes");
}

#[test]
fn choose_follows_capabilities() {
    let wlr = WaylandCaps {
        data_control_wlr: true,
        ..Default::default()
    };
    let ext_only = WaylandCaps {
        data_control_ext: true,
        ..Default::default()
    };
    assert_eq!(
        choose(BackendKind::WaylandVkbd, Some(&wlr), None),
        Some(ClipboardBackend::WlrDataControl)
    );
    assert_eq!(
        choose(BackendKind::WaylandVkbd, Some(&ext_only), None),
        None
    );
    let x11 = X11Caps {
        xtest: true,
        xfixes: true,
        xkb: true,
        screen: "1280x800".into(),
    };
    let no_xfixes = X11Caps {
        xfixes: false,
        ..x11.clone()
    };
    assert_eq!(
        choose(BackendKind::X11Xtest, None, Some(&x11)),
        Some(ClipboardBackend::XFixes)
    );
    assert_eq!(choose(BackendKind::X11Xtest, None, Some(&no_xfixes)), None);
}

#[test]
fn password_hint_is_detected_case_insensitively() {
    assert!(has_password_hint([
        "text/plain;charset=utf-8",
        "x-kde-passwordManagerHint"
    ]));
    assert!(has_password_hint(["X-KDE-PASSWORDMANAGERHINT"]));
    assert!(!has_password_hint(["text/plain", "UTF8_STRING"]));
    assert!(!has_password_hint(Vec::<&str>::new()));
}

#[test]
fn deliver_sends_text_and_drops_empty_text() {
    let (tx, rx) = mpsc::channel();
    let sink = ClipboardSink::new(tx, Arc::new(|| {}));
    sink.deliver(String::new());
    assert!(rx.try_recv().is_err());
    sink.deliver("hello".into());
    assert_eq!(rx.try_recv(), Ok(ClipboardEvent::Text("hello".into())));
}

#[test]
fn deliver_keeps_long_text_whole() {
    let (tx, rx) = mpsc::channel();
    let sink = ClipboardSink::new(tx, Arc::new(|| {}));
    let huge = "a".repeat(300_000);
    sink.deliver(huge.clone());
    assert_eq!(rx.try_recv(), Ok(ClipboardEvent::Text(huge)));
}

#[test]
fn sink_wakes_after_each_queued_event_and_not_when_dropped() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let (tx, rx) = mpsc::channel();
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let sink = ClipboardSink::new(
        tx,
        Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }),
    );
    sink.deliver(String::new());
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    sink.deliver("first".into());
    sink.send(ClipboardEvent::Error("lost owner".into()));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(rx.try_recv(), Ok(ClipboardEvent::Text("first".into())));
    assert_eq!(
        rx.try_recv(),
        Ok(ClipboardEvent::Error("lost owner".into()))
    );
    drop(rx);
    sink.deliver("after close".into());
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}
