//! Live reload of `config.json` edits made outside the settings window.
//!
//! Offline CLI commands (`kibo snippet`, `kibo app-rule`, `kibo config ...`)
//! write the file directly. The watcher compares a cheap stamp on each tick
//! and applies a valid external edit without a restart. The app's own saves
//! leave the in-memory config equal to the file, so they are a no-op.

use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

use domain::app_rules::rule_for;
use domain::config::Config;
use gtk4::glib;
use gtk4::prelude::*;

use super::apply_app_change;
use crate::app::{KeyboardApp, escape};
use crate::rows;

/// Effects that must run after the config borrow is released.
struct ReloadEffects {
    keyboard_changed: bool,
    long_press_changed: bool,
    language_changed: bool,
    gamepad_enabled: bool,
    rule_changed: bool,
    clipboard_rule_changed: bool,
    active_app: Option<String>,
}

/// Pick up valid external `config.json` edits. A missing or invalid file
/// keeps the running configuration; an invalid file is reported once per
/// stamp change.
pub(super) fn reload(state: &Rc<RefCell<KeyboardApp>>) {
    let Some(path) = domain::config::config_path() else {
        return;
    };
    let stamp = crate::file_stamp::of(&path);
    if state.borrow().config_stamp == stamp {
        return;
    }
    let Some(stamp) = stamp else {
        // File removed: keep the loaded config until a new file appears.
        state.borrow_mut().config_stamp = None;
        return;
    };
    let parsed = fs::read_to_string(&path)
        .map_err(|err| format!("read {}: {err}", path.display()))
        .and_then(|text| {
            Config::from_json_report(&text)
                .map_err(|err| format!("{err:#}"))
                .and_then(|(config, warnings)| {
                    if warnings.is_empty() {
                        Ok(config)
                    } else {
                        Err(format!(
                            "invalid configuration fields: {}",
                            warnings.join(", ")
                        ))
                    }
                })
        });
    let fresh = match parsed {
        Ok(config) => config,
        Err(message) => {
            let message = crate::app::redact_config_error(&message, &path);
            let mut st = state.borrow_mut();
            st.config_stamp = Some(stamp);
            st.emit(&format!(
                "VKBD config reloaded=false error=\"{}\"",
                escape(&message)
            ));
            return;
        }
    };
    let effects = {
        let mut st = state.borrow_mut();
        st.config_stamp = Some(stamp);
        if st.config == fresh {
            return;
        }
        apply(&mut st, fresh)
    };
    if effects.rule_changed {
        apply_app_change(state, effects.active_app.as_deref());
    }
    if effects.keyboard_changed || effects.long_press_changed {
        rows::rebuild_rows(state);
    }
    if effects.clipboard_rule_changed {
        crate::clipboard::update_quick_chip(state);
    }
    if effects.gamepad_enabled {
        crate::gamepad_ui::start(state);
    }
    if effects.keyboard_changed {
        crate::window::schedule_fit_to_target(state);
    }
    // The settings window reads its controls once at build time; rebuild the
    // visible one so externally changed values are shown rather than stale.
    let reopen_settings = state
        .borrow()
        .settings_window
        .as_ref()
        .is_some_and(|window| window.is_visible());
    if reopen_settings {
        let st = Rc::clone(state);
        glib::idle_add_local_once(move || crate::settings_ui::open(&st));
    }
    if effects.language_changed {
        let reopen_clipboard = state
            .borrow()
            .clipboard_window
            .as_ref()
            .is_some_and(|window| window.is_visible());
        if reopen_clipboard {
            let st = Rc::clone(state);
            glib::idle_add_local_once(move || crate::clipboard_window::open(&st));
        }
    }
}

/// Replace `st.config` with a validated external edit and apply the runtime
/// parts immediately. Returns the UI work that needs the state borrow to end.
fn apply(st: &mut KeyboardApp, fresh: Config) -> ReloadEffects {
    let old = std::mem::replace(&mut st.config, fresh);
    let language_changed = old.keyboard.language != st.config.keyboard.language;
    let keyboard_changed = old.keyboard != st.config.keyboard;
    let long_press_changed = old.long_press != st.config.long_press;
    let gif_changed = old.gifs.provider != st.config.gifs.provider
        || old.gifs.api_key != st.config.gifs.api_key
        || old.gifs.endpoint != st.config.gifs.endpoint
        || old.gifs.enabled != st.config.gifs.enabled;
    let translation_changed = old.translation != st.config.translation;
    let translation_urls_changed = old.translation.mozhi_url != st.config.translation.mozhi_url
        || old.translation.lingva_url != st.config.translation.lingva_url
        || old.translation.libretranslate_url != st.config.translation.libretranslate_url;
    let translation_source_changed =
        old.translation.provider != st.config.translation.provider || translation_urls_changed;
    let layout_override_changed =
        old.keyboard.layout_override != st.config.keyboard.layout_override;
    let gamepad_enabled = !old.keyboard.gamepad && st.config.keyboard.gamepad;
    let active_app = st.active_app.clone();
    let old_rule = active_app
        .as_deref()
        .and_then(|id| rule_for(&old.apps, id))
        .cloned();
    let new_rule = active_app
        .as_deref()
        .and_then(|id| rule_for(&st.config.apps, id))
        .cloned();
    let rule_changed = old_rule != new_rule;
    let clipboard_rule_changed = old_rule.as_ref().and_then(|rule| rule.clipboard)
        != new_rule.as_ref().and_then(|rule| rule.clipboard);
    if rule_changed && new_rule.as_ref().and_then(|rule| rule.clipboard) == Some(false) {
        st.quick_chip = domain::clipboard_chip::QuickChip::new();
    }
    if gif_changed {
        st.cancel_gif_previews();
        st.cancel_sticker_previews();
        st.gif_results.clear();
        st.gif_previews.clear();
        st.gif_status = None;
        st.gif_pending = false;
        st.gif_seq += 1;
        st.sticker_results.clear();
        st.sticker_previews.clear();
        st.sticker_status = None;
        st.sticker_pending = false;
        st.sticker_loaded = false;
        st.sticker_pick_pending = false;
        st.sticker_seq += 1;
    }
    if translation_urls_changed {
        crate::translator::reset_provider_checks(st);
    }
    if translation_source_changed {
        crate::translator::refresh_provider_ui(st);
    }
    if translation_changed {
        crate::translator::refresh(st);
        crate::translator::sync_bar(st);
    }
    st.engine.clear_undo();
    crate::app::refresh_runtime(st);
    // `layout_override` is config-only (not a settings key), so the reload
    // path applies it when no higher-priority layout source is active.
    if layout_override_changed
        && st.rule_layout.is_none()
        && st.custom_layout.is_none()
        && st.config.keyboard.input_languages.is_empty()
    {
        crate::app::restore_base_layout(st);
    }
    if keyboard_changed {
        crate::settings::apply_live_window(st);
    }
    if !rule_changed {
        crate::assist::refresh(st);
    }
    st.emit(&format!(
        "VKBD config reloaded=true apps={} snippets={}",
        st.config.apps.len(),
        st.config.typing.snippets.len()
    ));
    ReloadEffects {
        keyboard_changed,
        long_press_changed,
        language_changed,
        gamepad_enabled,
        rule_changed,
        clipboard_rule_changed,
        active_app,
    }
}
