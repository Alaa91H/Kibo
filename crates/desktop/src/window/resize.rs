use super::*;

/// Content size of the keyboard for the current expanded state. Expanded uses
/// the full monitor width (small margins) and at most 40% of the screen height.
pub(crate) fn target_content_size(st: &KeyboardApp) -> (u32, u32) {
    if st.expanded {
        let monitor = monitor_rect();
        let w = (monitor.width - 16).max(320) as u32;
        // Content height: the outer window plus the root's own margins add
        // up to 16 px, so reserve that to keep the whole window within 40%
        // of the screen height.
        let margin = crate::window_metrics::WINDOW_MARGIN * 4;
        let max_h = (((f64::from(monitor.height) * 0.40).floor() as i32) - margin).max(160);
        let h = max_h.min(monitor.height.max(160)) as u32;
        (w, h)
    } else {
        (
            st.config.keyboard.window_width.max(1),
            st.config.keyboard.window_height.max(1),
        )
    }
}

/// Key height used by rows for the current expanded state: expanded rows fill
/// the fixed keyboard height (rows + toolbar + spacing), never smaller than
/// the configured key height and capped so buttons stay usable.
pub(crate) fn effective_key_height(st: &KeyboardApp, rows: i32) -> i32 {
    if !st.expanded {
        return st.config.keyboard.key_height as i32;
    }
    let (_, h) = target_content_size(st);
    let spacing = st.config.keyboard.key_spacing as i32;
    let rows = rows.clamp(1, 8);
    // Toolbar plus root margins/gaps; keeps the natural row stack inside `h`
    // so the expanded window cannot grow past 40% of the screen.
    let toolbar = 60;
    let avail = h as i32 - toolbar - (rows - 1) * spacing;
    // Expanded mode ignores the configured minimum key height: the rows must
    // shrink to fit the fixed 40% height instead of pushing the window taller.
    (avail / rows).clamp(16, 120)
}

/// Apply a content size to the widgets and the native window, keeping the
/// bottom-center anchor on screen. Used by the expand toggle and the corner
/// drag handles.
pub(crate) fn apply_content_size(state: &Rc<RefCell<KeyboardApp>>, width: u32, height: u32) {
    let width_i = width.max(1) as i32;
    let height_i = height.max(1) as i32;
    let (outer_w, outer_h) = crate::window_metrics::window_outer_size(width.max(1), height.max(1));
    let (bottom, center, monitor) = {
        let st = state.borrow();
        st.root.set_size_request(width_i, height_i);
        st.translate_root.set_size_request(width_i, -1);
        let placed = st.x11_placed;
        let (x, y) = st.x11_pos;
        let old_w = st.window.width().max(1);
        let old_h = st.window.height().max(1);
        let monitor = work_rect(st.config.keyboard.above_taskbar);
        // Fixed keyboard modes (free and center) always grow from the
        // centered bottom anchor directly above the taskbar, so expanding
        // lands full width above it even after a page changed the height.
        // Custom pins keep the bottom-center of their saved position.
        let anchor = if placed
            && old_w > 1
            && old_h > 1
            && st.config.keyboard.position_mode == domain::config::POSITION_CUSTOM
        {
            (y + old_h, x + old_w / 2)
        } else {
            (
                monitor.y + monitor.height - effective_bottom_margin(&st.config.keyboard).max(0),
                monitor.x + monitor.width / 2,
            )
        };
        (anchor.0, anchor.1, monitor)
    };
    let x = (center - outer_w / 2).clamp(
        monitor.x,
        (monitor.x + monitor.width - outer_w).max(monitor.x),
    );
    let y = (bottom - outer_h).clamp(
        monitor.y,
        (monitor.y + monitor.height - outer_h).max(monitor.y),
    );
    #[cfg(target_os = "linux")]
    {
        let mut st = state.borrow_mut();
        match st.backend {
            BackendKind::X11Xtest => {
                if let Some(xid) = st.xid {
                    let _ = x11::place_x11(xid, x, y);
                }
                st.x11_pos = (x, y);
                st.x11_placed = true;
            }
            BackendKind::WaylandVkbd => {
                let side = (x - monitor.x).max(0);
                let bottom_m = (monitor.y + monitor.height - (y + outer_h)).max(0);
                st.wayland_side = side;
                st.wayland_bottom = bottom_m;
                st.window.set_margin(Edge::Left, side);
                st.window.set_margin(Edge::Bottom, bottom_m);
            }
        }
        crate::translator::sync_bar(&mut st);
        crate::suggest_window::sync_position(&mut st);
        crate::clip_edit_panel::sync_panel(&st);
    }
    #[cfg(not(target_os = "linux"))]
    {
        let mut st = state.borrow_mut();
        let above = st.config.keyboard.always_on_top;
        // The keyboard window is non-resizable so the window manager never
        // adds resize borders. On Windows a non-resizable window refuses
        // programmatic shrinking through SetWindowPos (its min track size is
        // locked to the current size), so unlock around the resize and lock
        // again at the new size.
        let was_resizable = st.window.is_resizable();
        if !was_resizable {
            st.window.set_resizable(true);
        }
        crate::desktop::place_window(&st.window, x, y, outer_w, outer_h, above);
        if !was_resizable {
            st.window.set_resizable(false);
        }
        st.x11_pos = (x, y);
        st.x11_placed = true;
        crate::translator::sync_bar(&mut st);
        crate::suggest_window::sync_position(&mut st);
        crate::clip_edit_panel::sync_panel(&st);
    }
}

pub(crate) fn refresh_expand_button(st: &KeyboardApp) {
    let (icon, tip) = if st.expanded {
        (
            crate::toolbar_icons::ToolbarIcon::Collapse,
            st.strings.window_collapse,
        )
    } else {
        (
            crate::toolbar_icons::ToolbarIcon::Expand,
            st.strings.window_expand,
        )
    };
    st.expand_button
        .set_child(Some(&crate::toolbar_icons::icon_sized(icon, 24)));
    st.expand_button.set_tooltip_text(Some(tip));
    st.expand_button
        .update_property(&[gtk4::accessible::Property::Label(tip)]);
    if st.expanded {
        st.expand_button.add_css_class("vk-chip-active");
    } else {
        st.expand_button.remove_css_class("vk-chip-active");
    }
}

/// Toggle the full-width large keyboard: full monitor width and at most 40%
/// of the screen height, anchored above the configured bottom margin.
pub(crate) fn toggle_expanded(state: &Rc<RefCell<KeyboardApp>>) {
    let expanded = {
        let mut st = state.borrow_mut();
        st.expanded = !st.expanded;
        st.expanded
    };
    let target = {
        let st = state.borrow();
        let (w, h) = target_content_size(&st);
        (w, h)
    };
    {
        let st = state.borrow();
        refresh_expand_button(&st);
    }
    if expanded {
        // Grow first, then rebuild rows at the expanded key height.
        apply_content_size(state, target.0, target.1);
        crate::rows::rebuild_rows(state);
    } else {
        // Rebuild the compact rows first so the window's natural minimum drops
        // back to the configured size, then resize and re-anchor after GTK has
        // processed the new minimum (an immediate SetWindowPos is overridden
        // by the old expanded minimum and leaves the window oversized).
        crate::rows::rebuild_rows(state);
        let deferred = Rc::clone(state);
        glib::timeout_add_local_once(std::time::Duration::from_millis(90), move || {
            let (w, h) = {
                let st = deferred.borrow();
                target_content_size(&st)
            };
            apply_content_size(&deferred, w, h);
            #[cfg(not(target_os = "linux"))]
            {
                let (outer_w, outer_h) =
                    crate::window_metrics::window_outer_size(w.max(1), h.max(1));
                let st = deferred.borrow();
                // GTK on Windows keeps the old larger minimum after the rows
                // shrink; remap the window so it re-negotiates the configured size.
                if st.window.width() > outer_w + 8 || st.window.height() > outer_h + 8 {
                    let above = st.config.keyboard.always_on_top;
                    st.window.set_default_size(outer_w, outer_h);
                    st.window.set_visible(false);
                    crate::desktop::show_no_focus(&st.window, above);
                }
            }
        });
    }
    // After the expanded / collapsed layout settles, re-place the translation
    // input bar and the clipboard edit card directly above the keyboard so
    // typed text stays fully visible in the expanded window.
    let deferred = Rc::clone(state);
    glib::timeout_add_local_once(std::time::Duration::from_millis(120), move || {
        let mut st = deferred.borrow_mut();
        crate::translator::sync_bar(&mut st);
        crate::clip_edit_panel::sync_panel(&st);
    });
    let st = state.borrow();
    println!(
        "VKBD keyboard expanded={} width={} height={}",
        u8::from(st.expanded),
        st.window.width(),
        st.window.height()
    );
}

/// Transparent drag handles on the two top corners: dragging outward grows the
/// keyboard around the bottom-center anchor (width and height together), capped
/// at the full monitor width and 40% of its height. Releasing saves the new
/// configured size.
pub(crate) fn wire_resize(state: &Rc<RefCell<KeyboardApp>>) {
    let overlay = state.borrow().overlay.clone();
    for left in [true, false] {
        let handle = gtk::DrawingArea::new();
        // A thin strip at the very top corner keeps the toolbar buttons below
        // it clickable while the corner stays easy to grab.
        handle.set_content_width(30);
        handle.set_content_height(12);
        handle.set_halign(if left {
            gtk::Align::Start
        } else {
            gtk::Align::End
        });
        handle.set_valign(gtk::Align::Start);
        handle.set_cursor_from_name(Some(if left { "nwse-resize" } else { "nesw-resize" }));
        handle.add_css_class("vk-resize-handle");
        overlay.add_overlay(&handle);
        let gesture = gtk::GestureDrag::new();
        gesture.set_button(1);
        let st = Rc::clone(state);
        let start = Rc::new(std::cell::Cell::new((0i32, 0i32)));
        let live = Rc::new(std::cell::Cell::new((0u32, 0u32)));
        let begin_st = Rc::clone(&st);
        let start_c = Rc::clone(&start);
        let live_begin = Rc::clone(&live);
        gesture.connect_drag_begin(move |_, _, _| {
            // A drag from expanded mode starts from the compact configured
            // size instead of saving the full-screen expanded dimensions.
            let (w, h) = {
                let mut st = begin_st.borrow_mut();
                if st.expanded {
                    st.expanded = false;
                    refresh_expand_button(&st);
                }
                let (w, h) = target_content_size(&st);
                (w as i32, h as i32)
            };
            start_c.set((w, h));
            live_begin.set((w.max(1) as u32, h.max(1) as u32));
        });
        let update_st = Rc::clone(&st);
        let start_c = Rc::clone(&start);
        let live_update = Rc::clone(&live);
        gesture.connect_drag_update(move |_, dx, dy| {
            let (start_w, start_h) = start_c.get();
            let monitor = monitor_rect();
            let max_w = (monitor.width - 8).max(320);
            let margin = crate::window_metrics::WINDOW_MARGIN * 2;
            // Same lower bound as the `window_height` setting, so a dragged
            // size always persists; on short screens allow the 40% cap itself
            // to become the minimum.
            let max_h = (((f64::from(monitor.height) * 0.40).floor() as i32) - margin)
                .max(domain::config::WINDOW_HEIGHT_MIN as i32);
            let min_h = domain::config::WINDOW_HEIGHT_MIN.min(max_h as u32) as i32;
            let raw_w = if left {
                start_w as f64 - 2.0 * dx
            } else {
                start_w as f64 + 2.0 * dx
            };
            let raw_h = start_h as f64 - dy;
            let new_w = (raw_w.round() as i32).clamp(320, max_w) as u32;
            let new_h = (raw_h.round() as i32).clamp(min_h, max_h) as u32;
            live_update.set((new_w, new_h));
            update_st.borrow_mut().expanded = false;
            apply_content_size(&update_st, new_w, new_h);
        });
        let end_st = Rc::clone(&st);
        let live_end = Rc::clone(&live);
        gesture.connect_drag_end(move |_, _, _| {
            let (w, h) = live_end.get();
            if w == 0 || h == 0 {
                return;
            }
            let _ = crate::settings::apply_setting(&end_st, "window_width", &w.to_string());
            let _ = crate::settings::apply_setting(&end_st, "window_height", &h.to_string());
            refresh_expand_button(&end_st.borrow());
            crate::rows::rebuild_rows(&end_st);
        });
        handle.add_controller(gesture);
    }
}

/// Show the keyboard when input focus changes according to
/// `keyboard.show_on_input`: `always` keeps the keyboard visible as before,
/// `text` shows it when a text field is focused (Windows), and `touch` only on
/// touch-enabled screens.
pub(crate) fn spawn_auto_show(state: &Rc<RefCell<KeyboardApp>>) {
    #[cfg(target_os = "windows")]
    {
        physical_keys::spawn();
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetSystemMetrics};
        let hide_state = Rc::clone(state);
        let mut focus_tick: u32 = 0;
        glib::timeout_add_local(Duration::from_millis(50), move || {
            if !crate::app::is_shown(&hide_state) {
                set_keyboard_scroll_capture(false);
                // Poll the foreground text focus about three times a second.
                // A WinEvent hook is not reliable while our window is hidden
                // and the GTK loop is not dispatching thread messages.
                focus_tick = focus_tick.wrapping_add(1);
                if focus_tick % 6 == 0 {
                    let mode = hide_state.borrow().config.keyboard.show_on_input.clone();
                    let show = match mode.as_str() {
                        domain::config::SHOW_ON_INPUT_TEXT => {
                            let fg = unsafe { GetForegroundWindow() };
                            !fg.is_null() && win_text_focus::text_input_focused(fg)
                        }
                        domain::config::SHOW_ON_INPUT_TOUCH => unsafe {
                            const SM_DIGITIZER: i32 = 94;
                            const NID_INTEGRATED_TOUCH: i32 = 0x01;
                            (GetSystemMetrics(SM_DIGITIZER) & NID_INTEGRATED_TOUCH) != 0
                        },
                        _ => false,
                    };
                    if show {
                        hide_state.borrow().emit("VKBD show_on_input focus=true");
                        crate::window::show_window(&hide_state);
                    }
                }
            }
            if physical_keys::take() {
                let enabled = hide_state.borrow().config.keyboard.hide_on_physical_key;
                if enabled && crate::app::is_shown(&hide_state) {
                    hide_state.borrow().emit("VKBD physical_key hide=true");
                    crate::window::hide_window(&hide_state);
                }
            }
            let scroll = physical_keys::take_scroll();
            if scroll != 0 && crate::app::is_shown(&hide_state) {
                crate::rows::scroll_clipboard(f64::from(scroll));
            }
            glib::ControlFlow::Continue
        });
    }
    #[cfg(not(target_os = "windows"))]
    let _ = state;
}

/// Low-level Windows keyboard hook for `hide_on_physical_key`. It ignores
/// injected key events (`LLKHF_INJECTED`), so Kibo's own typing never closes
/// the keyboard, and it never consumes a key: every event goes to the next
/// hook unchanged.
#[cfg(target_os = "windows")]
mod physical_keys {
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetMessageW, MSG, SetWindowsHookExW, WH_KEYBOARD_LL,
    };

    static PRESSED: AtomicBool = AtomicBool::new(false);
    static CAPTURE_SCROLL: AtomicBool = AtomicBool::new(false);
    static SCROLL_DELTA: AtomicI32 = AtomicI32::new(0);

    #[repr(C)]
    struct KbHook {
        vk_code: u32,
        scan_code: u32,
        flags: u32,
        time: u32,
        extra: usize,
    }

    unsafe extern "system" fn hook(code: i32, wparam: usize, lparam: isize) -> isize {
        if code >= 0 && lparam != 0 {
            const WM_KEYDOWN: usize = 0x0100;
            const WM_SYSKEYDOWN: usize = 0x0104;
            const WM_KEYUP: usize = 0x0101;
            const WM_SYSKEYUP: usize = 0x0105;
            const LLKHF_INJECTED: u32 = 0x10;
            let info = unsafe { &*(lparam as *const KbHook) };
            let key_down = wparam == WM_KEYDOWN || wparam == WM_SYSKEYDOWN;
            let key_up = wparam == WM_KEYUP || wparam == WM_SYSKEYUP;
            // While the clipboard page is open, arrows and Page Up/Down scroll
            // the list and are consumed so they do not move the app cursor.
            if CAPTURE_SCROLL.load(Ordering::Relaxed) {
                let delta = match info.vk_code {
                    0x26 => 64,
                    0x28 => -64,
                    0x21 => 360,
                    0x22 => -360,
                    _ => 0,
                };
                if delta != 0 && (key_down || key_up) {
                    if key_down {
                        SCROLL_DELTA.fetch_add(delta, Ordering::SeqCst);
                    }
                    return 1;
                }
            }
            if key_down && (info.flags & LLKHF_INJECTED) == 0 {
                PRESSED.store(true, Ordering::SeqCst);
            }
        }
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }

    pub(super) fn spawn() {
        std::thread::spawn(|| unsafe {
            let installed = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), std::ptr::null_mut(), 0);
            if installed.is_null() {
                return;
            }
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
        });
    }

    pub(super) fn take() -> bool {
        PRESSED.swap(false, Ordering::SeqCst)
    }

    pub(super) fn set_capture(active: bool) {
        CAPTURE_SCROLL.store(active, Ordering::SeqCst);
        if !active {
            SCROLL_DELTA.store(0, Ordering::SeqCst);
        }
    }

    pub(super) fn take_scroll() -> i32 {
        SCROLL_DELTA.swap(0, Ordering::SeqCst)
    }
}

/// Enable or disable physical-key scrolling for the clipboard page.
pub(crate) fn set_keyboard_scroll_capture(active: bool) {
    #[cfg(target_os = "windows")]
    physical_keys::set_capture(active);
    #[cfg(not(target_os = "windows"))]
    let _ = active;
}

/// Text-input classification for the Windows auto-show hook. It inspects the
/// actual focused control through `GetGUIThreadInfo` (not only the top-level
/// window), rejects password and read-only edit controls, and recognizes
/// modern text hosts (browsers, UWP, Notepad, Office, Windows Terminal).
#[cfg(target_os = "windows")]
mod win_text_focus {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GA_ROOT, GUITHREADINFO, GWL_STYLE, GetAncestor, GetClassNameW, GetGUIThreadInfo,
        GetWindowLongPtrW, GetWindowThreadProcessId,
    };

    fn class_of(hwnd: HWND) -> String {
        let mut buf = [0u16; 256];
        let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if len > 0 {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            String::new()
        }
    }

    pub(super) fn text_input_focused(hwnd: HWND) -> bool {
        let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
        let top = if root.is_null() { hwnd } else { root };
        let mut info: GUITHREADINFO = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        let mut focus = top;
        let thread = unsafe { GetWindowThreadProcessId(top, std::ptr::null_mut()) };
        let ok = thread != 0 && unsafe { GetGUIThreadInfo(thread, &mut info) } != 0;
        if !ok {
            // Without focus details only the top-level class is known; do not
            // risk popping the keyboard over browser chrome or toolbars.
            return false;
        }
        if !info.hwndFocus.is_null() {
            focus = info.hwndFocus;
        }
        let class = class_of(focus);
        let lower_class = class.to_ascii_lowercase();
        // Common non-text controls inside text-host applications must never
        // pop the keyboard (buttons, combo boxes, toolbars, lists, trees).
        if matches!(
            class.as_str(),
            "Button"
                | "ComboBox"
                | "ComboBoxEx32"
                | "ToolbarWindow32"
                | "SysHeader32"
                | "SysListView32"
                | "SysTreeView32"
                | "ScrollBar"
                | "msctls_progress32"
        ) || lower_class.contains("windowsforms10.button")
            || lower_class.contains("windowsforms10.static")
        {
            return false;
        }
        let is_edit = lower_class.contains("edit")
            || matches!(class.as_str(), "Scintilla" | "RichTextBox" | "TextBox");
        if is_edit {
            const ES_PASSWORD: isize = 0x0020;
            const ES_READONLY: isize = 0x0800;
            let style = unsafe { GetWindowLongPtrW(focus, GWL_STYLE) };
            if (style & (ES_PASSWORD | ES_READONLY)) != 0 {
                return false;
            }
            return true;
        }
        let top_class = class_of(top);
        // Chromium/Electron windows host both page text fields and browser
        // chrome; only accept them when the focused child is a web/editing
        // surface, not the top-level chrome window itself.
        if top_class == "Chrome_WidgetWin_1" || top_class == "OpusApp" {
            return focus != top
                && (lower_class.contains("renderwidgethost")
                    || lower_class.contains("chrome_widgetwin")
                    || matches!(class.as_str(), "Scintilla"));
        }
        matches!(
            top_class.as_str(),
            "MozillaWindowClass"
                | "Windows.UI.Core.CoreWindow"
                | "ApplicationFrameWindow"
                | "Notepad"
                | "WordPadClass"
                | "CASCADIA_HOSTING_WINDOW_CLASS"
                | "Scintilla"
        )
    }
}
