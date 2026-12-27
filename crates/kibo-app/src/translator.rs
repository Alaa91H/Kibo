//! In-window translation panel (TL-01..TL-04).
//!
//! While the panel is open, clicked keys edit a panel buffer instead of being
//! injected. Enter (or the Translate button) sends the buffer to the configured
//! online provider on a worker thread; the cleaned result is typed into the
//! focused app afterwards. There is no local engine (product choice): sources
//! are free online services only (MyMemory, LibreTranslate custom server).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk4::Button;
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
use kibo_core::translate::{language as find_language, swap_direction};
use kibo_platform::inject::{ControlKey, InjectAction};
use kibo_platform::translate::{self, Outcome, Request};

use crate::app::{KeyKind, KeyboardApp, Page, escape};
use crate::rows;

/// Longest text kept in the panel buffer.
pub(crate) const MAX_INPUT_CHARS: usize = 1000;

/// Result of one background translation request.
pub(crate) struct TranslatorEvent {
    pub seq: u64,
    pub result: Result<Outcome, String>,
}

/// Append typed text to the panel buffer, capped at `MAX_INPUT_CHARS` chars.
/// Arabic digits become Latin digits (ADR-0015).
pub(crate) fn push_text(buffer: &mut String, text: &str) {
    let text = kibo_core::digits::latin_digits(text);
    let room = MAX_INPUT_CHARS.saturating_sub(buffer.chars().count());
    for ch in text.chars().take(room) {
        buffer.push(ch);
    }
}

/// Remove the last character (a full Unicode scalar) from the buffer.
pub(crate) fn pop_char(buffer: &mut String) {
    buffer.pop();
}

/// Update the panel labels from the current state (buffer, target language).
pub(crate) fn refresh(st: &mut KeyboardApp) {
    let empty = st.translator_text.is_empty();
    let label = if empty {
        st.strings.translate_placeholder.to_string()
    } else {
        st.translator_text.clone()
    };
    st.translate_text.set_label(&label);
    if empty {
        st.translate_text.add_css_class("kibo-translate-empty");
    } else {
        st.translate_text.remove_css_class("kibo-translate-empty");
    }
    let target = st.config.translation.target.to_uppercase();
    st.translate_target.set_label(&format!("→ {target}"));
    let source = st.config.translation.source.clone();
    let source_label = if source.eq_ignore_ascii_case("auto") {
        // TL-09: show the locally detected language while typing so the user
        // can correct it with the source picker before translating.
        let auto = st.strings.language_auto;
        match kibo_core::translate::detect(&st.translator_text) {
            Some(lang) => format!("{auto} ({})", lang.code.to_uppercase()),
            None => auto.to_string(),
        }
    } else {
        source.to_uppercase()
    };
    st.translate_source.set_label(&format!("{source_label} →"));
}

fn report_error(st: &mut KeyboardApp, message: &str) {
    let status = format!("{}: {message}", st.strings.translate_failed);
    st.set_status(&status);
    st.emit(&format!("KIBO translate error=\"{}\"", escape(message)));
}

/// Open or close the panel from the toolbar button.
pub(crate) fn toggle(state: &Rc<RefCell<KeyboardApp>>) {
    let open = !state.borrow().translator_open;
    set_open(state, open);
}

/// Close the panel (close button).
pub(crate) fn close(state: &Rc<RefCell<KeyboardApp>>) {
    if state.borrow().translator_open {
        set_open(state, false);
    }
}

fn set_open(state: &Rc<RefCell<KeyboardApp>>, open: bool) {
    {
        let mut st = state.borrow_mut();
        st.translator_open = open;
        if open {
            st.language_pick_source = false;
            // Opening translation cancels an unfinished emoji search so keys
            // go to the translation panel again.
            st.emoji_query_active = false;
            st.emoji_query.clear();
        }
        // Panel typing and inserted results are not part of the tracked word.
        st.break_word();
        // Closing on the language page must not leave the picker behind.
        if !open && st.page == Page::Languages {
            st.set_page(Page::Letters);
        }
        // Invalidate any in-flight request so a stale result is never inserted.
        st.translator_seq = st.translator_seq.wrapping_add(1);
        st.translator_pending = false;
        st.translate_box.set_visible(open);
        refresh(&mut st);
        st.set_status("");
        let event = if open {
            "KIBO translate panel=open"
        } else {
            "KIBO translate panel=closed"
        };
        st.emit(event);
    }
    // The panel changes the window height, so key positions change too.
    rows::rebuild_rows(state);
}

/// Connect the toolbar and panel buttons to the panel actions.
pub(crate) fn wire(state: &Rc<RefCell<KeyboardApp>>) {
    type Action = fn(&Rc<RefCell<KeyboardApp>>);
    let buttons: [(Button, Action); 6] = {
        let s = state.borrow();
        [
            (s.translate_button.clone(), toggle),
            (s.translate_run.clone(), request),
            (s.translate_close.clone(), close),
            (s.translate_target.clone(), open_choose_target),
            (s.translate_source.clone(), open_choose_source),
            (s.translate_swap.clone(), swap),
        ]
    };
    for (button, action) in buttons {
        let st = Rc::clone(state);
        button.connect_clicked(move |_| action(&st));
    }
}

/// Save the current config; a failed save keeps the value in memory only and
/// is reported as `saved=false` (no fake success).
fn persist_config(st: &mut KeyboardApp) -> bool {
    // Re-read config.json first so manual edits made while Kibo runs survive;
    // only the translation values changed in the panel are written back.
    let Some(path) = kibo_core::config::config_path() else {
        eprintln!("kibo: saving config failed: no config directory (HOME is not set)");
        return false;
    };
    let result = kibo_core::config::Config::read_from(&path).and_then(|mut fresh| {
        fresh.translation = st.config.translation.clone();
        fresh.save_to(&path)?;
        st.config = fresh;
        crate::settings::apply_visual(st);
        Ok(())
    });
    match result {
        Ok(()) => true,
        Err(err) => {
            eprintln!("kibo: saving config failed: {err:#}");
            false
        }
    }
}

/// Open the language page to pick the target language (TL-10).
pub(crate) fn open_choose_target(state: &Rc<RefCell<KeyboardApp>>) {
    open_language_page(state, false);
}

/// Open the language page to pick the source language or `Auto` (TL-09).
pub(crate) fn open_choose_source(state: &Rc<RefCell<KeyboardApp>>) {
    open_language_page(state, true);
}

fn open_language_page(state: &Rc<RefCell<KeyboardApp>>, source: bool) {
    {
        let mut st = state.borrow_mut();
        if !st.translator_open {
            return;
        }
        st.language_pick_source = source;
        st.set_page(Page::Languages);
        st.emit(&format!(
            "KIBO translate languages=open mode={}",
            if source { "source" } else { "target" }
        ));
    }
    rows::rebuild_rows(state);
}

/// Pick the target language, persist it and return to the key rows.
pub(crate) fn set_target(state: &Rc<RefCell<KeyboardApp>>, code: &'static str) {
    pick_language(state, false, find_language(code).map(|lang| lang.code));
}

/// Pick the source language, persist it and return to the key rows (TL-09).
pub(crate) fn set_source(state: &Rc<RefCell<KeyboardApp>>, code: &'static str) {
    pick_language(state, true, find_language(code).map(|lang| lang.code));
}

/// Choose `Auto` for the source language (local detection).
pub(crate) fn set_source_auto(state: &Rc<RefCell<KeyboardApp>>) {
    pick_language(state, true, Some("auto"));
}

fn pick_language(state: &Rc<RefCell<KeyboardApp>>, source: bool, code: Option<&'static str>) {
    let Some(resolved) = code else {
        return;
    };
    {
        let mut st = state.borrow_mut();
        if !st.translator_open || st.page != Page::Languages || st.language_pick_source != source {
            return;
        }
        // A new source or target makes an in-flight request stale.
        cancel_on_edit(&mut st);
        if source {
            st.config.translation.source = resolved.to_string();
        } else {
            st.config.translation.target = resolved.to_string();
        }
        let saved = persist_config(&mut st);
        st.set_page(Page::Letters);
        st.set_status("");
        refresh(&mut st);
        let field = if source { "source" } else { "target" };
        st.emit(&format!("KIBO translate {field}={resolved} saved={saved}"));
    }
    rows::rebuild_rows(state);
}

/// Swap source and target (⇄). The source comes from the config or from the
/// text typed in the panel; the buffer is cleared because its language may no
/// longer match the new source, and an in-flight request is cancelled (TL-10).
pub(crate) fn swap(state: &Rc<RefCell<KeyboardApp>>) {
    let mut st = state.borrow_mut();
    if !st.translator_open {
        return;
    }
    let plan = match swap_direction(
        &st.config.translation.source,
        &st.config.translation.target,
        &st.translator_text,
    ) {
        Ok(plan) => plan,
        Err(err) => {
            let hint = st.strings.translate_swap_unavailable;
            st.set_status(hint);
            st.emit(&format!(
                "KIBO translate swap_failed error=\"{}\"",
                err.reason()
            ));
            return;
        }
    };
    cancel_on_edit(&mut st);
    st.config.translation.source = plan.source;
    st.config.translation.target = plan.target;
    let saved = persist_config(&mut st);
    st.translator_text.clear();
    st.set_status("");
    refresh(&mut st);
    let (source, target) = (
        st.config.translation.source.clone(),
        st.config.translation.target.clone(),
    );
    st.emit(&format!(
        "KIBO translate swap source={source} target={target} saved={saved}"
    ));
}

/// Any edit cancels an in-flight request: its stale reply must not overwrite
/// the new text (TL-05: any edit cancels the running request).
fn cancel_on_edit(st: &mut KeyboardApp) {
    if st.translator_pending {
        st.translator_seq = st.translator_seq.wrapping_add(1);
        st.translator_pending = false;
        st.set_status("");
        st.emit("KIBO translate cancelled=edit");
    }
}

/// Route a key click to the panel while it is open; returns true when consumed.
/// Shift is never consumed here: the key rows toggle and reset the latch, and
/// a latched Shift is consumed by the next panel key just like normal typing.
pub(crate) fn handle_key(state: &Rc<RefCell<KeyboardApp>>, kind: &KeyKind) -> bool {
    let was_shift = {
        let st = state.borrow();
        if !st.translator_open {
            return false;
        }
        st.shift_latched
    };
    match kind {
        KeyKind::Language(_)
        | KeyKind::LanguageAuto
        | KeyKind::Shift
        | KeyKind::Modifier(_)
        | KeyKind::Chord { .. }
        | KeyKind::EditSelect
        | KeyKind::EditTerminal
        | KeyKind::EditPaste
        | KeyKind::ClipPause
        | KeyKind::ClipClear
        | KeyKind::ClipManage
        | KeyKind::ClipFilter
        | KeyKind::ClipPausedBanner
        | KeyKind::Emoji(_) => {
            return false;
        }
        KeyKind::Text(text) => {
            let mut st = state.borrow_mut();
            cancel_on_edit(&mut st);
            push_text(&mut st.translator_text, text);
            refresh(&mut st);
        }
        KeyKind::Control(ControlKey::Backspace) => {
            let mut st = state.borrow_mut();
            cancel_on_edit(&mut st);
            pop_char(&mut st.translator_text);
            refresh(&mut st);
        }
        KeyKind::Control(ControlKey::Enter) => request(state),
        KeyKind::Control(key) => {
            let st = state.borrow();
            let name = key.name();
            st.emit(&format!("KIBO translate key={name} ignored=true"));
        }
    }
    if was_shift {
        let mut st = state.borrow_mut();
        if st.shift_latched {
            st.shift_latched = false;
            drop(st);
            rows::request_rebuild(state);
        }
    }
    true
}

/// Start a translation request for the current buffer (Enter or Translate).
pub(crate) fn request(state: &Rc<RefCell<KeyboardApp>>) {
    let mut st = state.borrow_mut();
    if !st.translator_open || st.translator_pending {
        return;
    }
    if st.translator_text.trim().is_empty() {
        let hint = st.strings.translate_placeholder;
        st.set_status(hint);
        return;
    }
    let cfg = st.config.translation.clone();
    let Some(provider_id) = cfg.provider.clone() else {
        let message = st.strings.translate_no_provider;
        report_error(&mut st, message);
        return;
    };
    let provider =
        match translate::provider_from_config(&provider_id, cfg.libretranslate_url.as_deref()) {
            Ok(provider) => provider,
            Err(err) => {
                let message = err.to_string();
                report_error(&mut st, &message);
                return;
            }
        };
    let text = st.translator_text.clone();
    let source = if cfg.source.eq_ignore_ascii_case("auto") {
        None
    } else {
        Some(cfg.source.clone())
    };
    let target = cfg.target.clone();
    let consent = cfg.network_consent;
    let seq = st.translator_seq;
    let tx = st.translator_tx.clone();
    st.translator_pending = true;
    let working = st.strings.translate_working;
    st.set_status(working);
    let chars = text.chars().count();
    st.emit(&format!(
        "KIBO translate start provider={provider_id} chars={chars}"
    ));
    std::thread::spawn(move || {
        let result = translate::run(Request {
            text: &text,
            source: source.as_deref(),
            target: &target,
            provider: provider.as_ref(),
            consent,
        })
        .map_err(|err| err.to_string());
        let _ = tx.send(TranslatorEvent { seq, result });
    });
}

/// Poll finished background requests on the GTK main loop.
pub(crate) fn spawn_poller(state: &Rc<RefCell<KeyboardApp>>) {
    let st = Rc::clone(state);
    glib::timeout_add_local(Duration::from_millis(80), move || {
        let events: Vec<TranslatorEvent> = {
            let s = st.borrow();
            let mut events = Vec::new();
            while let Ok(event) = s.translator_rx.try_recv() {
                events.push(event);
            }
            events
        };
        for event in events {
            finish(&st, event);
        }
        ControlFlow::Continue
    });
}

fn finish(state: &Rc<RefCell<KeyboardApp>>, event: TranslatorEvent) {
    let mut st = state.borrow_mut();
    if event.seq != st.translator_seq || !st.translator_open {
        return;
    }
    st.translator_pending = false;
    match event.result {
        Ok(outcome) => {
            let chars = outcome.text.chars().count();
            // Clear the buffer now so the panel is usable while the result is
            // typed on the injection worker thread; completion logs the event.
            st.translator_text.clear();
            st.break_word();
            st.set_status("");
            rows::queue_injection(
                &mut st,
                rows::InjectionTag::Translation {
                    provider: outcome.provider.to_string(),
                    source: outcome.source.code.to_string(),
                    target: outcome.target.code.to_string(),
                    chars,
                },
                InjectAction::TypeText(outcome.text),
            );
        }
        Err(message) => report_error(&mut st, &message),
    }
    refresh(&mut st);
    crate::assist::refresh(&mut st);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_text_appends_and_caps_length() {
        let mut buffer = String::new();
        push_text(&mut buffer, "مرحبا");
        push_text(&mut buffer, " hello");
        assert_eq!(buffer, "مرحبا hello");

        let mut full = String::new();
        push_text(&mut full, &"x".repeat(MAX_INPUT_CHARS + 50));
        assert_eq!(full.chars().count(), MAX_INPUT_CHARS);
        push_text(&mut full, "more");
        assert_eq!(full.chars().count(), MAX_INPUT_CHARS);
    }

    #[test]
    fn push_text_converts_arabic_digits() {
        let mut buffer = String::new();
        push_text(&mut buffer, "رقم ١٢٣ و ۴۵");
        assert_eq!(buffer, "رقم 123 و 45");
        push_text(&mut buffer, "٦");
        assert_eq!(buffer, "رقم 123 و 456");
        assert!(!kibo_core::digits::has_forbidden_digit(&buffer));
    }

    #[test]
    fn pop_char_removes_one_unicode_scalar() {
        let mut buffer = String::from("مرحبا");
        pop_char(&mut buffer);
        assert_eq!(buffer, "مرحب");
        buffer.clear();
        pop_char(&mut buffer);
        assert!(buffer.is_empty());
    }
}
