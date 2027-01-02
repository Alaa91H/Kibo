use super::*;

/// Open the settings window (pages, search, preview and marker live in `settings_ui.rs`).
pub(crate) fn open(state: &Rc<RefCell<KeyboardApp>>) {
    crate::settings_ui::open(state);
}

/// Restore the default config, apply it live and rebuild the settings window.
pub(crate) fn reset_settings(state: &Rc<RefCell<KeyboardApp>>) {
    let Some(path) = domain::config::config_path() else {
        fail(state, "reset", "no config directory (HOME is not set)");
        return;
    };
    let previous =
        domain::config::Config::read_from(&path).unwrap_or_else(|_| state.borrow().config.clone());
    let fresh = domain::config::Config::default();
    if let Err(err) = fresh.save_to(&path) {
        let message = redact_config_error(&format!("{err:#}"), &path);
        state.borrow_mut().emit(&format!(
            "VKBD settings save_failed error=\"{}\"",
            escape(&message)
        ));
        let text = format!("{}: {message}", state.borrow().strings.settings_save_failed);
        fail(state, "reset", &text);
        return;
    }
    {
        let mut st = state.borrow_mut();
        if previous != fresh {
            st.settings_undo.push(previous);
        }
        st.engine.clear_undo();
        st.config = fresh;
        apply_language(&mut st);
        crate::app::refresh_runtime(&mut st);
        apply_live_window(&mut st);
        st.emit("VKBD settings reset");
    }
    crate::watch::refresh_app_rule_live(state);
    rows::rebuild_rows(state);
    crate::window::schedule_fit_to_target(state);
    assist::refresh(&mut state.borrow_mut());
    open(state);
}

/// Undo the last saved settings change (`Undo` button and `kibo settings --undo`).
pub(crate) fn undo_settings(state: &Rc<RefCell<KeyboardApp>>) {
    let previous = {
        let mut st = state.borrow_mut();
        st.settings_undo.pop()
    };
    let Some(previous) = previous else {
        state.borrow().emit("VKBD settings undo applied=false");
        return;
    };
    let Some(path) = domain::config::config_path() else {
        state
            .borrow()
            .emit("VKBD settings save_failed error=\"no config directory (HOME is not set)\"");
        state.borrow_mut().settings_undo.push(previous);
        return;
    };
    if let Err(err) = previous.save_to(&path) {
        let message = escape(&redact_config_error(&format!("{err:#}"), &path));
        let mut st = state.borrow_mut();
        st.settings_undo.push(previous);
        st.emit(&format!("VKBD settings save_failed error=\"{message}\""));
        return;
    }
    {
        let mut st = state.borrow_mut();
        st.engine.clear_undo();
        st.config = previous;
        apply_language(&mut st);
        crate::app::refresh_runtime(&mut st);
        apply_live_window(&mut st);
        st.emit("VKBD settings undo applied=true");
    }
    crate::watch::refresh_app_rule_live(state);
    rows::rebuild_rows(state);
    crate::window::schedule_fit_to_target(state);
    assist::refresh(&mut state.borrow_mut());
    let window_visible = state
        .borrow()
        .settings_window
        .as_ref()
        .is_some_and(|window| window.is_visible());
    if window_visible {
        open(state);
    } else {
        crate::settings_ui::refresh_status(state);
    }
}

pub(crate) fn close_settings(state: &Rc<RefCell<KeyboardApp>>) {
    let window = state.borrow().settings_window.clone();
    if let Some(window) = window {
        window.set_visible(false);
        crate::settings_ui::stop_topmost_guard();
        crate::settings_ui::clear_handles(state);
        state.borrow().emit("VKBD settings closed");
    }
}

/// Hide the settings window when it exists (Ctrl+W / test command).
pub(crate) fn close(state: &Rc<RefCell<KeyboardApp>>) {
    close_settings(state);
}
