//! Text-editing panel (completion plan Phase 3): selection mode, terminal
//! mode and paste that converts forbidden digits before Ctrl+V.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use platform::clipboard::{self, ClipboardBackend};
use platform::inject::{BackendKind, ControlKey, InjectAction, Modifier};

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
        .emit(&format!("VKBD edit select={}", if on { 1 } else { 0 }));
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
        .emit(&format!("VKBD edit terminal={}", if on { 1 } else { 0 }));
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
            st.transient.session_text().clipboard_raw(),
            st.edit_terminal_mode,
            st.backend,
        )
    };
    let Some(stored) = stored else {
        let mut st = state.borrow_mut();
        let msg = st.strings.edit_clipboard_empty;
        st.set_status(msg);
        st.emit("VKBD edit paste digits_converted=0 error=\"clipboard empty\"");
        return;
    };
    // The stored history item is already converted to Latin digits; the raw
    // clipboard text (kept in memory by the watcher) shows whether the system
    // clipboard still carries forbidden digits and is what gets restored.
    let original = match raw {
        Some(text) => text,
        None => stored.clone(),
    };
    let converted = domain::digits::latin_digits(&original);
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
                            eprintln!("vkbd: clipboard restore failed: {err}");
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
                let label = domain::keys::display_label(&converted);
                rows::queue_injection(
                    &mut st,
                    InjectionTag::Key {
                        label,
                        text: converted.clone(),
                    },
                    InjectAction::TypeText(converted.clone()),
                );
                st.emit(&format!(
                    "VKBD edit paste mods={} digits_converted=1 chars={chars} method=type error=\"{}\"",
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
            "VKBD edit paste mods={} digits_converted={} chars={chars}",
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

/// Send one paste chord after a file (sticker or GIF) was put on the system
/// clipboard; the clipboard content is left untouched.
pub(crate) fn paste_copied_file(state: &Rc<RefCell<KeyboardApp>>) {
    let terminal = state.borrow().edit_terminal_mode;
    let mods = copy_modifiers(terminal);
    let mut st = state.borrow_mut();
    st.break_word();
    crate::assist::refresh(&mut st);
    st.emit(&format!(
        "VKBD edit paste_file mods={}",
        rows::mods_string(&mods)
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

/// Paste a long clipboard-page entry: put the text on the system clipboard,
/// send one Ctrl+V chord and restore the previous clipboard text afterwards
/// when it is still ours. Falls back to typing the text when the clipboard
/// tool fails. The text is already Latin-digit converted by the page.
pub(crate) fn paste_long(state: &Rc<RefCell<KeyboardApp>>, text: &str) {
    let (terminal, backend, previous) = {
        let st = state.borrow();
        (
            st.edit_terminal_mode,
            st.backend,
            st.transient.session_text().clipboard_raw(),
        )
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
                        eprintln!("vkbd: clipboard restore failed: {err}");
                    }
                }
            });
            let mut st = state.borrow_mut();
            let chars = text.chars().count();
            st.break_word();
            crate::assist::refresh(&mut st);
            st.emit(&format!(
                "VKBD clipboard paste_long chars={chars} method=clipboard"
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
                "VKBD clipboard paste_long chars={chars} method=type error=\"{}\"",
                crate::app::escape(&err)
            ));
            let label = domain::keys::display_label(text);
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
    #[cfg(target_os = "linux")]
    let clipboard_backend = match backend {
        BackendKind::WaylandVkbd => ClipboardBackend::WlrDataControl,
        BackendKind::X11Xtest => ClipboardBackend::XFixes,
    };
    #[cfg(target_os = "windows")]
    let clipboard_backend = {
        let _ = backend;
        ClipboardBackend::WindowsClipboard
    };
    #[cfg(target_os = "macos")]
    let clipboard_backend = {
        let _ = backend;
        ClipboardBackend::MacosPasteboard
    };
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    let clipboard_backend = {
        let _ = backend;
        return Err("clipboard write is not supported on this platform".into());
    };
    clipboard::write_text(clipboard_backend, text)?;
    std::thread::sleep(Duration::from_millis(80));
    Ok(())
}
