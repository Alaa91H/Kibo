//! Window shell widgets and styling.

use gtk4 as gtk;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, Label, Orientation,
};
use kibo_core::config::KeyboardConfig;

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
    pub translate_button: Button,
    pub bubble_box: GtkBox,
    pub translate_box: GtkBox,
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
    pub grip: GtkBox,
    pub style_provider: CssProvider,
}

fn system_prefers_light() -> bool {
    gtk::Settings::default().is_some_and(|s| !s.is_gtk_application_prefer_dark_theme())
}

/// CSS applied on top of the base style for the chosen theme, font size, key height and corner radius.
pub(crate) fn dynamic_css(config: &KeyboardConfig) -> String {
    let font = config.font_size;
    let height = config.key_height;
    let radius = config.corner_radius;
    let mut css = format!(
        ".kibo-key {{ font-size: {font}px; min-height: {height}px; }}\n.kibo-key, .kibo-chip, .kibo-suggest {{ border-radius: {radius}px; }}\n"
    );
    let light = match config.theme.as_str() {
        "light" => true,
        "system" => system_prefers_light(),
        _ => false,
    };
    if light {
        css.push_str(
            "window.kibo-window { background-color: #eef3f5; }\n\
             .kibo-title { color: #14323d; }\n\
             .kibo-key { background: #cfe3ea; color: #0e232b; }\n\
             .kibo-key:hover { background: #b9d6e0; }\n\
             .kibo-key:active { background: #9cc4d2; }\n\
             .kibo-key-active { background: #e0a030; color: #14323d; }\n\
             .kibo-chip { background: #cfe3ea; color: #0e232b; }\n\
             .kibo-chip:hover { background: #b9d6e0; }\n\
             .kibo-chip-active { background: #e0a030; color: #14323d; }\n\
             .kibo-status { color: #8a4b00; }\n\
             .kibo-translate { background: #dde9ee; }\n\
             .kibo-translate-text { color: #14323d; }\n\
             .kibo-translate-empty { color: #5d7c86; }\n\
             .kibo-suggest { background: #dde9ee; color: #14323d; }\n\
             .kibo-suggest:hover { background: #cfe3ea; }\n\
             .kibo-grip { background: #dde9ee; color: #45636c; }\n",
        );
    }
    css
}

const CSS: &str = r#"
window.kibo-window { background-color: #14323d; }
.kibo-title { font-weight: bold; color: #e6f4f8; font-size: 15px; }
.kibo-key {
    background: #1f5d70; color: #ffffff; border: none; border-radius: 8px;
    min-width: 40px; min-height: 44px; padding: 2px 8px; font-size: 17px; box-shadow: none;
}
.kibo-key:hover { background: #2a7389; }
.kibo-key:active { background: #3c92ab; }
.kibo-key-active { background: #e0a030; color: #14323d; }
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
.kibo-translate { background: #0e232b; border-radius: 8px; padding: 4px 8px; }
.kibo-translate-target {
    background: none; border: none; box-shadow: none; color: #e0a030;
    font-weight: bold; font-size: 13px; padding: 2px 6px; min-height: 0;
}
.kibo-translate-target:hover { background: #1f5d70; }
.kibo-translate-text { color: #e6f4f8; font-size: 14px; }
.kibo-translate-empty { color: #7fa3ad; }
.kibo-suggest {
    background: #0e232b; color: #e6f4f8; border: none; border-radius: 8px;
    padding: 4px 10px; font-size: 14px; min-height: 34px; box-shadow: none;
}
.kibo-suggest:hover { background: #1f5d70; }
.kibo-suggest:disabled { background: #0e232b; color: #0e232b; }
.kibo-grip { background: #0e232b; border-radius: 6px; color: #9fc4ce; }
.kibo-bubble {
    background: #0e232b; border-radius: 8px; padding: 4px 6px;
}
.kibo-alt { background: #e0a030; color: #14323d; font-weight: bold; }
.kibo-alt:hover { background: #efb64f; }
.kibo-alt-hint { font-size: 9px; color: #e0a030; padding: 0 3px; }
.kibo-mod-active { background: #e0a030; color: #14323d; }
.kibo-settings-preview {
    background: #cfe3ea; color: #0e232b; padding: 8px 12px;
}
.kibo-settings-marker { color: #7fa3ad; font-size: 12px; }
.kibo-settings-marker-modified { color: #e0a030; font-weight: bold; }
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

    let root = GtkBox::new(Orientation::Vertical, 6);
    root.set_margin_top(8);
    root.set_margin_bottom(8);
    root.set_margin_start(8);
    root.set_margin_end(8);
    // Keep the window width stable across pages (letters is the widest page;
    // emoji and clipboard pages must not shrink the window sideways).
    root.set_size_request(768, -1);

    // Toolbar: title, language switch button, hide button.
    let toolbar = GtkBox::new(Orientation::Horizontal, 6);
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
    let title = Label::new(Some(strings.app_title));
    title.add_css_class("kibo-title");
    title.set_hexpand(true);
    title.set_halign(Align::Start);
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
    emoji_button.set_tooltip_text(Some(strings.emoji_tooltip));
    toolbar.append(&emoji_button);

    let clip_button = Button::with_label("📋");
    clip_button.set_focus_on_click(false);
    clip_button.set_can_focus(false);
    clip_button.add_css_class("kibo-chip");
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

    let translate_button = Button::with_label("🌐");
    translate_button.set_focus_on_click(false);
    translate_button.set_can_focus(false);
    translate_button.add_css_class("kibo-chip");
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

    root.append(&toolbar);

    // Status line: always allocated at a fixed height so showing a message
    // never changes the window height (test geometry stays valid).
    let status_label = Label::new(None);
    status_label.add_css_class("kibo-status");
    status_label.set_wrap(false);
    status_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    status_label.set_size_request(-1, 18);
    status_label.set_visible(true);
    root.append(&status_label);

    // Translation panel (hidden unless opened from the toolbar).
    let translate_box = GtkBox::new(Orientation::Horizontal, 6);
    translate_box.add_css_class("kibo-translate");
    translate_box.set_visible(false);
    let translate_source = Button::with_label("Auto →");
    translate_source.set_focus_on_click(false);
    translate_source.set_can_focus(false);
    // Fixed width: the label shows the detected language while typing, and a
    // growing label must not shift the panel buttons beside it.
    translate_source.set_size_request(132, -1);
    translate_source.add_css_class("kibo-translate-target");
    translate_source.set_tooltip_text(Some(strings.translate_source_tooltip));
    translate_box.append(&translate_source);
    let translate_swap = Button::with_label("⇄");
    translate_swap.set_focus_on_click(false);
    translate_swap.set_can_focus(false);
    translate_swap.add_css_class("kibo-chip");
    translate_swap.set_tooltip_text(Some(strings.translate_swap_tooltip));
    translate_box.append(&translate_swap);
    let translate_target = Button::with_label("→ EN");
    translate_target.set_focus_on_click(false);
    translate_target.set_can_focus(false);
    translate_target.add_css_class("kibo-translate-target");
    translate_target.set_tooltip_text(Some(strings.translate_language_tooltip));
    translate_box.append(&translate_target);
    let translate_text = Label::new(Some(strings.translate_placeholder));
    translate_text.add_css_class("kibo-translate-text");
    translate_text.add_css_class("kibo-translate-empty");
    translate_text.set_hexpand(true);
    translate_text.set_halign(Align::Start);
    translate_text.set_ellipsize(gtk::pango::EllipsizeMode::End);
    translate_text.set_max_width_chars(40);
    translate_box.append(&translate_text);
    let translate_run = Button::with_label(strings.translate_run);
    translate_run.set_focus_on_click(false);
    translate_run.set_can_focus(false);
    translate_run.add_css_class("kibo-chip");
    translate_box.append(&translate_run);
    let translate_close = Button::with_label("✕");
    translate_close.set_focus_on_click(false);
    translate_close.set_can_focus(false);
    translate_close.add_css_class("kibo-chip");
    translate_close.set_tooltip_text(Some(strings.translate_close));
    translate_box.append(&translate_close);
    root.append(&translate_box);

    // Suggestion bar (WA-01): three fixed slots above the keys. Empty slots
    // keep their size so the window never changes height while typing.
    let suggest_bar = GtkBox::new(Orientation::Horizontal, 6);
    suggest_bar.set_halign(Align::Center);
    let suggest_buttons: [Button; 3] = std::array::from_fn(|_| Button::new());
    for button in &suggest_buttons {
        button.set_focus_on_click(false);
        button.set_can_focus(false);
        button.add_css_class("kibo-suggest");
        button.set_size_request(210, 34);
        button.set_sensitive(false);
        button.set_tooltip_text(Some(strings.suggestion_tooltip));
        suggest_bar.append(button);
    }
    root.append(&suggest_bar);

    // Long-press alternate bubble (hidden unless a key with alternates is held).
    let bubble_box = GtkBox::new(Orientation::Horizontal, 6);
    bubble_box.add_css_class("kibo-bubble");
    bubble_box.set_halign(Align::Center);
    bubble_box.set_visible(false);
    root.append(&bubble_box);

    // Key rows, rebuilt from the active layout.
    let rows_box = GtkBox::new(Orientation::Vertical, 4);
    root.append(&rows_box);

    // Drag grip at the bottom: only drags that start here move the keyboard.
    let grip = GtkBox::new(Orientation::Horizontal, 0);
    grip.add_css_class("kibo-grip");
    grip.set_size_request(-1, 28);
    let grip_label = Label::new(Some(strings.drag));
    grip_label.set_hexpand(true);
    grip_label.set_halign(Align::Center);
    grip.append(&grip_label);
    root.append(&grip);

    window.set_child(Some(&root));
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
        translate_button,
        bubble_box,
        translate_box,
        translate_target,
        translate_source,
        translate_swap,
        translate_text,
        translate_run,
        translate_close,
        suggest_buttons,
        lang_button,
        settings_button,
        hide_button,
        status_label,
        grip,
        style_provider: install_dynamic_css(),
    }
}
