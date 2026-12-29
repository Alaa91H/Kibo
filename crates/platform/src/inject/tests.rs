use super::*;

#[test]
fn control_key_evdev_codes() {
    assert_eq!(ControlKey::Backspace.evdev(), 14);
    assert_eq!(ControlKey::Tab.evdev(), 15);
    assert_eq!(ControlKey::Enter.evdev(), 28);
    assert_eq!(ControlKey::Left.evdev(), 105);
    assert_eq!(ControlKey::Right.evdev(), 106);
    assert_eq!(ControlKey::Delete.evdev(), 111);
    assert_eq!(ControlKey::Up.evdev(), 103);
    assert_eq!(ControlKey::Down.evdev(), 108);
    assert_eq!(ControlKey::Home.evdev(), 102);
    assert_eq!(ControlKey::End.evdev(), 107);
    assert_eq!(ControlKey::PageUp.evdev(), 104);
    assert_eq!(ControlKey::PageDown.evdev(), 109);
}

#[test]
fn phase2_keys_and_modifiers_have_codes_and_names() {
    assert_eq!(ControlKey::Escape.evdev(), 1);
    assert_eq!(ControlKey::F1.evdev(), 59);
    assert_eq!(ControlKey::F10.evdev(), 68);
    assert_eq!(ControlKey::F11.evdev(), 87);
    assert_eq!(ControlKey::F12.evdev(), 88);
    assert_eq!(ControlKey::KeyC.evdev(), 46);
    assert_eq!(ControlKey::KeyV.evdev(), 47);
    assert_eq!(ControlKey::F12.name(), "f12");
    assert_eq!(Modifier::Shift.xkb_mask(), 1);
    assert_eq!(Modifier::Ctrl.xkb_mask(), 4);
    assert_eq!(Modifier::Alt.xkb_mask(), 8);
    assert_eq!(Modifier::Super.xkb_mask(), 64);
    assert_eq!(ControlKey::letter('c'), Some(ControlKey::KeyC));
    assert_eq!(ControlKey::letter('q'), None);
    assert_eq!(Modifier::Ctrl.evdev(), 29);
    assert_eq!(Modifier::Alt.evdev(), 56);
    assert_eq!(Modifier::Shift.evdev(), 42);
    assert_eq!(Modifier::Super.evdev(), 125);
    assert_eq!(Modifier::Super.name(), "super");
}

#[test]
fn control_key_names() {
    assert_eq!(ControlKey::Backspace.name(), "backspace");
    assert_eq!(ControlKey::Tab.name(), "tab");
    assert_eq!(ControlKey::Enter.name(), "enter");
    assert_eq!(ControlKey::Delete.name(), "delete");
    assert_eq!(ControlKey::Left.name(), "left");
    assert_eq!(ControlKey::Right.name(), "right");
    assert_eq!(ControlKey::Up.name(), "up");
    assert_eq!(ControlKey::Down.name(), "down");
    assert_eq!(ControlKey::Home.name(), "home");
    assert_eq!(ControlKey::End.name(), "end");
    assert_eq!(ControlKey::PageUp.name(), "pageup");
    assert_eq!(ControlKey::PageDown.name(), "pagedown");
}

#[test]
fn backend_labels() {
    assert_eq!(BackendKind::WaylandVkbd.label(), "wayland-vkbd");
    assert_eq!(BackendKind::X11Xtest.label(), "x11-xtest");
}

#[test]
fn cancel_generation_only_stops_jobs_queued_before_the_cancel() {
    let generation = AtomicU64::new(0);
    let first = generation.load(Ordering::SeqCst);
    assert!(!job_cancelled(&generation, first));
    generation.fetch_add(1, Ordering::SeqCst);
    assert!(job_cancelled(&generation, first));
    let second = generation.load(Ordering::SeqCst);
    assert!(!job_cancelled(&generation, second));
}
