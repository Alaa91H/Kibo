use super::*;

/// Widgets of the keyboard window shell (rows are rebuilt on layout changes).
pub(crate) struct Shell {
    pub window: ApplicationWindow,
    pub root: GtkBox,
    pub rows_scroll: gtk::ScrolledWindow,
    pub rows_box: GtkBox,
    pub mode_button: Button,
    /// Full-width large keyboard toggle beside the grid/X button.
    pub expand_button: Button,
    /// Arabic writing-style button shown on Arabic layouts.
    pub style_button: Button,
    pub emoji_button: Button,
    pub clip_button: Button,
    pub private_button: Button,
    pub quick_button: Button,
    pub quick_label: Label,
    pub quick_clear_button: Button,
    pub fn_button: Button,
    pub edit_button: Button,
    pub phone_button: Button,
    pub translate_button: Button,
    pub voice_button: Button,
    /// Floating clipboard edit card window shown above the keyboard.
    pub clip_edit_panel: crate::clip_edit_panel::ClipEditPanel,
    pub bubble_box: GtkBox,
    pub swipe_trail: crate::swipe_ui::SwipeTrail,
    /// Separate non-focusable translation bar window shown above the keyboard.
    pub translate_window: ApplicationWindow,
    pub translate_root: GtkBox,
    pub translate_target: Button,
    pub translate_source: Button,
    pub translate_swap: Button,
    pub translate_consent: Button,
    pub translate_input: TranslateInput,
    pub translate_focus: Button,
    pub translate_run: Button,
    pub translate_undo: Button,
    pub translate_close: Button,
    pub translate_provider: Button,
    pub translate_provider_popover: gtk::Popover,
    pub translate_provider_title: Label,
    pub translate_provider_rows: Vec<Button>,
    pub translate_provider_status: Label,
    pub translate_provider_check: Button,
    pub suggest_buttons: [Button; 3],
    pub lang_button: Button,
    pub settings_button: Button,
    pub hide_button: Button,
    pub status_label: Label,
    /// Top toolbar; dragging its empty area or the title moves the window.
    pub toolbar: GtkBox,
    /// Suggestion strip; hidden while there are no suggestions.
    pub suggest_bar: GtkBox,
    /// Separate non-focusable window that holds the suggestion strip above
    /// the keyboard so suggestions never change the keyboard height.
    pub suggest_window: ApplicationWindow,
    pub style_provider: CssProvider,
    /// Window overlay hosting the swipe trail and the corner resize handles.
    pub overlay: gtk::Overlay,
}

/// Set once the XDG desktop portal answered a color-scheme request.
pub(crate) static PORTAL_THEME: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Read the desktop color scheme from the XDG desktop portal
/// (`org.freedesktop.appearance color-scheme`: 1 prefer dark, 2 prefer light).
/// Returns `None` when no session bus, portal or preference is available.
pub(crate) fn portal_prefers_light() -> Option<bool> {
    use gtk::gio;
    use gtk::glib;
    let connection = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    let reply = connection
        .call_sync(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
            "Read",
            Some(&("org.freedesktop.appearance", "color-scheme").to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            300,
            gio::Cancellable::NONE,
        )
        .ok()?;
    let inner: glib::Variant = reply.child_value(0).get()?;
    PORTAL_THEME.store(true, std::sync::atomic::Ordering::Relaxed);
    match inner.get::<u32>() {
        Some(1) => Some(false),
        Some(2) => Some(true),
        _ => None,
    }
}

/// True when the desktop portal answered at least once (so a watcher can poll it).
/// Windows has no XDG portal; there the registry answers the system theme.
pub(crate) fn portal_theme_available() -> bool {
    cfg!(target_os = "windows") || PORTAL_THEME.load(std::sync::atomic::Ordering::Relaxed)
}

/// Windows system light/dark preference from the current-user registry
/// (`AppsUseLightTheme`: 1 light, 0 dark).
#[cfg(target_os = "windows")]
fn windows_prefers_light() -> Option<bool> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let value: Vec<u16> = "AppsUseLightTheme"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut data: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    // SAFETY: both strings are NUL-terminated UTF-16 buffers and `data` is a
    // writable u32 with its size passed in bytes.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    (result == 0).then_some(data != 0)
}

/// The GTK fallback preference captured once before Kibo sets its own
/// `gtk_application_prefer_dark_theme`: prefer-dark flag first, then a
/// `-dark` theme name, otherwise GTK's light default.
pub(crate) fn initial_gtk_prefers_light() -> bool {
    static ORIGINAL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ORIGINAL.get_or_init(|| {
        if !gtk::is_initialized() {
            return false;
        }
        let Some(settings) = gtk::Settings::default() else {
            return true;
        };
        if settings.is_gtk_application_prefer_dark_theme() {
            return false;
        }
        let theme = settings.property::<String>("gtk-theme-name");
        !theme.to_ascii_lowercase().contains("dark")
    })
}

/// The desktop dark/light preference for `keyboard.theme = system`: ask the
/// XDG desktop portal first (real GNOME/KDE light/dark setting), fall back to
/// the GTK preference captured before Kibo applies its own theme.
pub(crate) fn system_prefers_light() -> bool {
    #[cfg(target_os = "windows")]
    if let Some(light) = windows_prefers_light() {
        return light;
    }
    if gtk::is_initialized()
        && let Some(light) = portal_prefers_light()
    {
        return light;
    }
    initial_gtk_prefers_light()
}

/// True when `keyboard.theme` resolves to the light palette (also used for the
/// app-wide GTK dark/light preference).
pub(crate) fn theme_is_light(config: &KeyboardConfig) -> bool {
    match config.theme.as_str() {
        "light" => true,
        "system" => system_prefers_light(),
        _ => false,
    }
}
