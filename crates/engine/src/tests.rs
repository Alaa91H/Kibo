use crate::test_host::TestHost;
use crate::*;

fn started_host() -> TestHost {
    let mut host = TestHost::new();
    host.start(InputContext::default(), Capabilities::default());
    host
}

#[test]
fn session_start_and_end_emit_view_and_reject_events_before_start() {
    let mut session = Session::new();
    let before = session.handle(Event::Key {
        key: KeyId::Text("a".into()),
        phase: PressPhase::Press,
        at_ms: 1,
    });
    assert!(before.actions.is_empty() && before.view.is_none());

    let started = session.handle(Event::SessionStarted {
        session: SessionId(7),
        context: InputContext::default(),
        caps: Box::new(Capabilities {
            commit_unicode: Support::Supported,
            ..Capabilities::default()
        }),
    });
    let view = started.view.expect("start view");
    assert_eq!(view.page, Some(Page::Letters));
    assert_eq!(view.closed, Some(false));
    assert_eq!(session.session_id(), SessionId(7));
    assert!(session.capabilities().commit_unicode.is_supported());

    let ended = session.handle(Event::SessionEnded);
    assert_eq!(ended.view.expect("end view").closed, Some(true));
    assert!(session.handle(Event::SessionEnded).view.is_none());
}

#[test]
fn shift_double_tap_uses_host_time_and_modifiers_toggle() {
    let mut host = started_host();
    let first = host.press(KeyId::Shift, 1_000);
    let modifiers = first.view.expect("view").modifiers.expect("modifiers");
    assert!(modifiers.shift_latched && !modifiers.shift_locked);

    let locked = host.press(KeyId::Shift, 1_400);
    let modifiers = locked.view.expect("view").modifiers.expect("modifiers");
    assert!(!modifiers.shift_latched && modifiers.shift_locked);

    let unlocked = host.press(KeyId::Shift, 2_000);
    let modifiers = unlocked.view.expect("view").modifiers.expect("modifiers");
    assert!(!modifiers.shift_latched && !modifiers.shift_locked);

    host.press(KeyId::Shift, 3_000);
    let cancelled = host.press(KeyId::Shift, 3_401);
    let modifiers = cancelled.view.expect("view").modifiers.expect("modifiers");
    assert!(!modifiers.shift_latched && !modifiers.shift_locked);

    host.press(KeyId::Modifier(Modifier::Ctrl), 4_000);
    assert_eq!(host.session.modifier_state(Modifier::Ctrl), 1);
    host.press(KeyId::Modifier(Modifier::Ctrl), 4_001);
    assert_eq!(host.session.modifier_state(Modifier::Ctrl), 2);
    host.send(Event::Command(UserCommand::ClearModifiers));
    assert_eq!(host.session.modifier_state(Modifier::Ctrl), 0);

    host.press(KeyId::Modifier(Modifier::Alt), 5_000);
    host.send(Event::Command(UserCommand::ClearModifiers));
    host.press(KeyId::Shift, 6_000);
    host.press(KeyId::Text("x".into()), 6_001);
    assert!(!host.session.shift_latched());
    assert_eq!(host.session.active_modifiers(), Modifiers::default());
}

#[test]
fn page_change_ends_word_clears_undo_and_shift_latch() {
    let mut host = started_host();
    host.press(KeyId::Text("he".into()), 10);
    host.press(KeyId::Shift, 11);
    host.session.set_undo("teh", "the", 12);
    let out = host.press(KeyId::Page(Page::Symbols), 13);
    assert_eq!(out.view.expect("view").page, Some(Page::Symbols));
    assert_eq!(host.session.word(), "");
    assert!(!host.session.shift_latched());
    assert!(!host.session.undo_available());
    assert!(host.session.suggestions().is_empty());

    host.press(KeyId::Page(Page::Letters), 14);
    host.press(KeyId::Text("ok".into()), 15);
    host.send(Event::Command(UserCommand::BreakWord));
    assert_eq!(host.session.word(), "");
}

#[test]
fn context_change_clears_buffer_and_applies_privacy_policy() {
    let mut host = started_host();
    host.press(KeyId::Text("he".into()), 10);
    host.session.set_undo("teh", "the", 11);
    let changed = host.send(Event::ContextChanged {
        context: InputContext {
            sensitivity: Sensitivity::Sensitive,
            ..InputContext::default()
        },
    });
    assert!(changed.view.expect("view").privacy.is_some());
    assert_eq!(host.session.word(), "");
    assert!(!host.session.undo_available());
    assert!(!host.session.allows(PrivacyAction::LearnNewWord));
    assert!(!host.session.allows(PrivacyAction::Suggestions));
    assert!(!host.session.allows(PrivacyAction::ClipboardCapture));

    let same = host.send(Event::ContextChanged {
        context: InputContext {
            sensitivity: Sensitivity::Sensitive,
            ..InputContext::default()
        },
    });
    assert!(same.view.is_none());
}

#[test]
fn privacy_policy_table_covers_all_field_states() {
    let normal = PrivacyPolicy::for_context(&InputContext::default());
    for action in [
        PrivacyAction::LearnNewWord,
        PrivacyAction::LearnExistingWord,
        PrivacyAction::Suggestions,
        PrivacyAction::ClipboardCapture,
        PrivacyAction::Network,
        PrivacyAction::Sound,
        PrivacyAction::KeyPreview,
    ] {
        assert!(normal.allows(action), "{action:?}");
    }

    let sensitive = PrivacyPolicy::for_context(&InputContext {
        sensitivity: Sensitivity::Sensitive,
        ..InputContext::default()
    });
    for action in [
        PrivacyAction::LearnNewWord,
        PrivacyAction::LearnExistingWord,
        PrivacyAction::Suggestions,
        PrivacyAction::ClipboardCapture,
        PrivacyAction::Network,
        PrivacyAction::Sound,
        PrivacyAction::KeyPreview,
    ] {
        assert!(!sensitive.allows(action), "{action:?}");
    }

    let unknown = PrivacyPolicy::for_context(&InputContext {
        sensitivity: Sensitivity::Unknown,
        ..InputContext::default()
    });
    assert_eq!(unknown.learning, LearningPolicy::ExistingOnly);
    assert!(!unknown.allows(PrivacyAction::LearnNewWord));
    assert!(unknown.allows(PrivacyAction::LearnExistingWord));
    assert!(unknown.allows(PrivacyAction::Suggestions));

    let no_learning = PrivacyPolicy::for_context(&InputContext {
        no_personalized_learning: true,
        ..InputContext::default()
    });
    assert_eq!(no_learning.learning, LearningPolicy::None);
    assert!(!no_learning.allows(PrivacyAction::LearnNewWord));
    assert!(!no_learning.allows(PrivacyAction::LearnExistingWord));
    assert!(no_learning.allows(PrivacyAction::Suggestions));
}

#[test]
fn word_buffer_uses_host_time_for_timeout_and_keeps_diacritics() {
    let mut session = Session::new();
    session.on_text("hel", 1_000);
    assert_eq!(session.word(), "hel");
    assert!(!session.expire(5_999));
    assert!(session.expire(6_000));
    assert_eq!(session.word(), "");
    assert!(session.stale());
    assert_eq!(session.raw_len(), 0);
    session.on_text("the", 7_000);
    assert_eq!(session.word(), "");
    session.on_text(" ", 7_001);
    assert!(!session.stale());
    session.on_text("the", 7_002);
    assert_eq!(session.word(), "the");
    session.on_backspace(7_003);
    assert_eq!(session.word(), "th");
    session.break_word();

    session.on_text("مَ", 8_000);
    assert_eq!(session.word(), "م");
    assert_eq!(session.raw_len(), 2);
    session.on_backspace(8_001);
    assert_eq!(session.word(), "م");
    assert_eq!(session.raw_len(), 1);
    session.on_backspace(8_002);
    assert_eq!(session.word(), "");
}

#[test]
fn suggestions_have_revisions_and_stale_accepts_are_ignored() {
    let mut host = started_host();
    host.press(KeyId::Text("hel".into()), 10);
    let revision = host
        .session
        .replace_suggestions(vec!["hello".into(), "help".into()]);
    let items = host.session.suggestions().to_vec();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].revision, revision);
    let id = items[0].id;

    let stale_event = Event::AcceptSuggestion {
        id,
        revision: Revision(revision.0.saturating_sub(1)),
    };
    assert!(host.send(stale_event).actions.is_empty());
    assert!(host.session.selected_suggestion().is_none());

    assert!(host.session.select_suggestion(id, revision));
    assert_eq!(host.session.selected_suggestion(), Some(id));
    let accepted = host.send(Event::AcceptSuggestion { id, revision });
    assert_eq!(accepted.actions.len(), 2);
    assert!(matches!(
        &accepted.actions[0],
        Action::Commit { text, .. } if text == "lo"
    ));
    assert!(matches!(
        &accepted.actions[1],
        Action::Commit { text, .. } if text == " "
    ));
    assert_eq!(host.session.word(), "");
    assert_eq!(host.session.last_word(), "hello");
    assert!(host.session.suggestions().is_empty());
    assert!(host.session.selected_suggestion().is_none());
    let bumped = host.session.suggestions_revision();
    assert!(bumped > revision);
    let repeated = host.send(Event::AcceptSuggestion { id, revision });
    assert!(repeated.actions.is_empty());
    assert_eq!(host.session.word(), "");
    assert!(!host.session.select_suggestion(id, bumped));

    let next_revision = host.session.replace_suggestions(vec!["world".into()]);
    assert!(next_revision > bumped);
    assert!(!host.session.select_suggestion(id, next_revision));
}

#[test]
fn contract_backspace_applies_pending_undo_before_plain_backspace() {
    let mut host = started_host();
    host.session.set_undo("the", "teh", 100);
    let undo = host.send(Event::Key {
        key: KeyId::Backspace,
        phase: PressPhase::Press,
        at_ms: 200,
    });
    assert_eq!(undo.actions.len(), 1);
    assert!(matches!(
        &undo.actions[0],
        Action::Replace { expected, with, .. } if expected == "the " && with == "teh"
    ));
    assert_eq!(host.session.word(), "teh");
    assert!(!host.session.undo_available());

    let plain = host.send(Event::Key {
        key: KeyId::Backspace,
        phase: PressPhase::Press,
        at_ms: 300,
    });
    assert!(matches!(
        &plain.actions[0],
        Action::SendKey {
            key: LogicalKey::Backspace,
            ..
        }
    ));
    assert_eq!(host.session.word(), "te");
}

#[test]
fn undo_is_host_timed_and_expires() {
    let mut session = Session::new();
    session.set_undo("teh", "the", 1_000);
    assert!(session.undo_available());
    let record = session.take_undo(6_000).expect("valid undo");
    assert_eq!(record.corrected, "teh");
    assert_eq!(record.original, "the");
    assert!(!session.undo_available());

    session.set_undo("teh", "the", 10_000);
    assert!(session.take_undo(15_001).is_none());
    assert!(!session.undo_available());
}

#[test]
fn boundary_text_is_clamped_at_char_boundary() {
    let clamped = clamp_text("😀😀😀".to_string(), 9);
    assert!(clamped.len() <= 9);
    assert_eq!(clamped, "😀😀");
    let long = "a".repeat(MAX_TEXT_BYTES + 10);
    let clamped = clamp_text(long, MAX_TEXT_BYTES);
    assert_eq!(clamped.len(), MAX_TEXT_BYTES);
}

#[test]
fn action_failure_and_focus_loss_clear_extracted_session_state() {
    let mut host = started_host();
    host.press(KeyId::Text("he".into()), 10);
    host.session.replace_suggestions(vec!["hello".into()]);
    host.session.set_undo("teh", "the", 11);
    let failed = host.send(Event::ActionFailed {
        action: ActionId(1),
        error: PlatformError::new("inject", "stopped"),
    });
    assert!(failed.view.is_some());
    assert_eq!(host.session.word(), "");
    assert!(!host.session.undo_available());
    assert!(host.session.suggestions().is_empty());

    host.press(KeyId::Text("wo".into()), 20);
    host.send(Event::FocusLost);
    assert_eq!(host.session.word(), "");
    assert!(host.session.suggestions().is_empty());
}

#[test]
fn enter_and_swipe_events_follow_the_contract() {
    let mut host = started_host();
    host.press(KeyId::Text("hi".into()), 10);
    let enter = host.press(KeyId::Enter, 11);
    assert!(matches!(
        enter.actions.as_slice(),
        [Action::PerformEnterAction(EnterAction::Default)]
    ));
    assert_eq!(host.session.word(), "");

    let swipe = host.send(Event::Swipe {
        path: vec![SwipePoint { x: 1, y: 2 }; MAX_SWIPE_POINTS + 5],
    });
    assert!(swipe.actions.is_empty() && swipe.view.is_none());

    let surrounding = host.send(Event::SurroundingText(Some(SurroundingText {
        before: "secret".into(),
        after: String::new(),
    })));
    assert!(surrounding.actions.is_empty() && surrounding.view.is_none());
}

#[test]
fn test_host_records_actions_and_service_requests() {
    let mut host = started_host();
    host.press(KeyId::Text("ab".into()), 10);
    let actions = host.actions();
    assert_eq!(actions.len(), 1);
    assert!(matches!(
        &actions[0],
        Action::Commit { id: ActionId(1), text } if text == "ab"
    ));
    let request = host.session.make_request(ServiceRequestKind::PlaySound {
        name: "click".into(),
    });
    assert_eq!(request.id, RequestId(1));
    let result = host.send(Event::ServiceResult {
        request: request.id,
        result: Ok(ServiceValue::Empty),
    });
    assert!(result.actions.is_empty() && result.view.is_none());
}

mod buffer;

#[test]
fn private_mode_blocks_every_action_and_restores_context_policy() {
    let mut host = started_host();
    let all = [
        PrivacyAction::LearnNewWord,
        PrivacyAction::LearnExistingWord,
        PrivacyAction::Suggestions,
        PrivacyAction::ClipboardCapture,
        PrivacyAction::Network,
        PrivacyAction::Sound,
        PrivacyAction::KeyPreview,
    ];
    for action in all {
        assert!(host.session.allows(action), "{action:?}");
    }
    host.session.on_text("hel", 10);
    host.session.set_undo("the", "teh", 10);
    host.session.replace_suggestions(vec!["hello".into()]);

    let toggled = host.send(Event::Command(UserCommand::TogglePrivateMode));
    let view = toggled.view.expect("view");
    assert_eq!(view.private_mode, Some(true));
    assert!(view.privacy.expect("privacy").learning == LearningPolicy::None);
    assert!(host.session.private_mode());
    for action in all {
        assert!(!host.session.allows(action), "{action:?}");
    }
    assert_eq!(host.session.word(), "");
    assert!(host.session.suggestions().is_empty());
    assert!(!host.session.undo_available());

    // A context change while private mode is on cannot relax the policy.
    host.send(Event::ContextChanged {
        context: InputContext {
            sensitivity: Sensitivity::Normal,
            ..InputContext::default()
        },
    });
    assert!(host.session.private_mode());
    for action in all {
        assert!(!host.session.allows(action), "{action:?}");
    }

    let off = host.send(Event::Command(UserCommand::TogglePrivateMode));
    assert_eq!(off.view.expect("view").private_mode, Some(false));
    assert!(!host.session.private_mode());
    for action in all {
        assert!(host.session.allows(action), "{action:?}");
    }
}

mod context;
