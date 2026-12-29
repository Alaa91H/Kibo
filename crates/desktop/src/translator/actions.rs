use super::*;

/// Any edit cancels an in-flight request: its stale reply must not overwrite
/// the new text (TL-05: any edit cancels the running request).
pub(crate) fn cancel_on_edit(st: &mut KeyboardApp) {
    if st.transient.translator_pending() {
        // Real cancellation: the worker checks this flag before each chunk and
        // before the provider starts; the stale reply is dropped by sequence.
        cancel_in_flight(st);
        st.set_status("");
        st.emit("VKBD translate cancelled=edit");
    }
}

/// Undo the last inserted translation: erase the typed result and type the
/// original input back, restoring it in the panel buffer.
pub(crate) fn undo_last(state: &Rc<RefCell<KeyboardApp>>) {
    let mut st = state.borrow_mut();
    if !st.translator_open || st.transient.translator_pending() {
        return;
    }
    let expired = st
        .transient
        .session_text()
        .translator_undo_expired(UNDO_WINDOW);
    if expired {
        st.transient.session_text_mut().clear_translator_preview();
        st.emit("VKBD translate undo expired=1");
        let hint = st.strings.translate_undo_none;
        st.set_status(hint);
        return;
    }
    let Some((input, result)) = st.transient.session_text_mut().take_translator_undo() else {
        let hint = st.strings.translate_undo_none;
        st.set_status(hint);
        return;
    };
    let backspaces = result.chars().count();
    let chars = input.chars().count();
    st.transient
        .session_text_mut()
        .set_translator_input(input.clone());
    st.break_word();
    refresh(&mut st);
    let hint = st.strings.translate_undo_done;
    st.set_status(hint);
    rows::queue_injection(
        &mut st,
        rows::InjectionTag::Undo { chars },
        InjectAction::Replace {
            backspaces,
            text: input,
        },
    );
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
        if st.translate_provider_popover.is_visible() {
            st.translate_provider_popover.popdown();
            st.emit("VKBD translate provider_popover=closed reason=outside");
            return true;
        }
        st.engine.shift_latched()
    };
    match kind {
        KeyKind::Language(_)
        | KeyKind::LanguageAuto
        | KeyKind::LanguagePagePrev
        | KeyKind::LanguagePageNext
        | KeyKind::LanguagePageIndicator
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
        | KeyKind::ClipPagePrev
        | KeyKind::ClipPageNext
        | KeyKind::ClipPageIndicator
        | KeyKind::ClipPausedBanner
        | KeyKind::Emoji(_)
        | KeyKind::NewLine
        | KeyKind::SwitchLayout
        | KeyKind::Voice => {
            return false;
        }
        KeyKind::Text(text) => {
            let mut st = state.borrow_mut();
            cancel_on_edit(&mut st);
            st.transient.session_text_mut().append_translator_text(text);
            refresh(&mut st);
        }
        KeyKind::Control(ControlKey::Backspace) => {
            let mut st = state.borrow_mut();
            cancel_on_edit(&mut st);
            st.transient.session_text_mut().backspace_translator_text();
            refresh(&mut st);
        }
        KeyKind::Control(ControlKey::Enter) => request(state),
        KeyKind::Control(key) => {
            let st = state.borrow();
            let name = key.name();
            st.emit(&format!("VKBD translate key={name} ignored=true"));
        }
    }
    if was_shift {
        let mut st = state.borrow_mut();
        if st.engine.shift_latched() {
            st.engine.clear_shift_latch();
            drop(st);
            rows::request_rebuild(state);
        }
    }
    true
}

/// Start a translation request for the current buffer (Enter or Translate).
pub(crate) fn request(state: &Rc<RefCell<KeyboardApp>>) {
    let mut st = state.borrow_mut();
    if !st.translator_open || st.transient.translator_pending() {
        return;
    }
    if st
        .transient
        .session_text()
        .translator_text()
        .trim()
        .is_empty()
    {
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
    // The platform layer picks the right config URL slot for providers that
    // accept a custom server (Lingva, Mozhi engines, LibreTranslate).
    let provider = match translate::provider_from_translation_config(&provider_id, &cfg, None) {
        Ok(provider) => provider,
        Err(err) => {
            let message = err.to_string();
            report_error(&mut st, &message);
            return;
        }
    };
    let scope = provider_scope(&provider_id, &cfg);
    let now = now_secs();
    let blocked_wait = st
        .translator_rates
        .get(&scope)
        .filter(|rate| rate.is_blocked(now))
        .map(|rate| rate.remaining(now));
    if let Some(wait) = blocked_wait {
        let msg = format!("{} ({wait}s)", st.strings.translate_rate_limited);
        st.set_status(&msg);
        st.emit(&format!("VKBD translate rate_limited wait={wait}"));
        return;
    }
    if !st.engine.allows(engine::PrivacyAction::Network) {
        let hint = st.strings.private_mode_blocked;
        st.set_status(hint);
        st.emit("VKBD translate blocked=private");
        return;
    }
    let text = st.transient.session_text().translator_text().to_string();
    let source_auto = cfg.source.eq_ignore_ascii_case("auto");
    let source = if source_auto {
        None
    } else {
        Some(cfg.source.clone())
    };
    let target = cfg.target.clone();
    // Local translation cache (memory only): a hit is typed at once and no
    // network request is sent. With `auto`, the locally detected language is
    // part of the key, the same way `run` resolves it.
    let resolved_source = if source_auto {
        domain::translate::detect(&text).map(|lang| lang.code.to_string())
    } else {
        Some(cfg.source.clone())
    };
    if let Some(source_code) = resolved_source
        && let Some(cached) = st
            .transient
            .session_text_mut()
            .cached_translation(&scope, &source_code, &target, &text)
            .map(str::to_string)
        && let Some(source_lang) = find_language(&source_code)
        && let Some(target_lang) = find_language(&target)
    {
        let outcome = Outcome {
            text: cached,
            provider: provider.id(),
            source: source_lang,
            target: target_lang,
        };
        st.emit("VKBD translate cache=hit");
        accept_outcome(&mut st, outcome, &text, &scope);
        return;
    }
    let consent = cfg.network_consent;
    // First-use consent: nothing is sent and no worker starts until the user
    // presses the consent button in the panel.
    if provider.requires_network() && !consent {
        let hint = st.strings.translate_consent_hint;
        st.set_status(hint);
        st.emit("VKBD translate consent=required");
        return;
    }
    // A new request cancels the previous one (it cannot be pending here) and
    // remembers which window had focus so a moved focus is detected.
    let (seq, tx, cancel_flag) = st
        .transient
        .begin_translation(|| platform::active_window::active_window().map(|window| window.app_id));
    let working = st.strings.translate_working;
    st.set_status(working);
    let chars = text.chars().count();
    st.emit(&format!(
        "VKBD translate start provider={provider_id} chars={chars}"
    ));
    let input = text.clone();
    std::thread::spawn(move || {
        let cancelled = || cancel_flag.load(Ordering::SeqCst);
        let result = translate::run_cancellable(
            Request {
                text: &text,
                source: source.as_deref(),
                target: &target,
                provider: provider.as_ref(),
                consent,
            },
            &cancelled,
        )
        .map_err(|err| err.to_string());
        let _ = tx.send(TranslatorEvent {
            seq,
            input,
            scope,
            result,
        });
        crate::ui_events::wake(drain_events);
    });
}

/// Drain finished background requests on the GTK main loop. The worker wakes
/// the loop after sending, so no polling timer runs while idle.
pub(crate) fn drain_events() {
    crate::ui_events::with_app(|state| {
        let events: Vec<TranslatorEvent> = {
            let s = state.borrow();
            s.transient.drain_translator_events()
        };
        for event in events {
            finish(state, event);
        }
    });
}

/// Remember a finished translation, then type it through the normal injection
/// path. The buffer is cleared now so the panel is usable while the result is
/// typed on the injection worker thread; completion logs the event.
pub(crate) fn accept_outcome(st: &mut KeyboardApp, outcome: Outcome, input: &str, scope: &str) {
    let chars = outcome.text.chars().count();
    st.transient.session_text_mut().record_translator_cache(
        scope,
        outcome.source.code,
        outcome.target.code,
        input,
        &outcome.text,
    );
    st.transient
        .session_text_mut()
        .record_translator_preview(input, &outcome.text);
    st.transient.session_text_mut().clear_translator_input();
    st.break_word();
    st.set_status("");
    rows::queue_injection(
        st,
        rows::InjectionTag::Translation {
            provider: outcome.provider.to_string(),
            source: outcome.source.code.to_string(),
            target: outcome.target.code.to_string(),
            chars,
        },
        InjectAction::TypeText(outcome.text),
    );
}

/// True when a finished translation may be applied: it belongs to the
/// current sequence, the panel is open and private mode is off.
pub(crate) fn translation_event_current(
    event_seq: u64,
    current_seq: u64,
    open: bool,
    private_mode: bool,
) -> bool {
    event_seq == current_seq && open && !private_mode
}

pub(crate) fn finish(state: &Rc<RefCell<KeyboardApp>>, event: TranslatorEvent) {
    let mut st = state.borrow_mut();
    if !translation_event_current(
        event.seq,
        st.transient.translator_seq(),
        st.translator_open,
        st.engine.private_mode(),
    ) {
        return;
    }
    st.transient.finish_translation();
    match event.result {
        Ok(outcome) => {
            // Window identity: if the focused app changed while the request
            // ran, keep the result as a preview and do not type it.
            let current = platform::active_window::active_window().map(|window| window.app_id);
            if st.transient.translation_target_changed(current.as_deref()) {
                // The result was NOT typed, so it is not undoable: keep it in
                // the panel buffer (visible, editable, ready to press Translate
                // again) instead of the undo preview.
                let chars = outcome.text.chars().count();
                st.transient
                    .session_text_mut()
                    .set_translator_input(outcome.text);
                let hint = st.strings.translate_window_changed;
                st.set_status(hint);
                st.emit(&format!(
                    "VKBD translate window_changed=true inserted=false chars={chars}"
                ));
            } else {
                st.translator_rates
                    .entry(event.scope.clone())
                    .or_default()
                    .on_success();
                accept_outcome(&mut st, outcome, &event.input, &event.scope);
            }
        }
        Err(message) => {
            if message == "translation cancelled" {
                st.emit("VKBD translate cancelled=worker");
            } else {
                if message.contains("429") {
                    // HTTP 429: back off before the next request to this
                    // provider and endpoint; other providers stay usable.
                    let wait = st
                        .translator_rates
                        .entry(event.scope.clone())
                        .or_default()
                        .on_rate_limited(parse_retry_after(&message), now_secs());
                    st.emit(&format!("VKBD translate rate_limited wait={wait}"));
                }
                report_error(&mut st, &message);
            }
        }
    }
    refresh(&mut st);
    crate::assist::refresh(&mut st);
}
