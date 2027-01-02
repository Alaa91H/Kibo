use super::*;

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
    #[allow(dead_code)]
    ClipPause,
    /// Clipboard page toolbar: clear unpinned items (two clicks confirm).
    #[allow(dead_code)]
    ClipClear,
    /// Clipboard page toolbar: open the focusable clipboard manager window.
    #[allow(dead_code)]
    ClipManage,
    /// Clipboard page toolbar: cycle All/Text/Links/OTP filter.
    #[allow(dead_code)]
    ClipFilter,
    /// Clipboard page controls: previous/next page and page indicator.
    #[allow(dead_code)]
    ClipPagePrev,
    #[allow(dead_code)]
    ClipPageNext,
    #[allow(dead_code)]
    ClipPageIndicator,
    /// Clipboard page banner shown while saving new copies is paused; clicking resumes.
    ClipPausedBanner,
    /// Clipboard page header title (non-interactive, transparent).
    #[allow(dead_code)]
    PageTitle,
    /// Section label above a card group (pinned / recent / emoji group).
    SectionLabel,
    /// Empty clipboard state message card.
    ClipEmpty,
    /// Invisible half-cell that keeps an odd last clipboard card half width.
    ClipSpacer,
    /// Emoji page controls and items (KBoard port Phase K5 UI).
    Emoji(crate::emoji_ui::EmojiAction),
    /// Push-to-talk microphone key on the Fn page (KBoard K8).
    Voice,
    /// Dedicated new-line key beside Enter (sends Shift+Enter).
    NewLine,
    /// Language-switch key beside Space when `language_beside_space` is on.
    SwitchLayout,
    /// Gboard symbols page switch: 0 = first page, 1 = second page.
    SymbolsPage(usize),
    /// Return from the symbols page to the letters page.
    LettersPage,
    /// Cycle the Arabic writing style (tashkeel, Arabizi, elongation, ...).
    ArabicStyle,
}

#[derive(Debug, Clone)]
pub struct KeySpec {
    pub kind: KeyKind,
    pub label: String,
}

/// Message from a background GIF or sticker worker: one search reply, one
/// preview image, or one copy/paste result.
pub enum GifEvent {
    Search {
        seq: u64,
        query: String,
        provider: String,
        result: Result<Vec<domain::gif::GifResult>, String>,
    },
    Preview {
        seq: u64,
        url: String,
        bytes: Vec<u8>,
    },
    /// Result of copying a picked GIF (file plus link, or link fallback).
    Copied {
        url: String,
        result: Result<(), String>,
    },
    StickerSearch {
        seq: u64,
        query: String,
        provider: String,
        result: Result<Vec<domain::gif::GifResult>, String>,
    },
    StickerPreview {
        seq: u64,
        url: String,
        bytes: Vec<u8>,
    },
    /// Result of copying a picked online sticker to the clipboard.
    StickerPicked {
        url: String,
        result: Result<(), String>,
    },
}

/// A key button in the current rows, used for geometry reports in tests.
pub struct KeyWidget {
    pub row: usize,
    pub col: usize,
    pub label: String,
    pub hint: Option<String>,
    pub kind: KeyKind,
    pub button: Button,
}

pub struct KeyboardApp {
    pub window: ApplicationWindow,
    /// Root overlay: rows plus the swipe trail and corner resize handles.
    pub overlay: gtk::Overlay,
    /// Root content box; its size request follows `window_width`/`window_height`.
    pub root: gtk::Box,
    /// Key rows container, hidden while the full-area recording effect is shown.
    pub rows_scroll: gtk::ScrolledWindow,
    pub rows_box: gtk::Box,
    pub mode_button: Button,
    /// Expand/collapse the keyboard into the full-width large layout.
    pub expand_button: Button,
    /// Arabic writing-style toolbar button (shown on Arabic layouts).
    pub style_button: Button,
    /// True while the expanded full-width layout is active.
    pub expanded: bool,
    /// Window top-left before expanding; collapsing returns to it.
    pub pre_expand_pos: Option<(i32, i32)>,
    /// Wayland margins before expanding, restored when collapsing.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub pre_expand_wayland: Option<(i32, i32)>,
    /// Bumped when the app places the window explicitly, so the height anchor
    /// timer does not move it again for that size change.
    pub placement_serial: u64,
    /// Bumped for each pending size-fit pass so older timers do nothing.
    pub size_fit_serial: u64,
    pub emoji_button: Button,
    pub clip_button: Button,
    pub private_button: Button,
    pub quick_button: Button,
    /// Text slot inside the quick-paste chip beside its icon.
    pub quick_label: Label,
    pub quick_clear_button: Button,
    pub fn_button: Button,
    pub edit_button: Button,
    pub phone_button: Button,
    pub translate_button: Button,
    /// Top toolbar microphone: toggles voice recording / transcription.
    pub voice_button: Button,
    /// Floating clipboard edit card window shown above the keyboard.
    pub clip_edit_panel: crate::clip_edit_panel::ClipEditPanel,
    pub bubble_box: gtk::Box,
    /// Floating popover that hosts the shared bubble box, centered above the
    /// held key (alternates, skin tones and clipboard actions all use it).
    pub bubble_popover: Option<gtk::Popover>,
    pub bubble_buttons: Vec<Button>,
    /// Key that opened the alternate popup; carries `.vk-key-long-press`.
    pub bubble_anchor: Option<Button>,
    /// Separate translation bar window shown above the keyboard.
    pub translate_window: gtk::ApplicationWindow,
    pub translate_root: gtk::Box,
    pub translate_target: Button,
    pub translate_source: Button,
    pub translate_swap: Button,
    pub translate_consent: Button,
    pub translate_input: crate::translator_input::TranslateInput,
    pub translate_focus: Button,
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
    /// Separate non-focusable suggestion window above the keyboard.
    pub suggest_window: ApplicationWindow,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub suggest_xid: Option<u32>,
    /// X11/native strip position, or Wayland (left, bottom) margins.
    pub suggest_pos: (i32, i32),
    pub suggest_placed: bool,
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
    /// Engine-owned keyboard session state (page, modifiers, word buffer,
    /// suggestions, undo and privacy policy).
    pub engine: engine::Session,
    /// Host clock origin for engine timestamps in milliseconds.
    pub started: std::time::Instant,
    /// Text-editing panel: arrows select text; copy and paste use Ctrl+Shift.
    pub edit_select_mode: bool,
    pub edit_terminal_mode: bool,
    /// Selected Gboard symbols page: 0 = punctuation, 1 = math/currency.
    pub symbol_page: usize,
    pub bubble_visible: bool,
    pub bubble_key: String,
    pub bubble_options: Vec<String>,
    /// Clipboard clear waits for a second click after the first arms it.
    pub clip_clear_armed: bool,
    pub quick_chip: QuickChip,
    /// Clipboard page filter (All/Text/Links/OTP).
    pub clip_filter: domain::clipboard_detect::ClipFilter,
    /// Current page of the in-keyboard clipboard view (0-based).
    pub clip_page: usize,
    /// Emoji page view, page, skin tone and favorite-mode state (K5 UI).
    pub emoji_view: crate::emoji_ui::EmojiView,
    pub emoji_page: usize,
    pub emoji_skin_tone: u8,
    pub emoji_favorite_mode: bool,
    /// GIF tab state: last query, results, status line, worker channel.
    pub gif_query: String,
    pub gif_results: Vec<domain::gif::GifResult>,
    /// Decoded preview thumbnails keyed by the GIF media URL.
    pub gif_previews: HashMap<String, gtk::gdk::Texture>,
    pub gif_status: Option<String>,
    pub gif_pending: bool,
    pub gif_seq: u64,
    /// Stops the GIF preview downloads of a superseded search.
    pub gif_preview_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub gif_tx: mpsc::Sender<GifEvent>,
    pub gif_rx: Receiver<GifEvent>,
    /// Online sticker tab state: query, results, previews, status, worker.
    pub sticker_query: String,
    pub sticker_results: Vec<domain::gif::GifResult>,
    /// Decoded sticker thumbnails keyed by the sticker media URL.
    pub sticker_previews: HashMap<String, gtk::gdk::Texture>,
    pub sticker_status: Option<String>,
    pub sticker_pending: bool,
    pub sticker_loaded: bool,
    pub sticker_pick_pending: bool,
    pub sticker_seq: u64,
    /// Stops the sticker preview downloads of a superseded search.
    pub sticker_preview_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Local sticker gallery shown in the emoji bottom bar.
    pub stickers: Vec<crate::stickers::Sticker>,
    /// Custom JSON key layout loaded from `keyboard.layout_file` (KBoard K3).
    pub custom_layout: Option<domain::layout_json::CustomLayout>,
    /// Watches the custom layout file for edits made while Kibo runs.
    pub layout_watcher: Option<domain::layout_json::LayoutWatcher>,
    /// App id of the last focused window seen by the watcher (KBoard K9).
    pub active_app: Option<String>,
    /// Last seen file stamp of `config.json` (size, mtime/ctime, inode/created).
    /// The watcher reloads the file when an offline CLI command changes it.
    pub config_stamp: Option<(u64, i64, i64, u64)>,
    /// Per-app rule overrides from `apps` (KBoard K6).
    pub rule_layout: Option<String>,
    pub rule_suggestions: Option<bool>,
    pub rule_autocorrect: Option<bool>,
    pub rule_learning: Option<bool>,
    pub rule_clipboard: Option<bool>,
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
    /// Foreign window that had focus before an overlay window mapped.
    #[cfg(target_os = "linux")]
    pub overlay_restore_focus: Option<u32>,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub wayland_side: i32,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub wayland_bottom: i32,
    pub tray_active: bool,
    pub clip_store: domain::clipboard_store::ClipboardStore,
    /// Converted text placed on the clipboard by edit-panel Paste; the restore
    /// timer only restores when this is still pending (a newer copy cancels it).
    pub clipboard_restore_pending: Option<String>,
    pub clipboard_status: Option<String>,
    pub clipboard_rx: Receiver<ClipboardEvent>,
    pub translator_open: bool,
    /// True: keys edit the translation input; false: keys go to the focused app.
    pub translator_input_active: bool,
    pub language_pick_source: bool,
    /// Current page (0-based) of the translation language picker.
    pub language_page: usize,
    /// Transient session state cleared together when private mode turns on.
    pub transient: TransientState,
    /// Provider availability probes run on a worker thread and report back
    /// through this channel; results are cached for the session in
    /// `provider_status` (one slot per `PROVIDERS` entry).
    pub provider_status: Vec<Option<Result<(), String>>>,
    /// 429 backoff per provider and resolved server URL.
    pub translator_rates: HashMap<String, domain::translate_ext::RateLimit>,
    /// Sentence state, double-space period and capitalization (KBoard port K2).
    pub typing_aid: domain::typing::TypingAid,
    /// Cached personal dictionary words and usage counts, reloaded only when
    /// their files change (checked by metadata, not by reading the files).
    pub personal_cache: Vec<String>,
    pub personal_stamp: Option<(u64, i64, i64, u64)>,
    pub usage_cache: domain::usage::Usage,
    pub usage_stamp: Option<(u64, i64, i64, u64)>,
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
