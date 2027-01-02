//! Per-key visual styling: kinds, palette classes, sizes and labels.

use super::helpers::{align_page_label, configure_clip_card_label, set_ltr_text};
use super::*;

pub(super) struct KeyStyle<'a> {
    pub page: Page,
    pub style: RowStyle,
    pub key_height: i32,
    pub shift_active: bool,
    pub clipboard_paused: bool,
    pub modifier_states: [u8; 4],
    pub newline_tooltip: &'a str,
    pub lang_tooltip: &'a str,
    pub emoji_tabs: &'a (
        crate::emoji_ui::EmojiView,
        u8,
        bool,
        crate::i18n::Lang,
        crate::i18n::Strings,
    ),
    pub edit_select: bool,
    pub edit_terminal: bool,
    pub is_clipboard_page: bool,
    pub rtl_text: bool,
    pub state: &'a Rc<RefCell<KeyboardApp>>,
}

pub(super) fn apply_key_style(button: &Button, spec: &KeySpec, ctx: &KeyStyle<'_>) {
    let KeyStyle {
        page,
        style,
        key_height,
        shift_active,
        clipboard_paused,
        modifier_states,
        newline_tooltip,
        lang_tooltip,
        edit_select,
        edit_terminal,
        is_clipboard_page,
        rtl_text,
        state,
        ..
    } = *ctx;
    let emoji_tabs = ctx.emoji_tabs;
    match &spec.kind {
        KeyKind::Shift => {
            if shift_active {
                button.add_css_class("vk-key-active");
            }
            // Gboard shift/caps-lock glyph: filled up arrow above a
            // short baseline bar, drawn with the button text color.
            let shift_icon = crate::toolbar_icons::icon(crate::toolbar_icons::ToolbarIcon::Shift);
            shift_icon.set_size_request(24, 24);
            button.set_child(Some(&shift_icon));
            button.set_tooltip_text(Some(&spec.label));
            button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
            button.set_size_request(52, key_height);
        }
        KeyKind::Modifier(modifier) => {
            let state_code = match modifier {
                Modifier::Ctrl => modifier_states[0],
                Modifier::Alt => modifier_states[1],
                Modifier::Super => modifier_states[3],
                Modifier::Shift => modifier_states[2],
            };
            if state_code == 1 {
                button.add_css_class("vk-mod-active");
            } else if state_code == 2 {
                button.add_css_class("vk-key-active");
            }
            button.set_size_request(58, key_height);
        }
        KeyKind::Control(ControlKey::Backspace) | KeyKind::Control(ControlKey::Delete) => {
            button.set_size_request(56, key_height)
        }
        KeyKind::Control(
            ControlKey::Home | ControlKey::End | ControlKey::PageUp | ControlKey::PageDown,
        ) => button.set_size_request(62, key_height),
        KeyKind::Control(ControlKey::Enter) => button.set_size_request(64, key_height),
        KeyKind::NewLine => {
            button.set_size_request(-1, key_height);
            button.set_tooltip_text(Some(newline_tooltip));
        }
        KeyKind::SwitchLayout => {
            button.set_size_request(64, key_height);
            button.set_tooltip_text(Some(lang_tooltip));
        }
        KeyKind::Control(
            ControlKey::F1
            | ControlKey::F2
            | ControlKey::F3
            | ControlKey::F4
            | ControlKey::F5
            | ControlKey::F6
            | ControlKey::F7
            | ControlKey::F8
            | ControlKey::F9
            | ControlKey::F10
            | ControlKey::F11
            | ControlKey::F12,
        ) => button.set_size_request(62, key_height),
        KeyKind::EditSelect | KeyKind::EditTerminal | KeyKind::EditPaste => {
            let active = (matches!(spec.kind, KeyKind::EditSelect) && edit_select)
                || (matches!(spec.kind, KeyKind::EditTerminal) && edit_terminal);
            if active {
                button.add_css_class("vk-key-active");
            }
            button.set_size_request(64, key_height);
        }
        KeyKind::Chord { .. } => button.set_size_request(58, key_height),
        KeyKind::Language(_) | KeyKind::LanguageAuto => {
            // Native language names can be long ("Chinese
            // (Traditional)"); a smaller font and an ellipsis keep the
            // four-column picker inside the keyboard width.
            button.add_css_class("vk-lang-key");
            button.set_tooltip_text(Some(&spec.label));
            if let Some(label) = button
                .child()
                .and_then(|child| child.downcast::<gtk::Label>().ok())
            {
                label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                label.set_max_width_chars(10);
            }
            button.set_size_request(52, key_height);
        }
        KeyKind::Control(_) | KeyKind::LanguagePagePrev | KeyKind::LanguagePageNext => {
            button.set_size_request(52, key_height)
        }
        KeyKind::LanguagePageIndicator => button.set_size_request(72, key_height),
        KeyKind::Voice => {
            button.set_size_request(64, key_height);
            // The microphone is emoji: use the bundled color font and
            // remove it if that font is unavailable.
            crate::emoji_font::apply_mixed_button_emoji(button, &spec.label);
        }
        KeyKind::ClipPause => {
            if clipboard_paused {
                button.add_css_class("vk-key-active");
            }
            button.add_css_class("vk-clip-icon");
            let icon = if clipboard_paused {
                crate::toolbar_icons::ToolbarIcon::Play
            } else {
                crate::toolbar_icons::ToolbarIcon::Pause
            };
            button.set_child(Some(&crate::toolbar_icons::icon_sized(icon, 22)));
            button.set_tooltip_text(Some(&spec.label));
            button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
        }
        KeyKind::ClipManage => {
            button.add_css_class("vk-clip-icon");
            let pencil =
                crate::toolbar_icons::icon_sized(crate::toolbar_icons::ToolbarIcon::Pencil, 22);
            button.set_child(Some(&pencil));
            button.set_tooltip_text(Some(&spec.label));
            button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
        }
        KeyKind::ClipPausedBanner => {
            button.add_css_class("vk-key-paused");
            button.set_size_request(-1, key_height)
        }
        KeyKind::ClipClear | KeyKind::ClipFilter => {
            button.add_css_class("vk-clip-chip");
            ellipsize_button_label(button, 16);
            button.set_tooltip_text(Some(&spec.label));
            button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
        }
        KeyKind::PageTitle => {
            button.add_css_class("vk-page-title");
            align_page_label(button, rtl_text);
            button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
        }
        KeyKind::SectionLabel => {
            button.add_css_class("vk-section-label");
            align_page_label(button, rtl_text);
            button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
        }
        KeyKind::ClipEmpty => {
            button.add_css_class("vk-clip-empty");
            if let Some(label) = button
                .child()
                .and_then(|child| child.downcast::<gtk::Label>().ok())
            {
                label.set_wrap(true);
                label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                label.set_max_width_chars(44);
                label.set_justify(gtk::Justification::Center);
                label.set_xalign(0.5);
            }
        }
        KeyKind::ClipSpacer => {
            button.add_css_class("vk-clip-spacer");
            button.set_can_target(false);
            button.update_property(&[gtk::accessible::Property::Label("")]);
        }
        KeyKind::ClipPagePrev | KeyKind::ClipPageNext => {
            button.add_css_class("vk-page-chip");
            set_ltr_text(button);
            button.set_size_request(-1, 30)
        }
        KeyKind::ClipPageIndicator => {
            button.add_css_class("vk-page-chip");
            set_ltr_text(button);
            ellipsize_button_label(button, 8);
            button.set_size_request(-1, 30)
        }
        KeyKind::Emoji(crate::emoji_ui::EmojiAction::Search) => {
            button.add_css_class("vk-search-bar");
            button.set_child(Some(&crate::toolbar_icons::icon_label(
                crate::toolbar_icons::ToolbarIcon::Search,
                &spec.label,
                20,
            )));
            button.set_tooltip_text(Some(&spec.label));
            button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
        }
        KeyKind::Emoji(crate::emoji_ui::EmojiAction::StickerSearch) => {
            button.add_css_class("vk-search-bar");
            button.set_child(Some(&crate::toolbar_icons::icon_label(
                crate::toolbar_icons::ToolbarIcon::Search,
                &spec.label,
                20,
            )));
            button.set_tooltip_text(Some(emoji_tabs.4.emoji_sticker_search));
            button.update_property(&[gtk::accessible::Property::Label(
                emoji_tabs.4.emoji_sticker_search,
            )]);
        }
        KeyKind::Emoji(crate::emoji_ui::EmojiAction::Recent) => {
            button.add_css_class("vk-emoji-clock");
            button.set_child(Some(&crate::toolbar_icons::icon_sized(
                crate::toolbar_icons::ToolbarIcon::Clock,
                22,
            )));
            if matches!(emoji_tabs.0, crate::emoji_ui::EmojiView::Recent) {
                button.add_css_class("vk-tab-active");
            }
            button.set_tooltip_text(Some(&spec.label));
            button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
        }
        KeyKind::Emoji(action) if crate::emoji_ui::is_bottom_tab(action) => {
            button.add_css_class("vk-emoji-bottom-tab");
            if matches!(
                action,
                crate::emoji_ui::EmojiAction::EmojiTab | crate::emoji_ui::EmojiAction::StickerTab
            ) {
                button.add_css_class("vk-emoji-glyph");
                crate::emoji_font::apply_button_font(button);
            } else if matches!(action, crate::emoji_ui::EmojiAction::KaomojiTab) {
                // The `:-)` kaomoji face keeps its left-to-right order
                // on the right-to-left keyboard.
                set_ltr_text(button);
            }
            if crate::emoji_ui::is_active_tab(action, &emoji_tabs.0, emoji_tabs.1, emoji_tabs.2) {
                button.add_css_class("vk-tab-active");
            }
            let tip = match action {
                crate::emoji_ui::EmojiAction::KaomojiTab => ":-)",
                crate::emoji_ui::EmojiAction::EmojiTab => emoji_tabs.4.emoji_tooltip,
                crate::emoji_ui::EmojiAction::StickerTab => emoji_tabs.4.emoji_sticker_tab,
                crate::emoji_ui::EmojiAction::GifTab => emoji_tabs.4.emoji_gif_tab,
                _ => "",
            };
            if !tip.is_empty() {
                button.set_tooltip_text(Some(tip));
            }
            button.update_property(&[gtk::accessible::Property::Label(tip)]);
        }
        KeyKind::Emoji(action @ crate::emoji_ui::EmojiAction::KaomojiCategory(_)) => {
            button.add_css_class("vk-kaomoji-chip");
            if crate::emoji_ui::is_active_tab(action, &emoji_tabs.0, emoji_tabs.1, emoji_tabs.2) {
                button.add_css_class("vk-tab-active");
            }
            ellipsize_button_label(button, 10);
            button.set_tooltip_text(Some(&spec.label));
            button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
        }
        KeyKind::Emoji(crate::emoji_ui::EmojiAction::Pick { emoji, .. }) => {
            button.set_size_request(78, key_height);
            if *emoji {
                // Emoji glyphs (including ZWJ sequences and skin
                // variants) must never be ellipsized into "…"; the
                // larger emoji font comes from `.vk-emoji-key`.
                button.add_css_class("vk-emoji-key");
                crate::emoji_font::apply_button_font(button);
            } else {
                button.add_css_class("vk-kaomoji-key");
                button.set_direction(gtk::TextDirection::Ltr);
                if let Some(label) = button
                    .child()
                    .and_then(|child| child.downcast::<gtk::Label>().ok())
                {
                    label.set_direction(gtk::TextDirection::Ltr);
                    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                    label.set_max_width_chars(14);
                }
                button.set_tooltip_text(Some(&spec.label));
            }
        }
        KeyKind::Emoji(crate::emoji_ui::EmojiAction::Prev | crate::emoji_ui::EmojiAction::Next) => {
            button.add_css_class("vk-emoji-page-key");
            set_ltr_text(button);
            button.set_tooltip_text(Some(&spec.label));
        }
        KeyKind::Emoji(action) if crate::emoji_ui::is_tab_action(action) => {
            button.add_css_class("vk-emoji-tab");
            crate::emoji_font::apply_button_font(button);
            if crate::emoji_ui::is_active_tab(action, &emoji_tabs.0, emoji_tabs.1, emoji_tabs.2) {
                button.add_css_class("vk-tab-active");
            }
            let tip = match action {
                crate::emoji_ui::EmojiAction::Group(id) => {
                    crate::emoji_ui::group_name(&emoji_tabs.4, id)
                }
                crate::emoji_ui::EmojiAction::Recent => emoji_tabs.4.emoji_recent.to_string(),
                crate::emoji_ui::EmojiAction::Favorites => emoji_tabs.4.emoji_favorites.to_string(),
                crate::emoji_ui::EmojiAction::Search => emoji_tabs.4.emoji_search.to_string(),
                crate::emoji_ui::EmojiAction::Skin => {
                    if emoji_tabs.1 == 0 {
                        emoji_tabs.4.emoji_skin.to_string()
                    } else {
                        format!(
                            "{} {}",
                            emoji_tabs.4.emoji_skin,
                            crate::emoji_ui::skin_badge(emoji_tabs.1)
                        )
                    }
                }
                crate::emoji_ui::EmojiAction::FavoriteMode => {
                    emoji_tabs.4.emoji_fav_mode.to_string()
                }
                _ => String::new(),
            };
            if !tip.is_empty() {
                button.set_tooltip_text(Some(&tip));
            }
            button.set_size_request(34, key_height);
        }
        KeyKind::Emoji(crate::emoji_ui::EmojiAction::StickerPick { path, name }) => {
            button.add_css_class("vk-sticker-card");
            button.set_size_request(88, key_height.max(54));
            let picture = gtk::Picture::for_filename(path);
            picture.set_content_fit(gtk::ContentFit::Contain);
            picture.set_can_shrink(true);
            picture.set_can_target(false);
            picture.set_size_request(72, 44);
            button.set_child(Some(&picture));
            button.set_tooltip_text(Some(name));
            button.update_property(&[gtk::accessible::Property::Label(name)]);
        }
        KeyKind::Emoji(crate::emoji_ui::EmojiAction::StickerOnlinePick { url, title }) => {
            button.add_css_class("vk-sticker-card");
            button.set_size_request(88, key_height.max(54));
            let preview = state
                .try_borrow()
                .ok()
                .and_then(|st| st.sticker_previews.get(url).cloned());
            if let Some(texture) = preview {
                let picture = gtk::Picture::for_paintable(&texture);
                picture.set_content_fit(gtk::ContentFit::Contain);
                picture.set_can_shrink(true);
                picture.set_can_target(false);
                picture.set_size_request(72, 44);
                button.set_child(Some(&picture));
            } else {
                ellipsize_button_label(button, 8);
            }
            button.set_tooltip_text(Some(title));
            button.update_property(&[gtk::accessible::Property::Label(title)]);
        }
        KeyKind::Emoji(crate::emoji_ui::EmojiAction::GifPick { url, .. }) => {
            button.add_css_class("vk-gif-card");
            button.set_size_request(150, key_height);
            let preview = state
                .try_borrow()
                .ok()
                .and_then(|st| st.gif_previews.get(url).cloned());
            if let Some(texture) = preview {
                // Real thumbnail: the preview image beside the title.
                let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                content.set_valign(gtk::Align::Center);
                let picture = gtk::Picture::for_paintable(&texture);
                picture.set_content_fit(gtk::ContentFit::Cover);
                picture.set_size_request(52, 26);
                picture.set_can_shrink(true);
                let label = gtk::Label::new(Some(&spec.label));
                label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                label.set_max_width_chars(11);
                label.set_halign(gtk::Align::Start);
                label.set_hexpand(true);
                content.append(&picture);
                content.append(&label);
                button.set_child(Some(&content));
            } else {
                ellipsize_button_label(button, 16);
            }
            button.set_tooltip_text(Some(state.borrow().strings.emoji_gif_tap));
            button.update_property(&[gtk::accessible::Property::Label(&spec.label)]);
        }
        KeyKind::Emoji(_) => button.set_size_request(84, key_height),
        KeyKind::SymbolsPage(_) | KeyKind::LettersPage => {
            if page == Page::Emoji {
                button.add_css_class("vk-emoji-letter-tab");
            }
            button.set_size_request(-1, key_height);
        }
        KeyKind::ArabicStyle => {
            button.set_size_request(46, key_height);
            button.add_css_class("vk-key-special");
            button.add_css_class("vk-lang-key");
            button.set_tooltip_text(Some(state.borrow().strings.arabic_style_tooltip));
        }
        KeyKind::Text(text) if text == " " => button.set_size_request(200, key_height),
        KeyKind::Text(text) => {
            if is_clipboard_page && text != " " {
                button.add_css_class("vk-clip-card");
                configure_clip_card_label(button, &spec.label);
            }
        }
    }
    // Gboard-style palette classes: teal special keys, rounded pills
    // at the bottom corners and a white line globe for the language
    // switch. The row direction stays left-to-right as in the images.
    let on_bottom = style == RowStyle::Bottom;
    if spec.label.contains('\n') {
        button.add_css_class("vk-key-two-line");
    }
    match &spec.kind {
        KeyKind::Shift
        | KeyKind::Control(ControlKey::Backspace)
        | KeyKind::Control(ControlKey::Delete) => {
            button.add_css_class("vk-key-special");
            button.add_css_class("vk-key-glyph");
        }
        KeyKind::Control(ControlKey::Enter) => {
            button.add_css_class("vk-key-special");
            button.add_css_class("vk-key-glyph");
            if on_bottom {
                button.add_css_class("vk-key-pill");
            }
        }
        KeyKind::SymbolsPage(_) | KeyKind::LettersPage if page == Page::Emoji => {}
        KeyKind::SymbolsPage(_) | KeyKind::LettersPage => {
            button.add_css_class("vk-key-special");
            if on_bottom {
                button.add_css_class("vk-key-pill");
            }
        }
        KeyKind::SwitchLayout if on_bottom => {
            let globe = crate::toolbar_icons::icon(crate::toolbar_icons::ToolbarIcon::Globe);
            globe.set_size_request(22, 22);
            button.set_child(Some(&globe));
        }
        KeyKind::Text(text)
            if on_bottom && matches!(text.as_str(), "." | "," | "،" | "«" | "»") =>
        {
            button.add_css_class("vk-key-special");
            if matches!(text.as_str(), "," | "،") {
                button.add_css_class("vk-emoji-comma");
            }
        }
        _ => {}
    }
}
