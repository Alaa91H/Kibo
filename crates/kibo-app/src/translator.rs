//! Translation bar shown in a separate non-focus window above the keyboard
//! (TL-01..TL-04).
//!
//! While the bar is open, clicked keys edit its buffer instead of being
//! injected; the wide read-only text box mirrors that buffer. Enter (or the
//! Translate button) sends the buffer to the configured online provider on a
//! worker thread; the cleaned result is typed into the focused app afterwards.
//! There is no local engine (product choice): sources are free online services
//! only (MyMemory, Google, Microsoft, DeepL, Yandex, Apertium, Lingva, five
//! Mozhi engines and a custom LibreTranslate server).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use gtk4::Button;
#[cfg(target_os = "linux")]
use gtk4::glib;
use gtk4::prelude::*;
#[cfg(target_os = "linux")]
use gtk4_layer_shell::LayerShell as _;
use kibo_core::config::TranslationConfig;
use kibo_core::translate::{PROVIDERS, language as find_language, provider_info, swap_direction};
use kibo_core::translate_ext::{now_secs, parse_retry_after};
#[cfg(target_os = "linux")]
use kibo_platform::inject::BackendKind;
use kibo_platform::inject::{ControlKey, InjectAction};
use kibo_platform::translate::{self, Outcome, Request};

use crate::app::{KeyKind, KeyboardApp, Page, escape};
use crate::rows;
#[cfg(target_os = "linux")]
use crate::x11;

/// Longest text kept in the panel buffer.
pub(crate) const MAX_INPUT_CHARS: usize = 1000;
/// The Undo button only acts for this long after a result was typed, so a
/// stale preview can never backspace unrelated later text.
const UNDO_WINDOW: Duration = Duration::from_secs(30);

/// Result of one background translation request.
pub(crate) struct TranslatorEvent {
    pub seq: u64,
    /// Panel text that was sent (kept for the preview and undo).
    pub input: String,
    /// Cache/rate-limit scope: provider id plus any configured server URL.
    pub scope: String,
    pub result: Result<Outcome, String>,
}

/// Result of one background provider availability probe.
pub(crate) struct ProviderProbeEvent {
    pub id: String,
    /// Provider + configured server URL scope at probe start.
    pub scope: String,
    pub result: Result<(), String>,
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

/// Update the translation bar text box and labels from the current state
/// (buffer, source and target language, consent card).
pub(crate) fn refresh(st: &mut KeyboardApp) {
    if st.translator_text.is_empty() {
        st.translate_entry.set_text("");
    } else {
        st.translate_entry.set_text(&st.translator_text);
        st.translate_entry.set_position(-1);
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
    // First-use consent card: shown while the user has not yet allowed
    // network translation (TL-17); hidden once consent is granted.
    st.translate_consent
        .set_visible(st.translator_open && !st.config.translation.network_consent);
}

/// Re-apply the localized texts of the translation bar (called after a
/// `keyboard.language` change; the bar is not rebuilt like the key rows).
pub(crate) fn refresh_strings(st: &mut KeyboardApp) {
    let s = st.strings;
    st.translate_source
        .set_tooltip_text(Some(s.translate_source_tooltip));
    st.translate_swap
        .set_tooltip_text(Some(s.translate_swap_tooltip));
    st.translate_target
        .set_tooltip_text(Some(s.translate_language_tooltip));
    st.translate_consent.set_label(s.translate_consent);
    st.translate_consent
        .set_tooltip_text(Some(s.translate_consent_hint));
    st.translate_run.set_label(s.translate_run);
    st.translate_undo
        .set_tooltip_text(Some(s.translate_undo_tooltip));
    st.translate_close.set_tooltip_text(Some(s.translate_close));
    st.translate_entry
        .set_placeholder_text(Some(s.translate_placeholder));
    st.translate_provider
        .set_tooltip_text(Some(s.translate_provider));
    st.translate_provider_title.set_label(s.translate_provider);
    st.translate_provider_check
        .set_label(s.translate_provider_check);
    refresh(st);
    refresh_provider_ui(st);
}

/// Position of the translation bar above the keyboard: centered on the
/// keyboard, its bottom edge 6 px above the keyboard top, clamped below the
/// monitor top.
fn bar_position(
    keyboard_x: i32,
    keyboard_y: i32,
    keyboard_w: i32,
    bar_w: i32,
    bar_h: i32,
    monitor_top: i32,
) -> (i32, i32) {
    let x = keyboard_x + (keyboard_w - bar_w).max(0) / 2;
    let y = (keyboard_y - bar_h - 6).max(monitor_top);
    (x, y)
}

/// Keep the translation bar just above the keyboard when the keyboard moves,
/// resizes or drags; on Wayland the layer-shell bottom margin follows the
/// keyboard height.
pub(crate) fn sync_bar(st: &mut KeyboardApp) {
    if !st.translator_open {
        return;
    }
    #[cfg(target_os = "linux")]
    match st.backend {
        BackendKind::WaylandVkbd => {
            let bottom = st.wayland_bottom + st.window.height().max(1) + 6;
            st.translate_window
                .set_margin(gtk4_layer_shell::Edge::Left, st.wayland_side);
            st.translate_window
                .set_margin(gtk4_layer_shell::Edge::Bottom, bottom);
        }
        BackendKind::X11Xtest => {
            let Some(xid) = st.translate_xid else {
                return;
            };
            let bar_w = st.translate_window.width().max(1);
            let bar_h = st.translate_window.height();
            if bar_h < 2 {
                return;
            }
            let top = crate::app::monitor_geometry()
                .map(|area| area.y())
                .unwrap_or(0);
            let (x, y) = bar_position(
                st.x11_pos.0,
                st.x11_pos.1,
                st.window.width().max(1),
                bar_w,
                bar_h,
                top,
            );
            if (x, y) == st.translate_pos {
                return;
            }
            match x11::place_x11(xid, x, y) {
                Ok(()) => {
                    st.translate_pos = (x, y);
                    st.emit(&format!(
                        "KIBO translate bar x={x} y={y} size={bar_w}x{bar_h}"
                    ));
                }
                Err(err) => eprintln!("kibo: translate bar move failed: {err:#}"),
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = &st.backend;
        let bar_w = st.translate_window.width().max(1);
        let bar_h = st.translate_window.height();
        if bar_h < 2 {
            return;
        }
        let top = crate::app::monitor_geometry()
            .map(|area| area.y())
            .unwrap_or(0);
        let (x, y) = bar_position(
            st.x11_pos.0,
            st.x11_pos.1,
            st.window.width().max(1),
            bar_w,
            bar_h,
            top,
        );
        if (x, y) == st.translate_pos && st.translate_placed {
            return;
        }
        crate::desktop::place_window(&st.translate_window, x, y, bar_w, bar_h, true);
        st.translate_pos = (x, y);
        st.translate_placed = true;
        st.emit(&format!(
            "KIBO translate bar x={x} y={y} size={bar_w}x{bar_h}"
        ));
    }
}

/// X11 map handler for the translation bar: make it a no-focus, above window
/// and place it above the keyboard.
#[cfg(target_os = "linux")]
pub(crate) fn on_bar_map(state: &Rc<RefCell<KeyboardApp>>) {
    let st = Rc::clone(state);
    glib::timeout_add_local_once(Duration::from_millis(120), move || {
        let (xid, hints_done) = {
            let s = st.borrow();
            (s.translate_xid, s.translate_placed)
        };
        let Some(xid) = xid else { return };
        if let Err(err) = x11::apply_x11_hints(xid, true, !hints_done) {
            eprintln!("kibo: translate bar X11 hints failed: {err:#}");
        } else {
            st.borrow_mut().translate_placed = true;
        }
        sync_bar(&mut st.borrow_mut());
        let st2 = Rc::clone(&st);
        glib::timeout_add_local_once(Duration::from_millis(300), move || {
            let xid = st2.borrow().translate_xid;
            if let Some(xid) = xid {
                if let Err(err) = x11::apply_x11_hints(xid, true, false) {
                    eprintln!("kibo: translate bar X11 hints failed: {err:#}");
                }
                sync_bar(&mut st2.borrow_mut());
            }
        });
    });
}

/// Grant network-translation consent from the first-use card and save it.
pub(crate) fn allow_network(state: &Rc<RefCell<KeyboardApp>>) {
    let mut st = state.borrow_mut();
    st.config.translation.network_consent = true;
    let saved = persist_config(&mut st);
    let allowed = st.strings.translate_consent_allowed;
    st.set_status(allowed);
    st.refresh_translate_consent();
    st.emit(&format!(
        "KIBO translate consent=granted saved={}",
        u8::from(saved)
    ));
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
    let bar = {
        let mut st = state.borrow_mut();
        st.translator_open = open;
        if open {
            st.language_pick_source = false;
            st.language_page = 0;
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
        st.translator_cancel.store(true, Ordering::SeqCst);
        st.translator_pending = false;
        if !open {
            st.translator_preview.clear();
            st.translator_preview_at = None;
        }
        refresh(&mut st);
        refresh_provider_ui(&mut st);
        st.set_status("");
        let event = if open {
            "KIBO translate panel=open"
        } else {
            "KIBO translate panel=closed"
        };
        st.emit(event);
        // Showing the bar must happen after this borrow is released: the
        // first show realizes the window and its realize handler updates
        // `translate_xid` in the same state cell.
        if open {
            Some(st.translate_window.clone())
        } else {
            st.translate_window.set_visible(false);
            None
        }
    };
    if let Some(bar) = bar {
        bar.set_visible(true);
        #[cfg(target_os = "linux")]
        bar.present();
        #[cfg(not(target_os = "linux"))]
        crate::desktop::show_no_focus(&bar, true);
        sync_bar(&mut state.borrow_mut());
    }
    rows::rebuild_rows(state);
}

/// Connect the toolbar and panel buttons to the panel actions.
pub(crate) fn wire(state: &Rc<RefCell<KeyboardApp>>) {
    type Action = fn(&Rc<RefCell<KeyboardApp>>);
    let (buttons, provider_button, popover, rows, check): (
        [(Button, Action); 8],
        Button,
        gtk4::Popover,
        Vec<Button>,
        Button,
    ) = {
        let s = state.borrow();
        (
            [
                (s.translate_button.clone(), toggle),
                (s.translate_run.clone(), request),
                (s.translate_close.clone(), close),
                (s.translate_target.clone(), open_choose_target),
                (s.translate_source.clone(), open_choose_source),
                (s.translate_swap.clone(), swap),
                (s.translate_undo.clone(), undo_last),
                (s.translate_consent.clone(), allow_network),
            ],
            s.translate_provider.clone(),
            s.translate_provider_popover.clone(),
            s.translate_provider_rows.clone(),
            s.translate_provider_check.clone(),
        )
    };
    for (button, action) in buttons {
        let st = Rc::clone(state);
        let popover = popover.clone();
        button.connect_clicked(move |_| {
            popover.popdown();
            action(&st);
        });
    }
    let toggle_popover = popover.clone();
    let toggle_state = Rc::clone(state);
    provider_button.connect_clicked(move |_| {
        let was_visible = toggle_popover.is_visible();
        if was_visible {
            toggle_popover.popdown();
        } else {
            toggle_popover.popup();
        }
        toggle_state.borrow().emit(&format!(
            "KIBO translate provider_popover={} was={was_visible}",
            if was_visible { "closed" } else { "open" }
        ));
    });
    for (button, info) in rows.into_iter().zip(PROVIDERS.iter()) {
        let id = info.id;
        let st = Rc::clone(state);
        let row_popover = popover.clone();
        button.connect_clicked(move |_| {
            row_popover.popdown();
            select_provider(&st, id);
        });
    }
    let st = Rc::clone(state);
    check.connect_clicked(move |_| check_current_provider(&st));

    // The provider popover cannot autohide (the bar window has no focus), so
    // a click on either window outside the popover (keyboard keys/toolbar or
    // the translation bar, including its read-only entry) dismisses it first
    // and is consumed instead of typing or triggering the covered control.
    // Row selection closes it directly.
    let keyboard_window = state.borrow().window.clone();
    let bar_window = state.borrow().translate_window.clone();
    install_popover_dismiss_gesture(&keyboard_window, state);
    install_popover_dismiss_gesture(&bar_window, state);
}

/// Close the provider popover on a click in `window` while it is visible and
/// consume that click so it cannot type into the buffer or press a bar control.
fn install_popover_dismiss_gesture(
    window: &gtk4::ApplicationWindow,
    state: &Rc<RefCell<KeyboardApp>>,
) {
    let click = gtk4::GestureClick::new();
    click.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let click_state = Rc::clone(state);
    click.connect_pressed(move |gesture, _, _, _| {
        let s = click_state.borrow();
        if s.translate_provider_popover.is_visible() {
            s.translate_provider_popover.popdown();
            s.emit("KIBO translate provider_popover=closed reason=outside");
            gesture.set_state(gtk4::EventSequenceState::Claimed);
        }
    });
    window.add_controller(click);
}

/// Cache and 429-backoff scope for a provider: its id plus the configured
/// server URL, so changing lingva_url/mozhi_url/libretranslate_url never
/// reuses results or rate limits from a different server.
fn provider_scope(id: &str, cfg: &TranslationConfig) -> String {
    match translate::configured_url(id, cfg) {
        Some(url) => format!("{id}@{}", url.trim().trim_end_matches('/')),
        None => id.to_string(),
    }
}

/// Short single-line error text for the picker status line. It removes the
/// transport boilerplate, lifts `(HTTP 429)` to the front, keeps the first
/// sentence and caps the result so the picker stays compact.
fn concise_error(err: &str) -> String {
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
fn provider_button_label(provider: Option<&str>) -> String {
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
    let checking = probe_pending_matches(
        st.provider_probe_pending.as_ref(),
        current.as_deref(),
        current_scope.as_deref(),
    );
    let any_pending = st.provider_probe_pending.is_some();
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
            button.add_css_class("kibo-provider-active");
        } else {
            button.remove_css_class("kibo-provider-active");
        }
        button.set_label(&label);
    }
    let rtl = st.lang.is_rtl() && st.config.keyboard.rtl_ui;
    let align = if rtl { 1.0 } else { 0.0 };
    let justify = if rtl {
        gtk4::Justification::Right
    } else {
        gtk4::Justification::Left
    };
    let halign = if rtl {
        gtk4::Align::End
    } else {
        gtk4::Align::Start
    };
    st.translate_provider_status.set_xalign(align);
    st.translate_provider_status.set_justify(justify);
    st.translate_provider_status.set_halign(halign);
    st.translate_provider_title.set_xalign(align);
    st.translate_provider_title.set_halign(halign);
    st.translate_provider_check.set_halign(halign);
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
    st.emit(&format!("KIBO translate provider={id} saved={saved}"));
}

/// Check the selected provider in the background with one fixed harmless
/// word (no user text). The result is cached for the session and reported in
/// the picker and the event log.
pub(crate) fn check_current_provider(state: &Rc<RefCell<KeyboardApp>>) {
    let (id, scope, cfg, tx) = {
        let mut st = state.borrow_mut();
        if !st.translator_open || st.provider_probe_pending.is_some() {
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
        st.provider_probe_pending = Some((id.clone(), scope.clone()));
        st.emit(&format!(
            "KIBO translate provider_check start provider={id}"
        ));
        refresh_provider_ui(&mut st);
        (
            id,
            scope,
            st.config.translation.clone(),
            st.provider_probe_tx.clone(),
        )
    };
    std::thread::spawn(move || {
        let result = translate::provider_from_translation_config(&id, &cfg, None)
            .and_then(|provider| provider.probe())
            .map_err(|err| err.to_string());
        let _ = tx.send(ProviderProbeEvent { id, scope, result });
        crate::ui_events::wake(drain_provider_events);
    });
}

/// True when an in-flight probe belongs to `id` at the current `scope`.
fn probe_pending_matches(
    pending: Option<&(String, String)>,
    id: Option<&str>,
    scope: Option<&str>,
) -> bool {
    match (pending, id, scope) {
        (Some((pending_id, pending_scope)), Some(id), Some(scope)) => {
            pending_id == id && pending_scope == scope
        }
        _ => false,
    }
}

/// Clear cached availability results and forget any probe in flight (called
/// when server URL settings change; a late result is then ignored).
pub(crate) fn reset_provider_checks(st: &mut KeyboardApp) {
    st.provider_status.fill(None);
    st.provider_probe_pending = None;
    if st.translator_open {
        refresh_provider_ui(st);
    }
}

/// Drain finished availability probes on the GTK main loop.
pub(crate) fn drain_provider_events() {
    crate::ui_events::with_app(|state| {
        let events: Vec<ProviderProbeEvent> = {
            let s = state.borrow();
            s.provider_probe_rx.try_iter().collect()
        };
        for event in events {
            let mut st = state.borrow_mut();
            let current_scope = provider_scope(&event.id, &st.config.translation);
            let expected = probe_pending_matches(
                st.provider_probe_pending.as_ref(),
                Some(event.id.as_str()),
                Some(event.scope.as_str()),
            ) && current_scope == event.scope;
            if !expected {
                // URL changed or checks were reset while the probe ran; drop
                // the stale result instead of showing it for the new server.
                st.emit(&format!(
                    "KIBO translate provider_check provider={} ignored=stale",
                    event.id
                ));
                continue;
            }
            st.provider_probe_pending = None;
            if let Some(index) = PROVIDERS.iter().position(|info| info.id == event.id)
                && let Some(slot) = st.provider_status.get_mut(index)
            {
                *slot = Some(event.result.clone());
            }
            let available = event.result.is_ok();
            st.emit(&format!(
                "KIBO translate provider_check provider={} available={}",
                event.id, available
            ));
            refresh_provider_ui(&mut st);
        }
    });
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
        st.language_page = 0;
        st.set_page(Page::Languages);
        st.emit(&format!(
            "KIBO translate languages=open mode={}",
            if source { "source" } else { "target" }
        ));
    }
    rows::rebuild_rows(state);
}

/// Show the previous page of the translation language picker.
pub(crate) fn prev_language_page(state: &Rc<RefCell<KeyboardApp>>) {
    let changed = {
        let mut st = state.borrow_mut();
        if st.translator_open && st.page == Page::Languages && st.language_page > 0 {
            st.language_page -= 1;
            true
        } else {
            false
        }
    };
    if changed {
        rows::rebuild_rows(state);
    }
}

/// Show the next page of the translation language picker.
pub(crate) fn next_language_page(state: &Rc<RefCell<KeyboardApp>>) {
    let changed = {
        let mut st = state.borrow_mut();
        let pages = crate::specs::language_page_count(&st);
        if st.translator_open && st.page == Page::Languages && st.language_page + 1 < pages {
            st.language_page += 1;
            true
        } else {
            false
        }
    };
    if changed {
        rows::rebuild_rows(state);
    }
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
        // Real cancellation: the worker checks this flag before each chunk and
        // before the provider starts; the stale reply is dropped by sequence.
        st.translator_cancel.store(true, Ordering::SeqCst);
        st.translator_pending = false;
        st.set_status("");
        st.emit("KIBO translate cancelled=edit");
    }
}

/// Undo the last inserted translation: erase the typed result and type the
/// original input back, restoring it in the panel buffer.
pub(crate) fn undo_last(state: &Rc<RefCell<KeyboardApp>>) {
    let mut st = state.borrow_mut();
    if !st.translator_open || st.translator_pending {
        return;
    }
    let expired = st.translator_preview.is_visible()
        && !st
            .translator_preview_at
            .is_some_and(|at| at.elapsed() <= UNDO_WINDOW);
    if expired {
        st.translator_preview.clear();
        st.translator_preview_at = None;
        st.emit("KIBO translate undo expired=1");
        let hint = st.strings.translate_undo_none;
        st.set_status(hint);
        return;
    }
    let Some((input, result)) = st.translator_preview.take_undo() else {
        let hint = st.strings.translate_undo_none;
        st.set_status(hint);
        return;
    };
    st.translator_preview_at = None;
    let backspaces = result.chars().count();
    let chars = input.chars().count();
    st.translator_text = input.clone();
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
            st.emit("KIBO translate provider_popover=closed reason=outside");
            return true;
        }
        st.shift_latched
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
        st.emit(&format!("KIBO translate rate_limited wait={wait}"));
        return;
    }
    let text = st.translator_text.clone();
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
        kibo_core::translate::detect(&text).map(|lang| lang.code.to_string())
    } else {
        Some(cfg.source.clone())
    };
    if let Some(source_code) = resolved_source
        && let Some(cached) = st
            .translator_cache
            .get(&scope, &source_code, &target, &text)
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
        st.emit("KIBO translate cache=hit");
        accept_outcome(&mut st, outcome, &text, &scope);
        return;
    }
    let consent = cfg.network_consent;
    // First-use consent: nothing is sent and no worker starts until the user
    // presses the consent button in the panel.
    if provider.requires_network() && !consent {
        let hint = st.strings.translate_consent_hint;
        st.set_status(hint);
        st.emit("KIBO translate consent=required");
        return;
    }
    let seq = st.translator_seq;
    let tx = st.translator_tx.clone();
    // A new request cancels the previous one (it cannot be pending here) and
    // remembers which window had focus so a moved focus is detected.
    st.translator_cancel.store(true, Ordering::SeqCst);
    let cancel_flag = Arc::new(AtomicBool::new(false));
    st.translator_cancel = Arc::clone(&cancel_flag);
    st.translator_target_window =
        kibo_platform::active_window::active_window().map(|window| window.app_id);
    st.translator_pending = true;
    let working = st.strings.translate_working;
    st.set_status(working);
    let chars = text.chars().count();
    st.emit(&format!(
        "KIBO translate start provider={provider_id} chars={chars}"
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
            s.translator_rx.try_iter().collect()
        };
        for event in events {
            finish(state, event);
        }
    });
}

/// Remember a finished translation, then type it through the normal injection
/// path. The buffer is cleared now so the panel is usable while the result is
/// typed on the injection worker thread; completion logs the event.
fn accept_outcome(st: &mut KeyboardApp, outcome: Outcome, input: &str, scope: &str) {
    let chars = outcome.text.chars().count();
    st.translator_cache.insert(
        scope,
        outcome.source.code,
        outcome.target.code,
        input,
        &outcome.text,
    );
    st.translator_preview.set(input, &outcome.text);
    st.translator_preview_at = Some(std::time::Instant::now());
    st.translator_text.clear();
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

fn finish(state: &Rc<RefCell<KeyboardApp>>, event: TranslatorEvent) {
    let mut st = state.borrow_mut();
    if event.seq != st.translator_seq || !st.translator_open {
        return;
    }
    st.translator_pending = false;
    match event.result {
        Ok(outcome) => {
            // Window identity: if the focused app changed while the request
            // ran, keep the result as a preview and do not type it.
            let before = st.translator_target_window.clone();
            let current = kibo_platform::active_window::active_window().map(|window| window.app_id);
            if let (Some(before), Some(current)) = (&before, &current)
                && before != current
            {
                // The result was NOT typed, so it is not undoable: keep it in
                // the panel buffer (visible, editable, ready to press Translate
                // again) instead of the undo preview.
                let chars = outcome.text.chars().count();
                st.translator_text = outcome.text;
                let hint = st.strings.translate_window_changed;
                st.set_status(hint);
                st.emit(&format!(
                    "KIBO translate window_changed=true inserted=false chars={chars}"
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
                st.emit("KIBO translate cancelled=worker");
            } else {
                if message.contains("429") {
                    // HTTP 429: back off before the next request to this
                    // provider and endpoint; other providers stay usable.
                    let wait = st
                        .translator_rates
                        .entry(event.scope.clone())
                        .or_default()
                        .on_rate_limited(parse_retry_after(&message), now_secs());
                    st.emit(&format!("KIBO translate rate_limited wait={wait}"));
                }
                report_error(&mut st, &message);
            }
        }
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
    fn bar_position_centers_above_the_keyboard_and_keeps_the_monitor_top() {
        assert_eq!(bar_position(158, 408, 784, 784, 100, 0), (158, 302));
        // Narrower bars stay centered over the keyboard.
        assert_eq!(bar_position(100, 500, 800, 400, 90, 0), (300, 404));
        // Never above the monitor top.
        assert_eq!(bar_position(0, 40, 800, 800, 120, 0), (0, 0));
    }

    #[test]
    fn concise_error_is_single_line_and_bounded() {
        assert_eq!(
            concise_error("  HTTP 429\n too   many requests "),
            "HTTP 429 too many requests"
        );
        assert_eq!(
            concise_error(
                "provider error (HTTP 429): Too many requests. Please slow down and try again."
            ),
            "HTTP 429: Too many requests."
        );
        assert_eq!(
            concise_error("provider error (HTTP 403): HTML error page: Just a moment..."),
            "HTTP 403: HTML error page: Just a moment..."
        );
        let long = "x".repeat(100);
        let short = concise_error(&long);
        assert_eq!(short.chars().count(), 64);
        assert!(short.ends_with('…'));
    }

    #[test]
    fn provider_button_label_uses_builtin_names_and_disabled_dash() {
        assert_eq!(provider_button_label(Some("mymemory")), "MyMemory ▾");
        assert_eq!(provider_button_label(Some("google")), "Google ▾");
        assert_eq!(
            provider_button_label(Some("libretranslate")),
            "LibreTranslate ▾"
        );
        assert_eq!(provider_button_label(Some("unknown")), "— ▾");
        assert_eq!(provider_button_label(None), "— ▾");
        for info in PROVIDERS {
            assert!(provider_info(info.id).is_some(), "{}", info.id);
        }
    }

    #[test]
    fn provider_scope_includes_configured_server_urls() {
        let default = TranslationConfig::default();
        let custom = TranslationConfig {
            lingva_url: Some("http://127.0.0.1:7000/".into()),
            mozhi_url: Some("http://127.0.0.1:8080/".into()),
            libretranslate_url: Some("http://127.0.0.1:5000".into()),
            ..TranslationConfig::default()
        };
        assert_eq!(provider_scope("google", &default), "google");
        assert_eq!(provider_scope("google", &custom), "google");
        assert_eq!(provider_scope("lingva", &default), "lingva");
        assert_eq!(
            provider_scope("lingva", &custom),
            "lingva@http://127.0.0.1:7000"
        );
        assert_eq!(
            provider_scope("mozhi", &custom),
            "mozhi@http://127.0.0.1:8080"
        );
        assert_eq!(
            provider_scope("yandex", &custom),
            "yandex@http://127.0.0.1:8080"
        );
        assert_eq!(
            provider_scope("libre", &custom),
            "libre@http://127.0.0.1:8080"
        );
        assert_eq!(
            provider_scope("libretranslate", &custom),
            "libretranslate@http://127.0.0.1:5000"
        );
    }

    #[test]
    fn pending_probe_matches_only_its_provider_and_scope() {
        let pending = ("mozhi".to_string(), "mozhi@http://a".to_string());
        assert!(probe_pending_matches(
            Some(&pending),
            Some("mozhi"),
            Some("mozhi@http://a")
        ));
        // Selecting another provider mid-probe is not "checking".
        assert!(!probe_pending_matches(
            Some(&pending),
            Some("google"),
            Some("google")
        ));
        // A URL change makes the in-flight probe stale.
        assert!(!probe_pending_matches(
            Some(&pending),
            Some("mozhi"),
            Some("mozhi@http://b")
        ));
        assert!(!probe_pending_matches(
            None,
            Some("mozhi"),
            Some("mozhi@http://a")
        ));
    }

    #[test]
    fn provider_cache_and_rate_limit_are_isolated_by_scope() {
        use kibo_core::translate_ext::{RateLimit, TranslationCache};
        let mut cache = TranslationCache::with_default_capacity();
        cache.insert("google", "en", "ar", "hello", "مرحبا");
        assert_eq!(cache.get("google", "en", "ar", "hello"), Some("مرحبا"));
        // Another provider never sees Google's cached translation.
        assert_eq!(cache.get("microsoft", "en", "ar", "hello"), None);
        // The same Mozhi provider on a different server URL is a new scope.
        cache.insert("mozhi@http://a", "en", "ar", "hello", "أهلا");
        assert_eq!(
            cache.get("mozhi@http://a", "en", "ar", "hello"),
            Some("أهلا")
        );
        assert_eq!(cache.get("mozhi@http://b", "en", "ar", "hello"), None);

        let mut rates: std::collections::HashMap<String, RateLimit> =
            std::collections::HashMap::new();
        let wait = rates
            .entry("deepl".to_string())
            .or_default()
            .on_rate_limited(None, 1_000);
        assert!(wait > 0);
        assert!(rates.get("deepl").is_some_and(|r| r.is_blocked(1_000)));
        // A 429 on DeepL leaves every other provider and URL usable.
        assert!(!rates.get("google").is_some_and(|r| r.is_blocked(1_000)));
        assert!(
            !rates
                .get("deepl@http://other")
                .is_some_and(|r| r.is_blocked(1_000))
        );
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
