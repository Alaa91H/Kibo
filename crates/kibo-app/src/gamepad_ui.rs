//! Gamepad navigation and typing (completion plan Phase 9, KBoard port K8).
//!
//! When `keyboard.gamepad` is on, Kibo starts the platform gamepad reader
//! (`kibo_platform::gamepad`) and polls decoded button presses on the GTK
//! main loop. Directions send arrow keys, A/Start sends Enter, B/Esc sends
//! Escape, X sends a space and Y sends Backspace, all through the normal
//! injection queue. A missing device is logged once as `status=unavailable`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;

use kibo_core::gamepad::GamepadAction;
use kibo_platform::inject::{ControlKey, InjectAction};

use crate::app::{KeyboardApp, escape};
use crate::rows::{self, InjectionTag};

fn apply(st: &mut KeyboardApp, action: GamepadAction) {
    st.emit(&format!("KIBO gamepad action={}", action.name()));
    st.break_word();
    crate::assist::refresh(st);
    match action {
        GamepadAction::Space => rows::insert_committed(st, " ".into()),
        other => {
            let control = match other {
                GamepadAction::Up => Some(ControlKey::Up),
                GamepadAction::Down => Some(ControlKey::Down),
                GamepadAction::Left => Some(ControlKey::Left),
                GamepadAction::Right => Some(ControlKey::Right),
                GamepadAction::Confirm => Some(ControlKey::Enter),
                GamepadAction::Back => Some(ControlKey::Escape),
                GamepadAction::Backspace => Some(ControlKey::Backspace),
                GamepadAction::Space => None,
            };
            if let Some(key) = control {
                rows::queue_injection(
                    st,
                    InjectionTag::Control(key),
                    InjectAction::TapControl(key),
                );
            }
        }
    }
}

/// Start listening for gamepad input when `keyboard.gamepad` is enabled.
pub(crate) fn start(state: &Rc<RefCell<KeyboardApp>>) {
    if !state.borrow().config.keyboard.gamepad || state.borrow().gamepad_started {
        return;
    }
    let (path, rx) = match kibo_platform::gamepad::start_listener() {
        Ok(found) => found,
        Err(err) => {
            let st = state.borrow();
            st.emit(&format!(
                "KIBO gamepad status=unavailable reason=\"{}\"",
                escape(&err)
            ));
            return;
        }
    };
    {
        let mut st = state.borrow_mut();
        st.gamepad_started = true;
        st.gamepad_active = true;
        st.emit(&format!(
            "KIBO gamepad status=ready device=\"{}\"",
            escape(&path.to_string_lossy())
        ));
    }
    let st = Rc::clone(state);
    glib::timeout_add_local(Duration::from_millis(60), move || {
        use std::sync::mpsc::TryRecvError;
        let mut actions = Vec::new();
        let mut disconnected = false;
        loop {
            match rx.try_recv() {
                Ok(action) => actions.push(action),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if disconnected {
            // The reader thread ended (device removed or read error): stop
            // polling and report it once instead of silently ignoring input.
            let mut app = st.borrow_mut();
            // Reader state only: `config.keyboard.gamepad` stays as the user
            // set it, so the settings window stays in sync with config.json.
            app.gamepad_started = false;
            app.gamepad_active = false;
            app.emit("KIBO gamepad status=unavailable reason=\"disconnected\"");
            return glib::ControlFlow::Break;
        }
        if actions.is_empty() {
            return glib::ControlFlow::Continue;
        }
        let mut app = st.borrow_mut();
        if !app.config.keyboard.gamepad || !app.gamepad_active {
            return glib::ControlFlow::Continue;
        }
        for action in actions {
            apply(&mut app, action);
        }
        glib::ControlFlow::Continue
    });
}
