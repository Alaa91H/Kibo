use super::*;

/// Cache and 429-backoff scope for a provider: its id plus the configured
/// server URL, so changing lingva_url/mozhi_url/libretranslate_url never
/// reuses results or rate limits from a different server.
pub(crate) fn provider_scope(id: &str, cfg: &TranslationConfig) -> String {
    match translate::configured_url(id, cfg) {
        Some(url) => format!("{id}@{}", url.trim().trim_end_matches('/')),
        None => id.to_string(),
    }
}

/// Short single-line error text for the picker status line. It removes the
/// transport boilerplate, lifts `(HTTP 429)` to the front, keeps the first
/// sentence and caps the result so the picker stays compact.
pub(crate) fn concise_error(err: &str) -> String {
    let raw: String = err
        .chars()
        .map(|ch| if ch.is_whitespace() { ' ' } else { ch })
        .filter(|ch| !ch.is_control())
        .collect();
    let mut cleaned = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some(rest) = cleaned.strip_prefix("provider error ") {
        cleaned = rest.to_string();
    }
    if let Some(rest) = cleaned.strip_prefix("(HTTP ")
        && let Some((code, after)) = rest.split_once("): ")
    {
        cleaned = format!("HTTP {code}: {after}");
    } else if let Some(rest) = cleaned.strip_prefix("(HTTP ")
        && let Some((code, _)) = rest.split_once(')')
    {
        cleaned = format!("HTTP {code}");
    }
    if let Some((first, _)) = cleaned.split_once(". ")
        && !first.is_empty()
    {
        cleaned = format!("{first}.");
    }
    if cleaned.chars().count() <= 64 {
        cleaned
    } else {
        let mut out: String = cleaned.chars().take(63).collect();
        out.push('…');
        out
    }
}

/// Label of the provider button: current provider name plus a drop arrow, or
/// a dash when translation is disabled (`provider: null`).
pub(crate) fn provider_button_label(provider: Option<&str>) -> String {
    let name = provider
        .and_then(provider_info)
        .map(|info| info.name)
        .unwrap_or("—");
    format!("{name} ▾")
}

/// Refresh the provider button, picker rows (active highlight and cached
/// check marks), status line and check button from the current state.
pub(crate) fn refresh_provider_ui(st: &mut KeyboardApp) {
    let strings = st.strings;
    let current = st.config.translation.provider.clone();
    // "Checking" belongs only to the provider+URL that was actually started;
    // selecting another provider during a probe must not show it as checking.
    let current_scope = current
        .as_deref()
        .map(|id| provider_scope(id, &st.config.translation));
    let checking = current
        .as_deref()
        .zip(current_scope.as_deref())
        .is_some_and(|(id, scope)| {
            st.transient
                .provider_probe()
                .pending()
                .is_some_and(|token| token.matches_current(id, scope))
        });
    let any_pending = st.transient.provider_probe().pending().is_some();
    let current_info = current.as_deref().and_then(provider_info);
    let button_label = provider_button_label(current.as_deref());
    let row_labels: Vec<(bool, String)> = PROVIDERS
        .iter()
        .enumerate()
        .map(|(index, info)| {
            let active = current.as_deref() == Some(info.id);
            let marker = match st.provider_status.get(index).and_then(Option::as_ref) {
                Some(Ok(())) => "✓ ",
                Some(Err(_)) => "✕ ",
                None => "",
            };
            (active, format!("{marker}{}", info.name))
        })
        .collect();
    let status = if checking {
        strings.translate_provider_checking.to_string()
    } else if let Some(info) = current_info {
        let slot = PROVIDERS
            .iter()
            .position(|known| known.id == info.id)
            .and_then(|index| st.provider_status.get(index))
            .and_then(Option::as_ref);
        match slot {
            Some(Ok(())) => strings.translate_provider_available.to_string(),
            Some(Err(err)) => format!(
                "{}: {}",
                strings.translate_provider_unavailable,
                concise_error(err)
            ),
            None => String::new(),
        }
    } else {
        String::new()
    };
    let can_check = !any_pending && current_info.is_some();
    st.translate_provider.set_label(&button_label);
    for (button, (active, label)) in st.translate_provider_rows.iter().zip(row_labels) {
        if active {
            button.add_css_class("vk-provider-active");
        } else {
            button.remove_css_class("vk-provider-active");
        }
        button.set_label(&label);
    }
    let rtl = crate::app::interface_direction(st.lang, st.config.keyboard.rtl_ui)
        == gtk4::TextDirection::Rtl;
    let justify = if rtl {
        gtk4::Justification::Right
    } else {
        gtk4::Justification::Left
    };
    // Start and xalign 0.0 follow the direction GTK gives the popover, so
    // they already flip for RTL; forcing End/1.0 here would flip twice.
    st.translate_provider_status.set_xalign(0.0);
    st.translate_provider_status.set_justify(justify);
    st.translate_provider_status.set_halign(gtk4::Align::Start);
    st.translate_provider_title.set_xalign(0.0);
    st.translate_provider_title.set_halign(gtk4::Align::Start);
    st.translate_provider_check.set_halign(gtk4::Align::Start);
    st.translate_provider_status.set_label(&status);
    st.translate_provider_status.set_visible(!status.is_empty());
    st.translate_provider_check.set_sensitive(can_check);
}

/// Pick a provider from the panel picker, persist it and refresh the labels.
pub(crate) fn select_provider(state: &Rc<RefCell<KeyboardApp>>, id: &'static str) {
    let mut st = state.borrow_mut();
    if !st.translator_open || provider_info(id).is_none() {
        return;
    }
    cancel_on_edit(&mut st);
    st.config.translation.provider = Some(id.to_string());
    let saved = persist_config(&mut st);
    refresh(&mut st);
    refresh_provider_ui(&mut st);
    st.emit(&format!("VKBD translate provider={id} saved={saved}"));
}

/// Check the selected provider in the background with one fixed harmless
/// word (no user text). The result is cached for the session and reported in
/// the picker and the event log.
pub(crate) fn check_current_provider(state: &Rc<RefCell<KeyboardApp>>) {
    let (token, cfg, tx) = {
        let mut st = state.borrow_mut();
        if !st.translator_open {
            return;
        }
        if !st.engine.allows(engine::PrivacyAction::Network) {
            let hint = st.strings.private_mode_blocked;
            st.set_status(hint);
            st.emit("VKBD translate provider_check blocked=private");
            return;
        }
        let Some(info) = st
            .config
            .translation
            .provider
            .as_deref()
            .and_then(provider_info)
        else {
            return;
        };
        let id = info.id.to_string();
        let scope = provider_scope(&id, &st.config.translation);
        let Some(token) = st.transient.provider_probe_mut().start(&id, &scope) else {
            return;
        };
        st.emit(&format!(
            "VKBD translate provider_check start provider={id}"
        ));
        refresh_provider_ui(&mut st);
        (
            token,
            st.config.translation.clone(),
            st.transient.provider_probe_sender(),
        )
    };
    std::thread::spawn(move || {
        let id = token.id().to_string();
        let result = translate::provider_from_translation_config(&id, &cfg, None)
            .and_then(|provider| provider.probe())
            .map_err(|err| err.to_string());
        let _ = tx.send(ProviderProbeEvent { token, result });
        crate::ui_events::wake(drain_provider_events);
    });
}

/// Clear cached availability results and forget any probe in flight (called
/// when server URL settings change; a late result is then ignored).
pub(crate) fn reset_provider_checks(st: &mut KeyboardApp) {
    st.provider_status.fill(None);
    st.transient.provider_probe_mut().clear();
    if st.translator_open {
        refresh_provider_ui(st);
    }
}

/// Drain finished availability probes on the GTK main loop.
pub(crate) fn drain_provider_events() {
    crate::ui_events::with_app(|state| {
        let events: Vec<ProviderProbeEvent> = {
            let s = state.borrow();
            s.transient.drain_provider_probe_events()
        };
        for event in events {
            let mut st = state.borrow_mut();
            let id = event.token.id().to_string();
            let current_scope = provider_scope(&id, &st.config.translation);
            let expected = st
                .transient
                .provider_probe()
                .matches_result(&event.token, &current_scope);
            if !expected {
                // URL changed, checks were reset or private mode cleared the
                // probe; drop the stale result instead of showing it for the
                // new server or provider.
                st.emit(&format!(
                    "VKBD translate provider_check provider={id} ignored=stale"
                ));
                refresh_provider_ui(&mut st);
                continue;
            }
            st.transient.provider_probe_mut().clear();
            if let Some(index) = PROVIDERS.iter().position(|info| info.id == id)
                && let Some(slot) = st.provider_status.get_mut(index)
            {
                *slot = Some(event.result.clone());
            }
            let available = event.result.is_ok();
            st.emit(&format!(
                "VKBD translate provider_check provider={id} available={available}"
            ));
            refresh_provider_ui(&mut st);
        }
    });
}

/// Save the current config; a failed save keeps the value in memory only and
/// is reported as `saved=false` (no fake success).
pub(crate) fn persist_config(st: &mut KeyboardApp) -> bool {
    // Re-read config.json first so manual edits made while Kibo runs survive;
    // only the translation values changed in the panel are written back.
    let Some(path) = domain::config::config_path() else {
        eprintln!("vkbd: saving config failed: no config directory (HOME is not set)");
        return false;
    };
    let result = domain::config::Config::read_from(&path).and_then(|mut fresh| {
        fresh.translation = st.config.translation.clone();
        fresh.save_to(&path)?;
        st.config = fresh;
        crate::settings::apply_visual(st);
        Ok(())
    });
    match result {
        Ok(()) => true,
        Err(err) => {
            eprintln!("vkbd: saving config failed: {err:#}");
            false
        }
    }
}
