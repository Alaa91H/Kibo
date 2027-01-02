//! Periodic watcher for the focused window, external layout changes, custom
//! layout file edits, config reloads and per-app rules (KBoard port K3, K6, K9).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use domain::app_rules::rule_for;
use domain::layout::{KeyboardLayout, LayoutId};
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;

use crate::app::{KeyboardApp, escape};
use crate::rows;
use crate::window;

mod config_reload;

/// Poll interval for the focused window and the system layout.
const POLL_MS: u64 = 1200;

/// Start the watcher timer and attach the swipe-down hide gesture to the key
/// area (KBoard K7). Gestures act only when `keyboard.gestures` is true.
pub(crate) fn spawn(state: &Rc<RefCell<KeyboardApp>>) {
    let drag = gtk4::GestureDrag::new();
    drag.set_button(1);
    drag.set_propagation_phase(gtk4::PropagationPhase::Bubble);
    let swipe_state = Rc::clone(state);
    drag.connect_drag_end(move |_, dx, dy| {
        let enabled = swipe_state.borrow().config.keyboard.gestures;
        if enabled && domain::gesture::is_hide_swipe(dx, dy) {
            swipe_state.borrow().emit("VKBD gesture hide_swipe=1");
            window::hide_window(&swipe_state);
        }
    });
    state.borrow().rows_box.add_controller(drag);

    let st = Rc::clone(state);
    glib::timeout_add_local(Duration::from_millis(POLL_MS), move || {
        tick(&st);
        ControlFlow::Continue
    });
}

fn tick(state: &Rc<RefCell<KeyboardApp>>) {
    config_reload::reload(state);
    reload_custom_layout(state);

    // External layout watcher: when Kibo does not pin a layout
    // (`layout_override`), has no custom layout file and no app rule layout,
    // follow the system input layout.
    let (watch_layout, current_name, input) = {
        let st = state.borrow();
        (
            st.config.keyboard.layout_override.is_none()
                && st.config.keyboard.input_languages.is_empty()
                && st.custom_layout.is_none()
                && st.rule_layout.is_none(),
            st.layout_name.clone(),
            st.input_source,
        )
    };
    if watch_layout
        && let Some(source) = input
        && let Ok(name) = source.active_layout()
        && !name.is_empty()
        && name != current_name
    {
        apply_external_layout(state, &name);
    }

    // Focused window and per-app rules (KBoard K6/K9). An empty workspace (no
    // active window) removes the rule and restores the base layout.
    let active = platform::active_window::active_window().map(|window| window.app_id);
    let changed = {
        let st = state.borrow();
        st.active_app != active
    };
    if changed {
        apply_app_change(state, active.as_deref());
    }
}

fn apply_external_layout(state: &Rc<RefCell<KeyboardApp>>, name: &str) {
    let Some(id) = LayoutId::from_system_name(name) else {
        let mut st = state.borrow_mut();
        st.layout_name = name.to_string();
        st.emit(&format!(
            "VKBD layout external_unsupported name=\"{}\"",
            escape(name)
        ));
        return;
    };
    match KeyboardLayout::load(id.clone()) {
        Ok(layout) => {
            {
                let mut st = state.borrow_mut();
                st.layout = layout;
                st.layout_name = name.to_string();
                st.clear_modifiers();
                crate::app::warm_for_layout(&st);
                st.break_word();
                st.emit(&format!(
                    "VKBD layout external name=\"{}\" xkb={}",
                    escape(name),
                    id.name
                ));
            }
            rows::request_rebuild(state);
        }
        Err(err) => {
            let mut st = state.borrow_mut();
            st.layout_name = name.to_string();
            st.emit(&format!(
                "VKBD layout external_failed name=\"{}\" error=\"{}\"",
                escape(name),
                escape(&format!("{err:#}"))
            ));
        }
    }
}

fn reload_custom_layout(state: &Rc<RefCell<KeyboardApp>>) {
    let reloaded = {
        let mut st = state.borrow_mut();
        let Some(watcher) = st.layout_watcher.as_mut() else {
            return;
        };
        if !watcher.reload_if_changed() {
            return;
        }
        let current = watcher.current().cloned();
        let has_error = watcher.error().is_some();
        let row_count = current.as_ref().map(|layout| layout.rows.len());
        st.custom_layout = current;
        crate::app::warm_for_layout(&st);
        let line = match (row_count, has_error) {
            (Some(rows), false) => format!("VKBD layout custom rows={rows} reloaded=true"),
            (_, true) => "VKBD layout custom reloaded=false error=true".to_string(),
            (None, false) => "VKBD layout custom reloaded=false".to_string(),
        };
        st.emit(&line);
        true
    };
    if reloaded {
        rows::request_rebuild(state);
    }
}

fn rule_flag(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "on",
        Some(false) => "off",
        None => "default",
    }
}

/// Apply the `apps` rule for the focused app id (`None` = no active window):
/// layout switch plus suggestions/autocorrect overrides. Without a rule the
/// base layout (`layout_override`, else the system layout, else `us`) comes
/// back. The emitted lines carry only the app id, never window titles.
/// Apply the focused app's rule again after the running config changed in
/// the settings window or was reset/undone, and refresh the quick-paste chip
/// visibility from the new clipboard rule.
pub(crate) fn refresh_app_rule_live(state: &Rc<RefCell<KeyboardApp>>) {
    let active = state.borrow().active_app.clone();
    if let Some(id) = active {
        apply_app_change(state, Some(&id));
    }
    crate::clipboard::update_quick_chip(state);
}

/// Apply the `apps` rule for the focused app id (`None` = no active window):
/// layout switch plus suggestions/autocorrect overrides. Without a rule the
/// base layout (`layout_override`, else the system layout, else `us`) comes
/// back. The emitted lines carry only the app id, never window titles.
fn apply_app_change(state: &Rc<RefCell<KeyboardApp>>, app_id: Option<&str>) {
    let mut st = state.borrow_mut();
    st.active_app = app_id.map(str::to_string);
    let rule = app_id.and_then(|id| rule_for(&st.config.apps, id)).cloned();
    let new_layout = rule.as_ref().and_then(|rule| rule.layout.clone());
    let new_suggestions = rule.as_ref().and_then(|rule| rule.suggestions);
    let new_autocorrect = rule.as_ref().and_then(|rule| rule.autocorrect);
    let new_learning = rule.as_ref().and_then(|rule| rule.learning);
    let new_clipboard = rule.as_ref().and_then(|rule| rule.clipboard);
    let changed = new_layout != st.rule_layout
        || new_suggestions != st.rule_suggestions
        || new_autocorrect != st.rule_autocorrect
        || new_learning != st.rule_learning
        || new_clipboard != st.rule_clipboard;
    // Assign the new rule flags before refreshing suggestions and usage caches
    // so the refresh uses the new app's privacy and suggestion policy.
    let had_layout_rule = st.rule_layout.is_some();
    if changed {
        st.rule_layout = new_layout.clone();
        st.rule_suggestions = new_suggestions;
        st.rule_autocorrect = new_autocorrect;
        st.rule_learning = new_learning;
        st.rule_clipboard = new_clipboard;
        if new_clipboard == Some(false) {
            st.quick_chip = domain::clipboard_chip::QuickChip::new();
        }
    }
    // A new focused app ends the tracked word in every case (rules or not):
    // a stale suggestion must never be typed into the other window, and the
    // bar restarts for the new field.
    st.break_word();
    crate::assist::refresh(&mut st);
    if !changed {
        return;
    }
    let mut rebuild = false;
    if st.custom_layout.is_none() && (new_layout.is_some() || had_layout_rule) {
        match &new_layout {
            Some(name) => match KeyboardLayout::load(LayoutId::new(name.clone())) {
                Ok(layout) => {
                    st.layout = layout;
                    st.layout_name = name.clone();
                    st.clear_modifiers();
                    crate::app::warm_for_layout(&st);
                    st.break_word();
                    rebuild = true;
                    if let Some(id) = app_id {
                        st.emit(&format!(
                            "VKBD rule app=\"{}\" layout={name} applied=true",
                            escape(id)
                        ));
                    }
                }
                Err(err) => {
                    if let Some(id) = app_id {
                        st.emit(&format!(
                            "VKBD rule app=\"{}\" layout_failed error=\"{}\"",
                            escape(id),
                            escape(&format!("{err:#}"))
                        ));
                    }
                }
            },
            None => {
                // Rule removed: go back to the base layout: the active
                // selected input language first, then `layout_override`, then
                // the system layout, then `us`.
                crate::app::restore_base_layout(&mut st);
                st.break_word();
                rebuild = true;
                if let Some(id) = app_id {
                    st.emit(&format!("VKBD rule app=\"{}\" layout=restored", escape(id)));
                }
            }
        }
    }
    match app_id {
        Some(id) => st.emit(&format!(
            "VKBD app focused=\"{}\" suggestions={} autocorrect={} learning={} clipboard={} layout={}",
            escape(id),
            rule_flag(st.rule_suggestions),
            rule_flag(st.rule_autocorrect),
            rule_flag(st.rule_learning),
            rule_flag(st.rule_clipboard),
            st.rule_layout.as_deref().unwrap_or("default")
        )),
        None => st.emit("VKBD app focused=none"),
    }
    drop(st);
    if new_clipboard == Some(false) {
        crate::clipboard::update_quick_chip(state);
    }
    if rebuild {
        rows::request_rebuild(state);
    }
}
