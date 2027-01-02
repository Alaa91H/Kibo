//! Text-field auto-show for Windows: focus/click tracking, low-level hooks
//! and the UI Automation fallback.

use super::*;

#[cfg(target_os = "windows")]
mod win_text_focus;

/// Track text-field focus while the keyboard is hidden so a fresh click (or
/// a focus move from a non-text control) opens it, but hiding the keyboard
/// with X while the same field still has focus does not pop it right back.
#[cfg(any(target_os = "windows", test))]
#[derive(Default)]
pub(crate) struct AutoShowTracker {
    hidden: bool,
    text_focused: bool,
}

#[cfg(any(target_os = "windows", test))]
impl AutoShowTracker {
    pub(crate) fn observe(&mut self, shown: bool, text_focused: bool, clicked: bool) -> bool {
        if shown {
            self.hidden = false;
            self.text_focused = false;
            return false;
        }
        let was_hidden = self.hidden;
        self.hidden = true;
        let open = text_focused && (clicked || (was_hidden && !self.text_focused));
        self.text_focused = text_focused;
        open
    }
}

/// Forget a pending physical click, e.g. the click on the close button that
/// hides the keyboard.
pub(crate) fn clear_auto_show_click() {
    #[cfg(target_os = "windows")]
    physical_keys::clear_click();
}

/// Show the keyboard when input focus changes according to
/// `keyboard.show_on_input`: `always` keeps the keyboard visible as before,
/// `text` opens it when a text field is clicked or newly focused (Windows),
/// and `touch` only on touch-enabled screens.
pub(crate) fn spawn_auto_show(state: &Rc<RefCell<KeyboardApp>>) {
    #[cfg(target_os = "windows")]
    {
        physical_keys::spawn();
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetSystemMetrics};
        let hide_state = Rc::clone(state);
        let mut auto_show = AutoShowTracker::default();
        // Hold a physical click for one poll tick so the target application
        // has processed it and moved keyboard focus to the clicked control.
        let mut pending_click: Option<(i32, i32)> = None;
        // UI Automation can be cross-process, so probe the focused control on
        // foreground changes, clicks, and about five times a second instead of
        // every 50 ms tick.
        let mut poll_tick: u32 = 0;
        let mut cached_focus = false;
        let mut last_fg: usize = 0;
        glib::timeout_add_local(Duration::from_millis(50), move || {
            let shown_now = crate::app::is_shown(&hide_state);
            let new_click = physical_keys::take_click();
            let check_click = pending_click.take();
            if shown_now {
                auto_show.observe(true, false, false);
                pending_click = None;
                poll_tick = 0;
                cached_focus = false;
                last_fg = 0;
            } else {
                set_keyboard_scroll_capture(false);
                let mode = hide_state.borrow().config.keyboard.show_on_input.clone();
                let show = match mode.as_str() {
                    domain::config::SHOW_ON_INPUT_TEXT => {
                        let fg = unsafe { GetForegroundWindow() };
                        if fg.is_null() {
                            cached_focus = false;
                            last_fg = 0;
                            auto_show.observe(false, false, false)
                        } else {
                            poll_tick = poll_tick.wrapping_add(1);
                            let fg_changed = fg as usize != last_fg;
                            if poll_tick == 1
                                || poll_tick % 4 == 0
                                || fg_changed
                                || check_click.is_some()
                            {
                                cached_focus = win_text_focus::text_input_focused(fg);
                                last_fg = fg as usize;
                            }
                            let clicked = check_click
                                .is_some_and(|(x, y)| win_text_focus::text_input_clicked(fg, x, y));
                            auto_show.observe(false, cached_focus, clicked)
                        }
                    }
                    domain::config::SHOW_ON_INPUT_TOUCH => {
                        poll_tick = 0;
                        cached_focus = false;
                        last_fg = 0;
                        unsafe {
                            const SM_DIGITIZER: i32 = 94;
                            const NID_INTEGRATED_TOUCH: i32 = 0x01;
                            (GetSystemMetrics(SM_DIGITIZER) & NID_INTEGRATED_TOUCH) != 0
                        }
                    }
                    _ => {
                        poll_tick = 0;
                        cached_focus = false;
                        last_fg = 0;
                        auto_show.observe(false, false, false);
                        false
                    }
                };
                pending_click = new_click;
                if show {
                    hide_state.borrow().emit("VKBD show_on_input focus=true");
                    crate::window::show_window(&hide_state);
                    auto_show.observe(true, false, false);
                    pending_click = None;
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

/// Low-level Windows keyboard and mouse hooks. They ignore injected events
/// (`LLKHF_INJECTED`/`LLMHF_INJECTED`), so Kibo's own typing never closes the
/// keyboard and never counts as a click, and they never consume an event:
/// every event goes to the next hook unchanged.
#[cfg(target_os = "windows")]
mod physical_keys {
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetCursorPos, GetMessageW, MSG, SetWindowsHookExW, WH_KEYBOARD_LL,
        WH_MOUSE_LL,
    };

    static PRESSED: AtomicBool = AtomicBool::new(false);
    static CAPTURE_SCROLL: AtomicBool = AtomicBool::new(false);
    static SCROLL_DELTA: AtomicI32 = AtomicI32::new(0);
    static CLICKED: AtomicBool = AtomicBool::new(false);
    static CLICK_X: AtomicI32 = AtomicI32::new(0);
    static CLICK_Y: AtomicI32 = AtomicI32::new(0);
    /// Previous left-button state for the polled click fallback.
    static POLL_DOWN: AtomicBool = AtomicBool::new(false);

    #[repr(C)]
    struct KbHook {
        vk_code: u32,
        scan_code: u32,
        flags: u32,
        time: u32,
        extra: usize,
    }

    #[repr(C)]
    struct MsHook {
        x: i32,
        y: i32,
        mouse_data: u32,
        flags: u32,
        time: u32,
        extra: usize,
    }

    unsafe extern "system" fn mouse_hook(code: i32, wparam: usize, lparam: isize) -> isize {
        if code >= 0 && lparam != 0 {
            const WM_LBUTTONDOWN: usize = 0x0201;
            const LLMHF_INJECTED: u32 = 0x01;
            let info = unsafe { &*(lparam as *const MsHook) };
            if wparam == WM_LBUTTONDOWN && (info.flags & LLMHF_INJECTED) == 0 {
                CLICK_X.store(info.x, Ordering::SeqCst);
                CLICK_Y.store(info.y, Ordering::SeqCst);
                CLICKED.store(true, Ordering::SeqCst);
            }
        }
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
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
            // Best effort: text-field auto-show still works through focus
            // changes when the mouse hook is unavailable.
            let _mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), std::ptr::null_mut(), 0);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
        });
    }

    pub(super) fn take() -> bool {
        PRESSED.swap(false, Ordering::SeqCst)
    }

    /// Record a polled left-button press when the low-level mouse hook is
    /// unavailable. The high bit gives the current button state, so a rising
    /// edge is caught even when another consumer cleared the low bit.
    fn poll_left_click() {
        let state = unsafe { GetAsyncKeyState(VK_LBUTTON as i32) } as u16;
        let down = state & 0x8000 != 0;
        let pressed = state & 0x0001 != 0;
        let was_down = POLL_DOWN.swap(down, Ordering::SeqCst);
        if (pressed || (down && !was_down)) && !CLICKED.load(Ordering::SeqCst) {
            let mut point = POINT { x: 0, y: 0 };
            if unsafe { GetCursorPos(&mut point) } != 0 {
                CLICK_X.store(point.x, Ordering::SeqCst);
                CLICK_Y.store(point.y, Ordering::SeqCst);
                CLICKED.store(true, Ordering::SeqCst);
            }
        }
    }

    pub(super) fn take_click() -> Option<(i32, i32)> {
        poll_left_click();
        if CLICKED.swap(false, Ordering::SeqCst) {
            Some((
                CLICK_X.load(Ordering::SeqCst),
                CLICK_Y.load(Ordering::SeqCst),
            ))
        } else {
            None
        }
    }

    /// Forget a pending click and swallow the click that is currently in
    /// progress, e.g. the click on the close button that hides the keyboard.
    pub(super) fn clear_click() {
        CLICKED.store(false, Ordering::SeqCst);
        let state = unsafe { GetAsyncKeyState(VK_LBUTTON as i32) } as u16;
        POLL_DOWN.store(state & 0x8000 != 0, Ordering::SeqCst);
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

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn records_only_physical_left_clicks() {
            let click = MsHook {
                x: 120,
                y: 340,
                mouse_data: 0,
                flags: 0,
                time: 0,
                extra: 0,
            };
            clear_click();
            let _ = unsafe { mouse_hook(0, 0x0201, &click as *const MsHook as isize) };
            assert_eq!(take_click(), Some((120, 340)));
            let injected = MsHook {
                x: 5,
                y: 6,
                mouse_data: 0,
                flags: 0x01,
                time: 0,
                extra: 0,
            };
            let _ = unsafe { mouse_hook(0, 0x0201, &injected as *const MsHook as isize) };
            assert_eq!(take_click(), None);
            let right = MsHook {
                x: 7,
                y: 8,
                mouse_data: 0,
                flags: 0,
                time: 0,
                extra: 0,
            };
            let _ = unsafe { mouse_hook(0, 0x0204, &right as *const MsHook as isize) };
            assert_eq!(take_click(), None);
        }
    }
}

/// Enable or disable physical-key scrolling for the clipboard page.
pub(crate) fn set_keyboard_scroll_capture(active: bool) {
    #[cfg(target_os = "windows")]
    physical_keys::set_capture(active);
    #[cfg(not(target_os = "windows"))]
    let _ = active;
}
