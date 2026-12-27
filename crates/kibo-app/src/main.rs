//! Kibo — Linux virtual keyboard (CLI entry point and single-instance wiring).

mod app;
mod assist;
mod clipboard;
mod clipboard_cli;
mod clipboard_window;
mod config_cli;
mod dictionary_cli;
mod edit;
mod emoji_cli;
mod emoji_ui;
mod i18n;
mod rows;
mod settings;
mod settings_ui;
mod specs;
mod translate_cli;
mod translator;
mod ui;
mod window;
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
    about = "Kibo — لوحة مفاتيح افتراضية ذكية لينكس · Linux virtual keyboard"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// Test harness mode: print key geometry and read control commands on stdin.
    #[arg(long, hide = true)]
    test_io: bool,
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
        /// Provider id: libretranslate | mymemory (default: translation.provider)
        #[arg(long)]
        provider: Option<String>,
        /// Server URL for libretranslate (default: translation.libretranslate_url)
        #[arg(long)]
        url: Option<String>,
        /// Consent to send the text to the selected network provider (this call)
        #[arg(long)]
        allow_network: bool,
        /// Print the result as JSON with source, target and provider
        #[arg(long)]
        json: bool,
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

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Some(Command::Doctor { json }) => doctor(json),
        Some(Command::Translate {
            text,
            to,
            from,
            provider,
            url,
            allow_network,
            json,
        }) => translate_cli::run(translate_cli::TranslateArgs {
            text,
            to,
            from,
            provider,
            url,
            allow_network,
            json,
        }),
        Some(Command::Dictionary { action }) => dictionary_cli::run(action),
        Some(Command::Clipboard { action }) => clipboard_cli::run(action),
        Some(Command::Emoji { action }) => emoji_cli::run(action),
        Some(Command::Config { action }) => config_cli::run(action),
        Some(Command::ClipboardWindow { close }) => {
            if close {
                launch_extra("clipboard-window", &["close"], cli.test_io)
            } else {
                launch_extra("clipboard-window", &[], cli.test_io)
            }
        }
        Some(Command::Settings {
            close,
            undo,
            page,
            search,
        }) => {
            if close {
                launch_extra("settings", &["close"], cli.test_io)
            } else if undo {
                launch_extra("settings", &["undo"], cli.test_io)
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
                launch_extra("settings", &extra, cli.test_io)
            }
        }
        Some(Command::Set { key, value }) => {
            launch_extra("set", &[key.as_str(), value.as_str()], cli.test_io)
        }
        Some(Command::Show) | None => launch("show", cli.test_io),
        Some(Command::Hide) => launch("hide", cli.test_io),
        Some(Command::Toggle) => launch("toggle", cli.test_io),
        Some(Command::Quit) => launch("quit", cli.test_io),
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

fn launch(action: &str, test_io: bool) -> ExitCode {
    launch_extra(action, &[], test_io)
}

fn launch_extra(action: &str, extra: &[&str], test_io: bool) -> ExitCode {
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
                let _ = apply_action(&app, &rt, name, &mut |rt, app| ensure_app(app, rt, test_io));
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
            if let Some(pos) = words.iter().position(|w| w == "set") {
                let key = words.get(pos + 1).cloned().unwrap_or_default();
                let value = words.get(pos + 2).cloned().unwrap_or_default();
                let code = match ensure_app(app, &rt, test_io) {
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
                return GlibExitCode::from(u8::try_from(code).unwrap_or(1));
            }
            if words.iter().any(|w| w == "clipboard-window") {
                let close = words.iter().any(|w| w == "close");
                if close && app.windows().is_empty() {
                    println!("KIBO clipboard window close skipped=none");
                    return GlibExitCode::from(0);
                }
                let code = match ensure_app(app, &rt, test_io) {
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
                return GlibExitCode::from(u8::try_from(code).unwrap_or(1));
            }
            if words.iter().any(|w| w == "settings") {
                let close = words.iter().any(|w| w == "close");
                let undo = words.iter().any(|w| w == "undo");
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
                    return GlibExitCode::from(0);
                }
                if !close
                    && !undo
                    && let Some(name) = &page_arg
                    && kibo_core::settings_view::SettingsPage::from_name(name).is_none()
                {
                    let message = crate::settings_ui::page_error(name);
                    println!("KIBO settings page_error=\"{message}\"");
                    return GlibExitCode::from(1);
                }
                let code = match ensure_app(app, &rt, test_io) {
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
                return GlibExitCode::from(u8::try_from(code).unwrap_or(1));
            }
            let action = words
                .iter()
                .find_map(|value| match value.as_str() {
                    "show" | "hide" | "toggle" | "quit" => Some(value.as_str()),
                    _ => None,
                })
                .unwrap_or("show");
            let code = apply_action(app, &rt, action, &mut |rt, app| {
                ensure_app(app, rt, test_io)
            });
            GlibExitCode::from(u8::try_from(code).unwrap_or(1))
        });
    }

    let mut run_args: Vec<&str> = vec!["kibo", action_arg(action)];
    run_args.extend(extra.iter().copied());
    let status = app.run_with_args(&run_args);
    ExitCode::from(u8::from(status))
}

fn ensure_app(
    app: &Application,
    runtime: &Runtime,
    test_io: bool,
) -> Result<Rc<RefCell<KeyboardApp>>, String> {
    // KBoard port K2: parse the English frequency and n-gram data at start
    // so the first correction or prediction never blocks a keystroke.
    kibo_core::freq::warm();
    if let Some(existing) = runtime.borrow().as_ref() {
        return Ok(Rc::clone(existing));
    }
    app.activate();
    let created = KeyboardApp::create(app, test_io).map_err(|err| format!("{err:#}"))?;
    *runtime.borrow_mut() = Some(Rc::clone(&created));
    Ok(created)
}

type EnsureFn<'a> =
    &'a mut dyn FnMut(&Runtime, &Application) -> Result<Rc<RefCell<KeyboardApp>>, String>;

/// Apply one keyboard action. `ensure` creates the window lazily on demand.
fn apply_action(app: &Application, runtime: &Runtime, action: &str, ensure: EnsureFn<'_>) -> i32 {
    match action {
        "quit" => {
            let existing = runtime.borrow().as_ref().map(Rc::clone);
            if let Some(state) = existing {
                state.borrow_mut().cancel_injection();
            }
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
                    } else if action == "show" {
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
}
