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
        let (window, bar_open, bar, above, strip) = {
            let s = state.borrow_mut();
            (
                s.window.clone(),
                s.translator_open,
                s.translate_window.clone(),
                s.config.keyboard.always_on_top,
                (!s.engine.suggestions().is_empty() && !s.suggest_window.is_visible())
                    .then(|| s.suggest_window.clone()),
            )
        };
        let (saved_pos, placed, mode, width, height) = {
            let s = state.borrow();
            let (target_w, target_h) = crate::window::target_content_size(&s);
            let width = if s.window.width() >= 4 {
                s.window.width()
            } else {
                target_w as i32
            };
            let height = if s.window.height() >= 4 {
                s.window.height()
            } else {
                target_h as i32
            };
            (
                s.x11_pos,
                s.x11_placed,
                s.config.keyboard.position_mode.clone(),
                width,
                height,
            )
        };
        crate::desktop::show_no_focus(&window, above);
        // Returning from minimize/tray must put the keyboard back at the
        // exact place it had before hiding (including a dragged free-mode
        // position), not let Windows or GTK re-center it. Hidden GTK windows
        // can report 1x1 sizes, so fall back to the target content size.
        if placed && mode == POSITION_FREE && width >= 4 && height >= 4 {
            crate::desktop::place_window(&window, saved_pos.0, saved_pos.1, width, height, above);
        }
        let delayed = Rc::clone(state);
        let window_delayed = window.clone();
        glib::timeout_add_local_once(Duration::from_millis(80), move || {
            let (placed, mode, width, height, pos, above, fallback) = {
                let s = delayed.borrow();
                let (target_w, target_h) = crate::window::target_content_size(&s);
                (
                    s.x11_placed,
                    s.config.keyboard.position_mode.clone(),
                    s.window.width(),
                    s.window.height(),
                    s.x11_pos,
                    s.config.keyboard.always_on_top,
                    (target_w as i32, target_h as i32),
                )
            };
            let width = if width >= 4 { width } else { fallback.0 };
            let height = if height >= 4 { height } else { fallback.1 };
            if placed && mode == POSITION_FREE {
                crate::desktop::place_window(&window_delayed, pos.0, pos.1, width, height, above);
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
