//! Window shell widgets and styling.

use gtk4 as gtk;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, Label, Orientation,
};
use kibo_core::config::{HINT_COLOR_DEFAULT, HINT_SIZE_MAX, HINT_SIZE_MIN, KeyboardConfig};

use crate::i18n::Strings;

/// Widgets of the keyboard window shell (rows are rebuilt on layout changes).
pub(crate) struct Shell {
    pub window: ApplicationWindow,
    pub rows_box: GtkBox,
    pub mode_button: Button,
    pub emoji_button: Button,
    pub clip_button: Button,
    pub quick_button: Button,
    pub quick_clear_button: Button,
    pub fn_button: Button,
    pub edit_button: Button,
    pub phone_button: Button,
    pub translate_button: Button,
    pub bubble_box: GtkBox,
    pub swipe_trail: crate::swipe_ui::SwipeTrail,
    /// Separate non-focusable translation bar window shown above the keyboard.
    pub translate_window: ApplicationWindow,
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
    /// Top toolbar; dragging its empty area or the title moves the window.
    pub toolbar: GtkBox,
    /// Suggestion strip; hidden while there are no suggestions.
    pub suggest_bar: GtkBox,
    pub style_provider: CssProvider,
}

/// Set once the XDG desktop portal answered a color-scheme request.
static PORTAL_THEME: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Read the desktop color scheme from the XDG desktop portal
/// (`org.freedesktop.appearance color-scheme`: 1 prefer dark, 2 prefer light).
/// Returns `None` when no session bus, portal or preference is available.
fn portal_prefers_light() -> Option<bool> {
    use gtk::gio;
    use gtk::glib;
    let connection = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    let reply = connection
        .call_sync(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
            "Read",
            Some(&("org.freedesktop.appearance", "color-scheme").to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            300,
            gio::Cancellable::NONE,
        )
        .ok()?;
    let inner: glib::Variant = reply.child_value(0).get()?;
    PORTAL_THEME.store(true, std::sync::atomic::Ordering::Relaxed);
    match inner.get::<u32>() {
        Some(1) => Some(false),
        Some(2) => Some(true),
        _ => None,
    }
}

/// True when the desktop portal answered at least once (so a watcher can poll it).
pub(crate) fn portal_theme_available() -> bool {
    PORTAL_THEME.load(std::sync::atomic::Ordering::Relaxed)
}

/// The GTK fallback preference captured once before Kibo sets its own
/// `gtk_application_prefer_dark_theme`: prefer-dark flag first, then a
/// `-dark` theme name, otherwise GTK's light default.
fn initial_gtk_prefers_light() -> bool {
    static ORIGINAL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ORIGINAL.get_or_init(|| {
        if !gtk::is_initialized() {
            return false;
        }
        let Some(settings) = gtk::Settings::default() else {
            return true;
        };
        if settings.is_gtk_application_prefer_dark_theme() {
            return false;
        }
        let theme = settings.property::<String>("gtk-theme-name");
        !theme.to_ascii_lowercase().contains("dark")
    })
}

/// The desktop dark/light preference for `keyboard.theme = system`: ask the
/// XDG desktop portal first (real GNOME/KDE light/dark setting), fall back to
/// the GTK preference captured before Kibo applies its own theme.
pub(crate) fn system_prefers_light() -> bool {
    if gtk::is_initialized()
        && let Some(light) = portal_prefers_light()
    {
        return light;
    }
    initial_gtk_prefers_light()
}

/// True when `keyboard.theme` resolves to the light palette (also used for the
/// app-wide GTK dark/light preference).
pub(crate) fn theme_is_light(config: &KeyboardConfig) -> bool {
    match config.theme.as_str() {
        "light" => true,
        "system" => system_prefers_light(),
        _ => false,
    }
}

/// CSS applied on top of the base style for the chosen theme, font size, key height and corner radius.
pub(crate) fn dynamic_css(config: &KeyboardConfig) -> String {
    let font = config.font_size;
    let height = config.key_height;
    let radius = config.corner_radius;
    let hint_size = config.hint_size.clamp(HINT_SIZE_MIN, HINT_SIZE_MAX);
    let hint_color = if kibo_core::config::valid_hex_color(&config.hint_color) {
        config.hint_color.as_str()
    } else {
        HINT_COLOR_DEFAULT
    };
    let emoji_font = (font + 8).clamp(18, 40);
    let lang_font = ((font as f32) * 0.62).round() as i32;
    let lang_font = lang_font.clamp(11, 20);
    // Compact-row font size and class come from `compact_row` so CSS, specs
    // and row assembly share one contract.
    let compact_font = crate::compact_row::font_px(font as i32);
    let compact_class = crate::compact_row::CSS_CLASS;
    let emoji_families = "\"Noto Color Emoji\", \"Twemoji Mozilla\", \"Apple Color Emoji\", \"Segoe UI Emoji\", \"Noto Emoji\", \"Noto Sans Symbols 2\", sans-serif";
    let mut css = format!(
        ".kibo-key {{ font-size: {font}px; min-height: {height}px; }}\n.kibo-key.kibo-lang-key {{ font-size: {lang_font}px; padding: 0 4px; }}\n.kibo-key.{compact_class} {{ font-size: {compact_font}px; padding: 0 4px; }}\n.kibo-key, .kibo-chip, .kibo-suggest {{ border-radius: {radius}px; }}\n.kibo-key, .kibo-chip, .kibo-suggest {{ transition-property: background, color; transition-duration: 120ms; transition-timing-function: ease-out; }}\n.kibo-key.kibo-emoji-key, .kibo-key.kibo-emoji-tab, .kibo-chip.kibo-emoji-chip {{ font-family: {emoji_families}; }}\n.kibo-chip.kibo-emoji-chip {{ font-size: 17px; }}\n.kibo-key.kibo-emoji-key {{ font-size: {emoji_font}px; padding: 0 2px; background: transparent; box-shadow: none; }}\n.kibo-key.kibo-emoji-key:hover {{ background: rgba(255, 255, 255, 0.09); }}\n.kibo-key.kibo-emoji-key:active {{ background: rgba(224, 160, 48, 0.35); }}\n.kibo-key.kibo-emoji-tab {{ font-size: {tab_font}px; padding: 0 2px; background: transparent; box-shadow: none; }}\n.kibo-key.kibo-emoji-tab:hover {{ background: rgba(255, 255, 255, 0.09); }}\n.kibo-key.kibo-emoji-tab.kibo-tab-active {{ background: rgba(224, 160, 48, 0.24); box-shadow: inset 0 -3px 0 #e0a030; }}\n.kibo-alt-hint {{ font-size: {hint_size}px; color: {hint_color}; }}\n",
        tab_font = (font + 3).clamp(16, 28)
    );
    let light = theme_is_light(config);
    if light {
        css.push_str(
            "window.kibo-window { background-color: #eef3f5; }\n\
             .kibo-toolbar { background: #dbe9ef; }\n\
             .kibo-title { color: #14323d; }\n\
             .kibo-key { background: #cfe3ea; color: #0e232b; }\n\
             .kibo-key:hover { background: #b9d6e0; }\n\
             .kibo-key:active { background: #9cc4d2; }\n\
             .kibo-key-active { background: #e0a030; color: #14323d; }\n\
             .kibo-key-swiping { background: #9cc4d2; box-shadow: 0 0 0 2px #e0a030 inset; }\n\
             .kibo-key-long-press { background: #b9d6e0; box-shadow: 0 0 0 2px #e0a030 inset; }\n\
             .kibo-key-ripple { animation-name: kibo-ripple-light; animation-duration: 180ms; }\n\
             .kibo-correct-flash { animation-name: kibo-correct-flash-light; animation-duration: 260ms; }\n\
             .kibo-chip { background: #cfe3ea; color: #0e232b; }\n\
             .kibo-chip:hover { background: #b9d6e0; }\n\
             .kibo-chip-active { background: #e0a030; color: #14323d; }\n\
             .kibo-status { color: #8a4b00; }\n\
             .kibo-translate { background: #dde9ee; }\n\
             .kibo-translate-target { background: #cfe3ea; color: #0e232b; }\n\
             .kibo-translate-target:hover { background: #b9d6e0; }\n\
             .kibo-translate-run { background: #e0a030; color: #14323d; }\n\
             .kibo-translate-run:hover { background: #efb64f; }\n\
             .kibo-translate-entry { background: #ffffff; color: #0e232b; border-color: #b9d6e0; }\n\
             .kibo-translate-entry:focus { border-color: #e0a030; }\n\
             .kibo-consent { background: #f0d9a8; color: #6b552f; }\n\
             .kibo-key.kibo-emoji-key:hover, .kibo-key.kibo-emoji-tab:hover { background: rgba(14, 35, 43, 0.08); }\n\
             .kibo-key.kibo-emoji-tab.kibo-tab-active { background: rgba(224, 160, 48, 0.3); color: #14323d; box-shadow: inset 0 -3px 0 #e0a030; }\n\
             .kibo-bubble { background: #eef3f5; border-color: #9cc4d2; }\n\
             .kibo-suggest { background: #dde9ee; color: #14323d; }\n\
             .kibo-suggest:hover { background: #cfe3ea; }\n\
             .kibo-provider-row { color: #0e232b; }\n\
             .kibo-provider-row:hover { background: #cfe3ea; }\n\
             .kibo-provider-row.kibo-provider-active { background: #e0a030; color: #14323d; }\n\
             .kibo-provider-title { color: #14323d; }\n\
             .kibo-provider-status { color: #8a4b00; }\n\
             popover.kibo-provider-popover > contents { background: #eef3f5; color: #14323d; border-color: #9cc4d2; }\n\
",
        );
    }
    // Key letter/digit accent color: appended last so it overrides the theme
    // text color. Active modifier keys keep their dark-on-accent contrast.
    if let Some(color) = config
        .key_text_color
        .as_deref()
        .filter(|color| kibo_core::config::valid_hex_color(color))
    {
        css.push_str(&format!(
            ".kibo-key {{ color: {color}; }}\n.kibo-key.kibo-key-active {{ color: #14323d; }}\n"
        ));
    }
    css
}

const CSS: &str = r#"
window.kibo-window { background-color: #14323d; }
.kibo-toolbar { background: #0e232b; border-radius: 10px; padding: 4px 6px; }
.kibo-title { font-weight: bold; color: #e6f4f8; font-size: 15px; }
.kibo-key {
    background: #1f5d70; color: #ffffff; border: none; border-radius: 8px;
    min-width: 32px; min-height: 44px; padding: 2px 8px; font-size: 17px; box-shadow: none;
}
.kibo-key:hover { background: #2a7389; }
.kibo-key:active { background: #3c92ab; }
.kibo-key-active { background: #e0a030; color: #14323d; }
.kibo-key-swiping { background: #3c92ab; box-shadow: 0 0 0 2px #7fd3ea inset; }
.kibo-key-long-press { background: #2a7389; box-shadow: 0 0 0 2px #e0a030 inset; }
.kibo-correct-flash { animation-name: kibo-correct-flash; animation-duration: 260ms; }
.kibo-key-ripple { animation-name: kibo-ripple; animation-duration: 180ms; }
@keyframes kibo-ripple {
    from { background-color: #5fb7cf; }
    to { background-color: #1f5d70; }
}
@keyframes kibo-ripple-light {
    from { background-color: #5fb7cf; }
    to { background-color: #cfe3ea; }
}
@keyframes kibo-correct-flash {
    from { background-color: #e0a030; color: #14323d; }
    to { background-color: #1f5d70; color: #ffffff; }
}
@keyframes kibo-correct-flash-light {
    from { background-color: #f2c46d; color: #14323d; }
    to { background-color: #eef3f5; color: #14323d; }
}
.kibo-chip {
    background: #1f5d70; color: #ffffff; border: none; border-radius: 12px;
    padding: 4px 12px; min-height: 28px; box-shadow: none; font-size: 13px;
}
.kibo-chip:hover { background: #2a7389; }
.kibo-chip-active { background: #e0a030; color: #14323d; }
.kibo-quick { background: #2f6b4f; color: #ffffff; }
.kibo-quick:hover { background: #3c8562; }
.kibo-key-otp {
    background: #4a355f; color: #ffd27d; font-family: monospace; font-weight: bold;
}
.kibo-key-otp:hover { background: #5b4275; }
.kibo-key-paused { background: #6b552f; color: #ffd27d; }
.kibo-status { color: #ffd27d; font-size: 12px; }
.kibo-translate-window { background-color: #14323d; }
.kibo-translate-target {
    background: #1f5d70; color: #e6f4f8; border: none; border-radius: 10px;
    font-weight: bold; font-size: 14px; padding: 6px 10px; min-height: 28px; box-shadow: none;
}
.kibo-translate-target:hover { background: #2a7389; }
.kibo-translate-run { background: #e0a030; color: #14323d; font-weight: bold; }
.kibo-translate-run:hover { background: #efb64f; }
.kibo-consent { background: #6b552f; color: #ffd27d; }
.kibo-translate-entry {
    background: #0e232b; color: #e6f4f8; border: 1px solid #1f5d70; border-radius: 10px;
    padding: 8px 12px; min-height: 28px; font-size: 16px; box-shadow: none;
}
.kibo-translate-entry:focus { border-color: #e0a030; }
.kibo-translate-entry placeholder { color: #7fa3ad; }
.kibo-translate-entry > text > placeholder { color: #7fa3ad; }
.kibo-suggest {
    background: #0e232b; color: #e6f4f8; border: none; border-radius: 8px;
    padding: 4px 10px; font-size: 14px; min-height: 34px; box-shadow: none;
}
.kibo-suggest:hover { background: #1f5d70; }
.kibo-suggest:disabled { background: #0e232b; color: #0e232b; }
.kibo-bubble {
    background: #0b1c23; border: 1px solid #2a7389; border-radius: 10px; padding: 5px 6px;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.35);
}
popover.kibo-bubble-popover { background: transparent; }
popover.kibo-bubble-popover > contents {
    background: transparent; box-shadow: none; border: none; margin: 0; padding: 0;
}
popover.kibo-bubble-popover arrow { background: transparent; border: none; }
.kibo-alt { background: #e0a030; color: #14323d; font-weight: bold; }
.kibo-alt:hover { background: #efb64f; }
.kibo-alt-hint { font-size: 9px; color: #e0a030; padding: 0 5px 0 3px; }
.kibo-alt-selected { background: #efb64f; color: #14323d; }
.kibo-toolbar-drag { color: #7fa3ad; font-size: 14px; padding: 0 2px; }
.kibo-settings-title { font-size: 18px; font-weight: bold; }
.kibo-settings-section { font-weight: 600; color: #2a7389; margin-top: 6px; }
.kibo-mod-active { background: #e0a030; color: #14323d; }
.kibo-settings-preview {
    background: #cfe3ea; color: #0e232b; padding: 8px 12px;
}
.kibo-provider-title { font-weight: bold; font-size: 12px; color: #e6f4f8; }
.kibo-provider-row {
    background: transparent; color: #e6f4f8; border: none; box-shadow: none;
    padding: 2px 8px; min-height: 20px; font-size: 13px; border-radius: 6px;
}
.kibo-provider-row:hover { background: #1f5d70; }
.kibo-provider-row.kibo-provider-active { background: #e0a030; color: #14323d; font-weight: bold; }
.kibo-provider-status { font-size: 11px; color: #ffd27d; }
popover.kibo-provider-popover > contents {
    background: #0e232b; color: #e6f4f8; border: 1px solid #2a7389; padding: 4px;
}
.kibo-provider-popover .kibo-chip { min-height: 24px; padding: 1px 10px; }
.kibo-settings-marker { color: #7fa3ad; font-size: 12px; }
.kibo-settings-marker-modified { color: #e0a030; font-weight: bold; }
.kibo-settings-note { font-size: 12px; opacity: 0.78; }
.kibo-position-preview { border-radius: 8px; background: alpha(currentColor, 0.06); }
.kibo-layout-editor-key {
    min-width: 34px; min-height: 32px; padding: 2px 6px; font-size: 14px; border-radius: 6px;
}
.kibo-layout-editor-key.kibo-editor-selected { background: #e0a030; color: #14323d; }
.kibo-layout-editor-key.kibo-editor-drop { box-shadow: 0 0 0 2px #e0a030 inset; }
.kibo-layout-row { border-radius: 6px; padding: 2px; }
"#;

fn install_css() {
    let provider = CssProvider::new();
    provider.load_from_string(CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn install_dynamic_css() -> CssProvider {
    let provider = CssProvider::new();
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
    }
    provider
}

pub(crate) fn build_shell(application: &Application, strings: &Strings) -> Shell {
    let window = ApplicationWindow::builder()
        .application(application)
        .title("Kibo")
        .decorated(false)
        .resizable(false)
        .build();
    window.add_css_class("kibo-window");
    install_css();

    // Equal 8 px margins on all four sides and one small gap between blocks:
    // no reserved status strip, no empty suggestion boxes and no bottom bar.
    let root = GtkBox::new(Orientation::Vertical, 4);
    root.set_margin_top(8);
    root.set_margin_bottom(8);
    root.set_margin_start(8);
    root.set_margin_end(8);
    // Keep the window width stable across pages (letters is the widest page;
    // emoji and clipboard pages must not shrink the window sideways).
    root.set_size_request(768, -1);

    // Toolbar: title, language switch button, hide button. The toolbar is
    // also the drag area for moving the keyboard window.
    let toolbar = GtkBox::new(Orientation::Horizontal, 6);
    toolbar.add_css_class("kibo-toolbar");
    toolbar.set_halign(Align::Fill);
    toolbar.set_hexpand(true);
    toolbar.set_tooltip_text(Some(strings.drag_tooltip));
    // Quick-paste chip(s) for a fresh copy: hidden unless a new copy arrives.
    // They sit before the title so showing them only shrinks the flexible
    // title; the other toolbar buttons keep their exact positions.
    let quick_button = Button::with_label("⇩");
    quick_button.set_focus_on_click(false);
    quick_button.set_can_focus(false);
    quick_button.add_css_class("kibo-chip");
    quick_button.add_css_class("kibo-quick");
    quick_button.set_tooltip_text(Some(strings.quick_paste_tooltip));
    quick_button.set_visible(false);
    if let Some(label) = quick_button
        .child()
        .and_then(|child| child.downcast::<Label>().ok())
    {
        label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        label.set_max_width_chars(16);
    }
    toolbar.append(&quick_button);
    let quick_clear_button = Button::with_label("✕");
    quick_clear_button.set_focus_on_click(false);
    quick_clear_button.set_can_focus(false);
    quick_clear_button.add_css_class("kibo-chip");
    quick_clear_button.set_tooltip_text(Some(strings.quick_dismiss_tooltip));
    quick_clear_button.set_visible(false);
    toolbar.append(&quick_clear_button);
    let drag_hint = Label::new(Some("⠿"));
    drag_hint.add_css_class("kibo-toolbar-drag");
    drag_hint.set_can_target(false);
    toolbar.append(&drag_hint);
    let title = Label::new(Some(strings.app_title));
    title.add_css_class("kibo-title");
    // The title keeps its natural width; every toolbar button below expands
    // equally so the bar spans the whole keyboard width.
    title.set_hexpand(false);
    title.set_halign(Align::Start);
    title.set_can_target(false);
    toolbar.append(&title);

    let mode_button = Button::with_label("123");
    mode_button.set_focus_on_click(false);
    mode_button.set_can_focus(false);
    mode_button.add_css_class("kibo-chip");
    mode_button.set_tooltip_text(Some(strings.symbols_tooltip));
    toolbar.append(&mode_button);

    let emoji_button = Button::with_label("😀");
    emoji_button.set_focus_on_click(false);
    emoji_button.set_can_focus(false);
    emoji_button.add_css_class("kibo-chip");
    emoji_button.add_css_class("kibo-emoji-chip");
    emoji_button.set_tooltip_text(Some(strings.emoji_tooltip));
    toolbar.append(&emoji_button);

    let clip_button = Button::with_label("📋");
    clip_button.set_focus_on_click(false);
    clip_button.set_can_focus(false);
    clip_button.add_css_class("kibo-chip");
    clip_button.add_css_class("kibo-emoji-chip");
    clip_button.set_tooltip_text(Some(strings.clipboard_tooltip));
    toolbar.append(&clip_button);

    let fn_button = Button::with_label("Fn");
    fn_button.set_focus_on_click(false);
    fn_button.set_can_focus(false);
    fn_button.add_css_class("kibo-chip");
    fn_button.set_tooltip_text(Some(strings.fn_tooltip));
    toolbar.append(&fn_button);

    let edit_button = Button::with_label("✏");
    edit_button.set_focus_on_click(false);
    edit_button.set_can_focus(false);
    edit_button.add_css_class("kibo-chip");
    edit_button.set_tooltip_text(Some(strings.edit_tooltip));
    toolbar.append(&edit_button);
    let phone_button = Button::with_label("☎");
    phone_button.set_focus_on_click(false);
    phone_button.set_can_focus(false);
    phone_button.add_css_class("kibo-chip");
    phone_button.set_tooltip_text(Some(strings.phone_tooltip));
    toolbar.append(&phone_button);

    let translate_button = Button::with_label("🌐");
    translate_button.set_focus_on_click(false);
    translate_button.set_can_focus(false);
    translate_button.add_css_class("kibo-chip");
    translate_button.add_css_class("kibo-emoji-chip");
    translate_button.set_tooltip_text(Some(strings.translate_tooltip));
    toolbar.append(&translate_button);

    let settings_button = Button::with_label("⚙");
    settings_button.set_focus_on_click(false);
    settings_button.set_can_focus(false);
    settings_button.add_css_class("kibo-chip");
    settings_button.set_tooltip_text(Some(strings.settings_tooltip));
    toolbar.append(&settings_button);

    let lang_button = Button::with_label("EN ⇄");
    lang_button.set_focus_on_click(false);
    lang_button.set_can_focus(false);
    lang_button.add_css_class("kibo-chip");
    lang_button.set_tooltip_text(Some(strings.switch_layout));
    toolbar.append(&lang_button);

    let hide_button = Button::with_label(strings.hide);
    hide_button.set_focus_on_click(false);
    hide_button.set_can_focus(false);
    hide_button.add_css_class("kibo-chip");
    hide_button.set_tooltip_text(Some(strings.hide_tooltip));
    toolbar.append(&hide_button);
    // Stretch every toolbar button across the bar so it reaches the keyboard
    // edges on both sides (buttons share the free width equally).
    let mut child = toolbar.first_child();
    while let Some(widget) = child {
        let next = widget.next_sibling();
        if widget.is::<Button>() {
            widget.set_hexpand(true);
            widget.set_halign(Align::Fill);
        }
        child = next;
    }

    root.append(&toolbar);

    // Status line: hidden until a message exists, so no empty strip takes space.
    let status_label = Label::new(None);
    status_label.add_css_class("kibo-status");
    status_label.set_wrap(false);
    status_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    status_label.set_visible(false);
    root.append(&status_label);

    // The translation bar is its own non-focusable window placed above the
    // keyboard (built by `build_translate_bar`); the keyboard window never
    // changes height when translation opens.

    // Suggestion bar (WA-01): only non-empty slots are shown, and the whole
    // strip is hidden while there is no suggestion (no empty boxes).
    let suggest_bar = GtkBox::new(Orientation::Horizontal, 6);
    suggest_bar.set_halign(Align::Center);
    suggest_bar.set_visible(false);
    let suggest_buttons: [Button; 3] = std::array::from_fn(|_| Button::new());
    for button in &suggest_buttons {
        button.set_focus_on_click(false);
        button.set_can_focus(false);
        button.add_css_class("kibo-suggest");
        button.set_size_request(210, 34);
        button.set_sensitive(false);
        button.set_visible(false);
        button.set_tooltip_text(Some(strings.suggestion_tooltip));
        suggest_bar.append(button);
    }
    root.append(&suggest_bar);

    // Key rows, rebuilt from the active layout.
    let rows_box = GtkBox::new(Orientation::Vertical, 4);
    rows_box.set_halign(Align::Fill);
    rows_box.set_hexpand(true);
    root.append(&rows_box);

    // The keyboard content fills the window; only the swipe trail is an
    // overlay (the alternate bubble is a popover attached to its key), so no
    // layout row is reserved for either.
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&root));
    let swipe_trail = crate::swipe_ui::SwipeTrail::new();
    overlay.add_overlay(&swipe_trail.area);
    // The shared bubble box lives inside a floating GtkPopover attached to
    // the held key (see `rows::open_popover`), so the popup is always centered
    // above the key and can extend past the keyboard edges like Gboard.
    let bubble_box = GtkBox::new(Orientation::Horizontal, 4);
    bubble_box.add_css_class("kibo-bubble");
    window.set_child(Some(&overlay));
    let bar = build_translate_bar(application, strings);
    Shell {
        window,
        rows_box,
        mode_button,
        emoji_button,
        clip_button,
        quick_button,
        quick_clear_button,
        fn_button,
        edit_button,
        phone_button,
        translate_button,
        bubble_box,
        swipe_trail,
        translate_window: bar.window,
        translate_target: bar.target,
        translate_source: bar.source,
        translate_swap: bar.swap,
        translate_consent: bar.consent,
        translate_entry: bar.entry,
        translate_run: bar.run,
        translate_undo: bar.undo,
        translate_close: bar.close,
        translate_provider: bar.provider,
        translate_provider_popover: bar.provider_popover,
        translate_provider_title: bar.provider_title,
        translate_provider_rows: bar.provider_rows,
        translate_provider_status: bar.provider_status,
        translate_provider_check: bar.provider_check,
        suggest_buttons,
        lang_button,
        settings_button,
        hide_button,
        status_label,
        toolbar,
        suggest_bar,
        style_provider: install_dynamic_css(),
    }
}

/// Widgets of the separate translation bar window shown above the keyboard.
struct TranslateBar {
    window: ApplicationWindow,
    source: Button,
    swap: Button,
    target: Button,
    consent: Button,
    entry: gtk::Entry,
    run: Button,
    undo: Button,
    close: Button,
    provider: Button,
    provider_popover: gtk::Popover,
    provider_title: Label,
    provider_rows: Vec<Button>,
    provider_status: Label,
    provider_check: Button,
}

/// Build the translation bar: one row of language and action controls and a
/// wide text box below it, styled like Gboard's translation bar. The window is
/// a separate, non-focusable window placed directly above the keyboard so the
/// focused app keeps focus and typed keys are captured by the keyboard.
fn build_translate_bar(application: &Application, strings: &Strings) -> TranslateBar {
    let window = ApplicationWindow::builder()
        .application(application)
        .title("Kibo translate")
        .decorated(false)
        .resizable(false)
        .build();
    window.add_css_class("kibo-window");
    window.add_css_class("kibo-translate-window");
    window.set_can_focus(false);
    let root = GtkBox::new(Orientation::Vertical, 6);
    root.set_margin_top(8);
    root.set_margin_bottom(8);
    root.set_margin_start(8);
    root.set_margin_end(8);
    root.set_size_request(768, -1);

    let header = GtkBox::new(Orientation::Horizontal, 6);
    let source = Button::with_label(&format!("{} →", strings.language_auto));
    source.set_focus_on_click(false);
    source.set_can_focus(false);
    source.set_size_request(148, -1);
    source.add_css_class("kibo-translate-target");
    source.set_tooltip_text(Some(strings.translate_source_tooltip));
    header.append(&source);
    let swap = Button::with_label("⇄");
    swap.set_focus_on_click(false);
    swap.set_can_focus(false);
    swap.add_css_class("kibo-chip");
    swap.set_tooltip_text(Some(strings.translate_swap_tooltip));
    header.append(&swap);
    let target = Button::with_label("→ EN");
    target.set_focus_on_click(false);
    target.set_can_focus(false);
    target.set_size_request(92, -1);
    target.add_css_class("kibo-translate-target");
    target.set_tooltip_text(Some(strings.translate_language_tooltip));
    header.append(&target);
    let spacer = GtkBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    header.append(&spacer);
    let consent = Button::with_label(strings.translate_consent);
    consent.set_focus_on_click(false);
    consent.set_can_focus(false);
    consent.add_css_class("kibo-chip");
    consent.add_css_class("kibo-consent");
    consent.set_tooltip_text(Some(strings.translate_consent_hint));
    consent.set_visible(false);
    header.append(&consent);
    let run = Button::with_label(strings.translate_run);
    run.set_focus_on_click(false);
    run.set_can_focus(false);
    run.add_css_class("kibo-chip");
    run.add_css_class("kibo-translate-run");
    header.append(&run);
    let undo = Button::with_label("↶");
    undo.set_focus_on_click(false);
    undo.set_can_focus(false);
    undo.add_css_class("kibo-chip");
    undo.set_tooltip_text(Some(strings.translate_undo_tooltip));
    header.append(&undo);
    let close = Button::with_label("✕");
    close.set_focus_on_click(false);
    close.set_can_focus(false);
    close.add_css_class("kibo-chip");
    close.set_tooltip_text(Some(strings.translate_close));
    header.append(&close);
    root.append(&header);

    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some(strings.translate_placeholder));
    entry.set_editable(false);
    entry.set_can_focus(false);
    entry.set_focus_on_click(false);
    entry.set_can_target(false);
    entry.set_hexpand(true);
    entry.add_css_class("kibo-translate-entry");

    // Provider row: the text box keeps most of the width and a compact button
    // beside it opens the provider picker and availability check.
    let entry_row = GtkBox::new(Orientation::Horizontal, 6);
    entry_row.append(&entry);
    let provider = Button::with_label("MyMemory ▾");
    provider.set_focus_on_click(false);
    provider.set_can_focus(false);
    provider.set_size_request(128, -1);
    provider.add_css_class("kibo-translate-target");
    provider.set_tooltip_text(Some(strings.translate_provider));
    let provider_popover = gtk::Popover::new();
    provider_popover.add_css_class("kibo-provider-popover");
    // The bar window cannot take focus, so an autohiding popover would close
    // as soon as its grab is refused. It stays open until the user picks a
    // provider, presses the button again, or clicks another bar button.
    provider_popover.set_has_arrow(false);
    provider_popover.set_autohide(false);
    provider_popover.set_focusable(false);
    provider_popover.set_can_focus(false);
    provider_popover.set_position(gtk::PositionType::Bottom);
    provider_popover.set_parent(&provider);
    let provider_box = GtkBox::new(Orientation::Vertical, 1);
    provider_box.set_margin_top(2);
    provider_box.set_margin_bottom(2);
    provider_box.set_margin_start(2);
    provider_box.set_margin_end(2);
    let provider_title = Label::new(Some(strings.translate_provider));
    provider_title.add_css_class("kibo-provider-title");
    provider_title.set_halign(Align::Start);
    provider_box.append(&provider_title);
    // Two columns keep twelve providers compact enough to fit above the
    // keyboard together with the status line and check button.
    let provider_grid = gtk::Grid::new();
    provider_grid.set_column_spacing(2);
    provider_grid.set_row_spacing(1);
    provider_grid.set_column_homogeneous(true);
    provider_grid.set_hexpand(true);
    let mut provider_rows = Vec::new();
    for (index, info) in kibo_core::translate::PROVIDERS.iter().enumerate() {
        let row = Button::with_label(info.name);
        row.set_focus_on_click(false);
        row.set_can_focus(false);
        row.add_css_class("kibo-provider-row");
        row.set_halign(Align::Fill);
        provider_grid.attach(&row, (index % 2) as i32, (index / 2) as i32, 1, 1);
        provider_rows.push(row);
    }
    provider_box.append(&provider_grid);
    let provider_status = Label::new(Some(""));
    provider_status.add_css_class("kibo-provider-status");
    provider_status.set_halign(Align::Start);
    provider_status.set_xalign(0.0);
    provider_status.set_wrap(true);
    provider_status.set_max_width_chars(36);
    provider_box.append(&provider_status);
    let provider_check = Button::with_label(strings.translate_provider_check);
    provider_check.set_focus_on_click(false);
    provider_check.set_can_focus(false);
    provider_check.add_css_class("kibo-chip");
    provider_check.set_halign(Align::Start);
    provider_box.append(&provider_check);
    provider_popover.set_child(Some(&provider_box));
    entry_row.append(&provider);
    root.append(&entry_row);
    window.set_child(Some(&root));
    TranslateBar {
        window,
        source,
        swap,
        target,
        consent,
        entry,
        run,
        undo,
        close,
        provider,
        provider_popover,
        provider_title,
        provider_rows,
        provider_status,
        provider_check,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_css_applies_clamped_hint_size_and_validated_color() {
        let mut config = KeyboardConfig::default();
        let css = dynamic_css(&config);
        assert!(
            css.contains(".kibo-alt-hint { font-size: 10px; color: #e0a030; }"),
            "{css}"
        );
        config.hint_size = 99;
        config.hint_color = "#12ab34".into();
        let css = dynamic_css(&config);
        assert!(
            css.contains(".kibo-alt-hint { font-size: 28px; color: #12ab34; }"),
            "{css}"
        );
        config.hint_size = 1;
        config.hint_color = "red".into();
        let css = dynamic_css(&config);
        assert!(
            css.contains(".kibo-alt-hint { font-size: 7px; color: #e0a030; }"),
            "{css}"
        );
    }

    #[test]
    fn dynamic_css_scales_and_clamps_compact_key_font() {
        let mut config = KeyboardConfig::default();
        let css = dynamic_css(&config);
        // Default 17 px * 0.8 = 13.6 -> 14 px compact font.
        assert!(
            css.contains(".kibo-key.kibo-compact-key { font-size: 14px; padding: 0 4px; }"),
            "{css}"
        );
        config.font_size = 32;
        let css = dynamic_css(&config);
        assert!(
            css.contains(".kibo-key.kibo-compact-key { font-size: 18px; padding: 0 4px; }"),
            "{css}"
        );
        config.font_size = 10;
        let css = dynamic_css(&config);
        assert!(
            css.contains(".kibo-key.kibo-compact-key { font-size: 11px; padding: 0 4px; }"),
            "{css}"
        );
    }
}
