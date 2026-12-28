//! Keyboard application state, dynamic key rows, tray and test hooks.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};

#[cfg(target_os = "linux")]
use anyhow::bail;
use anyhow::{Context as _, Result, anyhow};
use gtk4 as gtk;
use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, Button, Label};
#[cfg(target_os = "linux")]
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use kibo_core::clipboard_chip::QuickChip;
use kibo_core::config::Config;
use kibo_core::layout::{KeyboardLayout, LayoutId};
use kibo_core::settings_history::SettingsHistory;
use kibo_core::suggest::WordTracker;
use kibo_platform::clipboard::{self, ClipboardBackend, ClipboardEvent};
use kibo_platform::inject::{BackendKind, ControlKey, InjectDone, InjectHandle, Modifier};
use kibo_platform::input_source::InputSource;
use kibo_platform::probe::Capabilities;
use kibo_platform::tray::{TrayCommand, TrayLabels, spawn as spawn_tray};

use crate::i18n::{Lang, Strings, strings};
pub use crate::specs::Page;
use crate::translator::{self, ProviderProbeEvent, TranslatorEvent};
pub use crate::window::{hide_window, is_shown, show_window};
#[cfg(target_os = "linux")]
use crate::x11;
use crate::{assist, rows, ui, window};

/// How a key behaves when clicked.
#[derive(Debug, Clone)]
pub enum KeyKind {
    Text(String),
    Shift,
    Modifier(Modifier),
    Control(ControlKey),
    /// A direct chord from the text-editing panel (for example Ctrl+A, or
    /// Shift+Left while selection mode is active).
    Chord {
        mods: Vec<Modifier>,
        key: ControlKey,
    },
    EditSelect,
    EditPaste,
    EditTerminal,
    Language(&'static str),
    LanguageAuto,
    /// Translation language picker: previous page of languages.
    LanguagePagePrev,
    /// Translation language picker: next page of languages.
    LanguagePageNext,
    /// Translation language picker: current page indicator (1/4).
    LanguagePageIndicator,
    /// Clipboard page toolbar: pause or resume watching.
    ClipPause,
    /// Clipboard page toolbar: clear unpinned items (two clicks confirm).
    ClipClear,
    /// Clipboard page toolbar: open the focusable clipboard manager window.
    ClipManage,
    /// Clipboard page toolbar: cycle All/Text/Links/OTP filter.
    ClipFilter,
    /// Clipboard page banner shown while saving new copies is paused; clicking resumes.
    ClipPausedBanner,
    /// Emoji page controls and items (KBoard port Phase K5 UI).
    Emoji(crate::emoji_ui::EmojiAction),
    /// Push-to-talk microphone key on the Fn page (KBoard K8).
    Voice,
    /// Dedicated new-line key under Enter (sends Shift+Enter).
    NewLine,
    /// Language-switch key beside Space when `language_beside_space` is on.
    SwitchLayout,
}

#[derive(Debug, Clone)]
pub struct KeySpec {
    pub kind: KeyKind,
    pub label: String,
}

/// A key button in the current rows, used for geometry reports in tests.
pub struct KeyWidget {
    pub row: usize,
    pub col: usize,
    pub label: String,
    pub hint: Option<String>,
    pub button: Button,
}

/// Pending undo after an autocorrect: the field holds `corrected` plus the
/// separator typed after it, so one Backspace can restore `original`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutocorrectUndo {
    pub corrected: String,
    pub original: String,
    pub created: std::time::Instant,
}

pub struct KeyboardApp {
    pub window: ApplicationWindow,
    pub rows_box: gtk::Box,
    pub mode_button: Button,
    pub emoji_button: Button,
    pub clip_button: Button,
    pub quick_button: Button,
    pub quick_clear_button: Button,
    pub fn_button: Button,
    pub edit_button: Button,
    pub phone_button: Button,
    pub translate_button: Button,
    pub bubble_box: gtk::Box,
    /// Floating popover that hosts the shared bubble box, centered above the
    /// held key (alternates, skin tones and clipboard actions all use it).
    pub bubble_popover: Option<gtk::Popover>,
    pub bubble_buttons: Vec<Button>,
    /// Key that opened the alternate popup; carries `.kibo-key-long-press`.
    pub bubble_anchor: Option<Button>,
    /// Separate translation bar window shown above the keyboard.
    pub translate_window: gtk::ApplicationWindow,
    pub translate_target: Button,
    pub translate_source: Button,
    pub translate_swap: Button,
    pub translate_consent: Button,
    pub translate_entry: gtk::Entry,
    pub translate_run: Button,
    pub translate_undo: Button,
    pub translate_close: Button,
    pub translate_provider: Button,
    pub translate_provider_popover: gtk::Popover,
    pub translate_provider_title: Label,
    pub translate_provider_rows: Vec<Button>,
    pub translate_provider_status: Label,
    pub translate_provider_check: Button,
    pub suggest_buttons: [Button; 3],
    pub lang_button: Button,
    pub settings_button: Button,
    pub hide_button: Button,
    pub status_label: Label,
    /// Top toolbar: drag area for moving the keyboard window.
    pub toolbar: gtk::Box,
    /// Suggestion strip: hidden while there are no suggestions.
    pub suggest_bar: gtk::Box,
    pub settings_window: Option<gtk::Window>,
    pub settings_marker: Option<Label>,
    pub settings_preview_css: Option<gtk::CssProvider>,
    pub settings_search: Option<gtk::SearchEntry>,
    pub settings_stack: Option<gtk::Stack>,
    pub clipboard_window: Option<gtk::Window>,
    pub style_provider: gtk::CssProvider,
    pub key_widgets: Vec<KeyWidget>,
    pub backend: BackendKind,
    pub config: Config,
    pub strings: Strings,
    /// Interface language resolved from `keyboard.language` (or the locale).
    pub lang: Lang,
    pub layout: KeyboardLayout,
    pub layout_name: String,
    /// Selected input language active in `layout` when `keyboard.input_languages`
    /// is non-empty (`None` while following the system layout).
    pub active_input_language: Option<String>,
    /// Last `keyboard.input_languages` applied by `refresh_runtime`.
    pub input_languages_applied: Vec<String>,
    /// Focusable layout editor window, if open.
    pub layout_editor_window: Option<gtk::Window>,
    pub page: Page,
    pub shift_latched: bool,
    pub shift_locked: bool,
    /// Time of the last Shift tap that latched Shift, for the 400 ms
    /// Caps Lock window (a later second tap cancels Shift instead).
    pub shift_tap: Option<std::time::Instant>,
    /// Text-editing panel: arrows select text; copy and paste use Ctrl+Shift.
    pub edit_select_mode: bool,
    pub edit_terminal_mode: bool,
    /// One-shot state for Ctrl, Alt and Super (index 0, 1, 2).
    pub mod_once: [bool; 3],
    /// Locked state for Ctrl, Alt and Super (double press).
    pub mod_locked: [bool; 3],
    pub bubble_visible: bool,
    pub bubble_key: String,
    pub bubble_options: Vec<String>,
    /// Clipboard clear waits for a second click after the first arms it.
    pub clip_clear_armed: bool,
    pub quick_chip: QuickChip,
    /// Clipboard page filter (All/Text/Links/OTP).
    pub clip_filter: kibo_core::clipboard_detect::ClipFilter,
    /// Emoji page view, page, skin tone and favorite-mode state (K5 UI).
    pub emoji_view: crate::emoji_ui::EmojiView,
    pub emoji_page: usize,
    pub emoji_skin_tone: u8,
    pub emoji_favorite_mode: bool,
    pub emoji_query_active: bool,
    pub emoji_query: String,
    /// Custom JSON key layout loaded from `keyboard.layout_file` (KBoard K3).
    pub custom_layout: Option<kibo_core::layout_json::CustomLayout>,
    /// Watches the custom layout file for edits made while Kibo runs.
    pub layout_watcher: Option<kibo_core::layout_json::LayoutWatcher>,
    /// App id of the last focused window seen by the watcher (KBoard K9).
    pub active_app: Option<String>,
    /// Per-app rule overrides from `apps` (KBoard K6).
    pub rule_layout: Option<String>,
    pub rule_suggestions: Option<bool>,
    pub rule_autocorrect: Option<bool>,
    pub injector: InjectHandle,
    pub injection_rx: Receiver<InjectDone>,
    pub injection_seq: u64,
    pub injection_tags: HashMap<u64, rows::InjectionTag>,
    pub input_source: Option<InputSource>,
    pub xid: Option<u32>,
    pub x11_pos: (i32, i32),
    pub x11_placed: bool,
    /// X11 window id and last placed position of the translation bar.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub translate_xid: Option<u32>,
    pub translate_pos: (i32, i32),
    pub translate_placed: bool,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub x11_hidden: bool,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub x11_restore_focus: Option<u32>,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub wayland_side: i32,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub wayland_bottom: i32,
    pub tray_active: bool,
    pub clip_store: kibo_core::clipboard_store::ClipboardStore,
    /// Raw text of the newest clipboard item before digit conversion (kept in
    /// memory only, for the paste conversion and clipboard restore).
    pub clipboard_raw: Option<String>,
    /// Converted text placed on the clipboard by edit-panel Paste; the restore
    /// timer only restores when this is still pending (a newer copy cancels it).
    pub clipboard_restore_pending: Option<String>,
    pub clipboard_status: Option<String>,
    pub clipboard_rx: Receiver<ClipboardEvent>,
    pub translator_open: bool,
    pub language_pick_source: bool,
    /// Current page (0-based) of the translation language picker.
    pub language_page: usize,
    pub translator_pending: bool,
    pub translator_text: String,
    pub translator_seq: u64,
    pub translator_tx: mpsc::Sender<TranslatorEvent>,
    pub translator_rx: Receiver<TranslatorEvent>,
    /// Provider availability probes run on a worker thread and report back
    /// through this channel; results are cached for the session in
    /// `provider_status` (one slot per `PROVIDERS` entry).
    pub provider_probe_tx: mpsc::Sender<ProviderProbeEvent>,
    pub provider_probe_rx: Receiver<ProviderProbeEvent>,
    /// In-flight probe: (provider id, provider+URL scope). Results from a
    /// probe whose scope was cleared by a URL change are ignored.
    pub provider_probe_pending: Option<(String, String)>,
    pub provider_status: Vec<Option<Result<(), String>>>,
    /// Last translations (LRU, memory only) and 429 backoff per provider and
    /// resolved server URL.
    pub translator_cache: kibo_core::translate_ext::TranslationCache,
    pub translator_rates: HashMap<String, kibo_core::translate_ext::RateLimit>,
    /// Last inserted translation as (input, result), for the undo button.
    pub translator_preview: kibo_core::translate_ext::TranslationPreview,
    /// When the preview was inserted; Undo only works for a short window.
    pub translator_preview_at: Option<std::time::Instant>,
    /// Set to stop the running request (edit, close, swap, new request).
    pub translator_cancel: Arc<AtomicBool>,
    /// Focused app id when the running request started (window identity).
    pub translator_target_window: Option<String>,
    pub tracker: WordTracker,
    /// Sentence state, double-space period and capitalization (KBoard port K2).
    pub typing_aid: kibo_core::typing::TypingAid,
    /// Last completed word, used for opt-in next-word predictions.
    pub last_word: String,
    /// Word before `last_word`, for trigram next-word predictions.
    pub prev_word: String,
    pub suggestions: Vec<String>,
    /// Cached personal dictionary words and usage counts, reloaded only when
    /// their files change (checked by metadata, not by reading the files).
    pub personal_cache: Vec<String>,
    pub personal_stamp: Option<(u64, i64, i64, u64)>,
    pub usage_cache: kibo_core::usage::Usage,
    pub usage_stamp: Option<(u64, i64, i64, u64)>,
    /// Pending undo of the last autocorrect: one immediate Backspace restores
    /// the typed word and removes the separator that triggered the fix.
    pub autocorrect_undo: Option<AutocorrectUndo>,
    /// Voice input state (recording, transcription worker channel).
    pub voice: crate::voice_ui::VoiceState,
    /// Clicks on letter keys are ignored until this instant after a swipe.
    pub swipe_suppress_until: Option<std::time::Instant>,
    /// Pointer trail drawn over the keys while a swipe typing drag is active.
    pub swipe_trail: crate::swipe_ui::SwipeTrail,
    /// True after the gamepad reader thread was started once.
    pub gamepad_started: bool,
    /// True while the gamepad reader is connected (runtime state only).
    pub gamepad_active: bool,
    /// Previous configs for settings undo (newest last, capped at 20).
    pub settings_undo: SettingsHistory,
    pub test_io: bool,
    pub tray_rx: Receiver<TrayCommand>,
}

/// Escape a value for a `key="value"` log field.
pub fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\n', '\r'], " ")
}

pub(crate) fn codepoints(text: &str) -> String {
    text.chars()
        .map(|ch| format!("U+{:04X}", ch as u32))
        .collect::<Vec<_>>()
        .join(",")
}

fn resolve_initial_layout(config: &Config) -> Result<(KeyboardLayout, String, Option<String>)> {
    if let Some(first) = config.keyboard.input_languages.first() {
        let id = LayoutId::from_input_code(first).unwrap_or_else(|| LayoutId::new(first.clone()));
        match KeyboardLayout::load(id) {
            Ok(layout) => return Ok((layout, first.clone(), Some(first.clone()))),
            Err(err) => {
                eprintln!(
                    "kibo: input language '{first}' failed: {err:#}; trying the system layout"
                );
            }
        }
    }
    if let Some(name) = &config.keyboard.layout_override {
        let id = LayoutId::from_input_code(name).unwrap_or_else(|| LayoutId::new(name.clone()));
        match KeyboardLayout::load(id) {
            Ok(layout) => return Ok((layout, name.clone(), None)),
            Err(err) => {
                eprintln!("kibo: layout_override '{name}' failed: {err:#}; using the system layout")
            }
        }
    }
    let mut system_name: Option<String> = None;
    if let Some(source) = InputSource::detect() {
        match source.active_layout() {
            Ok(name) if !name.is_empty() => system_name = Some(name),
            Ok(_) => {}
            Err(err) => eprintln!("kibo: cannot read the active layout: {err:#}"),
        }
    }
    if let Some(name) = &system_name {
        match LayoutId::from_system_name(name) {
            Some(id) => match KeyboardLayout::load(id) {
                Ok(layout) => return Ok((layout, name.clone(), None)),
                Err(err) => eprintln!("kibo: cannot load layout '{name}': {err:#}"),
            },
            None => eprintln!("kibo: system layout '{name}' is not mapped; showing 'us'"),
        }
    }
    let layout = KeyboardLayout::load(LayoutId::us()).context("cannot load the 'us' XKB layout")?;
    Ok((layout, system_name.unwrap_or_else(|| "us".into()), None))
}

fn is_arabic_script(ch: char) -> bool {
    matches!(ch as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

static WARMED_ENGLISH: AtomicBool = AtomicBool::new(false);
static WARMED_ARABIC: AtomicBool = AtomicBool::new(false);

/// Which script tables a set of key texts needs: `(arabic, latin)`. Other
/// alphabetic scripts use the English tables, the only Latin/other tables
/// Kibo ships.
fn scripts_in_texts<'a>(texts: impl Iterator<Item = &'a str>) -> (bool, bool) {
    let mut arabic = false;
    let mut latin = false;
    for text in texts {
        for ch in text.chars() {
            if is_arabic_script(ch) {
                arabic = true;
            } else if ch.is_alphabetic() {
                latin = true;
            }
        }
    }
    (arabic, latin)
}

fn warm_language(arabic: bool) {
    let warmed = if arabic {
        &WARMED_ARABIC
    } else {
        &WARMED_ENGLISH
    };
    if warmed.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("kibo-freq-warm".into())
        .spawn(move || {
            if arabic {
                kibo_core::freq::warm_arabic();
            } else {
                kibo_core::freq::warm_english();
            }
        });
    if spawned.is_err() {
        // Thread creation failed: load synchronously rather than leaving the
        // tables cold on the first keystroke.
        warmed.store(false, Ordering::Release);
        if arabic {
            kibo_core::freq::warm_arabic();
        } else {
            kibo_core::freq::warm_english();
        }
    }
}

/// Warm only the frequency and n-gram tables of the active script, on a
/// worker thread so presenting the keyboard never waits for data parsing.
/// Each language is parsed once; the other language stays unloaded until a
/// layout switch needs it, saving startup time and memory. When a custom
/// layout is active, its own rows decide the script (mixing scripts warms
/// both).
pub(crate) fn warm_for_layout(st: &KeyboardApp) {
    if let Some(layout) = &st.custom_layout {
        let (arabic, latin) =
            scripts_in_texts(layout.rows.iter().flatten().map(|key| key.text.as_str()));
        if arabic {
            warm_language(true);
        }
        if latin || !arabic {
            warm_language(false);
        }
        return;
    }
    warm_language(st.layout.id().is_arabic_script());
}

/// Load one input language from `keyboard.input_languages` into the rows.
pub(crate) fn load_input_layout(st: &mut KeyboardApp, code: &str) -> bool {
    let id = LayoutId::from_input_code(code).unwrap_or_else(|| LayoutId::new(code.to_string()));
    match KeyboardLayout::load(id) {
        Ok(layout) => {
            st.layout = layout;
            st.layout_name = code.to_string();
            st.active_input_language = Some(code.to_string());
            warm_for_layout(st);
            st.break_word();
            st.emit(&format!(
                "KIBO layout switched name=\"{}\" xkb={} via=\"input_languages\"",
                escape(code),
                code
            ));
            true
        }
        Err(err) => {
            let msg = format!("{}: {code}", st.strings.layout_load_failed);
            st.set_status(&msg);
            st.emit(&format!(
                "KIBO layout switch_failed error=\"{}\"",
                escape(&format!("{err:#}"))
            ));
            false
        }
    }
}

/// Restore the base layout when no app rule applies: the active selected
/// input language first, then `layout_override`, then the system layout,
/// then `us`. Used when a rule ends or input languages are cleared.
pub(crate) fn restore_base_layout(st: &mut KeyboardApp) -> bool {
    if !st.config.keyboard.input_languages.is_empty() {
        let selected = &st.config.keyboard.input_languages;
        let code = st
            .active_input_language
            .clone()
            .filter(|code| selected.contains(code))
            .unwrap_or_else(|| selected[0].clone());
        return load_input_layout(st, &code);
    }
    st.active_input_language = None;
    if let Some(name) = st.config.keyboard.layout_override.clone()
        && let Ok(layout) = KeyboardLayout::load(
            LayoutId::from_input_code(&name).unwrap_or_else(|| LayoutId::new(name.clone())),
        )
    {
        st.layout = layout;
        st.layout_name = name;
        warm_for_layout(st);
        return true;
    }
    if let Some(source) = st.input_source
        && let Ok(name) = source.active_layout()
        && let Some(id) = LayoutId::from_system_name(&name)
        && let Ok(layout) = KeyboardLayout::load(id)
    {
        st.layout = layout;
        st.layout_name = name;
        warm_for_layout(st);
        return true;
    }
    if let Ok(layout) = KeyboardLayout::load(LayoutId::us()) {
        st.layout = layout;
        st.layout_name = "us".to_string();
        warm_for_layout(st);
        return true;
    }
    false
}

/// Apply `keyboard.input_languages`: keep the current selected language when
/// it is still in the list, otherwise load the first; an empty list restores
/// the system/override layout. Logs the new state.
pub(crate) fn apply_input_languages(st: &mut KeyboardApp) -> bool {
    let selected = st.config.keyboard.input_languages.clone();
    let ok = if selected.is_empty() {
        restore_base_layout(st)
    } else {
        let keep = st
            .active_input_language
            .clone()
            .filter(|code| selected.contains(code))
            .unwrap_or_else(|| selected[0].clone());
        load_input_layout(st, &keep)
    };
    let active = st
        .active_input_language
        .clone()
        .unwrap_or_else(|| "system".to_string());
    st.emit(&format!(
        "KIBO layout input_languages=\"{}\" active=\"{}\" applied={}",
        escape(&selected.join(",")),
        escape(&active),
        u8::from(ok)
    ));
    ok
}

/// Apply runtime-only keyboard settings from `st.config`: the custom layout
/// watcher (`keyboard.layout_file`) and the window direction (`keyboard.rtl_ui`).
/// Called at startup and after every settings change or undo, so `kibo set
/// layout_file ...` and `kibo set rtl_ui on|off` take effect at once.
/// Toolbar and bottom-row language keys: switch the system layout and reset
/// the typed word and page exactly as the toolbar button always did.
pub(crate) fn switch_language_from_ui(state: &Rc<RefCell<KeyboardApp>>) {
    let changed = state.borrow_mut().switch_layout();
    if changed {
        // Another layout means another language: end the tracked word
        // so a stale suggestion can never be typed into it.
        let mut app = state.borrow_mut();
        app.break_word();
        app.page = Page::Letters;
        app.language_pick_source = false;
        drop(app);
        rows::rebuild_rows(state);
    }
}

/// Label and tooltip shared by the toolbar language chip and the bottom-row
/// language key: layout badge (`AR ⇄`) or the custom-layout badge.
pub(crate) fn layout_switch_state(st: &KeyboardApp) -> (String, &'static str) {
    if st.custom_layout.is_some() {
        (
            st.strings.custom_layout_badge.to_string(),
            st.strings.custom_layout_switch_blocked,
        )
    } else {
        (
            format!("{} ⇄", st.layout.id().short_label()),
            st.strings.switch_layout,
        )
    }
}

pub(crate) fn refresh_runtime(st: &mut KeyboardApp) {
    let wanted = st
        .config
        .keyboard
        .layout_file
        .clone()
        .map(std::path::PathBuf::from);
    let changed = match (&st.layout_watcher, &wanted) {
        (Some(watcher), Some(path)) => watcher.path() != path.as_path(),
        (None, None) => false,
        _ => true,
    };
    if changed {
        st.layout_watcher = wanted.map(kibo_core::layout_json::LayoutWatcher::new);
        let mut error: Option<String> = None;
        if let Some(watcher) = st.layout_watcher.as_mut() {
            watcher.reload_if_changed();
            error = watcher.error().map(str::to_string);
        }
        if let Some(err) = error {
            st.emit(&format!("KIBO layout custom error=\"{}\"", escape(&err)));
        }
        st.custom_layout = st
            .layout_watcher
            .as_mut()
            .and_then(|w| w.current().cloned());
        warm_for_layout(st);
        st.break_word();
    }
    if st.input_languages_applied != st.config.keyboard.input_languages {
        apply_input_languages(st);
        st.input_languages_applied = st.config.keyboard.input_languages.clone();
    }
    let effective = Lang::resolve(&st.config.keyboard.language);
    if st.lang != effective {
        crate::settings::apply_language(st);
    }
    let rtl = st.lang.is_rtl() && st.config.keyboard.rtl_ui;
    let direction = if rtl {
        gtk::TextDirection::Rtl
    } else {
        gtk::TextDirection::Ltr
    };
    st.window.set_direction(direction);
    st.translate_window.set_direction(direction);
    if let Some(window) = &st.settings_window {
        window.set_direction(direction);
    }
    if let Some(window) = &st.clipboard_window {
        window.set_direction(direction);
    }
    if let Some(window) = &st.layout_editor_window {
        window.set_direction(direction);
    }
}

pub(crate) fn monitor_geometry() -> Option<gtk::gdk::Rectangle> {
    let display = gtk::gdk::Display::default()?;
    let monitor = display
        .monitors()
        .item(0)
        .and_then(|m| m.downcast::<gtk::gdk::Monitor>().ok())?;
    Some(monitor.geometry())
}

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

        let shell = ui::build_shell(application, &strings);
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
        let (translator_tx, translator_rx) = mpsc::channel();
        let (provider_probe_tx, provider_probe_rx) = mpsc::channel();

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
            bar.set_namespace(Some("kibo-translate"));
            bar.set_layer(Layer::Top);
            bar.set_keyboard_mode(KeyboardMode::None);
            bar.set_anchor(Edge::Left, true);
            bar.set_anchor(Edge::Right, false);
            bar.set_anchor(Edge::Bottom, true);
            bar.set_anchor(Edge::Top, false);
            bar.set_exclusive_zone(0);
            bar.set_margin(Edge::Left, margins.0);
            bar.set_margin(Edge::Bottom, margins.1);
        }

        let input_languages_applied = config.keyboard.input_languages.clone();
        let state = Rc::new(RefCell::new(KeyboardApp {
            window: shell.window,
            rows_box: shell.rows_box,
            mode_button: shell.mode_button,
            emoji_button: shell.emoji_button,
            clip_button: shell.clip_button,
            quick_button: shell.quick_button,
            quick_clear_button: shell.quick_clear_button,
            fn_button: shell.fn_button,
            edit_button: shell.edit_button,
            phone_button: shell.phone_button,
            translate_button: shell.translate_button,
            bubble_box: shell.bubble_box,
            bubble_popover: None,
            bubble_buttons: Vec::new(),
            bubble_anchor: None,
            translate_window: shell.translate_window,
            translate_target: shell.translate_target,
            translate_source: shell.translate_source,
            translate_swap: shell.translate_swap,
            translate_consent: shell.translate_consent,
            translate_entry: shell.translate_entry,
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
            page: Page::Letters,
            shift_latched: false,
            shift_locked: false,
            shift_tap: None,
            edit_select_mode: false,
            edit_terminal_mode: false,
            mod_once: [false; 3],
            mod_locked: [false; 3],
            bubble_visible: false,
            bubble_key: String::new(),
            bubble_options: Vec::new(),
            clip_clear_armed: false,
            quick_chip: QuickChip::new(),
            clip_filter: kibo_core::clipboard_detect::ClipFilter::All,
            emoji_view: crate::emoji_ui::EmojiView::Category("smileys".into()),
            emoji_page: 0,
            emoji_skin_tone: 0,
            emoji_favorite_mode: false,
            emoji_query_active: false,
            emoji_query: String::new(),
            custom_layout: None,
            layout_watcher: None,
            active_app: None,
            rule_layout: None,
            rule_suggestions: None,
            rule_autocorrect: None,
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
            wayland_side: margins.0,
            wayland_bottom: margins.1,
            tray_active,
            clip_store: kibo_core::clipboard_store::clipboard_path()
                .map(|path| kibo_core::clipboard_store::ClipboardStore::load(&path))
                .unwrap_or_default(),
            clipboard_raw: None,
            clipboard_restore_pending: None,
            clipboard_status: None,
            clipboard_rx,
            translator_open: false,
            language_pick_source: false,
            language_page: 0,
            translator_pending: false,
            translator_text: String::new(),
            translator_seq: 0,
            translator_tx,
            translator_rx,
            provider_probe_tx,
            provider_probe_rx,
            provider_probe_pending: None,
            provider_status: vec![None; kibo_core::translate::PROVIDERS.len()],
            translator_cache: kibo_core::translate_ext::TranslationCache::with_default_capacity(),
            translator_rates: HashMap::new(),
            translator_preview: kibo_core::translate_ext::TranslationPreview::default(),
            translator_preview_at: None,
            translator_cancel: Arc::new(AtomicBool::new(false)),
            translator_target_window: None,
            tracker: WordTracker::new(),
            typing_aid: kibo_core::typing::TypingAid::new(),
            last_word: String::new(),
            prev_word: String::new(),
            suggestions: Vec::new(),
            personal_cache: Vec::new(),
            personal_stamp: None,
            usage_cache: kibo_core::usage::Usage::default(),
            usage_stamp: None,
            autocorrect_undo: None,
            voice: crate::voice_ui::new_state(),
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
            state.borrow().mode_button.connect_clicked(move |_| {
                let target = if st.borrow().page == Page::Symbols {
                    Page::Letters
                } else {
                    Page::Symbols
                };
                if st.borrow_mut().set_page(target) {
                    rows::rebuild_rows(&st);
                }
            });
        }
        {
            let st = Rc::clone(&state);
            state.borrow().emoji_button.connect_clicked(move |_| {
                let target = if st.borrow().page == Page::Emoji {
                    Page::Letters
                } else {
                    Page::Emoji
                };
                if st.borrow_mut().set_page(target) {
                    rows::rebuild_rows(&st);
                }
            });
        }
        {
            let st = Rc::clone(&state);
            state.borrow().clip_button.connect_clicked(move |_| {
                let target = if st.borrow().page == Page::Clipboard {
                    Page::Letters
                } else {
                    Page::Clipboard
                };
                if st.borrow_mut().set_page(target) {
                    rows::rebuild_rows(&st);
                }
            });
        }
        {
            let st = Rc::clone(&state);
            state
                .borrow()
                .quick_button
                .connect_clicked(move |_| crate::clipboard::quick_paste(&st));
        }
        {
            let st = Rc::clone(&state);
            state
                .borrow()
                .quick_clear_button
                .connect_clicked(move |_| crate::clipboard::dismiss_quick(&st));
        }
        {
            let st = Rc::clone(&state);
            state.borrow().fn_button.connect_clicked(move |_| {
                let target = if st.borrow().page == Page::Function {
                    Page::Letters
                } else {
                    Page::Function
                };
                if st.borrow_mut().set_page(target) {
                    rows::rebuild_rows(&st);
                }
            });
        }
        {
            let st = Rc::clone(&state);
            state.borrow().edit_button.connect_clicked(move |_| {
                let target = if st.borrow().page == Page::Edit {
                    Page::Letters
                } else {
                    Page::Edit
                };
                if st.borrow_mut().set_page(target) {
                    rows::rebuild_rows(&st);
                }
            });
        }
        {
            let st = Rc::clone(&state);
            state.borrow().phone_button.connect_clicked(move |_| {
                let target = if st.borrow().page == Page::Phone {
                    Page::Letters
                } else {
                    Page::Phone
                };
                if st.borrow_mut().set_page(target) {
                    rows::rebuild_rows(&st);
                }
            });
        }
        translator::wire(&state);
        assist::wire(&state);
        window::attach_drag(&state);
        window::spawn_height_anchor(&state);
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
                    Err(err) => eprintln!("kibo: cannot read the X11 window id: {err:#}"),
                });
            let st_map = Rc::clone(&state);
            state
                .borrow()
                .window
                .connect_map(move |_| window::on_x11_map(&st_map));
            let st_bar_realize = Rc::clone(&state);
            state.borrow().translate_window.connect_realize(move |win| {
                match x11::x11_window_id(win) {
                    Ok(xid) => st_bar_realize.borrow_mut().translate_xid = Some(xid),
                    Err(err) => eprintln!("kibo: cannot read the translation bar X11 id: {err:#}"),
                }
            });
            let st_bar_map = Rc::clone(&state);
            state
                .borrow()
                .translate_window
                .connect_map(move |_| translator::on_bar_map(&st_bar_map));
        }

        window::spawn_tray_poller(&state, application);
        crate::clipboard::spawn_expiry_timer(&state);
        crate::gamepad_ui::start(&state);
        if test_io {
            window::spawn_stdin_poller(&state, application);
        }

        rows::rebuild_rows(&state);
        {
            let st = state.borrow();
            println!(
                "KIBO ready backend={} layout={} layout_name=\"{}\" tray={} input_source=\"{}\" clipboard={clipboard_label}",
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
                "KIBO config warnings={} fields={}",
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
            println!("KIBO minimized tray=registered");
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

    /// Show a status message, or hide the status line for an empty message
    /// so it never reserves an empty strip under the toolbar.
    pub fn set_status(&mut self, text: &str) {
        if text.is_empty() {
            self.status_label.set_label("");
            self.status_label.set_visible(false);
        } else {
            self.status_label.set_label(text);
            self.status_label.set_visible(true);
        }
    }

    /// Update the first-use network-translation consent card visibility.
    pub fn refresh_translate_consent(&mut self) {
        let show = self.translator_open && !self.config.translation.network_consent;
        self.translate_consent.set_visible(show);
    }

    /// Stop the action being typed and drop queued actions (hide and quit).
    pub fn cancel_injection(&mut self) {
        self.injector.cancel();
    }

    /// True when the Shift level is active (one-shot or Caps Lock).
    pub fn shift_active(&self) -> bool {
        self.shift_latched || self.shift_locked
    }

    /// Suggestions are on and the focused app rule does not turn them off.
    pub fn suggestions_enabled(&self) -> bool {
        self.config.keyboard.suggestions && self.rule_suggestions != Some(false)
    }

    /// Autocorrect is on and the focused app rule does not turn it off.
    pub fn autocorrect_enabled(&self) -> bool {
        self.config.keyboard.autocorrect && self.rule_autocorrect != Some(false)
    }

    pub(crate) fn mod_slot(modifier: Modifier) -> Option<usize> {
        match modifier {
            Modifier::Ctrl => Some(0),
            Modifier::Alt => Some(1),
            Modifier::Super => Some(2),
            Modifier::Shift => None,
        }
    }

    /// 0 = off, 1 = one-shot, 2 = locked.
    pub fn modifier_state(&self, modifier: Modifier) -> u8 {
        match Self::mod_slot(modifier) {
            Some(slot) => {
                if self.mod_locked[slot] {
                    2
                } else if self.mod_once[slot] {
                    1
                } else {
                    0
                }
            }
            None => {
                if self.shift_locked {
                    2
                } else if self.shift_latched {
                    1
                } else {
                    0
                }
            }
        }
    }

    /// Active modifiers in chord order (Ctrl, Alt, Shift, Super).
    pub fn active_modifiers(&self) -> Vec<Modifier> {
        let mut mods = Vec::new();
        if self.modifier_state(Modifier::Ctrl) > 0 {
            mods.push(Modifier::Ctrl);
        }
        if self.modifier_state(Modifier::Alt) > 0 {
            mods.push(Modifier::Alt);
        }
        if self.shift_active() {
            mods.push(Modifier::Shift);
        }
        if self.modifier_state(Modifier::Super) > 0 {
            mods.push(Modifier::Super);
        }
        mods
    }

    /// Clear the one-shot modifiers after a key or chord was used.
    pub fn clear_oneshot_modifiers(&mut self) {
        self.shift_latched = false;
        self.shift_tap = None;
        self.mod_once = [false; 3];
    }

    /// Clear every modifier (hide and close must not leave one stuck).
    pub fn clear_modifiers(&mut self) {
        self.shift_latched = false;
        self.shift_locked = false;
        self.shift_tap = None;
        self.mod_once = [false; 3];
        self.mod_locked = [false; 3];
    }

    /// Clear the popup state and detach the shared popover (page switch, hide,
    /// release and placement failure all share this one path).
    pub(crate) fn reset_bubble(&mut self) {
        if let Some(anchor) = self.bubble_anchor.take() {
            anchor.remove_css_class("kibo-key-long-press");
        }
        self.bubble_visible = false;
        self.bubble_key.clear();
        self.bubble_options.clear();
        self.bubble_buttons.clear();
        while let Some(child) = self.bubble_box.first_child() {
            self.bubble_box.remove(&child);
        }
        self.bubble_box.set_can_target(true);
        // Close the floating popup that hosted the bubble and detach it so the
        // same bubble box can be reused for the next key.
        if let Some(popover) = self.bubble_popover.take() {
            popover.popdown();
            popover.set_child(None::<&gtk::Widget>);
            popover.unparent();
        }
        self.bubble_box.set_visible(false);
    }

    pub(crate) fn emit(&self, line: &str) {
        println!("{line}");
    }

    /// True when keyboard digit keys use Arabic-Indic digits: the user chose
    /// `keyboard.digit_style = arabic` and the active layout is Arabic-script.
    /// When a custom layout is active it overrides the system/XKB layout, so
    /// its own letters decide; otherwise Arabic, Persian and Urdu do.
    pub fn digits_are_arabic(&self) -> bool {
        if self.config.keyboard.digit_style != kibo_core::config::DIGIT_STYLE_ARABIC {
            return false;
        }
        if let Some(layout) = &self.custom_layout {
            return layout
                .rows
                .iter()
                .flatten()
                .any(|key| key.text.chars().any(is_arabic_script));
        }
        self.layout.id().is_arabic_script()
    }

    /// Switch the visible key page; returns true when it changed.
    pub fn set_page(&mut self, page: Page) -> bool {
        if self.page == page {
            return false;
        }
        // Reload the persistent history when opening the clipboard page so
        // changes made by `kibo clipboard ...` apply without a restart.
        if page == Page::Clipboard
            && let Some(path) = kibo_core::clipboard_store::clipboard_path()
        {
            // Keep memory-only unpinned items while offline CLI edits apply.
            self.clip_store.reload_keep_session(&path);
        }
        if page != Page::Letters {
            // Leaving the query input ends an unfinished emoji search.
            self.emoji_query_active = false;
            self.emoji_query.clear();
        }
        if page != Page::Emoji {
            // Favorite mode is scoped to the emoji page.
            self.emoji_favorite_mode = false;
        }
        if page != Page::Function
            && let Some(recording) = self.voice.recording.take()
        {
            // Leaving the Fn page abandons an unfinished recording; the
            // temporary WAV is removed and nothing is transcribed.
            if let Ok(path) = recording.finish() {
                let _ = std::fs::remove_file(path);
            }
            self.voice.busy = false;
            self.emit("KIBO voice cancel reason=page_change");
        }
        if page != Page::Function && self.voice.busy {
            // A transcription already running is not aborted; it still
            // inserts its transcript when whisper-cli finishes.
            self.emit("KIBO voice pending page_change=1");
        }
        self.page = page;
        // A page switch ends the word being tracked for suggestions.
        self.break_word();
        if page != Page::Letters {
            self.shift_latched = false;
            self.shift_tap = None;
        }
        // Ctrl, Alt and Super live on the Fn page; keep their one-shot state
        // across page switches so a chord can finish with a letter key.
        self.clip_clear_armed = false;
        self.reset_bubble();
        if page != Page::Languages {
            self.language_pick_source = false;
            self.language_page = 0;
        }
        if page != Page::Edit {
            self.edit_select_mode = false;
            self.edit_terminal_mode = false;
        }
        let msg = match page {
            Page::Clipboard => {
                if let Some(err) = &self.clipboard_status {
                    format!("{}: {err}", self.strings.clipboard_watch_failed)
                } else if self.clip_store.is_empty() {
                    self.strings.clipboard_empty.to_string()
                } else {
                    String::new()
                }
            }
            _ => String::new(),
        };
        self.set_status(&msg);
        true
    }

    /// Switch the system input layout through the adapter and update the rows.
    /// End the tracked word and forget any pending autocorrect undo.
    pub fn break_word(&mut self) {
        self.tracker.on_break();
        self.autocorrect_undo = None;
        self.typing_aid.reset_sentence();
        self.last_word.clear();
        self.prev_word.clear();
    }

    pub fn switch_layout(&mut self) -> bool {
        // A custom layout replaces the language rows, so switching the system
        // or selected language would change only the badge, not the keys.
        // Refuse with a clear message until the custom layout is cleared.
        if self.custom_layout.is_some() {
            let msg = self.strings.custom_layout_switch_blocked.to_string();
            self.set_status(&msg);
            self.emit("KIBO layout switch_failed error=\"custom layout active\"");
            return false;
        }
        // With selected input languages, the language key cycles that list
        // locally instead of asking the desktop input-source adapter.
        let selected = self.config.keyboard.input_languages.clone();
        if !selected.is_empty() {
            if selected.len() == 1 {
                let name = selected[0].clone();
                let msg = format!("{} ({name})", self.strings.single_layout);
                self.set_status(&msg);
                self.emit(&format!(
                    "KIBO layout switch_failed error=\"single language\" name=\"{}\"",
                    escape(&name)
                ));
                return false;
            }
            let current = self
                .active_input_language
                .clone()
                .unwrap_or_else(|| self.layout.id().name.clone());
            let index = selected
                .iter()
                .position(|code| code == &current)
                .unwrap_or(0);
            let next_code = selected[(index + 1) % selected.len()].clone();
            let ok = load_input_layout(self, &next_code);
            if ok {
                self.set_status("");
            }
            return ok;
        }
        let Some(source) = self.input_source else {
            self.set_status(self.strings.no_input_source);
            self.emit("KIBO layout switch_failed error=\"no input source adapter\"");
            return false;
        };
        match source.next_layout() {
            Ok((from, to)) if from == to => {
                let msg = format!("{} ({to})", self.strings.single_layout);
                self.set_status(&msg);
                self.emit(&format!(
                    "KIBO layout switch_failed error=\"single layout\" name=\"{}\"",
                    escape(&to)
                ));
                false
            }
            Ok((_, name)) => {
                let Some(id) = LayoutId::from_system_name(&name) else {
                    let msg = format!("{}: {name}", self.strings.unsupported_layout);
                    self.set_status(&msg);
                    self.emit(&format!(
                        "KIBO layout switch_failed error=\"unsupported layout '{}'\"",
                        escape(&name)
                    ));
                    return false;
                };
                match KeyboardLayout::load(id.clone()) {
                    Ok(layout) => {
                        self.layout = layout;
                        self.layout_name = name;
                        warm_for_layout(self);
                        self.set_status("");
                        self.emit(&format!(
                            "KIBO layout switched name=\"{}\" xkb={} via=\"{}\"",
                            escape(&self.layout_name),
                            id.name,
                            source.describe()
                        ));
                        true
                    }
                    Err(err) => {
                        let msg = format!("{}: {err:#}", self.strings.layout_load_failed);
                        self.set_status(&msg);
                        self.emit(&format!(
                            "KIBO layout switch_failed error=\"{}\"",
                            escape(&format!("{err:#}"))
                        ));
                        false
                    }
                }
            }
            Err(err) => {
                let msg = format!("{}: {err:#}", self.strings.layout_switch_failed);
                self.set_status(&msg);
                self.emit(&format!(
                    "KIBO layout switch_failed error=\"{}\"",
                    escape(&format!("{err:#}"))
                ));
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_in_texts_distinguishes_arabic_latin_and_mixed() {
        assert_eq!(scripts_in_texts(["ض", "س"].into_iter()), (true, false));
        assert_eq!(scripts_in_texts(["a", "b"].into_iter()), (false, true));
        assert_eq!(scripts_in_texts(["a", "ب"].into_iter()), (true, true));
        assert_eq!(scripts_in_texts(["1", "?"].into_iter()), (false, false));
    }
}
