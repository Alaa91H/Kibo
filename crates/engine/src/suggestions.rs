//! Suggestion list, identifiers, revisions and selection state.

use crate::{MAX_SUGGESTIONS, Revision, SuggestionId};

/// One suggestion with an identifier valid for its revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub id: SuggestionId,
    pub revision: Revision,
    pub text: String,
}

/// Current suggestions. Every replacement increments the revision and gives
/// each item a fresh identifier; old identifiers are stale after replacement.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SuggestionState {
    items: Vec<Suggestion>,
    next_id: u64,
    revision: u64,
    selected: Option<SuggestionId>,
}

impl SuggestionState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn items(&self) -> &[Suggestion] {
        &self.items
    }

    pub fn revision(&self) -> Revision {
        Revision(self.revision)
    }

    pub fn selected(&self) -> Option<SuggestionId> {
        self.selected
    }

    /// Replace the list, bump the revision and clear the selection.
    pub fn replace(&mut self, labels: Vec<String>) -> Revision {
        self.revision = self.revision.saturating_add(1);
        let revision = Revision(self.revision);
        self.items = labels
            .into_iter()
            .take(MAX_SUGGESTIONS)
            .map(|text| {
                self.next_id = self.next_id.saturating_add(1);
                Suggestion {
                    id: SuggestionId(self.next_id),
                    revision,
                    text,
                }
            })
            .collect();
        self.selected = None;
        revision
    }

    /// Replace with an empty list and bump the revision.
    pub fn clear(&mut self) -> Revision {
        self.replace(Vec::new())
    }

    /// Select an item only when both its identifier and revision are current.
    pub fn select(&mut self, id: SuggestionId, revision: Revision) -> bool {
        if revision != self.revision() {
            return false;
        }
        if self.items.iter().any(|item| item.id == id) {
            self.selected = Some(id);
            true
        } else {
            false
        }
    }

    pub fn select_index(&mut self, index: usize) -> Option<SuggestionId> {
        let id = self.items.get(index)?.id;
        self.selected = Some(id);
        Some(id)
    }

    pub fn find(&self, id: SuggestionId) -> Option<&Suggestion> {
        self.items.iter().find(|item| item.id == id)
    }
}
