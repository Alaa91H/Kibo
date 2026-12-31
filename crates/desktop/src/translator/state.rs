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
    let (text, cursor) = {
        let session = st.transient.session_text();
        (
            session.translator_text().to_string(),
            session.translator_cursor(),
        )
    };
    let input_active = st.translator_open && st.translator_input_active;
    st.translate_input.update(&text, cursor, input_active);
    let target = st.config.translation.target.clone();
    st.translate_target
        .set_label(&crate::translator::language_pill_label(&target, None));
    let source = st.config.translation.source.clone();
    let source_label = if source.eq_ignore_ascii_case("auto") {
        // TL-09: show the locally detected language while typing so the user
        // can correct it with the source picker before translating.
        let auto = st.strings.language_auto;
        match domain::translate::detect(&text) {
            Some(lang) => format!("{auto} · {}", lang.name_native),
            None => auto.to_string(),
        }
    } else {
        crate::translator::language_pill_label(&source, None)
    };
    st.translate_source.set_label(&source_label);
    // Typing-target switch: amber when keys edit the translation buffer,
    // green when keys go to the focused main app window for corrections.
    let (focus_label, focus_tip) = if st.translator_input_active {
        (
            st.strings.translate_input_translation,
            st.strings.translate_input_tooltip,
        )
    } else {
        (
            st.strings.translate_input_app,
            st.strings.translate_input_tooltip,
        )
    };
    st.translate_focus.set_label(focus_label);
    st.translate_focus.set_tooltip_text(Some(focus_tip));
    if st.translator_input_active {
        st.translate_focus.add_css_class("vk-chip-active");
        st.translate_focus.remove_css_class("vk-input-app-active");
    } else {
        st.translate_focus.remove_css_class("vk-chip-active");
        st.translate_focus.add_css_class("vk-input-app-active");
    }
    // Translation works automatically without an approval prompt; the old
    // consent button is never shown.
    st.translate_consent.set_visible(false);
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
    st.translate_run.set_tooltip_text(Some(s.translate_run));
    st.translate_run
        .update_property(&[gtk4::accessible::Property::Label(s.translate_run)]);
    st.translate_undo
        .set_tooltip_text(Some(s.translate_undo_tooltip));
    st.translate_close.set_tooltip_text(Some(s.translate_close));
    st.translate_input.set_placeholder(s.translate_placeholder);
    st.translate_focus
        .set_tooltip_text(Some(s.translate_input_tooltip));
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

/// Hide the translation bar and invalidate its placement cache so the next
/// open places it above the keyboard again.
pub(crate) fn hide_bar_window(st: &mut KeyboardApp) {
    st.translate_window.set_visible(false);
    st.translate_pos = (i32::MIN, i32::MIN);
}

/// X11 map handler for the translation bar: make it a no-focus, above window
/// and place it above the keyboard.
#[cfg(target_os = "linux")]
pub(crate) fn on_bar_map(state: &Rc<RefCell<KeyboardApp>>) {
    let st = Rc::clone(state);
    glib::timeout_add_local_once(Duration::from_millis(120), move || {
        let xid = st.borrow().translate_xid;
        let Some(xid) = xid else { return };
        // The bar is a DOCK window, so never touch WM_HINTS after it is
        // mapped (that crashes Openbox 3.6.1); only re-apply the DOCK type,
        // EWMH state and WM_TAKE_FOCUS removal.
        if let Err(err) = x11::apply_overlay_x11_hints(xid, true, false) {
            eprintln!("vkbd: translate bar X11 hints failed: {err:#}");
        } else {
            st.borrow_mut().translate_placed = true;
        }
        sync_bar(&mut st.borrow_mut());
        if let Ok(mut s) = st.try_borrow_mut() {
            crate::suggest_window::restore_overlay_focus(&mut s, xid);
        }
        let st2 = Rc::clone(&st);
        glib::timeout_add_local_once(Duration::from_millis(300), move || {
            let xid = st2.borrow().translate_xid;
            if let Some(xid) = xid {
                if let Err(err) = x11::apply_overlay_x11_hints(xid, true, false) {
                    eprintln!("vkbd: translate bar X11 hints failed: {err:#}");
                }
                sync_bar(&mut st2.borrow_mut());
            }
        });
    });
}

/// Native pill label for one translation language code: the language's own
/// name (for example `العربية`, `Deutsch`), with the code as a fallback.
pub(crate) fn language_pill_label(code: &str, fallback: Option<&str>) -> String {
    match find_language(code) {
        Some(lang) => lang.name_native.to_string(),
        None => fallback.unwrap_or(code).to_string(),
    }
}

/// Grant network-translation consent from the first-use card and save it.
/// Kept for compatibility: translation is available automatically now.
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
            st.translator_input_active = true;
            st.translate_input.reset_blink();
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
            hide_bar_window(&mut st);
            None
        }
    };
    if let Some(bar) = bar {
        #[cfg(target_os = "linux")]
        {
            let x11 = state.borrow().backend == platform::inject::BackendKind::X11Xtest;
            if x11 {
                // X11: remember the focused app and map without `present()` so
                // the no-focus bar never takes keyboard focus from it.
                if let Ok(mut s) = state.try_borrow_mut() {
                    crate::suggest_window::remember_overlay_focus(&mut s);
                }
                bar.set_visible(true);
            } else {
                bar.set_visible(true);
                bar.present();
            }
        }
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
        [(Button, Action); 9],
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
                (s.translate_focus.clone(), toggle_input_target),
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

    // Clicking inside the translation text box places the caret there and
    // switches typing back to the translation input.
    let input_area = state.borrow().translate_input.area.clone();
    let input_helper = state.borrow().translate_input.clone();
    let click = gtk4::GestureClick::new();
    let click_state = Rc::clone(state);
    click.connect_pressed(move |gesture, _, x, _| {
        if click_state.borrow().translate_provider_popover.is_visible() {
            return;
        }
        let char_index = input_helper.index_at(x);
        let mut st = click_state.borrow_mut();
        if !st.translator_open {
            return;
        }
        st.translator_input_active = true;
        st.transient
            .session_text_mut()
            .set_translator_cursor(char_index);
        refresh(&mut st);
        st.emit(&format!(
            "VKBD translate cursor={char_index} target=translation"
        ));
        gesture.set_state(gtk4::EventSequenceState::Claimed);
    });
    input_area.add_controller(click);

    // Caret blink timer: cheap, always running at ~2 Hz, only redraws while
    // the translation input is the active typing target.
    let timer_state = Rc::clone(state);
    gtk4::glib::timeout_add_local(Duration::from_millis(530), move || {
        caret_tick(&timer_state);
        gtk4::glib::ControlFlow::Continue
    });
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
