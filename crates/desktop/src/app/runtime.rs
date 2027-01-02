use super::*;

pub(crate) fn resolve_initial_layout(
    config: &Config,
) -> Result<(KeyboardLayout, String, Option<String>)> {
    if let Some(first) = config.keyboard.input_languages.first() {
        let id = LayoutId::from_input_code(first).unwrap_or_else(|| LayoutId::new(first.clone()));
        match KeyboardLayout::load(id) {
            Ok(layout) => return Ok((layout, first.clone(), Some(first.clone()))),
            Err(err) => {
                eprintln!(
                    "vkbd: input language '{first}' failed: {err:#}; trying the system layout"
                );
            }
        }
    }
    if let Some(name) = &config.keyboard.layout_override {
        let id = LayoutId::from_input_code(name).unwrap_or_else(|| LayoutId::new(name.clone()));
        match KeyboardLayout::load(id) {
            Ok(layout) => return Ok((layout, name.clone(), None)),
            Err(err) => {
                eprintln!("vkbd: layout_override '{name}' failed: {err:#}; using the system layout")
            }
        }
    }
    let mut system_name: Option<String> = None;
    if let Some(source) = InputSource::detect() {
        match source.active_layout() {
            Ok(name) if !name.is_empty() => system_name = Some(name),
            Ok(_) => {}
            Err(err) => eprintln!("vkbd: cannot read the active layout: {err:#}"),
        }
    }
    if let Some(name) = &system_name {
        match LayoutId::from_system_name(name) {
            Some(id) => match KeyboardLayout::load(id) {
                Ok(layout) => return Ok((layout, name.clone(), None)),
                Err(err) => eprintln!("vkbd: cannot load layout '{name}': {err:#}"),
            },
            None => eprintln!("vkbd: system layout '{name}' is not mapped; showing 'us'"),
        }
    }
    let layout = KeyboardLayout::load(LayoutId::us()).context("cannot load the 'us' XKB layout")?;
    Ok((layout, system_name.unwrap_or_else(|| "us".into()), None))
}

pub(crate) fn is_arabic_script(ch: char) -> bool {
    matches!(ch as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

static WARMED_ENGLISH: AtomicBool = AtomicBool::new(false);
static WARMED_ARABIC: AtomicBool = AtomicBool::new(false);

/// Which script tables a set of key texts needs: `(arabic, latin)`. Other
/// alphabetic scripts use the English tables, the only Latin/other tables
/// Kibo ships.
pub(crate) fn scripts_in_texts<'a>(texts: impl Iterator<Item = &'a str>) -> (bool, bool) {
    let mut arabic = false;
    let mut latin = false;
    for text in texts {
        for ch in text.chars() {
            if is_arabic_script(ch) {
                arabic = true;
            } else if ch.is_alphabetic() {
                latin = true;
            }
        }
    }
    (arabic, latin)
}

pub(crate) fn warm_language(arabic: bool) {
    let warmed = if arabic {
        &WARMED_ARABIC
    } else {
        &WARMED_ENGLISH
    };
    if warmed.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("vk-freq-warm".into())
        .spawn(move || {
            if arabic {
                domain::freq::warm_arabic();
            } else {
                domain::freq::warm_english();
            }
        });
    if spawned.is_err() {
        // Thread creation failed: load synchronously rather than leaving the
        // tables cold on the first keystroke.
        warmed.store(false, Ordering::Release);
        if arabic {
            domain::freq::warm_arabic();
        } else {
            domain::freq::warm_english();
        }
    }
}

/// Warm only the frequency and n-gram tables of the active script, on a
/// worker thread so presenting the keyboard never waits for data parsing.
/// Each language is parsed once; the other language stays unloaded until a
/// layout switch needs it, saving startup time and memory. When a custom
/// layout is active, its own rows decide the script (mixing scripts warms
/// both).
pub(crate) fn warm_for_layout(st: &KeyboardApp) {
    if let Some(layout) = &st.custom_layout {
        let (arabic, latin) =
            scripts_in_texts(layout.rows.iter().flatten().map(|key| key.text.as_str()));
        if arabic {
            warm_language(true);
        }
        if latin || !arabic {
            warm_language(false);
        }
        return;
    }
    warm_language(st.layout.id().is_arabic_script());
}

/// Load one input language from `keyboard.input_languages` into the rows.
pub(crate) fn load_input_layout(st: &mut KeyboardApp, code: &str) -> bool {
    let id = LayoutId::from_input_code(code).unwrap_or_else(|| LayoutId::new(code.to_string()));
    match KeyboardLayout::load(id) {
        Ok(layout) => {
            st.layout = layout;
            st.layout_name = code.to_string();
            st.active_input_language = Some(code.to_string());
            st.clear_modifiers();
            warm_for_layout(st);
            st.break_word();
            st.emit(&format!(
                "VKBD layout switched name=\"{}\" xkb={} via=\"input_languages\"",
                escape(code),
                code
            ));
            true
        }
        Err(err) => {
            let msg = format!("{}: {code}", st.strings.layout_load_failed);
            st.set_status(&msg);
            st.emit(&format!(
                "VKBD layout switch_failed error=\"{}\"",
                escape(&format!("{err:#}"))
            ));
            false
        }
    }
}

/// Restore the base layout when no app rule applies: the active selected
/// input language first, then `layout_override`, then the system layout,
/// then `us`. Used when a rule ends or input languages are cleared.
pub(crate) fn restore_base_layout(st: &mut KeyboardApp) -> bool {
    if !st.config.keyboard.input_languages.is_empty() {
        let selected = &st.config.keyboard.input_languages;
        let code = st
            .active_input_language
            .clone()
            .filter(|code| selected.contains(code))
            .unwrap_or_else(|| selected[0].clone());
        return load_input_layout(st, &code);
    }
    st.active_input_language = None;
    if let Some(name) = st.config.keyboard.layout_override.clone()
        && let Ok(layout) = KeyboardLayout::load(
            LayoutId::from_input_code(&name).unwrap_or_else(|| LayoutId::new(name.clone())),
        )
    {
        st.layout = layout;
        st.layout_name = name;
        st.clear_modifiers();
        warm_for_layout(st);
        return true;
    }
    if let Some(source) = st.input_source
        && let Ok(name) = source.active_layout()
        && let Some(id) = LayoutId::from_system_name(&name)
        && let Ok(layout) = KeyboardLayout::load(id)
    {
        st.layout = layout;
        st.layout_name = name;
        st.clear_modifiers();
        warm_for_layout(st);
        return true;
    }
    if let Ok(layout) = KeyboardLayout::load(LayoutId::us()) {
        st.layout = layout;
        st.layout_name = "us".to_string();
        st.clear_modifiers();
        warm_for_layout(st);
        return true;
    }
    false
}

/// Apply `keyboard.input_languages`: keep the current selected language when
/// it is still in the list, otherwise load the first; an empty list restores
/// the system/override layout. Logs the new state.
pub(crate) fn apply_input_languages(st: &mut KeyboardApp) -> bool {
    let selected = st.config.keyboard.input_languages.clone();
    let ok = if selected.is_empty() {
        restore_base_layout(st)
    } else {
        let keep = st
            .active_input_language
            .clone()
            .filter(|code| selected.contains(code))
            .unwrap_or_else(|| selected[0].clone());
        load_input_layout(st, &keep)
    };
    let active = st
        .active_input_language
        .clone()
        .unwrap_or_else(|| "system".to_string());
    st.emit(&format!(
        "VKBD layout input_languages=\"{}\" active=\"{}\" applied={}",
        escape(&selected.join(",")),
        escape(&active),
        u8::from(ok)
    ));
    ok
}

/// Apply runtime-only keyboard settings from `st.config`: the custom layout
/// watcher (`keyboard.layout_file`) and the window direction (`keyboard.rtl_ui`).
/// Called at startup and after every settings change or undo, so `kibo set
/// layout_file ...` and `kibo set rtl_ui on|off` take effect at once.
/// Toolbar and bottom-row language keys: switch the system layout and reset
/// the typed word and page exactly as the toolbar button always did.
pub(crate) fn switch_language_from_ui(state: &Rc<RefCell<KeyboardApp>>) {
    switch_language_from_direction(state, true);
}

/// Switch to the next (`forward`) or previous input language after a gesture.
pub(crate) fn switch_language_from_direction(state: &Rc<RefCell<KeyboardApp>>, forward: bool) {
    // A gesture callback must never panic when the app is mid-update.
    let Ok(mut app) = state.try_borrow_mut() else {
        return;
    };
    let changed = app.switch_layout_dir(forward);
    if changed {
        // Another layout means another language: end the tracked word
        // so a stale suggestion can never be typed into it.
        app.break_word();
        app.engine.set_page(Page::Letters);
        app.language_pick_source = false;
    }
    drop(app);
    if changed {
        rows::rebuild_rows(state);
    }
}

/// Label and tooltip shared by the toolbar language chip and the bottom-row
/// language key: layout badge (`AR ⇄`) or the custom-layout badge.
pub(crate) fn layout_switch_state(st: &KeyboardApp) -> (String, &'static str) {
    if st.custom_layout.is_some() {
        (
            st.strings.custom_layout_badge.to_string(),
            st.strings.custom_layout_switch_blocked,
        )
    } else {
        (
            format!("{} ⇄", st.layout.id().short_label()),
            st.strings.switch_layout,
        )
    }
}

/// Interface direction shared by the keyboard window, secondary windows and
/// the GTK default direction (`keyboard.rtl_ui` off forces left-to-right).
pub(crate) fn interface_direction(lang: Lang, rtl_ui: bool) -> gtk::TextDirection {
    if lang.is_rtl() && rtl_ui {
        gtk::TextDirection::Rtl
    } else {
        gtk::TextDirection::Ltr
    }
}

pub(crate) fn refresh_runtime(st: &mut KeyboardApp) {
    let wanted = st
        .config
        .keyboard
        .layout_file
        .clone()
        .map(std::path::PathBuf::from);
    let changed = match (&st.layout_watcher, &wanted) {
        (Some(watcher), Some(path)) => watcher.path() != path.as_path(),
        (None, None) => false,
        _ => true,
    };
    if changed {
        st.layout_watcher = wanted.map(domain::layout_json::LayoutWatcher::new);
        let mut error: Option<String> = None;
        if let Some(watcher) = st.layout_watcher.as_mut() {
            watcher.reload_if_changed();
            error = watcher.error().map(str::to_string);
        }
        if let Some(err) = error {
            st.emit(&format!("VKBD layout custom error=\"{}\"", escape(&err)));
        }
        st.custom_layout = st
            .layout_watcher
            .as_mut()
            .and_then(|w| w.current().cloned());
        warm_for_layout(st);
        st.break_word();
    }
    if st.input_languages_applied != st.config.keyboard.input_languages {
        apply_input_languages(st);
        st.input_languages_applied = st.config.keyboard.input_languages.clone();
    }
    let effective = Lang::resolve(&st.config.keyboard.language);
    if st.lang != effective {
        crate::settings::apply_language(st);
    }
    let direction = interface_direction(st.lang, st.config.keyboard.rtl_ui);
    // Secondary windows do not mirror from their own direction alone: GTK
    // packs new containers with the default direction. Keep the default in
    // step so every dialog and manager window follows the interface language.
    gtk::Widget::set_default_direction(direction);
    st.translate_run.set_label(match direction {
        gtk::TextDirection::Rtl => "←",
        _ => "→",
    });
    st.window.set_direction(direction);
    st.translate_window.set_direction(direction);
    st.clip_edit_panel.window.set_direction(direction);
    st.suggest_window.set_direction(direction);
    if let Some(window) = &st.settings_window {
        window.set_direction(direction);
    }
    if let Some(window) = &st.clipboard_window {
        window.set_direction(direction);
    }
    if let Some(window) = &st.layout_editor_window {
        window.set_direction(direction);
    }
}

pub(crate) fn monitor_geometry() -> Option<gtk::gdk::Rectangle> {
    let display = gtk::gdk::Display::default()?;
    let monitor = display
        .monitors()
        .item(0)
        .and_then(|m| m.downcast::<gtk::gdk::Monitor>().ok())?;
    Some(monitor.geometry())
}

/// Bounds of the monitor whose rectangle contains the point `(x, y)`, falling
/// back to the first monitor when the point is outside every monitor.
pub(crate) fn monitor_geometry_at(x: i32, y: i32) -> Option<gtk::gdk::Rectangle> {
    let display = gtk::gdk::Display::default()?;
    let monitors = display.monitors();
    let mut first = None;
    for index in 0..monitors.n_items() {
        let Some(monitor) = monitors
            .item(index)
            .and_then(|item| item.downcast::<gtk::gdk::Monitor>().ok())
        else {
            continue;
        };
        let area = monitor.geometry();
        if first.is_none() {
            first = Some(area);
        }
        let inside_x = x >= area.x() && x < area.x().saturating_add(area.width());
        let inside_y = y >= area.y() && y < area.y().saturating_add(area.height());
        if inside_x && inside_y {
            return Some(area);
        }
    }
    first
}
