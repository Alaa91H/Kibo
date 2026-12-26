//! Suggestion bar actions (WA-01): show word completions and accept one.
//!
//! Suggestions come from the small built-in word list in `kibo_core::suggest`;
//! accepting a suggestion types only the missing letters through the normal
//! injection path, so it is plain text in the focused app (no clipboard, no
//! Enter, nothing before the user clicks a suggestion).

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use kibo_core::suggest::completion_suffix;

use crate::app::{KeyboardApp, Page, escape};
use crate::rows;

/// Number of slots in the suggestion bar (fixed positions).
pub(crate) const MAX_SUGGESTIONS: usize = 3;

/// Connect the suggestion buttons to their accept action.
pub(crate) fn wire(state: &Rc<RefCell<KeyboardApp>>) {
    for (index, button) in state.borrow().suggest_buttons.iter().enumerate() {
        let st = Rc::clone(state);
        button.connect_clicked(move |_| accept(&st, index));
    }
}

/// Recompute the suggestions for the tracked word and update the labels.
///
/// The bar keeps its three fixed slots and height at all times so the window
/// never changes size while typing; empty slots have an empty label and are
/// not sensitive.
pub(crate) fn refresh(st: &mut KeyboardApp) {
    let suggestions: Vec<String> =
        if st.config.keyboard.suggestions && !st.translator_open && st.page == Page::Letters {
            // Re-read the personal dictionary so `kibo dictionary` changes apply
            // to the next keystroke without restarting the app.
            let personal = kibo_core::dictionary::load_words();
            st.tracker.suggestions_with(MAX_SUGGESTIONS, &personal)
        } else {
            Vec::new()
        };
    for (index, button) in st.suggest_buttons.iter().enumerate() {
        let label = suggestions.get(index).map(String::as_str).unwrap_or("");
        button.set_label(label);
        button.set_sensitive(!label.is_empty());
    }
    st.suggestions = suggestions;
}

/// Accept suggestion `index`: type the letters that are still missing.
pub(crate) fn accept(state: &Rc<RefCell<KeyboardApp>>, index: usize) {
    let mut st = state.borrow_mut();
    if st.translator_open || st.page != Page::Letters || !st.config.keyboard.suggestions {
        return;
    }
    let Some(word) = st.suggestions.get(index).cloned() else {
        return;
    };
    let typed = st.tracker.word().to_string();
    let rest = completion_suffix(&typed, &word);
    if rest.is_empty() {
        return;
    }
    let chars = rest.chars().count();
    let completed = format!("{typed}{rest}");
    match rows::inject_text(&mut st.injector, &rest) {
        Ok(()) => {
            // The tracker appends the same suffix to its word and raw text, so
            // typed diacritics stay in sync with the field.
            st.tracker.accept_suggestion(&word);
            st.emit(&format!(
                "KIBO suggest accept word=\"{}\" chars={chars} inserted=true",
                escape(&completed)
            ));
            refresh(&mut st);
        }
        Err(err) => {
            st.emit(&format!(
                "KIBO suggest accept word=\"{}\" inserted=false error=\"{}\"",
                escape(&completed),
                escape(&format!("{err:#}"))
            ));
            let msg = format!("{}: {err:#}", st.strings.injection_failed);
            st.set_status(&msg);
        }
    }
}
