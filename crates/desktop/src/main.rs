//! Kibo — cross-platform virtual keyboard (CLI entry point and single-instance wiring).
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod app_rule_cli;
mod assist;
mod backup_cli;
mod clip_edit_panel;
mod clipboard;
mod clipboard_cli;
mod clipboard_window;
mod config_cli;
mod desktop;
mod dictionary_cli;
mod edit;
mod emoji_cli;
mod emoji_font;
mod emoji_ui;
mod file_stamp;
mod gamepad_ui;
mod gif_cli;
mod i18n;
mod i18n_catalog;
mod i18n_strings;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod ipc_codec;
mod layout_editor;
mod layout_editor_model;
mod privacy_cli;
mod rows;
mod settings;
mod settings_layout;
mod settings_ui;
mod snippet_cli;
mod sound;
mod specs;
mod stickers;
mod suggest_window;
mod swipe_ui;
mod text_dir;
mod toolbar_icons;
mod translate_cli;
mod translator;
mod translator_input;
mod ui;
mod ui_events;
mod voice_cli;
mod voice_ui;
mod watch;
#[cfg(target_os = "windows")]
mod win_instance;
mod window;
mod window_metrics;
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
use platform::probe::Capabilities;

use crate::app::KeyboardApp;

const APP_ID: &str = "io.github.alaa91h.Kibo";

mod commands;
mod runtime;

use commands::*;
use runtime::*;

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
    /// Manage custom text snippets (typing a trigger expands it on a separator)
    Snippet {
        #[command(subcommand)]
        action: snippet_cli::SnippetCommand,
    },
    /// Export or restore configuration and local data with SHA-256 checksums
    Backup {
        #[command(subcommand)]
        action: backup_cli::BackupCommand,
    },
    /// Manage per-application rules (layout, suggestions, autocorrect, learning, clipboard)
    AppRule {
        #[command(subcommand)]
        action: app_rule_cli::AppRuleCommand,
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
    /// Delete all local Kibo personal data (data and configuration directories)
    Wipe {
        /// Delete without asking for confirmation
        #[arg(long)]
        yes: bool,
    },
}

fn main() -> ExitCode {
    #[cfg(target_os = "windows")]
    configure_windows_runtime();
    let cli = Cli::parse();
    match cli.command {
        Some(Command::Doctor { json }) => doctor(json),
        Some(Command::Wipe { yes }) => privacy_cli::run(yes),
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
        Some(Command::Snippet { action }) => snippet_cli::run(action),
        Some(Command::Backup { action }) => backup_cli::run(action),
        Some(Command::AppRule { action }) => app_rule_cli::run(action),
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

#[cfg(test)]
mod tests;
