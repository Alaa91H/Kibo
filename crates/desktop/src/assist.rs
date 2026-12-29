//! Suggestion bar actions (WA-01): show word completions and accept one.
//!
//! Suggestions come from the built-in word lists, the English and Arabic
//! frequency lists, learned usage words and the personal dictionary in
//! `domain::suggest`;
//! accepting a suggestion types only the missing letters through the normal
//! injection path (or replaces the typed word when the Arabic spelling
//! differs), so it is plain text in the focused app (no clipboard, no Enter,
//! nothing before the user clicks a suggestion). A timer cancels a tracked
//! word after a pause. Accepted suggestions are counted in the optional usage
//! file and, with corpus frequency, rank the suggestions; no typed text is
//! stored.

use std::cell::{Cell, RefCell};
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use domain::digits::latin_digits;
use domain::suggest::{completion_suffix, requires_replacement};
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
use platform::inject::InjectAction;

use crate::app::{KeyboardApp, Page};
use crate::rows;

/// Number of slots in the suggestion bar (fixed positions).
pub(crate) const MAX_SUGGESTIONS: usize = 3;

/// Connect the suggestion buttons to their accept action, and start the
/// timer that cancels a tracked word after a pause.
pub(crate) fn wire(state: &Rc<RefCell<KeyboardApp>>) {
    for (index, button) in state.borrow().suggest_buttons.iter().enumerate() {
        // Short click accepts the suggestion. Holding it forgets the word
        // (learned usage count and personal dictionary entry, KBoard K2).
        let press = gtk4::GestureClick::new();
        press.set_button(1);
        press.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let fired = Rc::new(Cell::new(false));
        let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        {
            let fired = Rc::clone(&fired);
            let pending = Rc::clone(&pending);
            let st = Rc::clone(state);
            press.connect_pressed(move |_, _, _, _| {
                fired.set(false);
                if let Some(id) = pending.borrow_mut().take() {
                    id.remove();
                }
                let delay = {
                    let app = st.borrow();
                    app.config.long_press.enabled.then(|| {
                        Duration::from_millis(u64::from(app.config.long_press.delay_ms.max(300)))
                    })
                };
                let Some(delay) = delay else {
                    return;
                };
                let st_later = Rc::clone(&st);
                let fired_later = Rc::clone(&fired);
                let pending_later = Rc::clone(&pending);
                let timeout = glib::timeout_add_local_once(delay, move || {
                    *pending_later.borrow_mut() = None;
                    fired_later.set(true);
                    forget(&st_later, index);
                });
                *pending.borrow_mut() = Some(timeout);
            });
        }
        {
            let fired = Rc::clone(&fired);
            let pending = Rc::clone(&pending);
            let st = Rc::clone(state);
            press.connect_released(move |_, _, _, _| {
                if let Some(id) = pending.borrow_mut().take() {
                    id.remove();
                }
                if !fired.replace(false) {
                    accept(&st, index);
                }
            });
        }
        button.add_controller(press);
    }
    let st = Rc::clone(state);
    glib::timeout_add_seconds_local(1, move || {
        let mut app = st.borrow_mut();
        let now_ms = app.now_ms();
        if app.engine.expire(now_ms) && app.suggestions_enabled() {
            app.emit("VKBD suggest cleared reason=timeout");
            refresh(&mut app);
        }
        ControlFlow::Continue
    });
}

/// Fixed digits rule (ADR-0015): suggestions are never shown or typed with
/// Arabic digits; the same conversion runs on labels and on acceptance.
pub(crate) fn clean_word(word: &str) -> String {
    latin_digits(word)
}

/// Plain word suggestions (English letters or an Arabic word) are completed
/// or replaced as text; anything else (an emoji glyph) is pasted whole.
fn is_plain_word(word: &str) -> bool {
    (!word.is_empty() && word.chars().all(|ch| ch.is_ascii_alphabetic()))
        || domain::freq::is_arabic_word(word)
}

/// Cheap change stamp for a data file: size, ctime and inode. Reading the
/// metadata on each keystroke lets `kibo dictionary` and learned usage take
/// effect immediately without re-reading and re-parsing the files.
fn file_stamp(path: Option<&Path>) -> Option<(u64, i64, i64, u64)> {
    let meta = fs::metadata(path?).ok()?;
    if !meta.is_file() {
        return None;
    }
    #[cfg(unix)]
    {
        Some((meta.len(), meta.ctime(), meta.ctime_nsec(), meta.ino()))
    }
    #[cfg(not(unix))]
    {
        let modified = meta
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?;
        Some((
            meta.len(),
            modified.as_secs() as i64,
            i64::from(modified.subsec_nanos()),
            0,
        ))
    }
}

/// Refresh the personal dictionary and usage caches only when their files
/// changed. With learning off the usage file is neither read nor kept.
fn refresh_input_caches(st: &mut KeyboardApp) {
    let personal_path = domain::dictionary::dictionary_path();
    let personal_stamp = file_stamp(personal_path.as_deref());
    if st.personal_stamp != personal_stamp {
        st.personal_stamp = personal_stamp;
        st.personal_cache = domain::dictionary::load_words();
    }
    if st.usage_read_enabled() {
        let usage_path = domain::usage::usage_path();
        let usage_stamp = file_stamp(usage_path.as_deref());
        if st.usage_stamp != usage_stamp {
            st.usage_stamp = usage_stamp;
            st.usage_cache = domain::usage::load_usage();
        }
    } else {
        st.usage_stamp = None;
        st.usage_cache = domain::usage::Usage::default();
    }
}

/// Recompute the suggestions for the tracked word and update the labels.
///
/// Only filled slots are visible and the whole strip is hidden while there is
/// no suggestion, so no empty boxes sit below the toolbar.
pub(crate) fn refresh(st: &mut KeyboardApp) {
    refresh_input_caches(st);
    let suggestions: Vec<String> = if st.suggestions_enabled()
        && !st.translator_open
        && !st.transient.session_text().emoji_query_active()
        && st.page() == Page::Letters
    {
        let personal = &st.personal_cache;
        let usage = &st.usage_cache;
        let ascii_word = |w: &str| !w.is_empty() && w.chars().all(|ch| ch.is_ascii_alphabetic());
        let arabic_word = |w: &str| domain::freq::is_arabic_word(w);
        let plain_word = |w: &str| ascii_word(w) || arabic_word(w);
        let last_word = st.engine.last_word();
        let prev_word = st.engine.prev_word();
        let mut list = if st.engine.word().is_empty()
            && !st.engine.stale()
            && st.config.typing.next_word
            && plain_word(last_word)
        {
            let arabic = arabic_word(last_word);
            let same_script = |w: &str| {
                if arabic {
                    arabic_word(w)
                } else {
                    ascii_word(w)
                }
            };
            let mut previous: Vec<&str> = Vec::new();
            if same_script(prev_word) {
                previous.push(prev_word);
            }
            previous.push(last_word);
            if arabic {
                domain::freq::next_arabic_words(&previous, MAX_SUGGESTIONS)
            } else {
                domain::freq::next_english_words(&previous, MAX_SUGGESTIONS)
            }
        } else {
            st.engine
                .suggestions_ranked(MAX_SUGGESTIONS, personal, usage)
        };
        // KBoard port K2: the proposed correction goes in the middle slot
        // when it is not already one of the completions.
        let typed = st.engine.word().to_string();
        if st.config.typing.middle_correction && !typed.is_empty() && !st.engine.stale() {
            let fix = domain::autocorrect::correction_for(&typed).or_else(|| {
                if st.config.typing.nearby_correction {
                    domain::typing::nearby_correction(&typed)
                } else {
                    None
                }
            });
            if let Some(fix) = fix
                && !fix.eq_ignore_ascii_case(&typed)
                && !list.iter().any(|w| w.eq_ignore_ascii_case(&fix))
            {
                let at = list.len().min(1);
                list.insert(at, fix);
                list.truncate(MAX_SUGGESTIONS);
            }
        }
        // KBoard port K5/K8: emoji suggestions for the typed word (3+ letters)
        // fill free slots after the word completions.
        if list.len() < MAX_SUGGESTIONS
            && !typed.is_empty()
            && !st.engine.stale()
            && typed.chars().count() >= 3
        {
            for entry in domain::emoji_ext::suggest_for_word(&typed, MAX_SUGGESTIONS - list.len()) {
                if !list.iter().any(|word| word == &entry.glyph) {
                    list.push(entry.glyph.clone());
                }
            }
        }
        list
    } else {
        Vec::new()
    };
    // Fixed digits rule (ADR-0015): a suggestion is never shown with Arabic digits.
    let suggestions: Vec<String> = suggestions
        .into_iter()
        .map(|word| clean_word(&word))
        .filter(|label| {
            // Emoji suggestions are shown only when the bundled color emoji
            // font can draw them; never show a fallback symbol or tofu.
            !crate::emoji_ui::is_emoji_glyph(label)
                || crate::emoji_font::glyph_supported(&st.window, label)
        })
        .collect();
    let mut any = false;
    for (index, button) in st.suggest_buttons.iter().enumerate() {
        let label = suggestions.get(index).map(String::as_str).unwrap_or("");
        button.set_label(label);
        button.set_sensitive(!label.is_empty());
        button.set_visible(!label.is_empty());
        if !label.is_empty() && crate::emoji_ui::is_emoji_glyph(label) {
            // Emoji suggestions use the color emoji font; text suggestions
            // keep the normal keyboard font.
            button.add_css_class("vk-emoji-glyph");
            crate::emoji_font::apply_button_font(button);
        } else {
            button.remove_css_class("vk-emoji-glyph");
            crate::emoji_font::clear_button_font(button);
        }
        any |= !label.is_empty();
    }
    // Store the list before updating the strip window so the deferred show
    // callback and geometry logs always see the same suggestions as the bar.
    st.engine.replace_suggestions(suggestions);
    crate::suggest_window::update_visibility(st, any);
}

/// After a word suggestion is accepted, type one trailing space so the next
/// word starts immediately, and move the accepted word into the next-word
/// context. Emoji suggestions do not add a space.
fn auto_space_after_suggestion(st: &mut KeyboardApp) {
    let completed = st.engine.word().to_string();
    st.engine.remember_accepted_word(&completed);
    st.engine.end_word();
    st.typing_aid.on_text(" ");
    st.clear_oneshot_modifiers();
    refresh(st);
    rows::queue_injection(
        st,
        rows::InjectionTag::Key {
            label: domain::keys::display_label(" "),
            text: " ".into(),
        },
        InjectAction::TypeText(" ".into()),
    );
    st.emit("VKBD suggest auto_space=1");
}

/// Long-press forget: remove the word's learned usage count and personal
/// dictionary entry, then refresh the bar. Typing never happens.
pub(crate) fn forget(state: &Rc<RefCell<KeyboardApp>>, index: usize) {
    let (word, learning) = {
        let st = state.borrow();
        if st.translator_open
            || st.transient.session_text().emoji_query_active()
            || st.page() != Page::Letters
            || !st.suggestions_enabled()
        {
            return;
        }
        let Some(word) = st
            .engine
            .suggestions()
            .get(index)
            .map(|item| item.text.clone())
        else {
            return;
        };
        (clean_word(&word), st.config.keyboard.learning)
    };
    // With learning off Kibo promises neither to read nor to write usage.txt.
    let usage = if learning {
        domain::usage::forget_word(&word)
    } else {
        0
    };
    let dictionary = domain::dictionary::forget_word(&word);
    let mut st = state.borrow_mut();
    // No word content in the log: only the counts of removed records.
    st.emit(&format!(
        "VKBD suggest forgotten usage={} dictionary={}",
        usage,
        u8::from(dictionary)
    ));
    if usage > 0 || dictionary {
        let message = format!("{} {word}", st.strings.suggest_forgotten);
        st.set_status(&message);
    } else {
        let message = st.strings.suggest_not_learned.to_string();
        st.set_status(&message);
    }
    refresh(&mut st);
}

/// Accept suggestion `index`: type the letters that are still missing.
pub(crate) fn accept(state: &Rc<RefCell<KeyboardApp>>, index: usize) {
    let mut st = state.borrow_mut();
    if st.translator_open
        || st.transient.session_text().emoji_query_active()
        || st.page() != Page::Letters
        || !st.suggestions_enabled()
    {
        return;
    }
    let Some(word) = st
        .engine
        .suggestions()
        .get(index)
        .map(|item| item.text.clone())
    else {
        return;
    };
    let word = clean_word(&word);
    st.engine.select_suggestion_index(index);
    let typed = st.engine.word().to_string();
    // An emoji suggestion (not a plain letter word) replaces the typed word
    // with the glyph through the normal injection path and is remembered as
    // recent in the emoji preferences.
    if !is_plain_word(&word) {
        if typed.is_empty() {
            return;
        }
        let backspaces = st.engine.raw_len();
        let typed_chars = typed.chars().count();
        let chars = word.chars().count();
        let now = st.now_ms();
        st.engine.replace_with(&word, now);
        st.typing_aid.remove_chars(typed_chars);
        st.typing_aid.on_text(&word);
        let mut prefs = domain::emoji::EmojiPrefs::load();
        prefs.add_recent(&word);
        let _ = prefs.save();
        refresh(&mut st);
        rows::queue_injection(
            &mut st,
            rows::InjectionTag::Suggestion {
                completed: word.clone(),
                chars,
            },
            InjectAction::Replace {
                backspaces,
                text: word,
            },
        );
        return;
    }
    if typed.is_empty() {
        // Next-word prediction: type the whole word and track it.
        if st.engine.stale() {
            return;
        }
        let chars = word.chars().count();
        let now = st.now_ms();
        st.engine.replace_with(&word, now);
        st.typing_aid.on_text(&word);
        refresh(&mut st);
        rows::queue_injection(
            &mut st,
            rows::InjectionTag::Suggestion {
                completed: word.clone(),
                chars,
            },
            InjectAction::TypeText(word),
        );
        auto_space_after_suggestion(&mut st);
        return;
    }
    if requires_replacement(&typed, &word) {
        // Arabic hamza variants (`ان` + `أنا`): erase everything typed for the
        // word (including harakat, so `انَ` needs 3 Backspaces) and type the
        // full suggestion so the field gets the right spelling.
        let backspaces = st.engine.raw_len();
        let chars = word.chars().count();
        let typed_chars = typed.chars().count();
        let now = st.now_ms();
        st.engine.replace_with(&word, now);
        st.typing_aid.remove_chars(typed_chars);
        st.typing_aid.on_text(&word);
        refresh(&mut st);
        rows::queue_injection(
            &mut st,
            rows::InjectionTag::Suggestion {
                completed: word.clone(),
                chars,
            },
            InjectAction::Replace {
                backspaces,
                text: word,
            },
        );
        auto_space_after_suggestion(&mut st);
        return;
    }
    let rest = completion_suffix(&typed, &word);
    if rest.is_empty() {
        // A correction that replaces the whole word (`teh` -> `the`).
        if typed.eq_ignore_ascii_case(&word) {
            return;
        }
        let backspaces = st.engine.raw_len();
        let chars = word.chars().count();
        let typed_chars = typed.chars().count();
        let now = st.now_ms();
        st.engine.replace_with(&word, now);
        st.typing_aid.remove_chars(typed_chars);
        st.typing_aid.on_text(&word);
        refresh(&mut st);
        rows::queue_injection(
            &mut st,
            rows::InjectionTag::Suggestion {
                completed: word.clone(),
                chars,
            },
            InjectAction::Replace {
                backspaces,
                text: word,
            },
        );
        auto_space_after_suggestion(&mut st);
        return;
    }
    let chars = rest.chars().count();
    let completed = format!("{typed}{rest}");
    st.typing_aid.on_text(&rest);
    // Update the tracker now so quick repeated clicks and the bar stay in sync
    // while the suffix is typed on the worker thread. On failure the completion
    // handler resets the tracked word.
    let now = st.now_ms();
    st.engine.accept_buffer_suggestion(&word, now);
    refresh(&mut st);
    rows::queue_injection(
        &mut st,
        rows::InjectionTag::Suggestion { completed, chars },
        InjectAction::TypeText(rest),
    );
    auto_space_after_suggestion(&mut st);
}

#[cfg(test)]
mod tests;
