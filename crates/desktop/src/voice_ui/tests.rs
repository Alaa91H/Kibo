use super::*;

#[test]
fn voice_events_are_dropped_when_stale() {
    assert!(voice_event_current(2, 2));
    assert!(!voice_event_current(1, 2));
    // Private mode bumps the sequence, so an old result is dropped and a
    // matching event still clears the busy flag.
    let seq = 3u64;
    assert!(!voice_event_current(seq, seq.wrapping_add(1)));
    assert!(voice_event_current(
        seq.wrapping_add(1),
        seq.wrapping_add(1)
    ));
}

#[test]
fn discard_queued_voice_events_clears_busy() {
    let mut state = new_state();
    state.busy = true;
    assert!(!state.discard_queued());
    assert!(state.busy);
    assert!(
        state
            .tx
            .send(VoiceEvent {
                seq: 1,
                ok: true,
                text: "session text".to_string(),
            })
            .is_ok()
    );
    assert!(state.discard_queued());
    assert!(!state.busy);
    assert!(state.rx.try_recv().is_err());
    assert!(!state.discard_queued());
}
