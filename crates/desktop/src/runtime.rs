use super::*;

pub(crate) type Runtime = Rc<RefCell<Option<Rc<RefCell<KeyboardApp>>>>>;

/// Point GTK, GSettings, fontconfig and Kibo data at the portable Windows
/// bundle before GTK or GLib starts, so the app works from any install path
/// and working directory.
#[cfg(target_os = "windows")]
pub(crate) fn configure_windows_runtime() {
    use std::path::PathBuf;

    let Some(root) = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(PathBuf::from))
    else {
        return;
    };
    let set = |key: &str, value: PathBuf| {
        if std::env::var_os(key).is_none() && value.exists() {
            // Called once at process start before threads exist.
            unsafe {
                std::env::set_var(key, value);
            }
        }
    };
    // GtkApplication probes the session bus even with G_APPLICATION_NON_UNIQUE.
    // Point GIO at a closed local port so it never searches for or spawns the
    // session-wide gdbus.exe helper; Windows single-instance uses native IPC.
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        unsafe {
            std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "tcp:host=127.0.0.1,port=1");
        }
    }
    let share = root.join("share");
    if share.is_dir() {
        set("GTK_DATA_PREFIX", root.clone());
        let mut dirs = vec![share.clone()];
        if let Some(existing) = std::env::var_os("XDG_DATA_DIRS") {
            for part in existing.to_string_lossy().split(';') {
                if !part.is_empty() {
                    dirs.push(PathBuf::from(part));
                }
            }
        }
        unsafe {
            std::env::set_var(
                "XDG_DATA_DIRS",
                dirs.iter()
                    .map(|path| path.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(";"),
            );
        }
        set(
            "GSETTINGS_SCHEMA_DIR",
            share.join("glib-2.0").join("schemas"),
        );
    }
    set("KIBO_DATA_DIR", root.join("data"));
    set(
        "FONTCONFIG_FILE",
        root.join("etc").join("fonts").join("fonts.conf"),
    );
    let pixbuf = root.join("lib").join("gdk-pixbuf-2.0");
    if let Ok(entries) = std::fs::read_dir(&pixbuf) {
        for entry in entries.flatten() {
            let cache = entry.path().join("loaders.cache");
            if cache.is_file() {
                set("GDK_PIXBUF_MODULE_FILE", cache);
                break;
            }
        }
    }
}

pub(crate) fn ensure_app(
    app: &Application,
    runtime: &Runtime,
    test_io: bool,
    start_hidden: bool,
) -> Result<Rc<RefCell<KeyboardApp>>, String> {
    if let Some(existing) = runtime.borrow().as_ref() {
        return Ok(Rc::clone(existing));
    }
    app.activate();
    let created =
        KeyboardApp::create(app, test_io, start_hidden).map_err(|err| format!("{err:#}"))?;
    *runtime.borrow_mut() = Some(Rc::clone(&created));
    Ok(created)
}

pub(crate) type EnsureFn<'a> =
    &'a mut dyn FnMut(&Runtime, &Application) -> Result<Rc<RefCell<KeyboardApp>>, String>;

/// Apply one keyboard action. `ensure` creates the window lazily on demand.
pub(crate) fn apply_action(
    app: &Application,
    runtime: &Runtime,
    action: &str,
    start_hidden: bool,
    ensure: EnsureFn<'_>,
) -> i32 {
    match action {
        "quit" => {
            let existing = runtime.borrow().as_ref().map(Rc::clone);
            if let Some(state) = existing {
                state.borrow_mut().cancel_injection();
            }
            platform::tray::shutdown();
            app.quit();
            0
        }
        "hide" => {
            let existing = runtime.borrow().as_ref().map(Rc::clone);
            if let Some(state) = existing {
                app::hide_window(&state);
            }
            0
        }
        "show" | "toggle" => {
            let was_running = runtime.borrow().is_some();
            match ensure(runtime, app) {
                Ok(state) => {
                    if action == "toggle" && was_running {
                        if app::is_shown(&state) {
                            app::hide_window(&state);
                        } else {
                            app::show_window(&state);
                        }
                    } else if action == "show" && (was_running || !start_hidden) {
                        app::show_window(&state);
                    }
                    0
                }
                Err(reason) => {
                    println!(
                        "VKBD unsupported status=unsupported reason=\"{}\"",
                        app::escape(&reason)
                    );
                    eprintln!("vkbd: غير مدعوم · unsupported — {reason}");
                    2
                }
            }
        }
        _ => 1,
    }
}
