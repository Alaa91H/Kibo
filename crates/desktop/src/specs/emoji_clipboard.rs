use super::*;

pub(crate) fn emoji_control(action: EmojiAction, label: &str) -> KeySpec {
    KeySpec {
        kind: KeyKind::Emoji(action),
        label: label.to_string(),
    }
}

pub(crate) fn emoji_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    // Gboard-style icon tabs: Recent, the nine Unicode categories in order
    // (their emoji icon comes from the data file), then Search, Favorites,
    // global skin tone and favorite mode. Every tab is an emoji glyph; the
    // grid below holds emoji only (no kaomoji or text symbols).
    let supported = |icon: &str| crate::emoji_font::glyph_supported(&st.window, icon);
    let mut tabs = Vec::new();
    let mut push_tab = |action: EmojiAction, icon: &str| {
        if supported(icon) {
            tabs.push(emoji_control(action, icon));
        }
    };
    push_tab(EmojiAction::Recent, "🕘");
    for group in domain::emoji::groups() {
        push_tab(EmojiAction::Group(group.0.clone()), &group.2);
    }
    push_tab(EmojiAction::Search, "🔎");
    push_tab(EmojiAction::Favorites, "❤️");
    let skin_icon = if st.emoji_skin_tone == 0 {
        "✋".to_string()
    } else {
        format!("✋{}", emoji_ui::skin_badge(st.emoji_skin_tone))
    };
    push_tab(EmojiAction::Skin, &skin_icon);
    push_tab(EmojiAction::FavoriteMode, "⭐");
    let mut rows = Vec::new();
    if !tabs.is_empty() {
        rows.push(tabs);
    }
    for chunk in emoji_ui::page_items(st).chunks(8) {
        rows.push(
            chunk
                .iter()
                .map(|item| {
                    emoji_control(
                        EmojiAction::Pick {
                            glyph: item.base.clone(),
                            emoji: item.emoji,
                        },
                        &item.glyph,
                    )
                })
                .collect(),
        );
    }
    let mut bottom = vec![
        emoji_control(EmojiAction::Prev, "‹"),
        emoji_control(EmojiAction::Next, "›"),
    ];
    bottom.extend(utility_bottom_row(st));
    rows.push(bottom);
    rows
}

/// Localized name of the active clipboard filter (the log keeps `name()`).
pub(crate) fn clip_filter_label(st: &KeyboardApp) -> &'static str {
    match st.clip_filter {
        domain::clipboard_detect::ClipFilter::All => st.strings.clip_filter_all,
        domain::clipboard_detect::ClipFilter::Text => st.strings.clip_filter_text,
        domain::clipboard_detect::ClipFilter::Links => st.strings.clip_filter_links,
        domain::clipboard_detect::ClipFilter::Otp => st.strings.clip_filter_otp,
    }
}

/// Clipboard entries shown per in-keyboard page (matches the display limit).
pub(crate) const CLIPBOARD_PAGE_SIZE: usize = domain::clipboard_store::DISPLAY_LIMIT;

/// Number of clipboard pages for `total` matching entries (at least one).
pub(crate) fn clipboard_page_count_for(total: usize) -> usize {
    total.div_ceil(CLIPBOARD_PAGE_SIZE).max(1)
}

/// Next clipboard page index after one forward/backward step (wraps around).
pub(crate) fn flipped_clipboard_page(current: usize, pages: usize, forward: bool) -> usize {
    let pages = pages.max(1);
    let current = current.min(pages - 1);
    if forward {
        (current + 1) % pages
    } else {
        (current + pages - 1) % pages
    }
}

/// Clipboard entries matching the active filter, in store order.
pub(crate) fn clipboard_filtered(st: &KeyboardApp) -> Vec<String> {
    let texts = st.clip_store.visible_texts(usize::MAX);
    domain::clipboard_detect::filter_texts(&texts, st.clip_filter)
        .into_iter()
        .cloned()
        .collect()
}

pub(crate) fn clipboard_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let filtered = clipboard_filtered(st);
    let pages = clipboard_page_count_for(filtered.len());
    let page = st.clip_page.min(pages - 1);
    let mut rows: Vec<Vec<KeySpec>> = Vec::new();
    if st.clip_store.paused {
        rows.push(vec![KeySpec {
            kind: KeyKind::ClipPausedBanner,
            label: st.strings.clip_paused_banner.to_string(),
        }]);
    }
    rows.extend(
        filtered
            .into_iter()
            .skip(page * CLIPBOARD_PAGE_SIZE)
            .take(CLIPBOARD_PAGE_SIZE)
            .map(|text| {
                let text = text.clone();
                let det = domain::clipboard_detect::detect(&text);
                let mut label = if det.kind == domain::clipboard_detect::ClipKind::Otp {
                    // KBoard-style OTP highlight: lock badge and grouped digits.
                    let code = det.digits.as_deref().unwrap_or(&text);
                    format!("🔑 {}", domain::clipboard_detect::format_otp(code))
                } else {
                    // Link entries show a readable host/path card when the
                    // URL has one (`clipboard_detect::link_card`); other text
                    // keeps the plain summary.
                    let summary = if det.kind == domain::clipboard_detect::ClipKind::Link {
                        match domain::clipboard_detect::link_card(&text) {
                            Some((host, path)) => {
                                summarize(&format!("{host}{path}"), CLIPBOARD_LABEL_CHARS)
                            }
                            None => summarize(&text, CLIPBOARD_LABEL_CHARS),
                        }
                    } else {
                        summarize(&text, CLIPBOARD_LABEL_CHARS)
                    };
                    let mut label = summary;
                    if let Some(badge) = domain::clipboard_detect::badge(&det) {
                        label = format!("{badge} {label}");
                    }
                    label
                };
                if st.clip_store.is_pinned(&text) {
                    label = format!("📌 {label}");
                }
                vec![KeySpec {
                    kind: KeyKind::Text(text.clone()),
                    label,
                }]
            }),
    );
    let pause_label = if st.clip_store.paused {
        st.strings.clip_resume
    } else {
        st.strings.clip_pause
    };
    let mut controls = vec![
        KeySpec {
            kind: KeyKind::ClipPause,
            label: pause_label.to_string(),
        },
        KeySpec {
            kind: KeyKind::ClipClear,
            label: st.strings.clip_clear.to_string(),
        },
        KeySpec {
            kind: KeyKind::ClipManage,
            label: st.strings.clip_manage.to_string(),
        },
        KeySpec {
            kind: KeyKind::ClipFilter,
            label: format!("{}: {}", st.strings.clip_filter, clip_filter_label(st)),
        },
    ];
    if pages > 1 {
        controls.push(KeySpec {
            kind: KeyKind::ClipPagePrev,
            label: "‹".into(),
        });
        controls.push(KeySpec {
            kind: KeyKind::ClipPageIndicator,
            label: format!("{}/{}", page + 1, pages),
        });
        controls.push(KeySpec {
            kind: KeyKind::ClipPageNext,
            label: "›".into(),
        });
    }
    rows.push(controls);
    rows.push(utility_bottom_row(st));
    rows
}
