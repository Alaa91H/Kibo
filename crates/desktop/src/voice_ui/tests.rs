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
fn waveform_pill_stays_beside_the_visible_microphone() {
    // Compact window: 8 slots of 58.375 px, 190 px pill with a 6 px gap.
    let rtl_compact = wave_pill_start(467.0, true);
    assert!((rtl_compact - 181.125).abs() < 0.01, "{rtl_compact}");
    assert!(rtl_compact > 175.125 && rtl_compact + 190.0 <= 467.0);
    let ltr_compact = wave_pill_start(467.0, false);
    assert!((ltr_compact - 95.875).abs() < 0.01, "{ltr_compact}");
    assert!(ltr_compact + 190.0 < 291.875);
    // Expanded window: 8 slots of 238.75 px.
    let rtl_wide = wave_pill_start(1910.0, true);
    assert!((rtl_wide - 281.5).abs() < 0.01, "{rtl_wide}");
    assert!(rtl_wide + 190.0 < 477.5);
    let ltr_wide = wave_pill_start(1910.0, false);
    assert!((ltr_wide - 997.75).abs() < 0.01, "{ltr_wide}");
    assert!(ltr_wide + 190.0 < 1193.75);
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
