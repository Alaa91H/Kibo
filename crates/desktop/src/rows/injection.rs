//! Submodule of the dynamic key rows.

use super::*;

pub(crate) enum InjectionTag {
    Key {
        label: String,
        text: String,
    },
    Control(ControlKey),
    Chord {
        mods: String,
        key: ControlKey,
    },
    Suggestion {
        completed: String,
        chars: usize,
    },
    Autocorrect {
        undo: bool,
    },
    Translation {
        provider: String,
        source: String,
        target: String,
        chars: usize,
    },
    /// Undo of the last inserted translation (original input typed back).
    Undo {
        chars: usize,
    },
}

/// Queue an injection action on the worker thread. The tracker and suggestion
/// bar are updated by the callers immediately so the UI stays responsive; the
/// completion is logged here from the GTK main loop when the worker reports it.
pub(crate) fn queue_injection(st: &mut KeyboardApp, tag: InjectionTag, action: InjectAction) {
    let id = st.injection_seq;
    st.injection_seq = st.injection_seq.wrapping_add(1);
    match st.injector.send(id, action) {
        Ok(()) => {
            st.injection_tags.insert(id, tag);
        }
        Err(err) => finish_injection(st, tag, Err(err)),
    }
}

/// Drain finished injections on the GTK main loop. The injection worker wakes
/// the loop after each completion, so no periodic timer is needed.
pub(crate) fn drain_injection_events() {
    crate::ui_events::with_app(|state| {
        let events: Vec<InjectDone> = {
            let s = state.borrow();
            s.injection_rx.try_iter().collect()
        };
        for event in events {
            let mut s = state.borrow_mut();
            if let Some(tag) = s.injection_tags.remove(&event.id) {
                finish_injection(&mut s, tag, event.result);
            }
        }
    });
}

/// True for the error of an action stopped by `hide` or `quit`: the log line
/// stays, but the status line must not show a failure for a user cancel.
pub(crate) fn is_cancel(err: &str) -> bool {
    err == "cancelled"
}

pub(crate) fn finish_injection(
    st: &mut KeyboardApp,
    tag: InjectionTag,
    result: Result<(), String>,
) {
    match tag {
        InjectionTag::Key { label, text } => match result {
            Ok(()) => {
                let chars = text.chars().count();
                st.emit(&format!("VKBD key injected=true chars={chars}"));
            }
            Err(err) => {
                let chars = text.chars().count();
                st.emit(&format!(
                    "VKBD key chars={chars} injected=false error=\"{}\"",
                    escape(&err)
                ));
                st.break_word();
                crate::assist::refresh(st);
                if !is_cancel(&err) {
                    let msg = format!("{} ({label}): {err}", st.strings.injection_failed);
                    st.set_status(&msg);
                }
            }
        },
        InjectionTag::Control(key) => match result {
            Ok(()) => st.emit(&format!("VKBD key control={} injected=true", key.name())),
            Err(err) => {
                st.emit(&format!(
                    "VKBD key control={} injected=false error=\"{}\"",
                    key.name(),
                    escape(&err)
                ));
                if !is_cancel(&err) {
                    let msg = format!("{} ({}): {err}", st.strings.injection_failed, key.name());
                    st.set_status(&msg);
                }
            }
        },
        InjectionTag::Chord { mods, key } => match result {
            Ok(()) => st.emit(&format!(
                "VKBD key chord mods={mods} key={} injected=true",
                key.name()
            )),
            Err(err) => {
                st.emit(&format!(
                    "VKBD key chord mods={mods} key={} injected=false error=\"{}\"",
                    key.name(),
                    escape(&err)
                ));
                if !is_cancel(&err) {
                    let msg = format!(
                        "{} ({} + {}): {err}",
                        st.strings.injection_failed,
                        mods,
                        key.name()
                    );
                    st.set_status(&msg);
                }
            }
        },
        InjectionTag::Suggestion { completed, chars } => match result {
            Ok(()) => {
                if st.learning_enabled() {
                    let count = domain::usage::record_accepted(&completed);
                    if count > 0 {
                        st.emit(&format!("VKBD usage recorded count={count}"));
                    }
                }
                st.emit(&format!("VKBD suggest accept chars={chars} inserted=true"));
            }
            Err(err) => {
                st.emit(&format!(
                    "VKBD suggest accept chars={chars} inserted=false error=\"{}\"",
                    escape(&err)
                ));
                st.break_word();
                crate::assist::refresh(st);
                if !is_cancel(&err) {
                    let msg = format!("{}: {err}", st.strings.injection_failed);
                    st.set_status(&msg);
                }
            }
        },
        InjectionTag::Autocorrect { undo } => match result {
            Ok(()) => st.emit(&format!("VKBD autocorrect undo={undo} inserted=true")),
            Err(err) => {
                st.emit(&format!(
                    "VKBD autocorrect undo={undo} inserted=false error=\"{}\"",
                    escape(&err)
                ));
                st.engine.clear_undo();
                st.break_word();
                crate::assist::refresh(st);
                if !is_cancel(&err) {
                    let msg = format!("{}: {err}", st.strings.injection_failed);
                    st.set_status(&msg);
                }
            }
        },
        InjectionTag::Undo { chars } => match result {
            Ok(()) => {
                st.set_status("");
                st.emit(&format!("VKBD translate undo chars={chars} inserted=true"));
            }
            Err(err) => {
                st.emit(&format!(
                    "VKBD translate undo inserted=false error=\"{}\"",
                    escape(&err)
                ));
                if !is_cancel(&err) {
                    let msg = format!("{}: {err}", st.strings.injection_failed);
                    st.set_status(&msg);
                }
            }
        },
        InjectionTag::Translation {
            provider,
            source,
            target,
            chars,
        } => match result {
            Ok(()) => {
                st.set_status("");
                st.emit(&format!(
                    "VKBD translate provider={provider} source={source} target={target} chars={chars} inserted=true"
                ));
            }
            Err(err) => {
                st.emit(&format!(
                    "VKBD translate provider={provider} source={source} target={target} chars={chars} inserted=false error=\"{}\"",
                    escape(&err)
                ));
                if !is_cancel(&err) {
                    let msg = format!("{}: {err}", st.strings.injection_failed);
                    st.set_status(&msg);
                }
            }
        },
    }
}

/// Digits rule (ADR-0015, keyboard part superseded by ADR-0027): internal
/// text and mixed strings convert to Latin digits through `clean_key_text`.
/// Pure digit keys may follow `keyboard.digit_style` through
/// `key_text_for_injection`.
pub(crate) fn clean_key_text(raw: &str) -> String {
    domain::digits::latin_digits(raw)
}

/// One decision for what a keyboard text key types: a pure digit key keeps
/// Arabic-Indic digits only while the Arabic digit style is active for the
/// current (custom or system) Arabic-script layout; every other text stays
/// Latin so labels and injected text always agree.
pub(crate) fn key_text_for_injection(st: &KeyboardApp, raw: &str) -> String {
    if st.digits_are_arabic() && domain::digits::is_digit_text(raw) {
        raw.to_string()
    } else {
        clean_key_text(raw)
    }
}

pub(crate) fn mods_string(mods: &[Modifier]) -> String {
    mods.iter().map(|m| m.name()).collect::<Vec<_>>().join("+")
}
