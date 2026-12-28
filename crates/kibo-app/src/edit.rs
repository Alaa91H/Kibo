//! Text-editing panel (completion plan Phase 3): selection mode, terminal
//! mode and paste that converts forbidden digits before Ctrl+V.

use std::cell::RefCell;
use std::io::Write as _;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use kibo_platform::inject::{BackendKind, ControlKey, InjectAction, Modifier};

use crate::app::KeyboardApp;
use crate::rows::{self, InjectionTag};

/// Toggle selection mode (arrows become Shift+arrows). Logs the new state.
pub(crate) fn toggle_select(state: &Rc<RefCell<KeyboardApp>>) {
    let on = {
        let mut st = state.borrow_mut();
        st.edit_select_mode = !st.edit_select_mode;
        st.edit_select_mode
    };
    state
        .borrow()
        .emit(&format!("KIBO edit select={}", if on { 1 } else { 0 }));
    rows::request_rebuild(state);
}

/// Toggle terminal mode (copy and paste use Ctrl+Shift+C / Ctrl+Shift+V).
pub(crate) fn toggle_terminal(state: &Rc<RefCell<KeyboardApp>>) {
    let on = {
        let mut st = state.borrow_mut();
        st.edit_terminal_mode = !st.edit_terminal_mode;
        st.edit_terminal_mode
    };
    state
        .borrow()
        .emit(&format!("KIBO edit terminal={}", if on { 1 } else { 0 }));
    rows::request_rebuild(state);
}

/// Copy/paste modifiers for the current mode: Ctrl, or Ctrl+Shift in terminal
/// mode (Ctrl+Shift+C / Ctrl+Shift+V).
pub(crate) fn copy_modifiers(terminal: bool) -> Vec<Modifier> {
    if terminal {
        vec![Modifier::Ctrl, Modifier::Shift]
    } else {
        vec![Modifier::Ctrl]
    }
}

/// Paste the newest clipboard text. When it contains forbidden (Arabic-Indic)
/// digits, the clipboard is replaced with the Latin-digit text first, Ctrl+V is
/// sent, and the previous clipboard text is restored afterwards. Without
/// forbidden digits a plain Ctrl+V is sent.
pub(crate) fn paste(state: &Rc<RefCell<KeyboardApp>>) {
    let (stored, raw, terminal, backend) = {
        let st = state.borrow();
        (
            st.clip_store.newest_text(),
            st.clipboard_raw.clone(),
            st.edit_terminal_mode,
            st.backend,
        )
    };
    let Some(stored) = stored else {
        let mut st = state.borrow_mut();
        let msg = st.strings.edit_clipboard_empty;
        st.set_status(msg);
        st.emit("KIBO edit paste digits_converted=0 error=\"clipboard empty\"");
        return;
    };
    // The stored history item is already converted to Latin digits; the raw
    // clipboard text (kept in memory by the watcher) shows whether the system
    // clipboard still carries forbidden digits and is what gets restored.
    let original = match raw {
        Some(text) => text,
        None => stored.clone(),
    };
    let converted = kibo_core::digits::latin_digits(&original);
    let needs_convert = converted != original;
    let mods = copy_modifiers(terminal);
    if needs_convert {
        match set_clipboard_text(backend, &converted) {
            Ok(()) => {
                state.borrow_mut().clipboard_restore_pending = Some(converted.clone());
                let restore_state = Rc::clone(state);
                let restore_text = original.clone();
                let expected = converted.clone();
                glib::timeout_add_local_once(Duration::from_millis(900), move || {
                    let still_pending = {
                        let mut st = restore_state.borrow_mut();
                        if st.clipboard_restore_pending.as_deref() == Some(expected.as_str()) {
                            st.clipboard_restore_pending = None;
                            true
                        } else {
                            false
                        }
                    };
                    if still_pending {
                        let backend = restore_state.borrow().backend;
                        if let Err(err) = set_clipboard_text(backend, &restore_text) {
                            eprintln!("kibo: clipboard restore failed: {err}");
                        }
                    }
                });
            }
            Err(err) => {
                // Fallback that still obeys the fixed digits rule: type the
                // converted text directly when the clipboard cannot be set.
                let mut st = state.borrow_mut();
                let chars = converted.chars().count();
                st.break_word();
                crate::assist::refresh(&mut st);
                let label = kibo_core::keys::display_label(&converted);
                rows::queue_injection(
                    &mut st,
                    InjectionTag::Key {
                        label,
                        text: converted.clone(),
                    },
                    InjectAction::TypeText(converted.clone()),
                );
                st.emit(&format!(
                    "KIBO edit paste mods={} digits_converted=1 chars={chars} method=type error=\"{}\"",
                    rows::mods_string(&mods),
                    crate::app::escape(&err)
                ));
                return;
            }
        }
    }
    {
        let mut st = state.borrow_mut();
        let chars = converted.chars().count();
        st.break_word();
        crate::assist::refresh(&mut st);
        if needs_convert {
            let msg = st.strings.edit_digits_converted;
            st.set_status(msg);
        }
        st.emit(&format!(
            "KIBO edit paste mods={} digits_converted={} chars={chars}",
            rows::mods_string(&mods),
            if needs_convert { 1 } else { 0 }
        ));
        rows::queue_injection(
            &mut st,
            InjectionTag::Chord {
                mods: rows::mods_string(&mods),
                key: ControlKey::KeyV,
            },
            InjectAction::TapChord {
                mods: mods.clone(),
                key: ControlKey::KeyV,
            },
        );
    }
}

/// Paste a long clipboard-page entry: put the text on the system clipboard,
/// send one Ctrl+V chord and restore the previous clipboard text afterwards
/// when it is still ours. Falls back to typing the text when the clipboard
/// tool fails. The text is already Latin-digit converted by the page.
pub(crate) fn paste_long(state: &Rc<RefCell<KeyboardApp>>, text: &str) {
    let (terminal, backend, previous) = {
        let st = state.borrow();
        (st.edit_terminal_mode, st.backend, st.clipboard_raw.clone())
    };
    let mods = copy_modifiers(terminal);
    match set_clipboard_text(backend, text) {
        Ok(()) => {
            let expected = text.to_string();
            {
                let mut st = state.borrow_mut();
                st.clipboard_restore_pending = Some(expected.clone());
            }
            let restore_state = Rc::clone(state);
            glib::timeout_add_local_once(Duration::from_millis(1500), move || {
                let still_pending = {
                    let mut st = restore_state.borrow_mut();
                    if st.clipboard_restore_pending.as_deref() == Some(expected.as_str()) {
                        st.clipboard_restore_pending = None;
                        true
                    } else {
                        false
                    }
                };
                if still_pending && let Some(previous) = previous {
                    let backend = restore_state.borrow().backend;
                    if let Err(err) = set_clipboard_text(backend, &previous) {
                        eprintln!("kibo: clipboard restore failed: {err}");
                    }
                }
            });
            let mut st = state.borrow_mut();
            let chars = text.chars().count();
            st.break_word();
            crate::assist::refresh(&mut st);
            st.emit(&format!(
                "KIBO clipboard paste_long chars={chars} method=clipboard"
            ));
            rows::queue_injection(
                &mut st,
                InjectionTag::Chord {
                    mods: rows::mods_string(&mods),
                    key: ControlKey::KeyV,
                },
                InjectAction::TapChord {
                    mods: mods.clone(),
                    key: ControlKey::KeyV,
                },
            );
        }
        Err(err) => {
            // Fallback that still obeys the fixed digits rule: type the text.
            let mut st = state.borrow_mut();
            let chars = text.chars().count();
            st.break_word();
            crate::assist::refresh(&mut st);
            st.emit(&format!(
                "KIBO clipboard paste_long chars={chars} method=type error=\"{}\"",
                crate::app::escape(&err)
            ));
            let label = kibo_core::keys::display_label(text);
            rows::queue_injection(
                &mut st,
                InjectionTag::Key {
                    label,
                    text: text.to_string(),
                },
                InjectAction::TypeText(text.to_string()),
            );
        }
    }
}

/// Replace the system clipboard text with `text` through the session tools
/// (`wl-copy` on Wayland, `xclip` on X11). Runs on the GTK thread; both tools
/// fork into the background once they own the selection, so this returns
/// quickly.
pub(crate) fn set_clipboard_text(backend: BackendKind, text: &str) -> Result<(), String> {
    let (program, args): (&str, &[&str]) = match backend {
        BackendKind::WaylandVkbd => ("wl-copy", &[]),
        BackendKind::X11Xtest => ("xclip", &["-selection", "clipboard", "-i"]),
    };
    // stdout/stderr are not piped: wl-copy and xclip fork into the background
    // to own the selection, and reading a pipe to EOF would block until that
    // background process exits.
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("{program}: {err}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|err| format!("{program} stdin: {err}"))?;
    }
    let status = child.wait().map_err(|err| format!("{program}: {err}"))?;
    if !status.success() {
        return Err(format!("{program} exited with {status}"));
    }
    // Give the owner a moment to publish the selection before Ctrl+V runs.
    std::thread::sleep(Duration::from_millis(120));
    Ok(())
}
