//! Deterministic in-memory host for engine scenarios.
//!
//! Time is supplied by the test with `at_ms`; no clock, display or I/O is
//! involved. The host records every output so tests can inspect actions,
//! view updates and requests.

use crate::{Action, Capabilities, Engine, Event, InputContext, Output, Session, SessionId};

/// Headless host that drives one [`Session`].
#[derive(Debug, Default)]
pub struct TestHost {
    pub session: Session,
    pub outputs: Vec<Output>,
    session_seq: u64,
}

impl TestHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start(&mut self, context: InputContext, caps: Capabilities) -> Output {
        self.session_seq += 1;
        self.send(Event::SessionStarted {
            session: SessionId(self.session_seq),
            context,
            caps: Box::new(caps),
        })
    }

    pub fn send(&mut self, event: Event) -> Output {
        let output = self.session.handle(event);
        self.outputs.push(output.clone());
        output
    }

    /// Send a press event at controlled host time.
    pub fn press(&mut self, key: crate::KeyId, at_ms: u64) -> Output {
        self.send(Event::Key {
            key,
            phase: crate::PressPhase::Press,
            at_ms,
        })
    }

    pub fn actions(&self) -> Vec<Action> {
        self.outputs
            .iter()
            .flat_map(|output| output.actions.iter().cloned())
            .collect()
    }

    pub fn view(&self) -> Option<&crate::ViewUpdate> {
        self.outputs.last().and_then(|output| output.view.as_ref())
    }
}

impl Engine for TestHost {
    fn handle(&mut self, event: Event) -> Output {
        self.send(event)
    }
}
