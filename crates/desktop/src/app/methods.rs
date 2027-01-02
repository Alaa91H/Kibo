use super::*;

impl KeyboardApp {
    /// Current engine page.
    pub fn page(&self) -> Page {
        self.engine.page()
    }

    /// Host monotonic time for engine timestamps, in milliseconds.
    pub fn now_ms(&self) -> u64 {
        let ms = self.started.elapsed().as_millis();
        ms.min(u128::from(u64::MAX)) as u64
    }

    /// Show a status message, or hide the status line for an empty message
    /// so it never reserves an empty strip under the toolbar.
    pub fn set_status(&mut self, text: &str) {
        if text.is_empty() {
            self.status_label.set_label("");
            self.status_label.set_visible(false);
        } else {
            self.status_label.set_label(text);
            self.status_label.set_visible(true);
        }
    }

    /// Update the first-use network-translation consent card visibility.
    /// Translation is always available now, so the card never shows.
    pub fn refresh_translate_consent(&mut self) {
        self.translate_consent.set_visible(false);
    }

    /// Stop the action being typed and drop queued actions (hide and quit).
    pub fn cancel_injection(&mut self) {
        self.injector.cancel();
    }

    /// True when the Shift level is active (one-shot or Caps Lock).
    pub fn shift_active(&self) -> bool {
        self.engine.shift_active()
    }

    fn engine_modifier(modifier: Modifier) -> engine::Modifier {
        match modifier {
            Modifier::Ctrl => engine::Modifier::Ctrl,
            Modifier::Alt => engine::Modifier::Alt,
            Modifier::Shift => engine::Modifier::Shift,
            Modifier::Super => engine::Modifier::Super,
        }
    }

    /// Suggestions are on and the focused app rule does not turn them off.
    pub fn suggestions_enabled(&self) -> bool {
        self.config.keyboard.suggestions
            && self.rule_suggestions != Some(false)
            && self.engine.allows(engine::PrivacyAction::Suggestions)
    }

    /// Autocorrect is on and the focused app rule does not turn it off.
    pub fn autocorrect_enabled(&self) -> bool {
        self.config.keyboard.autocorrect
            && self.rule_autocorrect != Some(false)
            && self.engine.allows(engine::PrivacyAction::Suggestions)
    }

    /// Learning new words is requested by settings and allowed by policy.
    pub fn learning_enabled(&self) -> bool {
        self.config.keyboard.learning
            && self.rule_learning != Some(false)
            && self.engine.allows(engine::PrivacyAction::LearnNewWord)
    }

    /// Existing usage counts may be read by settings and policy.
    pub fn usage_read_enabled(&self) -> bool {
        self.config.keyboard.learning
            && self.rule_learning != Some(false)
            && self.engine.allows(engine::PrivacyAction::LearnExistingWord)
    }

    /// Stop the GIF preview downloads of a superseded search and arm a fresh
    /// cancellation flag for the next one.
    pub fn cancel_gif_previews(&mut self) {
        self.gif_preview_cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
        self.gif_preview_cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    }

    /// Stop the sticker preview downloads of a superseded search and arm a
    /// fresh cancellation flag for the next one.
    pub fn cancel_sticker_previews(&mut self) {
        self.sticker_preview_cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
        self.sticker_preview_cancel =
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    }

    /// One-touch private mode. Turning it on clears the extracted session and
    /// the local typing aid, then the caller rebuilds rows and suggestions.
    pub fn toggle_private_mode(&mut self) -> bool {
        let on = self.engine.toggle_private_mode();
        self.break_word();
        self.engine.clear_undo();
        self.engine.replace_suggestions(Vec::new());
        self.typing_aid = domain::typing::TypingAid::new();
        self.quick_chip = domain::clipboard_chip::QuickChip::new();
        if on {
            self.clear_private_session();
            self.set_status("");
        }
        self.emit(&format!("VKBD privacy private_mode={}", u8::from(on)));
        on
    }

    /// Drop derived text and in-flight work from the current session when
    /// private mode turns on. Stored history and settings stay untouched.
    fn clear_private_session(&mut self) {
        self.transient.clear();
        crate::clip_edit_panel::hide(self);
        crate::translator::refresh(self);
        crate::translator::refresh_provider_ui(self);
        crate::voice_ui::cancel_for_private(self);
    }

    /// 0 = off, 1 = one-shot, 2 = locked.
    pub fn modifier_state(&self, modifier: Modifier) -> u8 {
        self.engine.modifier_state(Self::engine_modifier(modifier))
    }

    /// Active modifiers in chord order (Ctrl, Alt, Shift, Super).
    pub fn active_modifiers(&self) -> Vec<Modifier> {
        let active = self.engine.active_modifiers();
        let mut mods = Vec::new();
        if active.ctrl {
            mods.push(Modifier::Ctrl);
        }
        if active.alt {
            mods.push(Modifier::Alt);
        }
        if active.shift {
            mods.push(Modifier::Shift);
        }
        if active.super_key {
            mods.push(Modifier::Super);
        }
        mods
    }

    /// Clear the one-shot modifiers after a key or chord was used.
    pub fn clear_oneshot_modifiers(&mut self) {
        self.engine.clear_oneshot_modifiers();
    }

    /// Clear every modifier (hide and close must not leave one stuck).
    pub fn clear_modifiers(&mut self) {
        self.engine.clear_modifiers();
    }

    /// Clear the popup state and detach the shared popover (page switch, hide,
    /// release and placement failure all share this one path).
    pub(crate) fn reset_bubble(&mut self) {
        if let Some(anchor) = self.bubble_anchor.take() {
            anchor.remove_css_class("vk-key-long-press");
        }
        self.bubble_visible = false;
        self.bubble_key.clear();
        self.bubble_options.clear();
        self.bubble_buttons.clear();
        while let Some(child) = self.bubble_box.first_child() {
            self.bubble_box.remove(&child);
        }
        self.bubble_box.set_can_target(true);
        // Close the floating popup that hosted the bubble and detach it so the
        // same bubble box can be reused for the next key.
        if let Some(popover) = self.bubble_popover.take() {
            popover.popdown();
            popover.set_child(None::<&gtk::Widget>);
            popover.unparent();
        }
        self.bubble_box.set_visible(false);
    }

    pub(crate) fn emit(&self, line: &str) {
        println!("{line}");
    }

    /// True when keyboard digit keys use Arabic-Indic digits: the user chose
    /// `keyboard.digit_style = arabic` and the active layout is Arabic-script.
    /// When a custom layout is active it overrides the system/XKB layout, so
    /// its own letters decide; otherwise Arabic, Persian and Urdu do.
    pub fn digits_are_arabic(&self) -> bool {
        if self.config.keyboard.digit_style != domain::config::DIGIT_STYLE_ARABIC {
            return false;
        }
        if let Some(layout) = &self.custom_layout {
            return layout
                .rows
                .iter()
                .flatten()
                .any(|key| key.text.chars().any(is_arabic_script));
        }
        self.layout.id().is_arabic_script()
    }

    /// Switch the visible key page; returns true when it changed.
    pub fn set_page(&mut self, page: Page) -> bool {
        if self.page() == page {
            return false;
        }
        // Reload the persistent history when opening the clipboard page so
        // changes made by `kibo clipboard ...` apply without a restart.
        if page == Page::Clipboard
            && let Some(path) = domain::clipboard_store::clipboard_path()
        {
            // Keep memory-only unpinned items while offline CLI edits apply.
            self.clip_store.reload_keep_session(&path);
        }
        if page != Page::Letters {
            // Leaving the query input ends an unfinished emoji search; the
            // clipboard edit stays open on the arrow/edit page so its keys
            // can scroll and move inside a long draft.
            self.transient.session_text_mut().clear_emoji_query();
            let had_clip_edit = self.transient.clip_edit_active();
            if page != Page::Edit {
                self.transient.cancel_clip_edit();
                if had_clip_edit {
                    crate::clip_edit_panel::hide(self);
                    self.set_status("");
                }
            }
        }
        if page != Page::Emoji {
            // Favorite mode is scoped to the emoji page.
            self.emoji_favorite_mode = false;
        }
        // Voice input lives on the top toolbar, not on one keyboard page, so
        // a recording or transcription keeps running while the user moves
        // between pages. Only private mode and the window lifecycle cancel it.
        self.engine.set_page(page);
        self.symbol_page = 0;
        // A page switch ends the word being tracked for suggestions.
        self.break_word();
        // Ctrl, Alt and Super live on the Fn page; keep their one-shot state
        // across page switches so a chord can finish with a letter key.
        self.clip_clear_armed = false;
        self.clip_page = 0;
        self.reset_bubble();
        if page != Page::Languages {
            self.language_pick_source = false;
            self.language_page = 0;
        }
        if page != Page::Edit {
            self.edit_select_mode = false;
            self.edit_terminal_mode = false;
        }
        // The clipboard page shows its own empty-state row; only a watcher
        // error stays in the status prompt above the keys.
        let msg = match page {
            Page::Clipboard => match &self.clipboard_status {
                Some(err) => format!("{}: {err}", self.strings.clipboard_watch_failed),
                None => String::new(),
            },
            _ => String::new(),
        };
        // Voice input lives on the top toolbar and keeps running across page
        // changes, so its listening/transcribing status must survive the page
        // switch instead of being cleared with the page prompt.
        if self.transient.voice_recording_active() {
            let listening = self.strings.voice_listening;
            self.set_status(listening);
        } else if self.transient.voice_busy() {
            let transcribing = self.strings.voice_transcribing;
            self.set_status(transcribing);
        } else {
            self.set_status(&msg);
        }
        crate::voice_ui::sync_recording_view(self);
        true
    }

    /// Switch the system input layout through the adapter and update the rows.
    /// End the tracked word and forget any pending autocorrect undo.
    pub fn break_word(&mut self) {
        self.engine.break_word();
        self.typing_aid.reset_sentence();
    }

    /// True when a language gesture can actually change the layout: at least
    /// two configured input languages, or no configured list with a system
    /// input-source adapter. A custom layout always blocks switching.
    pub fn can_switch_language(&self) -> bool {
        if self.custom_layout.is_some() {
            return false;
        }
        let selected = &self.config.keyboard.input_languages;
        if !selected.is_empty() {
            return selected.len() > 1;
        }
        self.input_source.is_some()
    }

    /// Cycle the active layout. `forward` advances to the next language in
    /// `keyboard.input_languages`; `false` goes to the previous one. External
    /// input-source adapters only expose the next layout, so they always step
    /// forward.
    pub fn switch_layout_dir(&mut self, forward: bool) -> bool {
        // A custom layout replaces the language rows, so switching the system
        // or selected language would change only the badge, not the keys.
        // Refuse with a clear message until the custom layout is cleared.
        if self.custom_layout.is_some() {
            let msg = self.strings.custom_layout_switch_blocked.to_string();
            self.set_status(&msg);
            self.emit("VKBD layout switch_failed error=\"custom layout active\"");
            return false;
        }
        // With selected input languages, the language key cycles that list
        // locally instead of asking the desktop input-source adapter.
        let selected = self.config.keyboard.input_languages.clone();
        if !selected.is_empty() {
            if selected.len() == 1 {
                let name = selected[0].clone();
                let msg = format!("{} ({name})", self.strings.single_layout);
                self.set_status(&msg);
                self.emit(&format!(
                    "VKBD layout switch_failed error=\"single language\" name=\"{}\"",
                    escape(&name)
                ));
                return false;
            }
            let current = self
                .active_input_language
                .clone()
                .unwrap_or_else(|| self.layout.id().name.clone());
            let Some(next_code) =
                domain::gesture::cycle_input_language(&selected, &current, forward)
            else {
                return false;
            };
            let ok = load_input_layout(self, &next_code);
            if ok {
                self.set_status("");
            }
            return ok;
        }
        let Some(source) = self.input_source else {
            self.set_status(self.strings.no_input_source);
            self.emit("VKBD layout switch_failed error=\"no input source adapter\"");
            return false;
        };
        match source.next_layout() {
            Ok((from, to)) if from == to => {
                let msg = format!("{} ({to})", self.strings.single_layout);
                self.set_status(&msg);
                self.emit(&format!(
                    "VKBD layout switch_failed error=\"single layout\" name=\"{}\"",
                    escape(&to)
                ));
                false
            }
            Ok((_, name)) => {
                let Some(id) = LayoutId::from_system_name(&name) else {
                    let msg = format!("{}: {name}", self.strings.unsupported_layout);
                    self.set_status(&msg);
                    self.emit(&format!(
                        "VKBD layout switch_failed error=\"unsupported layout '{}'\"",
                        escape(&name)
                    ));
                    return false;
                };
                match KeyboardLayout::load(id.clone()) {
                    Ok(layout) => {
                        self.layout = layout;
                        self.layout_name = name;
                        self.clear_modifiers();
                        warm_for_layout(self);
                        self.set_status("");
                        self.emit(&format!(
                            "VKBD layout switched name=\"{}\" xkb={} via=\"{}\"",
                            escape(&self.layout_name),
                            id.name,
                            source.describe()
                        ));
                        true
                    }
                    Err(err) => {
                        let msg = format!("{}: {err:#}", self.strings.layout_load_failed);
                        self.set_status(&msg);
                        self.emit(&format!(
                            "VKBD layout switch_failed error=\"{}\"",
                            escape(&format!("{err:#}"))
                        ));
                        false
                    }
                }
            }
            Err(err) => {
                let msg = format!("{}: {err:#}", self.strings.layout_switch_failed);
                self.set_status(&msg);
                self.emit(&format!(
                    "VKBD layout switch_failed error=\"{}\"",
                    escape(&format!("{err:#}"))
                ));
                false
            }
        }
    }
}
