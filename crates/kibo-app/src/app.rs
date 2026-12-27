//! Keyboard application state, dynamic key rows, tray and test hooks.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};

use anyhow::{Context as _, Result, anyhow, bail};
use gtk4 as gtk;
use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, Button, Label};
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
use kibo_platform::tray::{TrayCommand, spawn as spawn_tray};

use crate::i18n::{Lang, Strings, strings};
pub use crate::specs::Page;
use crate::translator::{self, TranslatorEvent};
pub use crate::window::{hide_window, is_shown, show_window};
use crate::{assist, rows, ui, window, x11};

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
    pub translate_button: Button,
    pub bubble_box: gtk::Box,
    pub bubble_buttons: Vec<Button>,
    pub translate_box: gtk::Box,
    pub translate_target: Button,
    pub translate_source: Button,
    pub translate_swap: Button,
    pub translate_text: Label,
    pub translate_run: Button,
    pub translate_close: Button,
    pub suggest_buttons: [Button; 3],
    pub lang_button: Button,
    pub settings_button: Button,
    pub hide_button: Button,
    pub status_label: Label,
    pub grip: gtk::Box,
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
    pub layout: KeyboardLayout,
    pub layout_name: String,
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
    pub injector: InjectHandle,
    pub injection_rx: Receiver<InjectDone>,
    pub injection_seq: u64,
    pub injection_tags: HashMap<u64, rows::InjectionTag>,
    pub input_source: Option<InputSource>,
    pub xid: Option<u32>,
    pub x11_pos: (i32, i32),
    pub x11_placed: bool,
    pub x11_hidden: bool,
    pub x11_restore_focus: Option<u32>,
    pub wayland_side: i32,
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
    pub translator_pending: bool,
    pub translator_text: String,
    pub translator_seq: u64,
    pub translator_tx: mpsc::Sender<TranslatorEvent>,
    pub translator_rx: Receiver<TranslatorEvent>,
    pub tracker: WordTracker,
    /// Sentence state, double-space period and capitalization (KBoard port K2).
    pub typing_aid: kibo_core::typing::TypingAid,
    /// Last completed word, used for opt-in next-word predictions.
    pub last_word: String,
    /// Word before `last_word`, for trigram next-word predictions.
    pub prev_word: String,
    pub suggestions: Vec<String>,
    /// Pending undo of the last autocorrect: one immediate Backspace restores
    /// the typed word and removes the separator that triggered the fix.
    pub autocorrect_undo: Option<AutocorrectUndo>,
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

fn resolve_initial_layout(config: &Config) -> Result<(KeyboardLayout, String)> {
    if let Some(name) = &config.keyboard.layout_override {
        match KeyboardLayout::load(LayoutId::new(name.clone())) {
            Ok(layout) => return Ok((layout, name.clone())),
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
                Ok(layout) => return Ok((layout, name.clone())),
                Err(err) => eprintln!("kibo: cannot load layout '{name}': {err:#}"),
            },
            None => eprintln!("kibo: system layout '{name}' is not mapped; showing 'us'"),
        }
    }
    let layout = KeyboardLayout::load(LayoutId::us()).context("cannot load the 'us' XKB layout")?;
    Ok((layout, system_name.unwrap_or_else(|| "us".into())))
}

fn monitor_geometry() -> Option<gtk::gdk::Rectangle> {
    let display = gtk::gdk::Display::default()?;
    let monitor = display
        .monitors()
        .item(0)
        .and_then(|m| m.downcast::<gtk::gdk::Monitor>().ok())?;
    Some(monitor.geometry())
}

pub(crate) fn x11_position(width: i32, height: i32, bottom_margin: i32) -> (i32, i32) {
    match monitor_geometry() {
        Some(area) => (
            area.x() + (area.width() - width) / 2,
            area.y() + area.height() - height - bottom_margin,
        ),
        None => (40, 40),
    }
}

impl KeyboardApp {
    /// Build the window, connect the injection backend and present the keyboard.
    pub fn create(application: &Application, test_io: bool) -> Result<Rc<RefCell<Self>>> {
        let caps = Capabilities::detect();
        let choice = caps.backend();
        let kind = choice
            .kind
            .ok_or_else(|| anyhow!("key injection is {}: {}", choice.status, choice.detail))?;
        if kind == BackendKind::WaylandVkbd && !caps.wayland.as_ref().is_some_and(|w| w.layer_shell)
        {
            bail!(
                "Wayland session offers virtual-keyboard-v1 but no wlr-layer-shell-v1; \
                 Kibo needs layer-shell for its no-focus overlay"
            );
        }

        // Connect the backend first: on a headless compositor the virtual
        // keyboard creates the seat keyboard that the layout is read from.
        let (injector, injection_rx) = InjectHandle::spawn(kind)
            .with_context(|| format!("cannot start {} key injection", kind.label()))?;

        let (config, config_warnings) = Config::load_report();
        let lang = Lang::detect();
        let strings = strings(lang);
        let (layout, layout_name) = resolve_initial_layout(&config)?;

        let shell = ui::build_shell(application, &strings);
        let input_source = InputSource::detect();
        let (tray_tx, tray_rx) = mpsc::channel();
        let tray_active = spawn_tray(tray_tx, layout.id().short_label());
        let clipboard_backend = clipboard::choose(kind, caps.wayland.as_ref(), caps.x11.as_ref());
        let clipboard_label = clipboard_backend
            .map(ClipboardBackend::label)
            .unwrap_or("unavailable");
        let (clipboard_tx, clipboard_rx) = mpsc::channel();
        if let Some(backend) = clipboard_backend {
            clipboard::spawn(backend, clipboard_tx);
        }
        let (translator_tx, translator_rx) = mpsc::channel();

        // On X11, remember which window had focus so it can be re-activated
        // after the keyboard maps with its no-focus hints (openbox focusNew
        // gives the new window focus once before the hints are applied).
        let previous_active = if kind == BackendKind::X11Xtest {
            x11::active_window()
        } else {
            None
        };
        let margins = (config.keyboard.side_margin, config.keyboard.bottom_margin);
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
        }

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
            translate_button: shell.translate_button,
            bubble_box: shell.bubble_box,
            bubble_buttons: Vec::new(),
            translate_box: shell.translate_box,
            translate_target: shell.translate_target,
            translate_source: shell.translate_source,
            translate_swap: shell.translate_swap,
            translate_text: shell.translate_text,
            translate_run: shell.translate_run,
            translate_close: shell.translate_close,
            suggest_buttons: shell.suggest_buttons,
            lang_button: shell.lang_button,
            settings_button: shell.settings_button,
            hide_button: shell.hide_button,
            status_label: shell.status_label,
            grip: shell.grip,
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
            layout,
            layout_name,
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
            emoji_view: crate::emoji_ui::EmojiView::Top,
            emoji_page: 0,
            emoji_skin_tone: 0,
            emoji_favorite_mode: false,
            emoji_query_active: false,
            emoji_query: String::new(),
            injector,
            injection_rx,
            injection_seq: 0,
            injection_tags: HashMap::new(),
            input_source,
            xid: None,
            x11_pos: (40, 40),
            x11_placed: false,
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
            translator_pending: false,
            translator_text: String::new(),
            translator_seq: 0,
            translator_tx,
            translator_rx,
            tracker: WordTracker::new(),
            typing_aid: kibo_core::typing::TypingAid::new(),
            last_word: String::new(),
            prev_word: String::new(),
            suggestions: Vec::new(),
            autocorrect_undo: None,
            settings_undo: SettingsHistory::new(),
            test_io,
            tray_rx,
        }));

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
            state.borrow().lang_button.connect_clicked(move |_| {
                let changed = st.borrow_mut().switch_layout();
                if changed {
                    // Another layout means another language: end the tracked word
                    // so a stale suggestion can never be typed into it.
                    let mut app = st.borrow_mut();
                    app.break_word();
                    app.page = Page::Letters;
                    app.language_pick_source = false;
                    drop(app);
                    rows::rebuild_rows(&st);
                }
            });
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
        translator::wire(&state);
        assist::wire(&state);
        window::attach_drag(&state);
        crate::settings::apply_visual(&state.borrow());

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
        }

        window::spawn_tray_poller(&state, application);
        crate::clipboard::spawn_poller(&state);
        translator::spawn_poller(&state);
        rows::spawn_injection_poller(&state);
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

        // Present only after the map handler is connected: on X11 the map
        // signal fires synchronously inside present(), and the handler borrows
        // the state, so no borrow may be held here.
        let window = state.borrow().window.clone();
        window.present();
        Ok(state)
    }

    pub fn set_status(&mut self, text: &str) {
        self.status_label.set_label(text);
        self.status_label.set_visible(true);
    }

    /// Stop the action being typed and drop queued actions (hide and quit).
    pub fn cancel_injection(&mut self) {
        self.injector.cancel();
    }

    /// True when the Shift level is active (one-shot or Caps Lock).
    pub fn shift_active(&self) -> bool {
        self.shift_latched || self.shift_locked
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

    /// Clear every modifier (hide, close and page changes must not leave one stuck).
    pub fn clear_modifiers(&mut self) {
        self.shift_latched = false;
        self.shift_locked = false;
        self.shift_tap = None;
        self.mod_once = [false; 3];
        self.mod_locked = [false; 3];
    }

    pub(crate) fn emit(&self, line: &str) {
        println!("{line}");
    }

    /// Keys for the current page, layout and shift state.
    pub fn key_specs(&self) -> Vec<Vec<KeySpec>> {
        crate::specs::key_specs_for(self)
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
        self.page = page;
        // A page switch ends the word being tracked for suggestions.
        self.break_word();
        if page != Page::Letters {
            self.shift_latched = false;
            self.shift_tap = None;
        }
        self.mod_once = [false; 3];
        self.clip_clear_armed = false;
        self.bubble_visible = false;
        self.bubble_key.clear();
        self.bubble_options.clear();
        self.bubble_box.set_visible(false);
        if page != Page::Languages {
            self.language_pick_source = false;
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
