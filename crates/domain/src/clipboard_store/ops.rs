use super::*;

impl ClipboardStore {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Newest stored text (what Paste uses).
    pub fn newest_text(&self) -> Option<String> {
        self.items.first().map(|item| item.text.clone())
    }

    /// Set the optional expiry in days (0 turns it off) and drop items that
    /// are already too old. Pinned items never expire.
    pub fn set_expiry(&mut self, days: u32) -> usize {
        self.expiry_days = days;
        self.prune_expired(now_secs())
    }

    /// Remove expired unpinned items. Pinned items never expire. When
    /// `persist_unpinned` is off the in-memory window is one hour
    /// ([`MEMORY_EXPIRY_SECS`]); when it is on, `expiry_days` applies (0 keeps
    /// items forever). Items with unknown age (`added_at == 0`, stamped on
    /// load) stay.
    pub fn prune_expired(&mut self, now: u64) -> usize {
        let max_age = if self.persist_unpinned {
            if self.expiry_days == 0 {
                return 0;
            }
            u64::from(self.expiry_days).saturating_mul(86_400)
        } else {
            MEMORY_EXPIRY_SECS
        };
        let before = self.items.len();
        self.items.retain(|item| {
            item.pinned || item.added_at == 0 || now.saturating_sub(item.added_at) < max_age
        });
        before - self.items.len()
    }

    /// Add a copied text (digits converted, deduplicated): a new item goes to
    /// the front as unpinned; an existing item moves to the front and keeps
    /// its pinned state. Empty or whitespace-only text is ignored.
    pub fn push(&mut self, text: &str) -> bool {
        if text.is_empty() || text.trim().is_empty() {
            return false;
        }
        let text = crate::digits::latin_digits(text);
        let now = now_secs();
        if let Some(index) = self.items.iter().position(|item| item.text == text) {
            if index == 0 {
                return false;
            }
            let mut item = self.items.remove(index);
            item.added_at = now;
            self.items.insert(0, item);
            return true;
        }
        self.items.insert(
            0,
            ClipItem {
                text,
                pinned: false,
                added_at: now,
            },
        );
        true
    }

    /// Add a manual item as pinned (manual pinned text).
    pub fn add_pinned(&mut self, text: &str) -> bool {
        let text = crate::digits::latin_digits(text);
        if text.trim().is_empty() {
            return false;
        }
        if let Some(item) = self.items.iter_mut().find(|item| item.text == text) {
            if item.pinned {
                return false;
            }
            item.pinned = true;
            item.added_at = now_secs();
            return true;
        }
        self.items.insert(
            0,
            ClipItem {
                text,
                pinned: true,
                added_at: now_secs(),
            },
        );
        true
    }

    /// Toggle the pin state of the item at `index`; returns the new state.
    pub fn toggle_pin(&mut self, index: usize) -> Option<bool> {
        let item = self.items.get_mut(index)?;
        item.pinned = !item.pinned;
        item.added_at = now_secs();
        Some(item.pinned)
    }

    /// Set the pin state of the item at `index`.
    pub fn set_pinned(&mut self, index: usize, pinned: bool) -> bool {
        match self.items.get_mut(index) {
            Some(item) => {
                item.pinned = pinned;
                item.added_at = now_secs();
                true
            }
            None => false,
        }
    }

    /// Delete the item at `index`.
    pub fn delete(&mut self, index: usize) -> Option<ClipItem> {
        if index < self.items.len() {
            Some(self.items.remove(index))
        } else {
            None
        }
    }

    /// True when the item with exactly this text is pinned.
    pub fn is_pinned(&self, text: &str) -> bool {
        self.items
            .iter()
            .any(|item| item.text == text && item.pinned)
    }

    /// Toggle the pin state of the item with exactly this text; returns the
    /// new state, or `None` when no item has this text.
    pub fn toggle_pin_text(&mut self, text: &str) -> Option<bool> {
        let item = self.items.iter_mut().find(|item| item.text == text)?;
        item.pinned = !item.pinned;
        item.added_at = now_secs();
        Some(item.pinned)
    }

    /// Replace the text of the item with exactly `old` by `new` (digits
    /// converted). The item keeps its position and pin state unless `new`
    /// already exists, in which case the old item is dropped. Returns false
    /// when `old` is missing or `new` is empty/whitespace.
    pub fn replace_text(&mut self, old: &str, new: &str) -> bool {
        if new.trim().is_empty() {
            return false;
        }
        let new = crate::digits::latin_digits(new);
        let Some(index) = self.items.iter().position(|item| item.text == old) else {
            return false;
        };
        if old == new {
            return false;
        }
        let item = self.items.remove(index);
        if let Some(existing) = self.items.iter_mut().find(|other| other.text == new) {
            existing.pinned |= item.pinned;
            return true;
        }
        self.items.insert(
            index.min(self.items.len()),
            ClipItem {
                text: new,
                pinned: item.pinned,
                added_at: item.added_at,
            },
        );
        true
    }

    /// Delete the item with exactly this text.
    pub fn delete_text(&mut self, text: &str) -> Option<ClipItem> {
        let index = self.items.iter().position(|item| item.text == text)?;
        self.delete(index)
    }

    /// Delete every unpinned item; returns how many were removed.
    pub fn clear_unpinned(&mut self) -> usize {
        let before = self.items.len();
        self.items.retain(|item| item.pinned);
        before - self.items.len()
    }

    /// Delete several items by index (multi-select delete); out-of-range
    /// indices are ignored and duplicates count once. Returns how many items
    /// were removed.
    pub fn delete_many(&mut self, indices: &[usize]) -> usize {
        let mut sorted: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|index| *index < self.items.len())
            .collect();
        sorted.sort_unstable();
        sorted.dedup();
        let removed = sorted.len();
        for index in sorted.into_iter().rev() {
            self.items.remove(index);
        }
        removed
    }

    /// One page of the history for on-demand loading at any size: pinned
    /// items first, then unpinned, each group newest first, filtered by
    /// `filter` and an optional case-insensitive text `query`. Returns
    /// `(matching_total, page_items)`; only the page is cloned, so a very
    /// large history costs one scan and no full copy.
    pub fn page(
        &self,
        filter: crate::clipboard_detect::ClipFilter,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> (usize, Vec<ClipItem>) {
        let needle = query.trim().to_lowercase();
        let mut total = 0usize;
        let mut out = Vec::new();
        for pinned in [true, false] {
            for item in self.items.iter().filter(|item| item.pinned == pinned) {
                if !needle.is_empty() && !item.text.to_lowercase().contains(&needle) {
                    continue;
                }
                if !crate::clipboard_detect::matches_filter(
                    &crate::clipboard_detect::detect(&item.text),
                    filter,
                ) {
                    continue;
                }
                if total >= offset && out.len() < limit {
                    out.push(item.clone());
                }
                total += 1;
            }
        }
        (total, out)
    }

    /// Indices of items whose text contains `query` (case-insensitive).
    pub fn search(&self, query: &str) -> Vec<usize> {
        let needle = query.to_lowercase();
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.text.to_lowercase().contains(&needle))
            .map(|(index, _)| index)
            .collect()
    }

    /// Item texts in display order: pinned first, then the other items, each
    /// group newest first, limited to `max` rows.
    pub fn visible_texts(&self, max: usize) -> Vec<String> {
        self.items
            .iter()
            .filter(|item| item.pinned)
            .chain(self.items.iter().filter(|item| !item.pinned))
            .take(max)
            .map(|item| item.text.clone())
            .collect()
    }
}
