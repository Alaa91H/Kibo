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
fn wave_history_rises_fast_and_settles_slowly() {
    let mut history = WaveHistory::new();
    assert_eq!(history.current(), 0.0);
    let up = history.push(1.0);
    assert!((up - 0.55).abs() < 0.001, "{up}");
    let down = history.push(0.0);
    assert!(down < up && down > 0.40, "{down}");
    assert!((history.at(0) - down).abs() < 0.001);
    assert!((history.at(1) - up).abs() < 0.001);
    for _ in 0..200 {
        history.push(1.0);
    }
    assert!(history.current() > 0.99);
    history.reset();
    assert_eq!(history.current(), 0.0);
    assert_eq!(history.at(0), 0.0);
}

#[test]
fn wave_history_clamps_levels_and_bars_cover_the_width() {
    let mut history = WaveHistory::new();
    assert_eq!(history.push(f32::NAN), 0.0);
    history.push(50.0);
    assert!(history.current() <= 1.0);
    history.push(-3.0);
    assert!(history.current() >= 0.0);
    assert_eq!(wave_bar_count(320.0), 36);
    assert_eq!(wave_bar_count(760.0), 84);
    assert_eq!(wave_bar_count(4000.0), FX_BARS);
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
