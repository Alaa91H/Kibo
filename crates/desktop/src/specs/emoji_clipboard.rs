use super::*;

pub(crate) fn emoji_control(action: EmojiAction, label: &str) -> KeySpec {
    KeySpec {
        kind: KeyKind::Emoji(action),
        label: label.to_string(),
    }
}

/// Gboard emoji page rows: search bar with the recents clock, a category
/// icon row, one section label, the emoji grid in eight columns, and the
/// bottom bar with the letters key, kaomoji and emoji tabs, paging and
/// Backspace. The kaomoji tab swaps the category row for category chips and
/// the grid for four-column kaomoji rows.
pub(crate) fn emoji_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    let supported = |icon: &str| crate::emoji_font::glyph_supported(&st.window, icon);
    let mut rows: Vec<Vec<KeySpec>> = Vec::new();

    // Search bar row: the clock opens Recently used, the bar starts search.
    let gif_view = matches!(st.emoji_view, EmojiView::Gif(_));
    let sticker_view = matches!(st.emoji_view, EmojiView::Stickers);
    if sticker_view {
        // Compact search control (full label in its tooltip) so the search,
        // add and paste controls share one row inside the keyboard width.
        rows.push(vec![
            emoji_control(EmojiAction::StickerSearch, st.strings.emoji_search),
            emoji_control(
                EmojiAction::StickerAdd,
                &format!("+ {}", st.strings.emoji_sticker_add),
            ),
            emoji_control(EmojiAction::StickerPaste, st.strings.edit_paste),
        ]);
    } else {
        let search_label = if gif_view {
            st.strings.emoji_gif_hint.to_string()
        } else {
            emoji_ui::search_placeholder(st)
        };
        let search_row = vec![
            emoji_control(EmojiAction::Recent, st.strings.emoji_recent),
            emoji_control(EmojiAction::Search, &search_label),
        ];
        rows.push(search_row);
        // Language-aware GIF search suggestions directly under the search
        // bar; the row scrolls sideways with drag or wheel.
        if gif_view && !st.transient.session_text().emoji_query_active() {
            let suggestions = domain::gif::suggestions(st.lang.code());
            if !suggestions.is_empty() {
                rows.push(
                    suggestions
                        .into_iter()
                        .map(|term| emoji_control(EmojiAction::GifSuggestion(term.clone()), &term))
                        .collect(),
                );
            }
        }
    }

    let kaomoji_view = matches!(st.emoji_view, EmojiView::Kaomoji(_));
    if kaomoji_view {
        // Kaomoji category chips in two compact rows (the reference scrolls
        // them sideways; the desktop page wraps them so every chip is visible).
        let chips: Vec<KeySpec> = domain::emoji::kaomoji_categories()
            .iter()
            .map(|category| {
                emoji_control(
                    EmojiAction::KaomojiCategory(category.id.clone()),
                    &emoji_ui::kaomoji_category_name(st.lang, &category.id),
                )
            })
            .collect();
        for chunk in chips.chunks(5) {
            rows.push(chunk.to_vec());
        }
    } else if sticker_view {
        // The gallery uses its own add/paste row above.
    } else {
        // Category icons: the nine Unicode groups, favorites, skin tone and
        // favorite mode. Recent lives on the clock button above, Search on
        // the search bar. GIF and stickers live in the bottom bar.
        let mut tabs = Vec::new();
        let mut push_tab = |action: EmojiAction, icon: &str| {
            if supported(icon) {
                tabs.push(emoji_control(action, icon));
            }
        };
        for group in domain::emoji::groups() {
            push_tab(EmojiAction::Group(group.0.clone()), &group.2);
        }
        push_tab(EmojiAction::Favorites, "❤️");
        // Skin tones stay available on long-press; keeping the tab row to
        // twelve buttons leaves room for the trailing GIF tab.
        push_tab(EmojiAction::FavoriteMode, "⭐");
        drop(push_tab);
        if !tabs.is_empty() {
            rows.push(tabs);
        }
    }

    rows.push(vec![KeySpec {
        kind: KeyKind::SectionLabel,
        label: emoji_section_label(st),
    }]);

    if sticker_view {
        // Online stickers fill the gallery from the keyless providers; a
        // search replaces the local stickers with the online results.
        let show_local = st.sticker_query.trim().is_empty();
        if st.sticker_pending {
            rows.push(vec![KeySpec {
                kind: KeyKind::SectionLabel,
                label: st.strings.emoji_sticker_loading.to_string(),
            }]);
        } else if let Some(status) = &st.sticker_status {
            rows.push(vec![KeySpec {
                kind: KeyKind::SectionLabel,
                label: status.clone(),
            }]);
        }
        const STICKER_COLUMNS: usize = 4;
        if show_local {
            for chunk in st.stickers.chunks(STICKER_COLUMNS) {
                let mut row: Vec<KeySpec> = chunk
                    .iter()
                    .map(|sticker| {
                        emoji_control(
                            EmojiAction::StickerPick {
                                path: sticker.path.to_string_lossy().into_owned(),
                                name: sticker.name.clone(),
                            },
                            &sticker.name,
                        )
                    })
                    .collect();
                // Keep a four-column grid even on the last partial row so
                // every sticker card has the same width.
                while row.len() < STICKER_COLUMNS {
                    row.push(KeySpec {
                        kind: KeyKind::ClipSpacer,
                        label: String::new(),
                    });
                }
                rows.push(row);
            }
        }
        for chunk in st.sticker_results.chunks(STICKER_COLUMNS) {
            let mut row: Vec<KeySpec> = chunk
                .iter()
                .map(|item| {
                    let title = if item.title.trim().is_empty() {
                        st.strings.emoji_sticker_tab.to_string()
                    } else {
                        item.title.chars().take(18).collect::<String>()
                    };
                    emoji_control(
                        EmojiAction::StickerOnlinePick {
                            url: item.url.clone(),
                            title: title.clone(),
                        },
                        &title,
                    )
                })
                .collect();
            while row.len() < STICKER_COLUMNS {
                row.push(KeySpec {
                    kind: KeyKind::ClipSpacer,
                    label: String::new(),
                });
            }
            rows.push(row);
        }
        if show_local
            && st.stickers.is_empty()
            && st.sticker_results.is_empty()
            && !st.sticker_pending
            && st.sticker_status.is_none()
        {
            rows.push(vec![KeySpec {
                kind: KeyKind::SectionLabel,
                label: st.strings.emoji_sticker_empty.to_string(),
            }]);
        }
    } else if gif_view {
        // GIF results: three cards per row; the whole grid scrolls, so every
        // result of the search is reachable (no paging).
        if let Some(status) = &st.gif_status {
            rows.push(vec![KeySpec {
                kind: KeyKind::SectionLabel,
                label: status.clone(),
            }]);
        } else if st.gif_pending {
            rows.push(vec![KeySpec {
                kind: KeyKind::SectionLabel,
                label: st.strings.emoji_gif_loading.to_string(),
            }]);
        }
        const GIF_COLUMNS: usize = 3;
        for chunk in st.gif_results.chunks(GIF_COLUMNS) {
            rows.push(
                chunk
                    .iter()
                    .map(|item| {
                        let title = if item.title.trim().is_empty() {
                            "GIF".to_string()
                        } else {
                            item.title.chars().take(18).collect::<String>()
                        };
                        emoji_control(
                            EmojiAction::GifPick {
                                url: item.url.clone(),
                                title: title.clone(),
                            },
                            &title,
                        )
                    })
                    .collect(),
            );
        }
    } else {
        let columns = if kaomoji_view { 4 } else { 8 };
        for chunk in emoji_ui::page_items(st).chunks(columns) {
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
    }

    // Gboard bottom bar: letters, kaomoji tab and emoji tab; the grid scrolls
    // instead of paging. Backspace closes the row.
    let mut bottom = vec![
        KeySpec {
            kind: KeyKind::LettersPage,
            label: letters_toggle_label(st.layout.id().is_arabic_script()).into(),
        },
        emoji_control(EmojiAction::KaomojiTab, ":-)"),
        emoji_control(EmojiAction::StickerTab, "🏷️"),
        emoji_control(EmojiAction::EmojiTab, "😀"),
    ];
    if st.config.gifs.enabled {
        bottom.push(emoji_control(EmojiAction::GifTab, st.strings.emoji_gif_tab));
    }
    bottom.push(KeySpec {
        kind: KeyKind::Control(ControlKey::Backspace),
        label: st.strings.backspace.to_string(),
    });
    rows.push(bottom);
    rows
}

/// Section label above the emoji or kaomoji grid.
fn emoji_section_label(st: &KeyboardApp) -> String {
    match &st.emoji_view {
        EmojiView::Favorites => st.strings.emoji_favorites.to_string(),
        EmojiView::Recent => match st.lang {
            crate::i18n::Lang::Ar => "الإيموجي المستخدم مؤخرًا".to_string(),
            crate::i18n::Lang::En => "Recently used emoji".to_string(),
            _ => st.strings.emoji_recent.to_string(),
        },
        EmojiView::Category(group) => emoji_ui::group_name(&st.strings, group),
        EmojiView::Search(query) => {
            format!("{}: {query}", st.strings.emoji_search)
        }
        EmojiView::Kaomoji(category) => emoji_ui::kaomoji_category_name(st.lang, category),
        EmojiView::Gif(query) => {
            if query.trim().is_empty() {
                st.strings.emoji_gif_tab.to_string()
            } else {
                format!("{}: {query}", st.strings.emoji_gif_tab)
            }
        }
        EmojiView::Stickers => {
            if st.sticker_query.trim().is_empty() {
                st.strings.emoji_sticker_tab.to_string()
            } else {
                format!("{}: {}", st.strings.emoji_sticker_tab, st.sticker_query)
            }
        }
    }
}

/// Localized name of the active clipboard filter (the log keeps `name()`).
#[allow(dead_code)]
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

/// Gboard clipboard page: header with the edit (manage), pause, clear,
/// filter controls and title; pinned and recent sections of two-column text
/// cards; optional page footer; utility bottom row. Cards keep the full
/// entry text (summarized and wrapped), and long-press opens Paste / Pin /
/// Edit / Delete.
pub(crate) fn clipboard_rows(st: &KeyboardApp) -> Vec<Vec<KeySpec>> {
    // The whole clipboard list scrolls in one page; no page footer buttons.
    let visible: Vec<String> = clipboard_filtered(st).into_iter().take(400).collect();
    let mut rows: Vec<Vec<KeySpec>> = Vec::new();
    if st.clip_store.paused {
        rows.push(vec![KeySpec {
            kind: KeyKind::ClipPausedBanner,
            label: st.strings.clip_paused_banner.to_string(),
        }]);
    }
    if visible.is_empty() {
        rows.push(vec![KeySpec {
            kind: KeyKind::ClipEmpty,
            label: st.strings.clipboard_empty.to_string(),
        }]);
    } else {
        let (pinned, recent): (Vec<String>, Vec<String>) = visible
            .into_iter()
            .partition(|text| st.clip_store.is_pinned(text));
        if !pinned.is_empty() {
            rows.push(vec![KeySpec {
                kind: KeyKind::SectionLabel,
                label: clip_pinned_label(st),
            }]);
            push_clip_cards(&mut rows, pinned);
        }
        if !recent.is_empty() {
            rows.push(vec![KeySpec {
                kind: KeyKind::SectionLabel,
                label: clip_recent_label(st),
            }]);
            push_clip_cards(&mut rows, recent);
        }
    }
    // The clipboard list fills the page and scrolls; there is no bottom bar.
    rows
}

/// Label of the pinned section ("Pinned items" in Arabic/English, the
/// localized Pin word elsewhere).
fn clip_pinned_label(st: &KeyboardApp) -> String {
    match st.lang {
        crate::i18n::Lang::Ar => "العناصر المثبتة".to_string(),
        crate::i18n::Lang::En => "Pinned items".to_string(),
        _ => st.strings.clip_pin.to_string(),
    }
}

/// Label of the recent (unpinned) section.
fn clip_recent_label(st: &KeyboardApp) -> String {
    match st.lang {
        crate::i18n::Lang::Ar => "الأحدث".to_string(),
        crate::i18n::Lang::En => "Latest".to_string(),
        _ => st.strings.emoji_recent.to_string(),
    }
}

/// Card preview: OTP codes stay formatted and monospace; everything else is
/// the summarized entry text wrapped over up to three lines on the card.
fn clip_card_label(text: &str) -> String {
    let det = domain::clipboard_detect::detect(text);
    if det.kind == domain::clipboard_detect::ClipKind::Otp {
        let code = det.digits.as_deref().unwrap_or(text);
        domain::clipboard_detect::format_otp(code)
    } else {
        summarize(text, 180)
    }
}

/// Two clipboard cards per row; an odd last entry keeps half width with an
/// invisible spacer beside it.
fn push_clip_cards(rows: &mut Vec<Vec<KeySpec>>, items: Vec<String>) {
    for pair in items.chunks(2) {
        let mut row: Vec<KeySpec> = pair
            .iter()
            .map(|text| KeySpec {
                kind: KeyKind::Text(text.clone()),
                label: clip_card_label(text),
            })
            .collect();
        if row.len() == 1 {
            row.push(KeySpec {
                kind: KeyKind::ClipSpacer,
                label: String::new(),
            });
        }
        rows.push(row);
    }
}
