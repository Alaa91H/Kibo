//! Event-to-output handling for [`Session`].

use domain::suggest::{completion_suffix, requires_replacement};

use super::*;
use crate::Engine;
use crate::contract::{
    Action, Event, ModifierView, Output, ServiceRequest, UserCommand, ViewUpdate,
};
use crate::modifiers::Modifier;
use crate::types::{
    ActionId, KeyId, LogicalKey, MAX_SURROUNDING_BYTES, MAX_TEXT_BYTES, PressPhase, RequestId,
    clamp_text,
};

impl Session {
    fn next_action_id(&mut self) -> ActionId {
        self.action_seq = self.action_seq.saturating_add(1);
        ActionId(self.action_seq)
    }

    fn modifier_view(&self) -> ModifierView {
        ModifierView {
            active: self.modifiers.active(),
            shift_latched: self.modifiers.shift_latched(),
            shift_locked: self.modifiers.shift_locked(),
            ctrl: self.modifiers.modifier_state(Modifier::Ctrl),
            alt: self.modifiers.modifier_state(Modifier::Alt),
            super_key: self.modifiers.modifier_state(Modifier::Super),
        }
    }

    fn full_view(&self) -> ViewUpdate {
        ViewUpdate {
            page: Some(self.page),
            modifiers: Some(self.modifier_view()),
            word: Some(self.buffer.word().to_string()),
            suggestions: Some(self.suggestions.items().to_vec()),
            selected_suggestion: Some(self.suggestions.selected()),
            privacy: Some(self.privacy.clone()),
            private_mode: Some(self.private_mode),
            undo_available: Some(self.undo.peek().is_some()),
            closed: Some(!self.active),
        }
    }

    fn page_view(&self) -> ViewUpdate {
        ViewUpdate {
            page: Some(self.page),
            modifiers: Some(self.modifier_view()),
            word: Some(self.buffer.word().to_string()),
            suggestions: Some(self.suggestions.items().to_vec()),
            selected_suggestion: Some(self.suggestions.selected()),
            undo_available: Some(self.undo.peek().is_some()),
            ..ViewUpdate::default()
        }
    }

    fn word_view(&self) -> ViewUpdate {
        ViewUpdate {
            modifiers: Some(self.modifier_view()),
            word: Some(self.buffer.word().to_string()),
            suggestions: Some(self.suggestions.items().to_vec()),
            selected_suggestion: Some(self.suggestions.selected()),
            undo_available: Some(self.undo.peek().is_some()),
            ..ViewUpdate::default()
        }
    }

    fn start(&mut self, session: SessionId, context: InputContext, caps: Capabilities) -> Output {
        self.session_id = session;
        self.active = true;
        self.page = Page::Letters;
        self.modifiers.clear_all();
        self.clear_extracted_session();
        self.context = context;
        self.capabilities = caps;
        self.private_mode = false;
        self.privacy = PrivacyPolicy::for_context(&self.context);
        self.action_seq = 0;
        self.request_seq = 0;
        self.last_event_ms = 0;
        Output {
            view: Some(self.full_view()),
            ..Output::default()
        }
    }

    fn handle_key(&mut self, key: KeyId, phase: PressPhase, at_ms: u64) -> Output {
        self.last_event_ms = at_ms;
        if phase == PressPhase::Release {
            return Output::default();
        }
        let mut output = Output::default();
        match key {
            KeyId::Text(raw) => {
                let text = clamp_text(raw, MAX_TEXT_BYTES);
                if text.is_empty() {
                    return output;
                }
                let before = self.buffer.word().to_string();
                self.buffer.on_text(&text, at_ms);
                if domain::typing::is_word_separator(&text) {
                    if text == " " {
                        if !before.is_empty() {
                            self.remember_completed_word(&before);
                        }
                    } else {
                        self.clear_word_context();
                    }
                } else if !before.is_empty() && self.buffer.word().is_empty() {
                    self.clear_word_context();
                }
                self.undo.clear();
                self.clear_oneshot_modifiers();
                self.suggestions.clear();
                let id = self.next_action_id();
                output.actions.push(Action::Commit { id, text });
                output.view = Some(self.word_view());
            }
            KeyId::Shift => {
                self.toggle_shift(at_ms);
                output.view = Some(ViewUpdate {
                    modifiers: Some(self.modifier_view()),
                    ..ViewUpdate::default()
                });
            }
            KeyId::Modifier(modifier) => {
                if modifier == Modifier::Shift {
                    self.toggle_shift(at_ms);
                } else {
                    self.toggle_modifier(modifier);
                }
                output.view = Some(ViewUpdate {
                    modifiers: Some(self.modifier_view()),
                    ..ViewUpdate::default()
                });
            }
            KeyId::Backspace => {
                let modifiers = self.modifiers.active();
                if let Some(undo) = self.undo.take(at_ms) {
                    self.buffer.replace_with(&undo.original, at_ms);
                    self.replace_last_word(&undo.corrected, &undo.original);
                    self.suggestions.clear();
                    if !modifiers.is_empty() {
                        self.clear_oneshot_modifiers();
                    }
                    let id = self.next_action_id();
                    output.actions.push(Action::Replace {
                        id,
                        expected: format!("{} ", undo.corrected),
                        with: undo.original,
                    });
                    output.view = Some(self.word_view());
                    return output;
                }
                self.buffer.on_backspace(at_ms);
                self.undo.clear();
                self.suggestions.clear();
                if !modifiers.is_empty() {
                    self.clear_oneshot_modifiers();
                }
                let id = self.next_action_id();
                output.actions.push(Action::SendKey {
                    id,
                    key: LogicalKey::Backspace,
                    modifiers,
                });
                output.view = Some(self.word_view());
            }
            KeyId::Enter => {
                self.clear_extracted_session();
                self.clear_oneshot_modifiers();
                output
                    .actions
                    .push(Action::PerformEnterAction(self.context.enter_action));
                output.view = Some(self.word_view());
            }
            KeyId::Break => {
                self.clear_extracted_session();
                output.view = Some(self.word_view());
            }
            KeyId::Page(page) => {
                self.set_page(page);
                output.view = Some(self.page_view());
            }
        }
        output
    }

    fn accept_suggestion(&mut self, id: SuggestionId, revision: Revision) -> Output {
        if revision != self.suggestions.revision() {
            return Output::default();
        }
        let Some(text) = self.suggestions.find(id).map(|item| item.text.clone()) else {
            return Output::default();
        };
        let now_ms = self.last_event_ms;
        let typed = self.buffer.word().to_string();
        let plain = is_plain_word(&text);
        let mut output = Output::default();
        if typed.is_empty() {
            if !plain || self.buffer.stale() {
                return output;
            }
            let action = Action::Commit {
                id: self.next_action_id(),
                text: text.clone(),
            };
            self.buffer.replace_with(&text, now_ms);
            output.actions.push(action);
            self.auto_space_after_suggestion(&mut output, &text);
        } else if !plain {
            let action = Action::Replace {
                id: self.next_action_id(),
                expected: typed.clone(),
                with: text.clone(),
            };
            self.buffer.replace_with(&text, now_ms);
            output.actions.push(action);
            self.undo.clear();
            self.clear_oneshot_modifiers();
        } else if requires_replacement(&typed, &text) {
            let action = Action::Replace {
                id: self.next_action_id(),
                expected: typed.clone(),
                with: text.clone(),
            };
            self.buffer.replace_with(&text, now_ms);
            output.actions.push(action);
            self.auto_space_after_suggestion(&mut output, &text);
        } else {
            let rest = completion_suffix(&typed, &text);
            if rest.is_empty() {
                if typed.eq_ignore_ascii_case(&text) {
                    return output;
                }
                let action = Action::Replace {
                    id: self.next_action_id(),
                    expected: typed.clone(),
                    with: text.clone(),
                };
                self.buffer.replace_with(&text, now_ms);
                output.actions.push(action);
            } else {
                let action = Action::Commit {
                    id: self.next_action_id(),
                    text: rest,
                };
                self.buffer.accept_suggestion(&text, now_ms);
                output.actions.push(action);
            }
            self.auto_space_after_suggestion(&mut output, &text);
        }
        if !output.actions.is_empty() {
            // The accepted item is consumed: bump the revision and clear the
            // list so a repeated or stale accept cannot type the word twice.
            self.suggestions.clear();
        }
        output.view = Some(self.word_view());
        output
    }

    fn auto_space_after_suggestion(&mut self, output: &mut Output, accepted: &str) {
        self.remember_accepted_word(accepted);
        self.buffer.on_break();
        self.undo.clear();
        self.clear_oneshot_modifiers();
        let id = self.next_action_id();
        output.actions.push(Action::Commit {
            id,
            text: " ".to_string(),
        });
    }

    pub fn next_request_id(&mut self) -> RequestId {
        self.request_seq = self.request_seq.saturating_add(1);
        RequestId(self.request_seq)
    }

    pub fn make_request(&mut self, kind: crate::contract::ServiceRequestKind) -> ServiceRequest {
        ServiceRequest {
            id: self.next_request_id(),
            kind,
        }
    }

    fn end_session(&mut self) -> Output {
        self.active = false;
        self.page = Page::Letters;
        self.modifiers.clear_all();
        self.clear_extracted_session();
        Output {
            view: Some(self.full_view()),
            ..Output::default()
        }
    }
}

impl Engine for Session {
    fn handle(&mut self, event: Event) -> Output {
        match event {
            Event::SessionStarted {
                session,
                context,
                caps,
            } => self.start(session, context, *caps),
            Event::SessionEnded => {
                if !self.active {
                    return Output::default();
                }
                self.end_session()
            }
            _ if !self.active => Output::default(),
            Event::ContextChanged { context } => {
                if !self.set_context(context) {
                    return Output::default();
                }
                Output {
                    view: Some(ViewUpdate {
                        word: Some(self.buffer.word().to_string()),
                        suggestions: Some(self.suggestions.items().to_vec()),
                        selected_suggestion: Some(self.suggestions.selected()),
                        privacy: Some(self.privacy.clone()),
                        undo_available: Some(false),
                        ..ViewUpdate::default()
                    }),
                    ..Output::default()
                }
            }
            Event::SurroundingText(Some(mut text)) => {
                text.before = clamp_text(text.before, MAX_SURROUNDING_BYTES);
                text.after = clamp_text(text.after, MAX_SURROUNDING_BYTES);
                // Bounded at the boundary; not stored while D1 is open.
                Output::default()
            }
            Event::SurroundingText(None) => Output::default(),
            Event::Key { key, phase, at_ms } => {
                if phase == PressPhase::Release {
                    Output::default()
                } else {
                    self.handle_key(key, phase, at_ms)
                }
            }
            Event::Swipe { .. } => {
                // Swipe recognition stays in the host during Phase 1; the
                // contract bounds the path type and accepts it as a no-op.
                Output::default()
            }
            Event::AcceptSuggestion { id, revision } => self.accept_suggestion(id, revision),
            Event::Command(command) => {
                let mut output = Output::default();
                match command {
                    UserCommand::SetPage(page) => {
                        self.set_page(page);
                        output.view = Some(self.page_view());
                    }
                    UserCommand::BreakWord => {
                        self.break_word();
                        self.suggestions.clear();
                        output.view = Some(self.word_view());
                    }
                    UserCommand::ClearModifiers => {
                        self.clear_modifiers();
                        output.view = Some(ViewUpdate {
                            modifiers: Some(self.modifier_view()),
                            ..ViewUpdate::default()
                        });
                    }
                    UserCommand::TogglePrivateMode => {
                        self.toggle_private_mode();
                        output.view = Some(self.full_view());
                    }
                }
                output
            }
            Event::ActionFailed { .. } => {
                self.clear_extracted_session();
                Output {
                    view: Some(self.word_view()),
                    ..Output::default()
                }
            }
            Event::ServiceResult { .. } => Output::default(),
            Event::FocusLost => {
                self.clear_extracted_session();
                Output {
                    view: Some(self.word_view()),
                    ..Output::default()
                }
            }
        }
    }
}

fn is_plain_word(word: &str) -> bool {
    (!word.is_empty() && word.chars().all(|ch| ch.is_ascii_alphabetic()))
        || domain::freq::is_arabic_word(word)
}
