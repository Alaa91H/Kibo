//! Native Windows notification-area icon through `Shell_NotifyIconW`.
//!
//! Left click toggles the keyboard, right click opens a localized menu with
//! show/hide and quit items. The icon is restored when Explorer restarts.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW, IDI_APPLICATION,
    IMAGE_ICON, LR_DEFAULTSIZE, LR_LOADFROMFILE, LoadIconW, LoadImageW, MF_SEPARATOR, MF_STRING,
    MSG, PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW,
    SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, TrackPopupMenu,
    TranslateMessage, WM_APP, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONDBLCLK,
    WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSEXW, WS_OVERLAPPED,
};

/// Commands sent from the tray to the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    Toggle,
    Quit,
}

/// Localized tray texts supplied by the app for the active interface language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayLabels {
    pub description: &'static str,
    pub toggle: &'static str,
    pub quit: &'static str,
}

const WINDOW_CLASS: &str = "Keyboard.TrayWindow";
const WINDOW_TITLE: &str = "Kibo tray";
const CALLBACK_MESSAGE: u32 = WM_APP + 1;
const UPDATE_LABELS_MESSAGE: u32 = WM_APP + 2;
const MENU_TOGGLE: usize = 1;
const MENU_QUIT: usize = 2;
const ICON_ID: u32 = 1;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static ICON: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static LABELS: Mutex<TrayLabels> = Mutex::new(TrayLabels {
    description: "Kibo virtual keyboard",
    toggle: "Show / hide keyboard",
    quit: "Quit Kibo",
});
static SENDER: Mutex<Option<mpsc::Sender<TrayCommand>>> = Mutex::new(None);
static LAST_TOGGLE: Mutex<Option<Instant>> = Mutex::new(None);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn current_labels() -> TrayLabels {
    match LABELS.lock() {
        Ok(guard) => *guard,
        Err(err) => *err.into_inner(),
    }
}

fn fill_tip(tip: &mut [u16; 128], text: &str) {
    tip.fill(0);
    for (slot, unit) in tip.iter_mut().take(127).zip(text.encode_utf16()) {
        *slot = unit;
    }
}

fn notify_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let labels = current_labels();
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = ICON_ID;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = CALLBACK_MESSAGE;
    data.hIcon = ICON.load(Ordering::Relaxed) as *mut c_void;
    let description = if labels.description.is_empty() {
        "Kibo"
    } else {
        labels.description
    };
    fill_tip(&mut data.szTip, description);
    data
}

fn add_icon(hwnd: HWND) -> bool {
    let data = notify_data(hwnd);
    unsafe { Shell_NotifyIconW(NIM_ADD, &data) != 0 }
}

fn remove_icon(hwnd: HWND) {
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = ICON_ID;
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &data);
    }
}

fn modify_icon(hwnd: HWND) {
    let data = notify_data(hwnd);
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

fn send_command(command: TrayCommand) {
    if let Ok(guard) = SENDER.lock()
        && let Some(tx) = guard.as_ref()
    {
        let _ = tx.send(command);
    }
}

fn toggle_from_tray() {
    let now = Instant::now();
    let should_send = match LAST_TOGGLE.lock() {
        Ok(mut guard) => match *guard {
            Some(previous) if now.duration_since(previous) < Duration::from_millis(450) => false,
            _ => {
                *guard = Some(now);
                true
            }
        },
        Err(err) => {
            *err.into_inner() = Some(now);
            true
        }
    };
    if should_send {
        send_command(TrayCommand::Toggle);
    }
}

fn show_menu(hwnd: HWND) {
    let labels = current_labels();
    let toggle = wide(labels.toggle);
    let quit = wide(labels.quit);
    let menu = unsafe { CreatePopupMenu() };
    if menu.is_null() {
        return;
    }
    unsafe {
        AppendMenuW(menu, MF_STRING, MENU_TOGGLE, toggle.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, MENU_QUIT, quit.as_ptr());
        let mut point = POINT { x: 0, y: 0 };
        GetCursorPos(&mut point);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, 0, 0, 0);
        DestroyMenu(menu);
    }
}

fn load_tray_icon() -> (*mut c_void, bool) {
    if let Ok(exe) = std::env::current_exe()
        && let Some(root) = exe.parent()
    {
        let icon_path = root.join("share").join("icons").join("kibo.ico");
        if icon_path.is_file() {
            let path = wide(&icon_path.to_string_lossy());
            let handle = unsafe {
                LoadImageW(
                    null_mut(),
                    path.as_ptr(),
                    IMAGE_ICON,
                    0,
                    0,
                    LR_LOADFROMFILE | LR_DEFAULTSIZE,
                )
            };
            if !handle.is_null() {
                return (handle, true);
            }
        }
    }
    let fallback = unsafe { LoadIconW(null_mut(), IDI_APPLICATION) };
    (fallback, false)
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let taskbar_created = TASKBAR_CREATED.load(Ordering::Relaxed);
    if taskbar_created != 0 && msg == taskbar_created {
        add_icon(hwnd);
        modify_icon(hwnd);
        return 0;
    }
    match msg {
        CALLBACK_MESSAGE => match (lparam as usize & 0xFFFF) as u32 {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                toggle_from_tray();
                0
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                show_menu(hwnd);
                0
            }
            _ => 0,
        },
        WM_COMMAND => {
            match wparam & 0xFFFF {
                MENU_TOGGLE => send_command(TrayCommand::Toggle),
                MENU_QUIT => send_command(TrayCommand::Quit),
                _ => {}
            }
            0
        }
        UPDATE_LABELS_MESSAGE => {
            modify_icon(hwnd);
            0
        }
        WM_CLOSE => {
            remove_icon(hwnd);
            unsafe {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            WINDOW.store(0, Ordering::Relaxed);
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Register the notification-area icon on a dedicated message-loop thread.
/// Returns `false` when the icon could not be created.
pub fn spawn(tx: mpsc::Sender<TrayCommand>, _code: String, labels: TrayLabels) -> bool {
    if WINDOW.load(Ordering::Relaxed) != 0 {
        return true;
    }
    match LABELS.lock() {
        Ok(mut guard) => *guard = labels,
        Err(err) => *err.into_inner() = labels,
    }
    match SENDER.lock() {
        Ok(mut guard) => *guard = Some(tx),
        Err(err) => *err.into_inner() = Some(tx),
    }
    let (result_tx, result_rx) = mpsc::channel::<bool>();
    let started = thread::Builder::new()
        .name("vk-tray".into())
        .spawn(move || run_tray(result_tx))
        .is_ok();
    if !started {
        return false;
    }
    result_rx
        .recv_timeout(Duration::from_secs(3))
        .unwrap_or(false)
}

fn run_tray(result_tx: mpsc::Sender<bool>) {
    let class_name = wide(WINDOW_CLASS);
    let title = wide(WINDOW_TITLE);
    let instance = unsafe { GetModuleHandleW(null()) };
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(window_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: null_mut(),
        hCursor: null_mut(),
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: null_mut(),
    };
    let atom = unsafe { RegisterClassExW(&class) };
    if atom == 0 {
        let existing = unsafe { FindWindowW(class_name.as_ptr(), title.as_ptr()) };
        if existing.is_null() {
            let _ = result_tx.send(false);
            return;
        }
    }
    let taskbar = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
    TASKBAR_CREATED.store(taskbar, Ordering::Relaxed);

    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if hwnd.is_null() {
        let _ = result_tx.send(false);
        return;
    }
    WINDOW.store(hwnd as isize, Ordering::Relaxed);
    let (icon, owned) = load_tray_icon();
    ICON.store(icon as isize, Ordering::Relaxed);
    // At sign-in Explorer can still be starting; retry briefly before giving
    // up so the app does not lose its tray icon for the whole session.
    let mut added = false;
    for attempt in 0..12 {
        if add_icon(hwnd) {
            added = true;
            break;
        }
        if attempt < 11 {
            thread::sleep(Duration::from_millis(250));
        }
    }
    let _ = result_tx.send(added);
    if !added {
        if owned {
            unsafe {
                DestroyIcon(icon);
            }
        }
        unsafe {
            DestroyWindow(hwnd);
        }
        return;
    }
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    unsafe {
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    if owned {
        // The process is exiting; release the file-backed icon handle.
        unsafe {
            DestroyIcon(icon);
        }
    }
}

/// Update the tray tooltip and context-menu labels.
pub fn set_labels(labels: TrayLabels) {
    match LABELS.lock() {
        Ok(mut guard) => *guard = labels,
        Err(err) => *err.into_inner() = labels,
    }
    let hwnd = WINDOW.load(Ordering::Relaxed) as HWND;
    if !hwnd.is_null() {
        unsafe {
            PostMessageW(hwnd, UPDATE_LABELS_MESSAGE, 0, 0);
        }
    }
}

/// Remove the notification-area icon before the process exits.
pub fn shutdown() {
    let hwnd = WINDOW.load(Ordering::Relaxed) as HWND;
    if hwnd.is_null() {
        return;
    }
    unsafe {
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
    }
    // Wait briefly so the icon is removed before the process exits.
    for _ in 0..100 {
        if WINDOW.load(Ordering::Relaxed) == 0 {
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
}
