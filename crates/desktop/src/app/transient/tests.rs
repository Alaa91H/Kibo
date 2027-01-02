use super::*;
use crate::voice_ui::VoiceEvent;
use std::sync::atomic::Ordering;

#[test]
fn voice_fx_preview_toggles_and_clear_stops_it() {
    let mut state = TransientState::new();
    assert!(!state.voice_recording_active());
    assert!(state.toggle_voice_fx_preview());
    assert!(state.voice_recording_active());
    assert!(!state.toggle_voice_fx_preview());
    assert!(!state.voice_recording_active());
    assert!(state.toggle_voice_fx_preview());
    state.clear();
    assert!(!state.voice_recording_active());
}

#[test]
fn clear_drops_text_work_and_queued_events() {
    let mut state = TransientState::new();
    state
        .session_text_mut()
        .set_translator_input("secret".to_string());
    state
        .session_text_mut()
        .set_clipboard_raw(Some("secret".to_string()));
    state.session_text_mut().start_emoji_query();
    state.session_text_mut().push_emoji_query("smile");
    let old_token = match state.provider_probe_mut().start("mozhi", "mozhi@http://a") {
        Some(token) => token,
        None => panic!("probe must start"),
    };
    let confirm_window = "org.example.App";
    let (seq, translator_tx, cancel) = state.begin_translation(|| Some(confirm_window.to_string()));
    assert_eq!(seq, 0);
    assert!(state.translator_pending());
    assert!(state.translation_target_changed(Some("org.example.App.Other")));
    assert!(
        translator_tx
            .send(TranslatorEvent {
                seq,
                input: "secret".to_string(),
                scope: "mozhi".to_string(),
                result: Err("old".to_string()),
            })
            .is_ok()
    );
    assert!(
        state
            .provider_probe_sender()
            .send(ProviderProbeEvent {
                token: old_token.clone(),
                result: Ok(()),
            })
            .is_ok()
    );
    state.set_voice_busy(true);
    assert!(
        state
            .voice_sender()
            .send(VoiceEvent {
                seq: 1,
                ok: true,
                text: "secret".to_string(),
            })
            .is_ok()
    );

    state.clear();

    assert!(state.session_text().translator_text().is_empty());
    assert!(state.session_text().clipboard_raw().is_none());
    assert!(!state.session_text().emoji_query_active());
    assert!(state.session_text().emoji_query().is_empty());
    assert!(!state.translator_pending());
    assert_eq!(state.translator_seq(), 1);
    assert!(cancel.load(Ordering::SeqCst));
    assert!(!state.translation_target_changed(Some("org.example.App.Other")));
    assert!(state.drain_translator_events().is_empty());
    assert!(state.drain_provider_probe_events().is_empty());
    assert!(state.provider_probe().pending().is_none());
    assert!(!state.voice_busy());
    assert!(state.voice_events().is_empty());
    let new_token = match state.provider_probe_mut().start("mozhi", "mozhi@http://a") {
        Some(token) => token,
        None => panic!("new probe must start"),
    };
    assert_ne!(old_token, new_token);
    assert!(
        !state
            .provider_probe()
            .matches_result(&old_token, "mozhi@http://a")
    );
    assert!(
        state
            .provider_probe()
            .matches_result(&new_token, "mozhi@http://a")
    );
}

#[test]
fn finish_translation_and_invalidate_voice_clear_pending_state() {
    let mut state = TransientState::new();
    let (_, _, cancel) = state.begin_translation(|| Some("org.example.App".to_string()));
    assert!(state.translator_pending());
    state.finish_translation();
    assert!(!state.translator_pending());
    assert!(!cancel.load(Ordering::SeqCst));

    state.set_voice_busy(true);
    assert!(state.voice_busy());
    assert_eq!(state.voice_seq(), 0);
    state.invalidate_voice();
    assert!(!state.voice_busy());
    assert_eq!(state.voice_seq(), 1);
}

#[test]
fn clip_edit_cursor_inserts_and_deletes_in_the_middle() {
    let mut state = TransientState::new();
    state.start_clip_edit("abcd");
    assert_eq!(state.clip_edit_cursor(), 4);
    state.move_clip_cursor(-2);
    assert_eq!(state.clip_edit_cursor(), 2);
    state.push_clip_edit("X");
    assert_eq!(state.clip_edit_draft(), "abXcd");
    assert_eq!(state.clip_edit_cursor(), 3);
    state.pop_clip_edit();
    assert_eq!(state.clip_edit_draft(), "abcd");
    assert_eq!(state.clip_edit_cursor(), 2);
    state.move_clip_cursor(isize::MIN);
    state.push_clip_edit("Z");
    assert_eq!(state.clip_edit_draft(), "Zabcd");
    state.move_clip_cursor(isize::MAX);
    state.move_clip_cursor(5);
    assert_eq!(state.clip_edit_cursor(), 5);
}
