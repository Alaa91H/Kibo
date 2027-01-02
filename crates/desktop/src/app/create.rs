use super::*;

impl KeyboardApp {
    /// Build the window, connect the injection backend and present the keyboard
    /// unless `start_hidden` is set and a tray icon is available.
    pub fn create(
        application: &Application,
        test_io: bool,
        start_hidden: bool,
    ) -> Result<Rc<RefCell<Self>>> {
        let caps = Capabilities::detect();
        let choice = caps.backend();
        let kind = choice
            .kind
            .ok_or_else(|| anyhow!("key injection is {}: {}", choice.status, choice.detail))?;
        #[cfg(target_os = "linux")]
        if kind == BackendKind::WaylandVkbd && !caps.wayland.as_ref().is_some_and(|w| w.layer_shell)
        {
            bail!(
                "Wayland session offers virtual-keyboard-v1 but no wlr-layer-shell-v1; \
                 Kibo needs layer-shell for its no-focus overlay"
            );
        }

        // Connect the backend first: on a headless compositor the virtual
        // keyboard creates the seat keyboard that the layout is read from.
        let (injector, injection_rx) = InjectHandle::spawn_with_notify(kind, || {
            crate::ui_events::wake(crate::rows::drain_injection_events);
        })
        .with_context(|| format!("cannot start {} key injection", kind.label()))?;

        let (config, config_warnings) = Config::load_report();
        let lang = Lang::resolve(&config.keyboard.language);
        let strings = strings(lang);
        let (layout, layout_name, active_input_language) = resolve_initial_layout(&config)?;

        // Register the bundled emoji font with Pango now that GTK is up, so
        // flags and newest emoji draw from Noto Color Emoji on Windows too.
        crate::emoji_font::register();
        let shell = ui::build_shell(application, &strings, &config.keyboard);
        let input_source = InputSource::detect();
        let (tray_tx, tray_rx) = mpsc::channel();
        let tray_labels = TrayLabels {
            description: strings.tray_description,
            toggle: strings.tray_toggle,
            quit: strings.tray_quit,
        };
        let tray_active = spawn_tray(tray_tx, layout.id().short_label(), tray_labels);
        // Windows starts hidden in the tray; without a tray icon a hidden
        // window would have no way to come back.
        let start_hidden = cfg!(target_os = "windows") && start_hidden && tray_active;
        let clipboard_backend = clipboard::choose(kind, caps.wayland.as_ref(), caps.x11.as_ref());
        let clipboard_label = clipboard_backend
            .map(ClipboardBackend::label)
            .unwrap_or("unavailable");
        let (clipboard_tx, clipboard_rx) = mpsc::channel();
        if let Some(backend) = clipboard_backend {
            clipboard::spawn_with_notify(backend, clipboard_tx, || {
                crate::ui_events::wake(crate::clipboard::drain_events);
            });
        }

        // On X11, remember which window had focus so it can be re-activated
        // after the keyboard maps with its no-focus hints (openbox focusNew
        // gives the new window focus once before the hints are applied).
        #[cfg(target_os = "linux")]
        let previous_active = if kind == BackendKind::X11Xtest {
            x11::active_window()
        } else {
            None
        };
        #[cfg(not(target_os = "linux"))]
        let previous_active = None;
        let margins = (config.keyboard.side_margin, config.keyboard.bottom_margin);
        #[cfg(not(target_os = "linux"))]
        {
            let above = config.keyboard.always_on_top;
            crate::desktop::prepare_keyboard_window(&shell.window, above);
            crate::desktop::prepare_translate_window(&shell.translate_window);
            crate::desktop::prepare_translate_window(&shell.suggest_window);
            crate::desktop::prepare_translate_window(&shell.clip_edit_panel.window);
        }
        #[cfg(target_os = "linux")]
        if kind == BackendKind::WaylandVkbd {
            let window = &shell.window;
            window.init_layer_shell();
            window.set_namespace(Some("kibo"));
            window.set_layer(Layer::Top);
            window.set_keyboard_mode(KeyboardMode::None);
            window.set_anchor(Edge::Left, true);
            window.set_anchor(Edge::Right, false);
            window.set_anchor(Edge::Bottom, true);
            window.set_anchor(Edge::Top, false);
            window.set_exclusive_zone(0);
            window.set_margin(Edge::Left, margins.0);
            window.set_margin(Edge::Bottom, margins.1);
            let bar = &shell.translate_window;
            bar.init_layer_shell();
            bar.set_namespace(Some("vk-translate"));
            bar.set_layer(Layer::Top);
            bar.set_keyboard_mode(KeyboardMode::None);
            bar.set_anchor(Edge::Left, true);
            bar.set_anchor(Edge::Right, false);
            bar.set_anchor(Edge::Bottom, true);
            bar.set_anchor(Edge::Top, false);
            bar.set_exclusive_zone(0);
            bar.set_margin(Edge::Left, margins.0);
            bar.set_margin(Edge::Bottom, margins.1);
            let strip = &shell.suggest_window;
            strip.init_layer_shell();
            strip.set_namespace(Some("vk-suggest"));
            strip.set_layer(Layer::Top);
            strip.set_keyboard_mode(KeyboardMode::None);
            strip.set_anchor(Edge::Left, true);
            strip.set_anchor(Edge::Right, false);
            strip.set_anchor(Edge::Bottom, true);
            strip.set_anchor(Edge::Top, false);
            strip.set_exclusive_zone(0);
            strip.set_margin(Edge::Left, margins.0);
            strip.set_margin(Edge::Bottom, margins.1);
        }

        let input_languages_applied = config.keyboard.input_languages.clone();
        let (gif_tx, gif_rx) = mpsc::channel();
        let state = Rc::new(RefCell::new(KeyboardApp {
            window: shell.window,
            overlay: shell.overlay,
            root: shell.root,
            rows_scroll: shell.rows_scroll,
            rows_box: shell.rows_box,
            mode_button: shell.mode_button,
            expand_button: shell.expand_button,
            style_button: shell.style_button,
            expanded: false,
            pre_expand_pos: None,
            pre_expand_wayland: None,
            placement_serial: 0,
            size_fit_serial: 0,
            emoji_button: shell.emoji_button,
            clip_button: shell.clip_button,
            private_button: shell.private_button,
            quick_button: shell.quick_button,
            quick_label: shell.quick_label,
            quick_clear_button: shell.quick_clear_button,
            fn_button: shell.fn_button,
            edit_button: shell.edit_button,
            phone_button: shell.phone_button,
            translate_button: shell.translate_button,
            voice_button: shell.voice_button,
            clip_edit_panel: shell.clip_edit_panel,
            bubble_box: shell.bubble_box,
            bubble_popover: None,
            bubble_buttons: Vec::new(),
            bubble_anchor: None,
            translate_window: shell.translate_window,
            translate_root: shell.translate_root,
            translate_target: shell.translate_target,
            translate_source: shell.translate_source,
            translate_swap: shell.translate_swap,
            translate_consent: shell.translate_consent,
            translate_input: shell.translate_input,
            translate_focus: shell.translate_focus,
            translate_run: shell.translate_run,
            translate_undo: shell.translate_undo,
            translate_close: shell.translate_close,
            translate_provider: shell.translate_provider,
            translate_provider_popover: shell.translate_provider_popover,
            translate_provider_title: shell.translate_provider_title,
            translate_provider_rows: shell.translate_provider_rows,
            translate_provider_status: shell.translate_provider_status,
            translate_provider_check: shell.translate_provider_check,
            suggest_buttons: shell.suggest_buttons,
            lang_button: shell.lang_button,
            settings_button: shell.settings_button,
            hide_button: shell.hide_button,
            status_label: shell.status_label,
            toolbar: shell.toolbar,
            suggest_bar: shell.suggest_bar,
            suggest_window: shell.suggest_window,
            suggest_xid: None,
            suggest_pos: (40, 40),
            suggest_placed: false,
            settings_window: None,
            settings_marker: None,
            settings_preview_css: None,
            settings_search: None,
            settings_stack: None,
            clipboard_window: None,
            style_provider: shell.style_provider,
            key_widgets: Vec::new(),
            backend: kind,
            config,
            strings,
            lang,
            layout,
            layout_name,
            active_input_language,
            input_languages_applied,
            layout_editor_window: None,
            engine: engine::Session::new(),
            started: std::time::Instant::now(),
            edit_select_mode: false,
            edit_terminal_mode: false,
            symbol_page: 0,
            bubble_visible: false,
            bubble_key: String::new(),
            bubble_options: Vec::new(),
            clip_clear_armed: false,
            quick_chip: QuickChip::new(),
            clip_filter: domain::clipboard_detect::ClipFilter::All,
            clip_page: 0,
            emoji_view: crate::emoji_ui::EmojiView::Category("smileys".into()),
            emoji_page: 0,
            emoji_skin_tone: 0,
            emoji_favorite_mode: false,
            gif_query: String::new(),
            gif_results: Vec::new(),
            gif_previews: HashMap::new(),
            gif_status: None,
            gif_pending: false,
            gif_seq: 0,
            gif_preview_cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            gif_tx,
            gif_rx,
            sticker_query: String::new(),
            sticker_results: Vec::new(),
            sticker_previews: HashMap::new(),
            sticker_status: None,
            sticker_pending: false,
            sticker_loaded: false,
            sticker_pick_pending: false,
            sticker_seq: 0,
            sticker_preview_cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            stickers: crate::stickers::load(),
            custom_layout: None,
            layout_watcher: None,
            active_app: None,
            config_stamp: None,
            rule_layout: None,
            rule_suggestions: None,
            rule_autocorrect: None,
            rule_learning: None,
            rule_clipboard: None,
            injector,
            injection_rx,
            injection_seq: 0,
            injection_tags: HashMap::new(),
            input_source,
            xid: None,
            x11_pos: (40, 40),
            x11_placed: false,
            translate_xid: None,
            translate_pos: (40, 40),
            translate_placed: false,
            x11_hidden: false,
            x11_restore_focus: previous_active,
            #[cfg(target_os = "linux")]
            overlay_restore_focus: None,
            wayland_side: margins.0,
            wayland_bottom: margins.1,
            tray_active,
            clip_store: domain::clipboard_store::clipboard_path()
                .map(|path| domain::clipboard_store::ClipboardStore::load(&path))
                .unwrap_or_default(),
            clipboard_restore_pending: None,
            clipboard_status: None,
            clipboard_rx,
            translator_open: false,
            translator_input_active: true,
            language_pick_source: false,
            language_page: 0,
            transient: TransientState::new(),
            provider_status: vec![None; domain::translate::PROVIDERS.len()],
            translator_rates: HashMap::new(),
            typing_aid: domain::typing::TypingAid::new(),
            personal_cache: Vec::new(),
            personal_stamp: None,
            usage_cache: domain::usage::Usage::default(),
            usage_stamp: None,
            swipe_suppress_until: None,
            swipe_trail: shell.swipe_trail,
            gamepad_started: false,
            gamepad_active: false,
            settings_undo: SettingsHistory::new(),
            test_io,
            tray_rx,
        }));

        crate::ui_events::register(&state);
        {
            let st = Rc::clone(&state);
            state
                .borrow()
                .private_button
                .connect_clicked(move |_| toggle_private_mode(&st));
        }
        {
            let st = Rc::clone(&state);
            state
                .borrow()
                .hide_button
                .connect_clicked(move |_| window::hide_window(&st));
        }
        {
            let st = Rc::clone(&state);
            state
                .borrow()
                .settings_button
                .connect_clicked(move |_| crate::settings::open(&st));
        }
        {
            let st = Rc::clone(&state);
            state
                .borrow()
                .lang_button
                .connect_clicked(move |_| switch_language_from_ui(&st));
        }
        {
            let st = Rc::clone(&state);
            state
                .borrow()
                .style_button
                .connect_clicked(move |_| crate::rows::toggle_style_menu(&st, None));
        }
        wire_page_buttons(&state);
        crate::clip_edit_panel::wire(&state);
        crate::stickers::wire_drop_target(&state);
        {
            let st = Rc::clone(&state);
            state
                .borrow()
                .voice_button
                .connect_clicked(move |_| crate::voice_ui::toggle(&st));
        }
        crate::voice_ui::wire_waveform(&state);
        translator::wire(&state);
        assist::wire(&state);
        window::attach_drag(&state);
        window::attach_wheel(&state);
        window::wire_resize(&state);
        window::spawn_auto_show(&state);
        window::spawn_height_anchor(&state);
        crate::window::refresh_expand_button(&state.borrow());
        {
            let gif_state = Rc::clone(&state);
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
                crate::emoji_ui::poll_gif(&gif_state);
                gtk::glib::ControlFlow::Continue
            });
        }
        crate::watch::spawn(&state);
        if state.borrow().config.keyboard.key_sounds {
            crate::sound::warm_up();
        }
        crate::settings::apply_visual(&state.borrow());
        window::spawn_system_theme_watch(&state);
        // Startup owner for the custom layout watcher and RTL direction; the
        // same function runs after every settings change and undo.
        refresh_runtime(&mut state.borrow_mut());
        warm_for_layout(&state.borrow());

        #[cfg(target_os = "linux")]
        if kind == BackendKind::X11Xtest {
            let st_realize = Rc::clone(&state);
            state
                .borrow()
                .window
                .connect_realize(move |win| match x11::x11_window_id(win) {
                    Ok(xid) => st_realize.borrow_mut().xid = Some(xid),
                    Err(err) => eprintln!("vkbd: cannot read the X11 window id: {err:#}"),
                });
            let st_map = Rc::clone(&state);
            state
                .borrow()
                .window
                .connect_map(move |_| window::on_x11_map(&st_map));
            let st_bar_realize = Rc::clone(&state);
            state.borrow().translate_window.connect_realize(move |win| {
                match x11::x11_window_id(win) {
                    Ok(xid) => {
                        st_bar_realize.borrow_mut().translate_xid = Some(xid);
                        // DOCK type and no-focus hints before the first map so
                        // the bar never takes keyboard focus from the app.
                        if let Err(err) = x11::apply_overlay_x11_hints(xid, true, true) {
                            eprintln!("vkbd: translation bar X11 hints failed: {err:#}");
                        }
                    }
                    Err(err) => eprintln!("vkbd: cannot read the translation bar X11 id: {err:#}"),
                }
            });
            let st_bar_map = Rc::clone(&state);
            state
                .borrow()
                .translate_window
                .connect_map(move |_| translator::on_bar_map(&st_bar_map));
            let st_suggest_realize = Rc::clone(&state);
            state.borrow().suggest_window.connect_realize(move |win| {
                match x11::x11_window_id(win) {
                    Ok(xid) => {
                        st_suggest_realize.borrow_mut().suggest_xid = Some(xid);
                        // DOCK type and no-focus hints before the first map;
                        // the strip must never take keyboard focus from the app.
                        if let Err(err) = x11::apply_overlay_x11_hints(xid, true, true) {
                            eprintln!("vkbd: suggestion window X11 hints failed: {err:#}");
                        }
                    }
                    Err(err) => {
                        eprintln!("vkbd: cannot read the suggestion window X11 id: {err:#}")
                    }
                }
            });
            let st_suggest_map = Rc::clone(&state);
            state
                .borrow()
                .suggest_window
                .connect_map(move |_| crate::suggest_window::on_x11_map(&st_suggest_map));
        }

        state
            .borrow()
            .suggest_window
            .connect_map(|_| crate::suggest_window::schedule_refresh());

        window::spawn_tray_poller(&state, application);
        crate::clipboard::spawn_expiry_timer(&state);
        #[cfg(not(target_os = "linux"))]
        {
            // Windows/macOS: keep the visible keyboard and its overlay bars in
            // the topmost band while always-on-top is enabled, in case another
            // topmost or fullscreen window changes the Z order.
            let guard_state = Rc::clone(&state);
            gtk::glib::timeout_add_seconds_local(1, move || {
                let (keyboard, bar, strip, above, bar_open, settings) = {
                    let s = guard_state.borrow();
                    (
                        s.window.clone(),
                        s.translate_window.clone(),
                        s.suggest_window.clone(),
                        s.config.keyboard.always_on_top,
                        s.translator_open,
                        s.settings_window.clone(),
                    )
                };
                if keyboard.is_visible() && above {
                    crate::desktop::reassert_above(&keyboard);
                }
                if bar_open && bar.is_visible() {
                    crate::desktop::reassert_above(&bar);
                }
                if strip.is_visible() && (above || bar_open) {
                    crate::desktop::reassert_above(&strip);
                }
                // The settings window opens above everything, including the
                // topmost keyboard, so raise it last on every tick.
                if let Some(settings) = settings.filter(|window| window.is_visible()) {
                    crate::desktop::raise_topmost_only(settings.upcast_ref::<gtk::Window>());
                }
                gtk::glib::ControlFlow::Continue
            });
        }
        crate::gamepad_ui::start(&state);
        if test_io {
            window::spawn_stdin_poller(&state, application);
        }

        rows::rebuild_rows(&state);
        {
            let st = state.borrow();
            println!(
                "VKBD ready backend={} layout={} layout_name=\"{}\" tray={} input_source=\"{}\" clipboard={clipboard_label}",
                st.backend.label(),
                st.layout.id().name,
                escape(&st.layout_name),
                if st.tray_active {
                    "registered"
                } else {
                    "unavailable"
                },
                st.input_source.map(|s| s.describe()).unwrap_or("none")
            );
        }

        // One rejected config value is reported instead of silently resetting
        // the settings: the status line shows a warning and the log lists the
        // rejected fields, while every valid value stays in use.
        if !config_warnings.is_empty() {
            let mut st = state.borrow_mut();
            let message = format!(
                "{}: {}",
                st.strings.config_invalid_values,
                config_warnings.join(", ")
            );
            st.set_status(&message);
            st.emit(&format!(
                "VKBD config warnings={} fields={}",
                config_warnings.len(),
                config_warnings.join(",")
            ));
        }

        // Closing the keyboard window keeps Kibo in the notification area
        // when the tray is active; the tray menu and Quit really exit.
        {
            let st_close = Rc::clone(&state);
            state.borrow().window.connect_close_request(move |_| {
                if cfg!(target_os = "windows") && st_close.borrow().tray_active {
                    window::hide_window(&st_close);
                    gtk::glib::Propagation::Stop
                } else {
                    gtk::glib::Propagation::Proceed
                }
            });
        }

        // Present only after the map handler is connected: on X11 the map
        // signal fires synchronously inside present(), and the handler borrows
        // the state, so no borrow may be held here.
        let window = state.borrow().window.clone();
        if start_hidden {
            println!("VKBD minimized tray=registered");
        } else {
            #[cfg(target_os = "linux")]
            window.present();
            #[cfg(not(target_os = "linux"))]
            {
                let above = state.borrow().config.keyboard.always_on_top;
                crate::desktop::show_no_focus(&window, above);
                let delayed = Rc::clone(&state);
                gtk::glib::timeout_add_local_once(
                    std::time::Duration::from_millis(150),
                    move || {
                        window::apply_position(&delayed, false);
                    },
                );
            }
        }
        Ok(state)
    }
}
