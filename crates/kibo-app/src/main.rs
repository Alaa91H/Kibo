//! Kibo — cross-platform virtual keyboard (CLI entry point and single-instance wiring).
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod assist;
mod clipboard;
mod clipboard_cli;
mod clipboard_window;
mod compact_row;
mod config_cli;
mod desktop;
mod dictionary_cli;
mod edit;
mod emoji_cli;
mod emoji_ui;
mod gamepad_ui;
mod gif_cli;
mod i18n;
mod i18n_catalog;
mod i18n_strings;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod ipc_codec;
mod layout_editor;
mod layout_editor_model;
mod rows;
mod settings;
mod settings_layout;
mod settings_ui;
mod sound;
mod specs;
mod swipe_ui;
mod translate_cli;
mod translator;
mod ui;
mod ui_events;
mod voice_cli;
mod voice_ui;
mod watch;
#[cfg(target_os = "windows")]
mod win_instance;
mod window;
#[cfg(target_os = "linux")]
mod x11;

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use clap::{Parser, Subcommand};
use gtk4::Application;
use gtk4::gio::{ApplicationFlags, SimpleAction};
use gtk4::glib::ExitCode as GlibExitCode;
use gtk4::prelude::*;
use kibo_platform::probe::Capabilities;

use crate::app::KeyboardApp;

const APP_ID: &str = "io.github.alaa91h.Kibo";

#[derive(Parser, Debug)]
#[command(
    name = "kibo",
    version,
    about = "Kibo — لوحة مفاتيح افتراضية ذكية · Smart virtual keyboard for Linux, Windows and macOS"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// Test harness mode: print key geometry and read control commands on stdin.
    #[arg(long, hide = true)]
    test_io: bool,
    /// Start in the notification area without showing the keyboard
    #[arg(long, global = true)]
    minimized: bool,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Show the keyboard
    Show,
    /// Hide the keyboard
    Hide,
    /// Toggle the keyboard
    Toggle,
    /// Quit the running instance
    Quit,
    /// Check platform capabilities (supported, partial, unsupported with reasons)
    Doctor {
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Translate text with the configured provider (reads stdin when no text is given)
    Translate {
        /// Text to translate
        text: Vec<String>,
        /// Target language code (default: translation.target or en)
        #[arg(long)]
        to: Option<String>,
        /// Source language code (default: translation.source or auto)
        #[arg(long)]
        from: Option<String>,
        /// Provider id: mymemory | google | microsoft | deepl | yandex | apertium | lingva | mozhi | libretranslate (default: translation.provider)
        #[arg(long)]
        provider: Option<String>,
        /// Server URL override for libretranslate, lingva, mozhi or yandex (default from config)
        #[arg(long)]
        url: Option<String>,
        /// List all built-in keyless translation providers and exit
        #[arg(long)]
        list_providers: bool,
        /// Check provider availability with a fixed test word (all providers, or --provider ID) and exit
        #[arg(long)]
        check_provider: bool,
        /// Consent to send the text to the selected network provider (this call)
        #[arg(long)]
        allow_network: bool,
        /// Print the result as JSON with source, target and provider
        #[arg(long)]
        json: bool,
        /// Search the built-in language list and print code and name
        #[arg(long)]
        search_languages: Option<String>,
        /// Toggle a language favorite by code (saved in languages.json)
        #[arg(long)]
        favorite: Option<String>,
    },
    /// Manage the local personal dictionary used by word suggestions
    Dictionary {
        #[command(subcommand)]
        action: dictionary_cli::DictionaryCommand,
    },
    /// Manage the clipboard history (pinned items are always saved; `persist on` keeps unpinned items on disk)
    Clipboard {
        #[command(subcommand)]
        action: clipboard_cli::ClipboardCommand,
    },
    /// Search emoji and kaomoji, manage favorites and skin tones
    Emoji {
        #[command(subcommand)]
        action: emoji_cli::EmojiCommand,
    },
    /// Export, import or reset the configuration file
    Config {
        #[command(subcommand)]
        action: config_cli::ConfigCommand,
    },
    /// Offline voice input through whisper.cpp (status, model download, transcription)
    Voice {
        #[command(subcommand)]
        action: voice_cli::VoiceCommand,
    },
    /// Search GIFs (off by default; needs gifs.enabled, consent and a KLIPY API key)
    Gif {
        #[command(subcommand)]
        action: gif_cli::GifCommand,
    },
    /// Open the focusable clipboard manager window (or close it with --close)
    ClipboardWindow {
        /// Close the clipboard manager window
        #[arg(long)]
        close: bool,
    },
    /// Open the settings window (or close it with --close, undo with --undo)
    Settings {
        /// Close the settings window
        #[arg(long)]
        close: bool,
        /// Undo the last saved settings change
        #[arg(long)]
        undo: bool,
        /// Show one settings page: appearance, typing or keyboard
        #[arg(long)]
        page: Option<String>,
        /// Filter settings by text (empty text clears the filter)
        #[arg(long)]
        search: Option<String>,
    },
    /// Change one setting in the running keyboard and save it
    Set {
        /// Setting name (for example number_row, theme, font_size, opacity)
        key: String,
        /// New value (for example on, off, light, 22, 80)
        value: String,
    },
}

type Runtime = Rc<RefCell<Option<Rc<RefCell<KeyboardApp>>>>>;

/// Point GTK, GSettings, fontconfig and Kibo data at the portable Windows
/// bundle before GTK or GLib starts, so the app works from any install path
/// and working directory.
#[cfg(target_os = "windows")]
fn configure_windows_runtime() {
    use std::path::PathBuf;

    let Some(root) = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(PathBuf::from))
    else {
        return;
    };
    let set = |key: &str, value: PathBuf| {
        if std::env::var_os(key).is_none() && value.exists() {
            // Called once at process start before threads exist.
            unsafe {
                std::env::set_var(key, value);
            }
        }
    };
    // GtkApplication probes the session bus even with G_APPLICATION_NON_UNIQUE.
    // Point GIO at a closed local port so it never searches for or spawns the
    // session-wide gdbus.exe helper; Windows single-instance uses native IPC.
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        unsafe {
            std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "tcp:host=127.0.0.1,port=1");
        }
    }
    let share = root.join("share");
    if share.is_dir() {
        set("GTK_DATA_PREFIX", root.clone());
        let mut dirs = vec![share.clone()];
        if let Some(existing) = std::env::var_os("XDG_DATA_DIRS") {
            for part in existing.to_string_lossy().split(';') {
                if !part.is_empty() {
                    dirs.push(PathBuf::from(part));
                }
            }
        }
        unsafe {
            std::env::set_var(
                "XDG_DATA_DIRS",
                dirs.iter()
                    .map(|path| path.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(";"),
            );
        }
        set(
            "GSETTINGS_SCHEMA_DIR",
            share.join("glib-2.0").join("schemas"),
        );
    }
    set("KIBO_DATA_DIR", root.join("data"));
    set(
        "FONTCONFIG_FILE",
        root.join("etc").join("fonts").join("fonts.conf"),
    );
    let pixbuf = root.join("lib").join("gdk-pixbuf-2.0");
    if let Ok(entries) = std::fs::read_dir(&pixbuf) {
        for entry in entries.flatten() {
            let cache = entry.path().join("loaders.cache");
            if cache.is_file() {
                set("GDK_PIXBUF_MODULE_FILE", cache);
                break;
            }
        }
    }
}

fn main() -> ExitCode {
    #[cfg(target_os = "windows")]
    configure_windows_runtime();
    let cli = Cli::parse();
    match cli.command {
        Some(Command::Doctor { json }) => doctor(json),
        Some(Command::Translate {
            text,
            to,
            from,
            provider,
            url,
            list_providers,
            check_provider,
            allow_network,
            json,
            search_languages,
            favorite,
        }) => translate_cli::run(translate_cli::TranslateArgs {
            text,
            to,
            from,
            provider,
            url,
            list_providers,
            check_provider,
            allow_network,
            json,
            search_languages,
            favorite,
        }),
        Some(Command::Dictionary { action }) => dictionary_cli::run(action),
        Some(Command::Clipboard { action }) => clipboard_cli::run(action),
        Some(Command::Emoji { action }) => emoji_cli::run(action),
        Some(Command::Config { action }) => config_cli::run(action),
        Some(Command::Voice { action }) => voice_cli::run(action),
        Some(Command::Gif { action }) => gif_cli::run(action),
        Some(Command::ClipboardWindow { close }) => {
            if close {
                launch_extra("clipboard-window", &["close"], cli.test_io, cli.minimized)
            } else {
                launch_extra("clipboard-window", &[], cli.test_io, cli.minimized)
            }
        }
        Some(Command::Settings {
            close,
            undo,
            page,
            search,
        }) => {
            if close {
                launch_extra("settings", &["close"], cli.test_io, cli.minimized)
            } else if undo {
                launch_extra("settings", &["undo"], cli.test_io, cli.minimized)
            } else {
                let mut extra: Vec<&str> = Vec::new();
                if let Some(page) = &page {
                    extra.push("--page");
                    extra.push(page.as_str());
                }
                if let Some(search) = &search {
                    extra.push("--search");
                    extra.push(search.as_str());
                }
                launch_extra("settings", &extra, cli.test_io, cli.minimized)
            }
        }
        Some(Command::Set { key, value }) => launch_extra(
            "set",
            &[key.as_str(), value.as_str()],
            cli.test_io,
            cli.minimized,
        ),
        Some(Command::Show) | None => launch_extra("show", &[], cli.test_io, cli.minimized),
        Some(Command::Hide) => launch_extra("hide", &[], cli.test_io, cli.minimized),
        Some(Command::Toggle) => launch_extra("toggle", &[], cli.test_io, cli.minimized),
        Some(Command::Quit) => launch_extra("quit", &[], cli.test_io, cli.minimized),
    }
}

fn doctor(json: bool) -> ExitCode {
    let caps = Capabilities::detect();
    if json {
        println!("{}", caps.to_json());
    } else {
        print!("{}", caps.doctor_text());
    }
    ExitCode::SUCCESS
}

fn action_arg(action: &str) -> &'static str {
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
fn has_command_flag(words: &[String], name: &str) -> bool {
    words
        .iter()
        .any(|word| word == name || word.strip_prefix("--") == Some(name))
}

fn handle_command_line(app: &Application, rt: &Runtime, words: &[String], test_io: bool) -> i32 {
    let minimized = words.iter().any(|w| w == "--minimized");
    if let Some(pos) = words.iter().position(|w| w == "set") {
        let key = words.get(pos + 1).cloned().unwrap_or_default();
        let value = words.get(pos + 2).cloned().unwrap_or_default();
        return match ensure_app(app, rt, test_io, minimized) {
            Ok(state) => match crate::settings::apply_setting(&state, &key, &value) {
                Ok(()) => 0,
                Err(message) => {
                    eprintln!("kibo: set failed: {message}");
                    1
                }
            },
            Err(reason) => {
                println!(
                    "KIBO unsupported status=unsupported reason=\"{}\"",
                    app::escape(&reason)
                );
                2
            }
        };
    }
    if words.iter().any(|w| w == "clipboard-window") {
        let close = has_command_flag(words, "close");
        if close && app.windows().is_empty() {
            println!("KIBO clipboard window close skipped=none");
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
                    "KIBO unsupported status=unsupported reason=\"{}\"",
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
            println!("KIBO settings close skipped=none");
            return 0;
        }
        if !close
            && !undo
            && let Some(name) = &page_arg
            && kibo_core::settings_view::SettingsPage::from_name(name).is_none()
        {
            let message = crate::settings_ui::page_error(name);
            println!("KIBO settings page_error=\"{message}\"");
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
                    "KIBO unsupported status=unsupported reason=\"{}\"",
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

fn launch_extra(action: &str, extra: &[&str], test_io: bool, minimized: bool) -> ExitCode {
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
            eprintln!("kibo: single-instance unavailable: {err}");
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
                eprintln!("kibo: single-instance listener failed: {err}");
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

fn ensure_app(
    app: &Application,
    runtime: &Runtime,
    test_io: bool,
    start_hidden: bool,
) -> Result<Rc<RefCell<KeyboardApp>>, String> {
    if let Some(existing) = runtime.borrow().as_ref() {
        return Ok(Rc::clone(existing));
    }
    app.activate();
    let created =
        KeyboardApp::create(app, test_io, start_hidden).map_err(|err| format!("{err:#}"))?;
    *runtime.borrow_mut() = Some(Rc::clone(&created));
    Ok(created)
}

type EnsureFn<'a> =
    &'a mut dyn FnMut(&Runtime, &Application) -> Result<Rc<RefCell<KeyboardApp>>, String>;

/// Apply one keyboard action. `ensure` creates the window lazily on demand.
fn apply_action(
    app: &Application,
    runtime: &Runtime,
    action: &str,
    start_hidden: bool,
    ensure: EnsureFn<'_>,
) -> i32 {
    match action {
        "quit" => {
            let existing = runtime.borrow().as_ref().map(Rc::clone);
            if let Some(state) = existing {
                state.borrow_mut().cancel_injection();
            }
            kibo_platform::tray::shutdown();
            app.quit();
            0
        }
        "hide" => {
            let existing = runtime.borrow().as_ref().map(Rc::clone);
            if let Some(state) = existing {
                app::hide_window(&state);
            }
            0
        }
        "show" | "toggle" => {
            let was_running = runtime.borrow().is_some();
            match ensure(runtime, app) {
                Ok(state) => {
                    if action == "toggle" && was_running {
                        if app::is_shown(&state) {
                            app::hide_window(&state);
                        } else {
                            app::show_window(&state);
                        }
                    } else if action == "show" && (was_running || !start_hidden) {
                        app::show_window(&state);
                    }
                    0
                }
                Err(reason) => {
                    println!(
                        "KIBO unsupported status=unsupported reason=\"{}\"",
                        app::escape(&reason)
                    );
                    eprintln!("kibo: غير مدعوم · unsupported — {reason}");
                    2
                }
            }
        }
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_arg_maps_unknown_to_show() {
        assert_eq!(action_arg("quit"), "quit");
        assert_eq!(action_arg("hide"), "hide");
        assert_eq!(action_arg("toggle"), "toggle");
        assert_eq!(action_arg("settings"), "settings");
        assert_eq!(action_arg("set"), "set");
        assert_eq!(action_arg("other"), "show");
    }

    #[test]
    fn close_and_undo_flags_parse_from_cli() {
        let close = Cli::try_parse_from(["kibo", "clipboard-window", "--close"])
            .expect("close flag parses");
        assert!(matches!(
            close.command,
            Some(Command::ClipboardWindow { close: true })
        ));
        let undo = Cli::try_parse_from(["kibo", "settings", "--undo"]).expect("undo flag parses");
        assert!(matches!(
            undo.command,
            Some(Command::Settings { undo: true, .. })
        ));
    }

    #[test]
    fn command_flags_accept_plain_and_dashed_forms() {
        assert!(has_command_flag(&["kibo".into(), "close".into()], "close"));
        assert!(has_command_flag(
            &["kibo".into(), "--close".into()],
            "close"
        ));
        assert!(!has_command_flag(&["kibo".into()], "close"));
    }

    #[test]
    fn minimized_flag_is_global_and_defaults_off() {
        let plain = Cli::try_parse_from(["kibo"]).expect("plain invocation parses");
        assert!(!plain.minimized);
        let startup =
            Cli::try_parse_from(["kibo", "--minimized"]).expect("startup invocation parses");
        assert!(startup.minimized);
        let subcommand =
            Cli::try_parse_from(["kibo", "show", "--minimized"]).expect("global flag parses");
        assert!(subcommand.minimized);
    }
}
