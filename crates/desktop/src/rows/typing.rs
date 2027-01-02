//! Submodule of the dynamic key rows.

use super::*;

/// True for the single characters that trigger autocorrect: a space or a
/// sentence separator, which already ends the tracked word.
pub(crate) fn is_autocorrect_separator(text: &str) -> bool {
    domain::typing::is_word_separator(text)
}

/// Type text through the normal path (tracker, suggestions, shift and
/// one-shot modifier reset, queued injection). With `keyboard.autocorrect`
/// on, a separator after a word with exactly one correction replaces the
/// word, types the correction and the separator, and remembers one undo.
pub(crate) fn remember_completed_word(st: &mut KeyboardApp, word: &str) {
    let trimmed = word.trim();
    if trimmed.is_empty() {
        return;
    }
    st.engine.remember_completed_word(trimmed);
}

pub(crate) fn replace_typing_word(st: &mut KeyboardApp, old_chars: usize, replacement: &str) {
    st.typing_aid.remove_chars(old_chars);
    st.typing_aid.on_text(replacement);
}

/// Replace the tracked word with `expanded`, type the separator, update the
/// typing aid, engine, undo entry and suggestions, flash the correction, emit
/// an optional log line and queue the replacement injection. Shared by
/// snippets, autocorrect, nearby correction and built-in shortcuts.
fn apply_completed_replacement(
    st: &mut KeyboardApp,
    typed: &str,
    typed_chars: usize,
    expanded: &str,
    separator: &str,
    log: Option<&str>,
) {
    let backspaces = st.engine.raw_len();
    let now = st.now_ms();
    st.engine.replace_with(expanded, now);
    st.engine.on_text(separator, now);
    let replaced = format!("{expanded}{separator}");
    replace_typing_word(st, typed_chars, &replaced);
    if separator == " " {
        remember_completed_word(st, expanded);
    } else {
        st.engine.clear_word_context();
    }
    crate::assist::refresh(st);
    flash_correction(st);
    st.engine.set_undo(expanded, typed, now);
    st.clear_oneshot_modifiers();
    if let Some(line) = log {
        st.emit(line);
    }
    queue_injection(
        st,
        InjectionTag::Autocorrect { undo: false },
        InjectAction::Replace {
            backspaces,
            text: replaced,
        },
    );
}

pub(crate) fn press_text(state: &Rc<RefCell<KeyboardApp>>, raw: &str) {
    // Digits typed from keyboard digit keys follow `keyboard.digit_style`:
    // Arabic-Indic digits are kept only for pure digit text while that style
    // is active on an Arabic-script layout; every other text path stays Latin.
    let text = {
        let st = state.borrow();
        let typed = key_text_for_injection(&st, raw);
        let style = st.config.keyboard.arabic_style.as_str();
        if st.layout.id().is_arabic_script() && !domain::arabic_styles::is_word_style(style) {
            // Continue the mark pattern from the letters already typed in this
            // word so tashkeel styles alternate across keys, not per key.
            let start = st.engine.word().chars().count();
            domain::arabic_styles::transform_at(style, &typed, start)
        } else {
            typed
        }
    };
    let had_latched = {
        let mut st = state.borrow_mut();
        st.engine.clear_undo();
        let had_latched = st.engine.shift_latched();
        let mut applied = false;
        let separator = is_autocorrect_separator(&text);
        let typed = st.engine.word().to_string();
        let typed_chars = typed.chars().count();
        // Word styles (ornate frames and dialect vocabularies) rewrite the
        // completed raw word when a separator is typed. This runs first so a
        // punctuation separator or a double space never skips the style.
        let word_style = st.config.keyboard.arabic_style.clone();
        let word_style_applies = st.layout.id().is_arabic_script()
            || domain::arabic_styles::applies_to_latin(&word_style);
        if separator
            && word_style_applies
            && domain::arabic_styles::is_word_style(&word_style)
            && !typed.is_empty()
        {
            let styled = domain::arabic_styles::transform_word(&word_style, &typed);
            if styled != typed {
                let backspaces = st.engine.raw_len();
                let now = st.now_ms();
                st.engine.replace_with(&styled, now);
                st.engine.on_text(&text, now);
                let replaced = format!("{styled}{text}");
                replace_typing_word(&mut st, typed_chars, &replaced);
                if text == " " {
                    remember_completed_word(&mut st, &styled);
                } else {
                    st.engine.clear_word_context();
                }
                crate::assist::refresh(&mut st);
                st.clear_oneshot_modifiers();
                st.emit("VKBD arabic style word applied=true");
                queue_injection(
                    &mut st,
                    InjectionTag::Key {
                        label: display_label(&styled),
                        text: styled.clone(),
                    },
                    InjectAction::Replace {
                        backspaces,
                        text: replaced,
                    },
                );
                applied = true;
            }
        }
        // KBoard port K2: a second space after a word replaces the first
        // space with a period and a space.
        if !applied
            && st.config.typing.double_space_period
            && domain::typing::is_double_space(&st.typing_aid, &text)
        {
            let now = st.now_ms();
            st.engine.on_text(domain::typing::DOUBLE_SPACE_TEXT, now);
            st.typing_aid.on_backspace();
            st.typing_aid.on_text(domain::typing::DOUBLE_SPACE_TEXT);
            st.typing_aid.mark_auto_space();
            st.engine.clear_word_context();
            crate::assist::refresh(&mut st);
            st.clear_oneshot_modifiers();
            st.emit("VKBD typing double_space=true");
            queue_injection(
                &mut st,
                InjectionTag::Key {
                    label: ". ".to_string(),
                    text: ". ".to_string(),
                },
                InjectAction::Replace {
                    backspaces: 1,
                    text: domain::typing::DOUBLE_SPACE_TEXT.to_string(),
                },
            );
            applied = true;
        }
        // KBoard port K2: smart punctuation spacing removes a stray space
        // before punctuation and keeps one space after the mark.
        if !applied
            && st.config.typing.punctuation_spacing
            && let Some(replacement) = domain::typing::punctuation_spacing(&st.typing_aid, &text)
        {
            st.typing_aid.on_backspace();
            st.typing_aid.on_text(&replacement);
            st.typing_aid.mark_auto_space();
            let now = st.now_ms();
            st.engine.on_text(&replacement, now);
            st.engine.clear_word_context();
            crate::assist::refresh(&mut st);
            st.clear_oneshot_modifiers();
            st.emit("VKBD typing punctuation_spacing=true");
            queue_injection(
                &mut st,
                InjectionTag::Key {
                    label: display_label(&replacement),
                    text: replacement.clone(),
                },
                InjectAction::Replace {
                    backspaces: 1,
                    text: replacement,
                },
            );
            applied = true;
        }
        // Custom snippets win over autocorrect and built-in shortcuts so a
        // user trigger can override the defaults.
        if !applied
            && separator
            && let Some(template) =
                domain::snippets::expansion_for(&st.config.typing.snippets, &typed)
                    .map(str::to_string)
        {
            let now = glib::DateTime::now_local().ok();
            let date = now
                .as_ref()
                .and_then(|dt| dt.format("%Y-%m-%d").ok())
                .map(|value| value.to_string())
                .unwrap_or_default();
            let time = now
                .as_ref()
                .and_then(|dt| dt.format("%H:%M").ok())
                .map(|value| value.to_string())
                .unwrap_or_default();
            let datetime = if date.is_empty() && time.is_empty() {
                String::new()
            } else {
                format!("{date} {time}")
            };
            let expanded = domain::snippets::expand_variables(
                &template,
                &domain::snippets::SnippetVariables {
                    date: &date,
                    time: &time,
                    datetime: &datetime,
                },
            );
            apply_completed_replacement(
                &mut st,
                &typed,
                typed_chars,
                &expanded,
                &text,
                Some("VKBD snippet inserted=true"),
            );
            applied = true;
        }
        if separator && !applied {
            // KBoard port K8: grammar and tashkeel hints for the completed word
            // (and the two-word phrase). A hint only shows a suggestion in the
            // status line; it never changes the typed text.
            if st.config.typing.grammar_hints
                && !typed.is_empty()
                && st.engine.allows(engine::PrivacyAction::Suggestions)
            {
                let tail = if st.engine.last_word().is_empty() {
                    typed.clone()
                } else {
                    format!("{} {}", st.engine.last_word(), typed)
                };
                let hint = domain::grammar::hint_for(&tail).or_else(|| {
                    domain::grammar::tashkeel_for(&typed).map(|suggestion| domain::grammar::Hint {
                        found: "",
                        suggestion,
                        kind: domain::grammar::HintKind::Tashkeel,
                    })
                });
                if let Some(hint) = hint {
                    let suggestion = domain::grammar::apply_hint_case(&typed, hint.suggestion);
                    let message = format!("{}: {}", st.strings.hint_label, suggestion);
                    st.set_status(&message);
                    st.emit(&format!(
                        "VKBD hint kind={} shown=true suggestion_chars={}",
                        hint.kind.label(),
                        suggestion.chars().count()
                    ));
                }
            }
            if st.autocorrect_enabled()
                && let Some(corrected) = domain::autocorrect::correction_for(&typed)
            {
                apply_completed_replacement(&mut st, &typed, typed_chars, &corrected, &text, None);
                applied = true;
            } else if st.autocorrect_enabled()
                && st.config.typing.nearby_correction
                && let Some(corrected) = domain::typing::nearby_correction(&typed)
            {
                apply_completed_replacement(&mut st, &typed, typed_chars, &corrected, &text, None);
                applied = true;
            } else if st.config.typing.shortcuts
                && let Some(expanded) = domain::typing::shortcut_for(&typed)
            {
                apply_completed_replacement(
                    &mut st,
                    &typed,
                    typed_chars,
                    &expanded,
                    &text,
                    Some("VKBD shortcut inserted=true"),
                );
                applied = true;
            } else if text == " " {
                if !typed.is_empty() {
                    remember_completed_word(&mut st, &typed);
                }
            } else {
                st.engine.clear_word_context();
            }
        }
        if !applied {
            // KBoard port K2: opt-in capitalization at the start of a sentence.
            let typed_text = domain::typing::apply_sentence_case(
                &st.typing_aid,
                st.config.typing.capitalize_sentences,
                &text,
            );
            let label = display_label(&typed_text);
            let now = st.now_ms();
            st.engine.on_text(&typed_text, now);
            st.typing_aid.on_text(&typed_text);
            crate::assist::refresh(&mut st);
            st.clear_oneshot_modifiers();
            queue_injection(
                &mut st,
                InjectionTag::Key {
                    label,
                    text: typed_text.clone(),
                },
                InjectAction::TypeText(typed_text),
            );
        }
        had_latched
    };
    if had_latched {
        request_rebuild(state);
    }
}
