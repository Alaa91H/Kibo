use super::*;

pub(crate) fn doctor(json: bool) -> ExitCode {
    let caps = Capabilities::detect();
    if json {
        println!("{}", caps.to_json());
    } else {
        print!("{}", caps.doctor_text());
    }
    ExitCode::SUCCESS
}

pub(crate) fn action_arg(action: &str) -> &'static str {
    match action {
        "hide" => "hide",
        "toggle" => "toggle",
        "quit" => "quit",
        "settings" => "settings",
        "clipboard-window" => "clipboard-window",
        "set" => "set",
        _ => "show",
    }
}

/// Match synthesized flags (`close`, `undo`) and CLI flags (`--close`, `--undo`).
pub(crate) fn has_command_flag(words: &[String], name: &str) -> bool {
    words
        .iter()
        .any(|word| word == name || word.strip_prefix("--") == Some(name))
}

pub(crate) fn handle_command_line(
    app: &Application,
    rt: &Runtime,
    words: &[String],
    test_io: bool,
) -> i32 {
    let minimized = words.iter().any(|w| w == "--minimized");
    if let Some(pos) = words.iter().position(|w| w == "set") {
        let key = words.get(pos + 1).cloned().unwrap_or_default();
        let value = words.get(pos + 2).cloned().unwrap_or_default();
        return match ensure_app(app, rt, test_io, minimized) {
            Ok(state) => match crate::settings::apply_setting(&state, &key, &value) {
                Ok(()) => 0,
                Err(message) => {
                    eprintln!("vkbd: set failed: {message}");
                    1
                }
            },
            Err(reason) => {
                println!(
                    "VKBD unsupported status=unsupported reason=\"{}\"",
                    app::escape(&reason)
                );
                2
            }
        };
    }
    if words.iter().any(|w| w == "clipboard-window") {
        let close = has_command_flag(words, "close");
        if close && app.windows().is_empty() {
            println!("VKBD clipboard window close skipped=none");
            return 0;
        }
        return match ensure_app(app, rt, test_io, minimized) {
            Ok(state) => {
                if close {
                    crate::clipboard_window::close(&state);
                } else {
                    crate::clipboard_window::open(&state);
                }
                0
            }
            Err(reason) => {
                println!(
                    "VKBD unsupported status=unsupported reason=\"{}\"",
                    app::escape(&reason)
                );
                2
            }
        };
    }
    if words.iter().any(|w| w == "settings") {
        let close = has_command_flag(words, "close");
        let undo = has_command_flag(words, "undo");
        let page_arg = words
            .iter()
            .position(|w| w == "--page")
            .map(|i| words.get(i + 1).cloned().unwrap_or_default());
        let search_arg = words
            .iter()
            .position(|w| w == "--search")
            .map(|i| words.get(i + 1).cloned().unwrap_or_default());
        // Closing a settings window that does not exist must not start
        // the keyboard window; with a running instance it has windows.
        if close && app.windows().is_empty() {
            println!("VKBD settings close skipped=none");
            return 0;
        }
        if !close
            && !undo
            && let Some(name) = &page_arg
            && domain::settings_view::SettingsPage::from_name(name).is_none()
        {
            let message = crate::settings_ui::page_error(name);
            println!("VKBD settings page_error=\"{message}\"");
            return 1;
        }
        return match ensure_app(app, rt, test_io, minimized) {
            Ok(state) => {
                if close {
                    crate::settings::close(&state);
                } else if undo {
                    crate::settings::undo_settings(&state);
                } else {
                    crate::settings::open(&state);
                    if let Some(name) = &page_arg {
                        crate::settings_ui::show_page(&state, name);
                    }
                    if let Some(query) = &search_arg {
                        crate::settings_ui::set_search(&state, query);
                    }
                }
                0
            }
            Err(reason) => {
                println!(
                    "VKBD unsupported status=unsupported reason=\"{}\"",
                    app::escape(&reason)
                );
                2
            }
        };
    }
    let action = words
        .iter()
        .find_map(|value| match value.as_str() {
            "show" | "hide" | "toggle" | "quit" => Some(value.as_str()),
            _ => None,
        })
        .unwrap_or("show");
    apply_action(app, rt, action, minimized, &mut |rt, app| {
        ensure_app(app, rt, test_io, minimized)
    })
}

pub(crate) fn launch_extra(
    action: &str,
    extra: &[&str],
    test_io: bool,
    minimized: bool,
) -> ExitCode {
    // Register the bundled color emoji font before GTK creates its first
    // font map, so every emoji label renders as real color emoji.
    if !crate::emoji_font::register() {
        eprintln!("vkbd: bundled color emoji font unavailable; emoji picker entries are hidden");
    }
    let mut words: Vec<String> = vec!["kibo".to_string(), action_arg(action).to_string()];
    if minimized {
        words.push("--minimized".to_string());
    }
    words.extend(extra.iter().map(|value| (*value).to_string()));

    #[cfg(target_os = "windows")]
    let primary = match win_instance::connect_or_claim(&words) {
        Ok(win_instance::Launch::Forwarded(code)) => {
            return ExitCode::from(u8::try_from(code).unwrap_or(1));
        }
        Ok(win_instance::Launch::Primary(guard)) => Some(guard),
        Err(err) => {
            eprintln!("vkbd: single-instance unavailable: {err}");
            return ExitCode::from(1);
        }
    };

    #[cfg(target_os = "windows")]
    let app = Application::builder()
        .application_id(APP_ID)
        .flags(ApplicationFlags::NON_UNIQUE | ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    #[cfg(not(target_os = "windows"))]
    let app = Application::builder()
        .application_id(APP_ID)
        .flags(ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let runtime: Runtime = Rc::new(RefCell::new(None));
    // Windows are created lazily by actions; keep GApplication happy.
    app.connect_activate(|_| {});

    for name in ["show", "hide", "toggle", "quit"] {
        let simple = SimpleAction::new(name, None);
        let rt = Rc::clone(&runtime);
        let app_weak = app.downgrade();
        simple.connect_activate(move |_, _| {
            if let Some(app) = app_weak.upgrade() {
                let _ = apply_action(&app, &rt, name, false, &mut |rt, app| {
                    ensure_app(app, rt, test_io, false)
                });
            }
        });
        app.add_action(&simple);
    }

    {
        let rt = Rc::clone(&runtime);
        app.connect_command_line(move |app, cmdline| {
            let words: Vec<String> = cmdline
                .arguments()
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
            let code = handle_command_line(app, &rt, &words, test_io);
            GlibExitCode::from(u8::try_from(code).unwrap_or(1))
        });
    }

    #[cfg(target_os = "windows")]
    let _instance_guard = primary.map(|guard| {
        let guard = Rc::new(guard);
        win_instance::set_handler(app.clone(), Rc::clone(&runtime), test_io);
        let starter = Rc::clone(&guard);
        // Start after the main loop owns the default context so remote
        // requests queued from the pipe thread always run on this thread.
        gtk4::glib::timeout_add_local_once(std::time::Duration::from_millis(1), move || {
            if let Err(err) = starter.start_server() {
                eprintln!("vkbd: single-instance listener failed: {err}");
            }
        });
        guard
    });

    let run_args: Vec<&str> = words.iter().map(String::as_str).collect();
    let status = app.run_with_args(&run_args);
    #[cfg(target_os = "windows")]
    {
        win_instance::clear_handler();
        drop(_instance_guard);
    }
    ExitCode::from(u8::from(status))
}
