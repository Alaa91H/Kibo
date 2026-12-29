use super::*;

pub(crate) const PAGE_SIZE: usize = 100;
pub(crate) const LABEL_CHARS: usize = 40;

/// Disk store plus the memory-only unpinned items of the running keyboard.
pub(crate) fn fresh_store(state: &Rc<RefCell<KeyboardApp>>) -> ClipboardStore {
    let mut store = clipboard_path()
        .map(|path| ClipboardStore::load(&path))
        .unwrap_or_default();
    let memory = state.borrow().clip_store.clone();
    store.merge_memory(&memory);
    store
}

pub(crate) fn persist(state: &Rc<RefCell<KeyboardApp>>, store: &ClipboardStore) -> bool {
    let Some(path) = clipboard_path() else {
        state
            .borrow()
            .emit("VKBD clipboard window save_failed error=\"no data directory\"");
        return false;
    };
    match store.save(&path) {
        Ok(()) => true,
        Err(err) => {
            state.borrow().emit(&format!(
                "VKBD clipboard window save_failed error=\"{}\"",
                escape(&format!("{err:#}"))
            ));
            false
        }
    }
}

/// Save the store and make the app's clipboard page show the new items at
/// once (the page reads `KeyboardApp::clip_store` when it rebuilds).
pub(crate) fn commit(state: &Rc<RefCell<KeyboardApp>>, store: &ClipboardStore) -> bool {
    if !persist(state, store) {
        return false;
    }
    state.borrow_mut().clip_store = store.clone();
    true
}

pub(crate) fn row_label(item: &ClipItem, unit: &str) -> String {
    let mark = if item.pinned { "📌 " } else { "" };
    let det = domain::clipboard_detect::detect(&item.text);
    let badge = domain::clipboard_detect::badge(&det)
        .map(|b| format!("{b} "))
        .unwrap_or_default();
    // Link entries show a host/path card label when the URL has one.
    let summary = if det.kind == domain::clipboard_detect::ClipKind::Link {
        match domain::clipboard_detect::link_card(&item.text) {
            Some((host, path)) => format!("{host}{path}"),
            None => summarize(&item.text, LABEL_CHARS),
        }
    } else {
        summarize(&item.text, LABEL_CHARS)
    };
    format!(
        "{badge}{mark}{} ({} {unit})",
        summarize(&summary, LABEL_CHARS),
        item.text.chars().count()
    )
}

/// One page of matching items (pinned first) and the total match count.
pub(crate) fn matching_items(
    store: &ClipboardStore,
    query: &str,
    page: usize,
) -> (usize, Vec<ClipItem>) {
    store.page(ClipFilter::All, query, page * PAGE_SIZE, PAGE_SIZE)
}

/// Widgets shared by the window's signal handlers.
pub(crate) struct Ui {
    pub(crate) state: Rc<RefCell<KeyboardApp>>,
    pub(crate) list: ListBox,
    pub(crate) search: Entry,
    pub(crate) editor: TextView,
    pub(crate) selected: Rc<RefCell<Option<String>>>,
    pub(crate) clear_armed: Rc<Cell<bool>>,
    pub(crate) clear: Button,
    pub(crate) pause: Button,
    pub(crate) page: Rc<Cell<usize>>,
    pub(crate) pager: Label,
}

impl Ui {
    pub(crate) fn clear_label(&self) -> &'static str {
        self.state.borrow().strings.clip_clear
    }

    /// Cancel a pending Clear unpinned confirmation after any other action.
    pub(crate) fn disarm(&self) {
        if self.clear_armed.get() {
            self.clear_armed.set(false);
            self.clear.set_label(self.clear_label());
        }
    }

    /// Rebuild the list rows for the current search text and page.
    pub(crate) fn refresh(&self, log_search: bool) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let store = fresh_store(&self.state);
        let unit = self.state.borrow().strings.clip_chars_unit;
        let query = self.search.text().to_string();
        let pages = {
            let (total, _) = matching_items(&store, &query, 0);
            total.div_ceil(PAGE_SIZE).max(1)
        };
        if self.page.get() >= pages {
            self.page.set(pages - 1);
        }
        let (total, items) = matching_items(&store, &query, self.page.get());
        for item in &items {
            let row = ListBoxRow::new();
            let text = row_label(item, unit);
            let (cleaned, attrs) = {
                let st = self.state.borrow();
                crate::emoji_font::sanitize_mixed_emoji(&st.window, &text)
            };
            let label = Label::new(Some(&cleaned));
            label.set_attributes(attrs.as_ref());
            label.set_halign(Align::Start);
            label.set_margin_top(6);
            label.set_margin_bottom(6);
            label.set_margin_start(8);
            label.set_margin_end(8);
            row.set_child(Some(&label));
            self.list.append(&row);
        }
        self.pager
            .set_label(&format!("{} / {}", self.page.get() + 1, pages));
        if log_search {
            self.state.borrow().emit(&format!(
                "VKBD clipboard window search query_chars={} matches={} page={} pages={}",
                query.chars().count(),
                total,
                self.page.get() + 1,
                pages
            ));
        }
        // Keep the editor on the selected item when it is still visible.
        let current = self.selected.borrow().clone();
        if let Some(text) = current {
            if items.iter().any(|item| item.text == text) {
                self.editor.buffer().set_text(&text);
            } else {
                *self.selected.borrow_mut() = None;
                self.editor.buffer().set_text("");
            }
        }
    }

    /// Texts of every highlighted list row on the current page.
    pub(crate) fn checked_texts(&self) -> Vec<String> {
        let store = fresh_store(&self.state);
        let query = self.search.text();
        let (_, items) = matching_items(&store, &query, self.page.get());
        self.list
            .selected_rows()
            .into_iter()
            .filter_map(|row| {
                let index = usize::try_from(row.index()).ok()?;
                items.get(index).map(|item| item.text.clone())
            })
            .collect()
    }

    pub(crate) fn save_edit(&self, new_text: &str) {
        let old = self.selected.borrow().clone();
        let mut store = fresh_store(&self.state);
        let changed = match &old {
            Some(old) => store.replace_text(old, new_text),
            None => store.add_pinned(new_text),
        };
        if !changed {
            self.state.borrow().emit(&format!(
                "VKBD clipboard window action=save changed=0 chars={}",
                new_text.chars().count()
            ));
            return;
        }
        if commit(&self.state, &store) {
            *self.selected.borrow_mut() = Some(domain::digits::latin_digits(new_text));
            self.state.borrow().emit(&format!(
                "VKBD clipboard window action=save changed=1 chars={} entries={}",
                new_text.chars().count(),
                store.len()
            ));
        } else {
            *self.selected.borrow_mut() = old;
        }
        crate::rows::request_rebuild(&self.state);
    }

    pub(crate) fn toggle_pin(&self) {
        let Some(text) = self.selected.borrow().clone() else {
            return;
        };
        let mut store = fresh_store(&self.state);
        let Some(pinned) = store.toggle_pin_text(&text) else {
            return;
        };
        if commit(&self.state, &store) {
            self.state.borrow().emit(&format!(
                "VKBD clipboard window action=pin pinned={} chars={} entries={}",
                u8::from(pinned),
                text.chars().count(),
                store.len()
            ));
        }
        crate::rows::request_rebuild(&self.state);
    }

    /// Delete every checked row; with no highlighted rows delete the item in
    /// the editor selection (the pre-paging behavior).
    pub(crate) fn delete(&self) {
        let checked = self.checked_texts();
        let mut store = fresh_store(&self.state);
        if !checked.is_empty() {
            let removed = checked
                .iter()
                .filter(|text| store.delete_text(text).is_some())
                .count();
            if removed > 0 && commit(&self.state, &store) {
                let editor_selected = self.selected.borrow().clone();
                if editor_selected.is_some_and(|text| checked.contains(&text)) {
                    *self.selected.borrow_mut() = None;
                }
                self.state.borrow().emit(&format!(
                    "VKBD clipboard window action=delete_selected removed={removed} entries={}",
                    store.len()
                ));
                crate::rows::request_rebuild(&self.state);
            }
            return;
        }
        let Some(text) = self.selected.borrow().clone() else {
            return;
        };
        if store.delete_text(&text).is_none() {
            return;
        }
        if commit(&self.state, &store) {
            *self.selected.borrow_mut() = None;
            self.state.borrow().emit(&format!(
                "VKBD clipboard window action=delete chars={} entries={}",
                text.chars().count(),
                store.len()
            ));
        }
        crate::rows::request_rebuild(&self.state);
    }

    pub(crate) fn clear_unpinned(&self) {
        let mut store = fresh_store(&self.state);
        let removed = store.clear_unpinned();
        if commit(&self.state, &store) {
            self.state.borrow().emit(&format!(
                "VKBD clipboard window action=clear removed={removed} entries={}",
                store.len()
            ));
        }
        crate::rows::request_rebuild(&self.state);
    }

    /// Pause or resume saving new copies (same store flag as the page key).
    pub(crate) fn toggle_pause(&self) {
        let mut store = fresh_store(&self.state);
        store.paused = !store.paused;
        let paused = store.paused;
        if commit(&self.state, &store) {
            self.state
                .borrow()
                .emit(&format!("VKBD clipboard paused={}", u8::from(paused)));
        }
        crate::rows::request_rebuild(&self.state);
    }

    pub(crate) fn sync_pause_label(&self) {
        let strings = self.state.borrow().strings;
        let paused = fresh_store(&self.state).paused;
        self.pause.set_label(if paused {
            strings.clip_resume
        } else {
            strings.clip_pause
        });
    }
}
