use super::*;

/// The Undo button only acts for this long after a result was typed, so a
/// stale preview can never backspace unrelated later text.
pub(crate) const UNDO_WINDOW: Duration = Duration::from_secs(30);

/// Result of one background translation request.
pub(crate) struct TranslatorEvent {
    pub seq: u64,
    /// Panel text that was sent (kept for the preview and undo).
    pub input: String,
    /// Cache/rate-limit scope: provider id plus any configured server URL.
    pub scope: String,
    pub result: Result<Outcome, String>,
}

/// Cancel any in-flight translation request and invalidate its sequence so a
/// late reply is ignored even if a new request starts.
pub(crate) fn cancel_in_flight(st: &mut KeyboardApp) {
    st.transient.cancel_translation();
}

/// Update the translation bar text box and labels from the current state
/// (buffer, source and target language, consent card).
pub(crate) fn refresh(st: &mut KeyboardApp) {
    let text = st.transient.session_text().translator_text().to_string();
    if text.is_empty() {
        st.translate_entry.set_text("");
    } else {
        st.translate_entry.set_text(&text);
        st.translate_entry.set_position(-1);
    }
    let target = st.config.translation.target.to_uppercase();
    st.translate_target.set_label(&format!("→ {target}"));
    let source = st.config.translation.source.clone();
    let source_label = if source.eq_ignore_ascii_case("auto") {
        // TL-09: show the locally detected language while typing so the user
        // can correct it with the source picker before translating.
        let auto = st.strings.language_auto;
        match domain::translate::detect(st.transient.session_text().translator_text()) {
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
pub(crate) fn bar_position(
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
                        "VKBD translate bar x={x} y={y} size={bar_w}x{bar_h}"
                    ));
                }
                Err(err) => eprintln!("vkbd: translate bar move failed: {err:#}"),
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
            "VKBD translate bar x={x} y={y} size={bar_w}x{bar_h}"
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
            eprintln!("vkbd: translate bar X11 hints failed: {err:#}");
        } else {
            st.borrow_mut().translate_placed = true;
        }
        sync_bar(&mut st.borrow_mut());
        let st2 = Rc::clone(&st);
        glib::timeout_add_local_once(Duration::from_millis(300), move || {
            let xid = st2.borrow().translate_xid;
            if let Some(xid) = xid {
                if let Err(err) = x11::apply_x11_hints(xid, true, false) {
                    eprintln!("vkbd: translate bar X11 hints failed: {err:#}");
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
        "VKBD translate consent=granted saved={}",
        u8::from(saved)
    ));
}

pub(crate) fn report_error(st: &mut KeyboardApp, message: &str) {
    let status = format!("{}: {message}", st.strings.translate_failed);
    st.set_status(&status);
    st.emit(&format!("VKBD translate error=\"{}\"", escape(message)));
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

pub(crate) fn set_open(state: &Rc<RefCell<KeyboardApp>>, open: bool) {
    let bar = {
        let mut st = state.borrow_mut();
        st.translator_open = open;
        if open {
            st.language_pick_source = false;
            st.language_page = 0;
            // Opening translation cancels an unfinished emoji search so keys
            // go to the translation panel again.
            st.transient.session_text_mut().clear_emoji_query();
        }
        // Panel typing and inserted results are not part of the tracked word.
        st.break_word();
        // Closing on the language page must not leave the picker behind.
        if !open && st.page() == Page::Languages {
            st.set_page(Page::Letters);
        }
        // Invalidate any in-flight request so a stale result is never inserted.
        cancel_in_flight(&mut st);
        if !open {
            st.transient.session_text_mut().clear_translator_preview();
        }
        refresh(&mut st);
        refresh_provider_ui(&mut st);
        st.set_status("");
        let event = if open {
            "VKBD translate panel=open"
        } else {
            "VKBD translate panel=closed"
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
            "VKBD translate provider_popover={} was={was_visible}",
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
pub(crate) fn install_popover_dismiss_gesture(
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
            s.emit("VKBD translate provider_popover=closed reason=outside");
            gesture.set_state(gtk4::EventSequenceState::Claimed);
        }
    });
    window.add_controller(click);
}
