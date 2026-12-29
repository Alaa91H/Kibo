//! Next-word context contract tests (host-supplied time).

use crate::test_host::TestHost;
use crate::*;

fn started_host() -> TestHost {
    let mut host = TestHost::new();
    host.start(InputContext::default(), Capabilities::default());
    host
}

#[test]
fn enter_and_break_clear_next_word_context() {
    let mut host = started_host();
    host.session.on_text("word", 10);
    host.session.remember_completed_word("word");
    host.session.remember_accepted_word("next");
    let enter = host.send(Event::Key {
        key: KeyId::Enter,
        phase: PressPhase::Press,
        at_ms: 11,
    });
    assert!(matches!(
        enter.actions.as_slice(),
        [Action::PerformEnterAction(EnterAction::Default)]
    ));
    assert!(host.session.last_word().is_empty());
    assert!(host.session.prev_word().is_empty());

    host.send(Event::Key {
        key: KeyId::Text("kept".into()),
        phase: PressPhase::Press,
        at_ms: 12,
    });
    host.session.remember_completed_word("kept");
    let broken = host.send(Event::Key {
        key: KeyId::Break,
        phase: PressPhase::Press,
        at_ms: 13,
    });
    assert!(broken.actions.is_empty());
    assert_eq!(host.session.word(), "");
    assert!(host.session.last_word().is_empty());
    assert!(host.session.prev_word().is_empty());
}

#[test]
fn next_word_context_tracks_words_and_clears_with_session_state() {
    let mut host = started_host();
    host.session.remember_completed_word("say");
    host.session.remember_completed_word("Hello");
    assert_eq!(host.session.last_word(), "hello");
    assert_eq!(host.session.prev_word(), "say");
    host.session.remember_completed_word("  ");
    assert_eq!(host.session.last_word(), "hello");
    host.session.remember_accepted_word("World");
    assert_eq!(host.session.last_word(), "world");
    assert_eq!(host.session.prev_word(), "hello");
    host.session.remember_accepted_word("  ");
    assert!(host.session.last_word().is_empty());
    assert_eq!(host.session.prev_word(), "world");
    host.session.replace_last_word("missing", "other");
    assert!(host.session.last_word().is_empty());
    host.session.remember_completed_word("word");
    host.session.replace_last_word("WORD", "word2");
    assert_eq!(host.session.last_word(), "word2");
    host.session.remember_completed_word("next");
    host.session.remember_accepted_word("accepted");
    host.send(Event::Command(UserCommand::TogglePrivateMode));
    assert!(host.session.last_word().is_empty());
    assert!(host.session.prev_word().is_empty());
    host.send(Event::Command(UserCommand::TogglePrivateMode));
    host.session.remember_completed_word("kept");
    host.session.end_word();
    assert_eq!(host.session.last_word(), "kept");
    host.session.break_word();
    assert!(host.session.last_word().is_empty() && host.session.prev_word().is_empty());

    host.send(Event::Key {
        key: KeyId::Text("a".into()),
        phase: PressPhase::Press,
        at_ms: 20,
    });
    host.session.remember_completed_word("page");
    host.session.set_page(Page::Symbols);
    assert!(host.session.last_word().is_empty() && host.session.prev_word().is_empty());
    host.session.set_page(Page::Letters);
    host.session.remember_completed_word("context");
    host.session.set_context(InputContext {
        sensitivity: Sensitivity::Sensitive,
        ..InputContext::default()
    });
    assert!(host.session.last_word().is_empty() && host.session.prev_word().is_empty());
    host.session.remember_completed_word("failed");
    host.send(Event::ActionFailed {
        action: ActionId(1),
        error: PlatformError::new("inject", "stopped"),
    });
    assert!(host.session.last_word().is_empty() && host.session.prev_word().is_empty());
    host.session.remember_completed_word("focus");
    host.send(Event::FocusLost);
    assert!(host.session.last_word().is_empty() && host.session.prev_word().is_empty());
    host.session.remember_completed_word("ended");
    host.send(Event::SessionEnded);
    assert!(host.session.last_word().is_empty() && host.session.prev_word().is_empty());
    host.session.remember_completed_word("stale");
    host.send(Event::SessionStarted {
        session: SessionId(2),
        context: InputContext::default(),
        caps: Box::new(Capabilities::default()),
    });
    assert!(host.session.last_word().is_empty() && host.session.prev_word().is_empty());
    host.session.remember_completed_word("after");
    host.send(Event::SessionEnded);
    host.session.remember_completed_word("restart");
    host.send(Event::SessionStarted {
        session: SessionId(3),
        context: InputContext::default(),
        caps: Box::new(Capabilities::default()),
    });
    assert!(host.session.last_word().is_empty() && host.session.prev_word().is_empty());
}

#[test]
fn typed_space_records_word_and_punctuation_clears_context() {
    let mut host = started_host();
    for ch in ["h", "i", " "] {
        host.send(Event::Key {
            key: KeyId::Text(ch.into()),
            phase: PressPhase::Press,
            at_ms: 20,
        });
    }
    assert_eq!(host.session.last_word(), "hi");
    host.send(Event::Key {
        key: KeyId::Text("there".into()),
        phase: PressPhase::Press,
        at_ms: 21,
    });
    host.session.remember_completed_word("there");
    host.send(Event::Key {
        key: KeyId::Text(".".into()),
        phase: PressPhase::Press,
        at_ms: 22,
    });
    assert!(host.session.last_word().is_empty());
    assert!(host.session.prev_word().is_empty());
    host.send(Event::Key {
        key: KeyId::Text("ok".into()),
        phase: PressPhase::Press,
        at_ms: 23,
    });
    host.send(Event::Key {
        key: KeyId::Text(" ".into()),
        phase: PressPhase::Press,
        at_ms: 24,
    });
    assert_eq!(host.session.last_word(), "ok");
    // Punctuation clears completed-word context even with an empty buffer.
    host.session.remember_completed_word("old");
    host.session.remember_completed_word("context");
    host.send(Event::Key {
        key: KeyId::Text(".".into()),
        phase: PressPhase::Press,
        at_ms: 25,
    });
    assert!(host.session.last_word().is_empty());
    assert!(host.session.prev_word().is_empty());
}

#[test]
fn undo_backspace_updates_next_word_context() {
    let mut host = started_host();
    host.session.remember_completed_word("said");
    host.session.remember_completed_word("the");
    host.session.set_undo("the", "teh", 10);
    let undone = host.send(Event::Key {
        key: KeyId::Backspace,
        phase: PressPhase::Press,
        at_ms: 11,
    });
    assert_eq!(undone.actions.len(), 1);
    assert_eq!(host.session.last_word(), "teh");
    assert_eq!(host.session.prev_word(), "said");
}
