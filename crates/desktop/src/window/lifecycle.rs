use super::*;

/// Show the keyboard window.
pub fn show_window(state: &Rc<RefCell<KeyboardApp>>) {
    #[cfg(target_os = "linux")]
    {
        let (window, x11, bar_open, strip_needed): (
            gtk::ApplicationWindow,
            Option<u32>,
            bool,
            bool,
        ) = {
            let mut s = state.borrow_mut();
            let strip_needed = !s.engine.suggestions().is_empty() && !s.suggest_window.is_visible();
            if s.backend == BackendKind::X11Xtest {
                s.x11_hidden = false;
                // Remember the window that has focus now so it can be restored if
                // the window manager gives the keyboard focus after de-iconify.
                if let Some(active) = x11::active_window()
                    && Some(active) != s.xid
                {
                    s.x11_restore_focus = Some(active);
                }
                let xid = s.xid;
                (s.window.clone(), xid, s.translator_open, strip_needed)
            } else {
                (s.window.clone(), None, s.translator_open, strip_needed)
            }
        };
        if let Some(xid) = x11 {
            if let Err(err) = x11::deiconify_window(xid) {
                eprintln!("vkbd: X11 show failed: {err:#}");
            }
            if bar_open {
                if let Ok(mut s) = state.try_borrow_mut() {
                    crate::suggest_window::remember_overlay_focus(&mut s);
                }
                let bar = state.borrow().translate_window.clone();
                bar.set_visible(true);
                crate::translator::sync_bar(&mut state.borrow_mut());
            }
            if strip_needed && let Ok(mut s) = state.try_borrow_mut() {
                crate::suggest_window::update_visibility(&mut s, true);
            }
        } else {
            window.present();
            {
                let st = state.borrow();
                if st.backend == BackendKind::WaylandVkbd
                    && st.config.keyboard.position_mode != POSITION_FREE
                    && !st.expanded
                {
                    drop(st);
                    let delayed = Rc::clone(state);
                    glib::timeout_add_local_once(Duration::from_millis(120), move || {
                        apply_position(&delayed, true);
                    });
                }
            }
            if bar_open {
                let bar = state.borrow().translate_window.clone();
                bar.set_visible(true);
                bar.present();
                crate::translator::sync_bar(&mut state.borrow_mut());
            }
            if strip_needed && let Ok(mut s) = state.try_borrow_mut() {
                crate::suggest_window::update_visibility(&mut s, true);
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let (window, bar_open, bar, above, strip, saved_pos, placed, outer_w, outer_h) = {
            let s = state.borrow();
            let (target_w, target_h) = crate::window::target_content_size(&s);
            let (outer_w, outer_h) =
                crate::window_metrics::window_outer_size(target_w.max(1), target_h.max(1));
            (
                s.window.clone(),
                s.translator_open,
                s.translate_window.clone(),
                s.config.keyboard.always_on_top,
                (!s.engine.suggestions().is_empty() && !s.suggest_window.is_visible())
                    .then(|| s.suggest_window.clone()),
                s.x11_pos,
                s.x11_placed,
                outer_w,
                outer_h,
            )
        };
        crate::desktop::show_no_focus(&window, above);
        // Returning from minimize/tray must put the keyboard back at the exact
        // place and size it had before hiding, including expanded mode and a
        // dragged free-mode position, not let Windows or GTK re-center or
        // shrink it. Hidden GTK windows can report 1x1 or old sizes, so use the
        // target outer size for the current expanded or compact state.
        if placed {
            crate::desktop::place_window(
                &window,
                saved_pos.0,
                saved_pos.1,
                outer_w,
                outer_h,
                above,
            );
            let mut s = state.borrow_mut();
            s.placement_serial = s.placement_serial.wrapping_add(1);
            crate::translator::sync_bar(&mut s);
            crate::suggest_window::sync_position(&mut s);
            crate::clip_edit_panel::sync_panel(&s);
        }
        let delayed = Rc::clone(state);
        let window_delayed = window.clone();
        glib::timeout_add_local_once(Duration::from_millis(80), move || {
            let (placed, pos, above, outer_w, outer_h) = {
                let s = delayed.borrow();
                let (target_w, target_h) = crate::window::target_content_size(&s);
                let (outer_w, outer_h) =
                    crate::window_metrics::window_outer_size(target_w.max(1), target_h.max(1));
                (
                    s.x11_placed,
                    s.x11_pos,
                    s.config.keyboard.always_on_top,
                    outer_w,
                    outer_h,
                )
            };
            if placed {
                crate::desktop::place_window(
                    &window_delayed,
                    pos.0,
                    pos.1,
                    outer_w,
                    outer_h,
                    above,
                );
                let mut s = delayed.borrow_mut();
                s.placement_serial = s.placement_serial.wrapping_add(1);
                crate::translator::sync_bar(&mut s);
                crate::suggest_window::sync_position(&mut s);
                crate::clip_edit_panel::sync_panel(&s);
            } else {
                apply_position(&delayed, false);
            }
        });
        if bar_open {
            crate::desktop::show_no_focus(&bar, true);
            crate::translator::sync_bar(&mut state.borrow_mut());
        }
        if let Some(strip) = strip {
            crate::desktop::show_no_focus(&strip, true);
            crate::suggest_window::schedule_refresh();
        }
    }
    let clipboard_open = state.borrow().page() == crate::app::Page::Clipboard && is_shown(state);
    crate::window::set_keyboard_scroll_capture(clipboard_open);
}

/// Hide the keyboard window (quit keeps running in the tray). Hiding also
/// stops the action being typed and drops queued injections.
pub fn hide_window(state: &Rc<RefCell<KeyboardApp>>) {
    crate::window::set_keyboard_scroll_capture(false);
    crate::window::clear_auto_show_click();
    {
        let mut s = state.borrow_mut();
        s.injector.cancel();
        // A pending autocorrect undo and tracked word end at hide; no modifier
        // may stay stuck after hide or close (ADR-0017).
        s.break_word();
        s.clear_modifiers();
        // Hiding cancels an unfinished emoji search and leaves favorite mode.
        s.transient.session_text_mut().clear_emoji_query();
        s.emoji_favorite_mode = false;
        s.reset_bubble();
        crate::suggest_window::update_visibility(&mut s, false);
        crate::translator::hide_bar_window(&mut s);
        crate::clip_edit_panel::hide(&mut s);
        #[cfg(target_os = "linux")]
        if s.backend == BackendKind::X11Xtest {
            // Iconify instead of un-mapping through GTK: the window manager maps
            // the same window again later and the no-focus WM_HINTS written on the
            // first map stay in place (GTK must not re-map the window).
            if let Some(xid) = s.xid
                && let Err(err) = x11::iconify_window(xid)
            {
                eprintln!("vkbd: X11 hide failed: {err:#}");
            }
            s.x11_hidden = true;
        } else {
            s.window.set_visible(false);
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = &s.backend;
            s.window.set_visible(false);
        }
    }
    crate::rows::request_rebuild(state);
}

/// True when the keyboard window is on screen.
pub fn is_shown(state: &Rc<RefCell<KeyboardApp>>) -> bool {
    let s = state.borrow();
    #[cfg(target_os = "linux")]
    if s.backend == BackendKind::X11Xtest {
        return !s.x11_hidden;
    }
    s.window.is_visible()
}

/// Quit the application and remove any tray icon.
pub fn quit(app: &Application) {
    platform::tray::shutdown();
    app.quit();
}

pub(crate) fn spawn_tray_poller(state: &Rc<RefCell<KeyboardApp>>, app: &Application) {
    // Without a registered tray icon no command can arrive: do not wake the
    // main loop for an empty channel.
    if !state.borrow().tray_active {
        return;
    }
    let st = Rc::clone(state);
    let app = app.clone();
    glib::timeout_add_local(Duration::from_millis(50), move || {
        let mut commands = Vec::new();
        {
            let s = st.borrow();
            while let Ok(command) = s.tray_rx.try_recv() {
                commands.push(command);
            }
        }
        for command in commands {
            match command {
                TrayCommand::Toggle => {
                    if is_shown(&st) {
                        hide_window(&st);
                    } else {
                        show_window(&st);
                    }
                }
                TrayCommand::Quit => {
                    st.borrow().injector.cancel();
                    quit(&app);
                }
            }
        }
        ControlFlow::Continue
    });
}

pub(crate) fn handle_test_command(state: &Rc<RefCell<KeyboardApp>>, app: &Application, line: &str) {
    match line {
        "" => {}
        "quit" => {
            state.borrow().injector.cancel();
            quit(app);
        }
        "hide" => hide_window(state),
        "show" => show_window(state),
        "settings" => crate::settings::open(state),
        "settings close" => crate::settings::close(state),
        "translate" => crate::translator::toggle(state),
        "translate close" => crate::translator::close(state),
        "provider check" => crate::translator::check_current_provider(state),
        "expand" => toggle_expanded(state),
        "clip edit" => {
            crate::rows::reload_clipboard(state);
            let text = state
                .borrow()
                .clip_store
                .items
                .first()
                .map(|item| item.text.clone());
            if let Some(text) = text {
                crate::rows::start_clip_edit(state, &text);
            } else {
                println!("VKBD clipboard edit_empty=1");
            }
        }
        "voice preview" => {
            let on = state.borrow_mut().transient.toggle_voice_fx_preview();
            println!("VKBD voice_fx preview={}", u8::from(on));
            let delayed = Rc::clone(state);
            glib::timeout_add_local_once(Duration::from_millis(250), move || {
                let st = delayed.borrow();
                let keys_visible = st.rows_scroll.is_visible();
                let fx = st
                    .root
                    .last_child()
                    .and_then(|widget| widget.downcast::<gtk::DrawingArea>().ok());
                let fx_visible = fx
                    .as_ref()
                    .is_some_and(|area| area.is_visible() && area.has_css_class("vk-voice-fx"));
                let toolbar_bottom = st
                    .toolbar
                    .compute_bounds(&st.window)
                    .map(|bounds| bounds.y() + bounds.height())
                    .unwrap_or(0.0);
                if let Some(bounds) = fx.and_then(|area| area.compute_bounds(&st.window)) {
                    println!(
                        "VKBD voice_fx keys_visible={keys_visible} fx_visible={fx_visible} x={:.0} y={:.0} w={:.0} h={:.0} toolbar_bottom={toolbar_bottom:.0} window={}x{}",
                        bounds.x(),
                        bounds.y(),
                        bounds.width(),
                        bounds.height(),
                        st.window.width(),
                        st.window.height()
                    );
                } else {
                    println!(
                        "VKBD voice_fx keys_visible={keys_visible} fx_visible={fx_visible} bounds=none toolbar_bottom={toolbar_bottom:.0} window={}x{}",
                        st.window.width(),
                        st.window.height()
                    );
                }
            });
        }
        "toggle" => {
            if is_shown(state) {
                hide_window(state);
            } else {
                show_window(state);
            }
        }
        other => {
            if let Some(rest) = other.strip_prefix("settings page ") {
                if !crate::settings_ui::show_page(state, rest) {
                    let message = crate::settings_ui::page_error(rest);
                    println!("VKBD settings page_error=\"{message}\"");
                }
            } else if let Some(rest) = other.strip_prefix("settings search ") {
                let _ = crate::settings_ui::set_search(state, rest);
            } else if let Some(rest) = other.strip_prefix("settings snippet add ") {
                let mut parts = rest.splitn(2, ' ');
                let trigger = parts.next().unwrap_or("");
                let text = parts.next().unwrap_or("");
                if let Err(err) = crate::settings::add_snippet(state, trigger, text) {
                    println!(
                        "VKBD settings snippet action=add applied=false error=\"{}\"",
                        escape(&err)
                    );
                }
            } else if let Some(rest) = other.strip_prefix("settings snippet remove ") {
                if let Err(err) = crate::settings::remove_snippet(state, rest.trim()) {
                    println!(
                        "VKBD settings snippet action=remove applied=false error=\"{}\"",
                        escape(&err)
                    );
                }
            } else if let Some(rest) = other.strip_prefix("settings app-rule ") {
                if !crate::settings::handle_app_rule_test_command(state, rest) {
                    println!("VKBD unknown_command=\"{}\"", escape(other));
                }
            } else if let Some(rest) = other.strip_prefix("emoji ") {
                handle_emoji_test_command(state, rest);
            } else if other == "style list" {
                crate::rows::toggle_style_menu(state, None);
            } else if let Some(rest) = other.strip_prefix("set ") {
                let mut parts = rest.splitn(2, ' ');
                let key = parts.next().unwrap_or("");
                let value = parts.next().unwrap_or("");
                let _ = crate::settings::apply_setting(state, key, value);
            } else if let Some(rest) = other.strip_prefix("provider ") {
                if let Some(info) = domain::translate::provider_info(rest.trim()) {
                    crate::translator::select_provider(state, info.id);
                } else {
                    println!(
                        "VKBD translate provider_error=\"unknown provider '{}'\"",
                        escape(rest.trim())
                    );
                }
            } else {
                println!("VKBD unknown_command=\"{}\"", escape(other));
            }
        }
    }
}

/// Test-io helpers (`--test-io`) for the emoji, GIF and sticker tabs: open
/// the tabs, run a search, or pick the first result to exercise the workers.
fn handle_emoji_test_command(state: &Rc<RefCell<KeyboardApp>>, rest: &str) {
    let _ = state.borrow_mut().set_page(crate::app::Page::Emoji);
    if rest == "gif" {
        crate::emoji_ui::handle_action(state, crate::emoji_ui::EmojiAction::GifTab);
    } else if rest == "stickers" {
        crate::emoji_ui::handle_action(state, crate::emoji_ui::EmojiAction::StickerTab);
    } else if rest == "gif pick 0" {
        let first = state
            .borrow()
            .gif_results
            .first()
            .map(|item| (item.url.clone(), item.title.clone()));
        match first {
            Some((url, title)) => crate::emoji_ui::handle_action(
                state,
                crate::emoji_ui::EmojiAction::GifPick { url, title },
            ),
            None => println!("VKBD emoji test_error=\"no gif results\""),
        }
    } else if rest == "sticker pick 0" {
        let first = state
            .borrow()
            .sticker_results
            .first()
            .map(|item| (item.url.clone(), item.title.clone()));
        match first {
            Some((url, title)) => crate::emoji_ui::handle_action(
                state,
                crate::emoji_ui::EmojiAction::StickerOnlinePick { url, title },
            ),
            None => println!("VKBD emoji test_error=\"no sticker results\""),
        }
    } else if let Some(query) = rest.strip_prefix("gif search ") {
        crate::emoji_ui::handle_action(
            state,
            crate::emoji_ui::EmojiAction::GifSuggestion(query.trim().to_string()),
        );
    } else if let Some(query) = rest.strip_prefix("sticker search ") {
        let query = query.trim().to_string();
        crate::emoji_ui::start_sticker_search(state, (!query.is_empty()).then_some(query));
        crate::rows::request_rebuild(state);
    } else {
        println!("VKBD unknown_command=\"emoji {}\"", escape(rest));
    }
}

pub(crate) fn spawn_stdin_poller(state: &Rc<RefCell<KeyboardApp>>, app: &Application) {
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut line = String::new();
        loop {
            line.clear();
            match std::io::stdin().read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if tx.send(line.clone()).is_err() {
                        break;
                    }
                }
            }
        }
    });
    let st = Rc::clone(state);
    let app = app.clone();
    glib::timeout_add_local(Duration::from_millis(30), move || {
        while let Ok(line) = rx.try_recv() {
            handle_test_command(&st, &app, line.trim());
        }
        ControlFlow::Continue
    });
}
