//! Windows text-input classification and click targeting.

use std::cell::RefCell;
use std::ffi::c_void;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Accessibility::CUIAutomation;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GUITHREADINFO, GWL_STYLE, GetAncestor, GetClassNameW, GetGUIThreadInfo,
    GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, WindowFromPoint,
};
use windows_sys::core::GUID;

enum ClassFocus {
    Text {
        control: HWND,
    },
    NotText,
    Inconclusive {
        /// Result to use when UI Automation is unavailable.
        fallback: bool,
        /// Whether a UIA Document element is an editable text surface.
        document_ok: bool,
    },
}

type Bounds = (i32, i32, i32, i32);

enum UiaFocus {
    Edit {
        editable: bool,
        bounds: Option<Bounds>,
    },
    Document {
        bounds: Option<Bounds>,
    },
    Other,
}

const IID_IUIAUTOMATION: GUID = GUID::from_u128(0x30cbe57d_d9d0_452a_ab13_7ac5ac4825ee);
const IID_IUIAUTOMATION_VALUE_PATTERN: GUID =
    GUID::from_u128(0xa94cd8b1_0844_4cd6_9d2d_640537ab39e9);
const UIA_EDIT_CONTROL_TYPE: i32 = 50004;
const UIA_DOCUMENT_CONTROL_TYPE: i32 = 50030;
const UIA_VALUE_PATTERN_ID: i32 = 10002;
const RPC_E_CHANGED_MODE: i32 = 0x8001_0106_u32 as i32;

#[repr(C)]
struct IUnknownVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
struct AutomationVtbl {
    base: IUnknownVtbl,
    _slots_3_7: [usize; 5],
    get_focused_element: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32,
}

#[repr(C)]
struct ElementVtbl {
    base: IUnknownVtbl,
    _slots_3_15: [usize; 13],
    get_current_pattern: unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32,
    _slots_17_20: [usize; 4],
    get_current_control_type: unsafe extern "system" fn(*mut c_void, *mut i32) -> i32,
    _slots_22_34: [usize; 13],
    get_current_is_password: unsafe extern "system" fn(*mut c_void, *mut i32) -> i32,
    _slots_36_42: [usize; 7],
    get_current_bounding_rectangle: unsafe extern "system" fn(*mut c_void, *mut RECT) -> i32,
}

#[repr(C)]
struct ValuePatternVtbl {
    base: IUnknownVtbl,
    _slot_3: usize,
    _slot_4: usize,
    get_current_is_read_only: unsafe extern "system" fn(*mut c_void, *mut i32) -> i32,
}

// Slot numbers come from UIAutomationClient.h; fail at compile time if a
// padding array drifts from the COM vtable layout.
const _: () = {
    use std::mem::offset_of;
    const SLOT: usize = std::mem::size_of::<usize>();
    assert!(offset_of!(AutomationVtbl, get_focused_element) == SLOT * 8);
    assert!(offset_of!(ElementVtbl, get_current_pattern) == SLOT * 16);
    assert!(offset_of!(ElementVtbl, get_current_control_type) == SLOT * 21);
    assert!(offset_of!(ElementVtbl, get_current_is_password) == SLOT * 35);
    assert!(offset_of!(ElementVtbl, get_current_bounding_rectangle) == SLOT * 43);
    assert!(offset_of!(ValuePatternVtbl, get_current_is_read_only) == SLOT * 5);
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

fn rect_contains(bounds: Bounds, x: i32, y: i32) -> bool {
    x >= bounds.0 && x < bounds.2 && y >= bounds.1 && y < bounds.3
}

fn native_control_contains(hwnd: HWND, x: i32, y: i32) -> bool {
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetWindowRect(hwnd, &mut rect) };
    ok != 0 && rect_contains((rect.left, rect.top, rect.right, rect.bottom), x, y)
}

fn classify(hwnd: HWND) -> ClassFocus {
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    let top = if root.is_null() { hwnd } else { root };
    let mut info: GUITHREADINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
    let mut focus = top;
    let thread = unsafe { GetWindowThreadProcessId(top, std::ptr::null_mut()) };
    let ok = thread != 0 && unsafe { GetGUIThreadInfo(thread, &mut info) } != 0;
    if !ok {
        // Without focus details fall back to UIA, which can still name
        // the focused control of another process.
        return ClassFocus::Inconclusive {
            fallback: false,
            document_ok: false,
        };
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
            | "SysTabControl32"
            | "ReBarWindow32"
            | "msctls_statusbar32"
            | "ScrollBar"
            | "Static"
            | "msctls_progress32"
    ) || lower_class.contains("windowsforms10.button")
        || lower_class.contains("windowsforms10.static")
    {
        return ClassFocus::NotText;
    }
    let is_edit = lower_class.contains("edit")
        || lower_class.contains("textbox")
        || matches!(class.as_str(), "Scintilla" | "RichTextBox" | "TextBox");
    if is_edit {
        const ES_PASSWORD: isize = 0x0020;
        const ES_READONLY: isize = 0x0800;
        let style = unsafe { GetWindowLongPtrW(focus, GWL_STYLE) };
        if (style & (ES_PASSWORD | ES_READONLY)) != 0 {
            return ClassFocus::NotText;
        }
        return ClassFocus::Text { control: focus };
    }
    // Office document surfaces render their own text instead of using a
    // standard Edit control.
    if matches!(lower_class.as_str(), "_wwg" | "excel7") {
        return ClassFocus::Text { control: focus };
    }
    let top_class = class_of(top);
    // Desktop, taskbar and file-manager chrome are never text inputs.
    if matches!(
        top_class.as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "CabinetWClass"
            | "ExploreWClass"
            | "ApplicationManager_ImmersiveShellWindow"
    ) {
        return ClassFocus::NotText;
    }
    // Chromium/Electron windows host both page text fields and browser
    // chrome in one window; the Win32 focus handle is often the top-level
    // window itself, so always let UIA name the focused control.
    if top_class.starts_with("Chrome_WidgetWin") {
        return ClassFocus::Inconclusive {
            fallback: true,
            document_ok: false,
        };
    }
    if matches!(top_class.as_str(), "OpusApp" | "XLMAIN") {
        return ClassFocus::Inconclusive {
            fallback: true,
            document_ok: true,
        };
    }
    if top_class == "MozillaWindowClass" {
        return ClassFocus::Inconclusive {
            fallback: true,
            document_ok: false,
        };
    }
    if matches!(
        top_class.as_str(),
        "Windows.UI.Core.CoreWindow" | "ApplicationFrameWindow"
    ) {
        return ClassFocus::Inconclusive {
            fallback: true,
            document_ok: true,
        };
    }
    if top_class == "WinUIDesktopWin32WindowClass"
        || lower_class.contains("inputsite")
        || lower_class.contains("desktopchildsitebridge")
    {
        return ClassFocus::Inconclusive {
            fallback: false,
            document_ok: true,
        };
    }
    if matches!(
        top_class.as_str(),
        "Notepad"
            | "WordPadClass"
            | "CASCADIA_HOSTING_WINDOW_CLASS"
            | "ConsoleWindowClass"
            | "Scintilla"
    ) {
        return ClassFocus::Inconclusive {
            fallback: true,
            document_ok: true,
        };
    }
    ClassFocus::Inconclusive {
        fallback: false,
        document_ok: false,
    }
}

fn vtable<T>(ptr: *mut c_void) -> *const T {
    unsafe { *(ptr as *const *const T) }
}

unsafe fn release(ptr: *mut c_void) {
    if !ptr.is_null() {
        let vtbl = vtable::<IUnknownVtbl>(ptr);
        let _ = unsafe { ((*vtbl).release)(ptr) };
    }
}

struct ComPtr(*mut c_void);

impl Drop for ComPtr {
    fn drop(&mut self) {
        unsafe { release(self.0) };
    }
}

thread_local! {
    static AUTOMATION: RefCell<Option<ComPtr>> = const { RefCell::new(None) };
}

fn with_automation(probe: impl FnOnce(*mut c_void) -> Option<UiaFocus>) -> Option<UiaFocus> {
    AUTOMATION.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            unsafe {
                let init = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
                if init < 0 && init != RPC_E_CHANGED_MODE {
                    return None;
                }
                let mut ptr: *mut c_void = std::ptr::null_mut();
                let hr = CoCreateInstance(
                    &CUIAutomation,
                    std::ptr::null_mut(),
                    CLSCTX_INPROC_SERVER,
                    &IID_IUIAUTOMATION,
                    &mut ptr,
                );
                if hr < 0 || ptr.is_null() {
                    return None;
                }
                *slot = Some(ComPtr(ptr));
            }
        }
        probe(slot.as_ref()?.0)
    })
}

unsafe fn value_pattern_read_only(
    elem_vtbl: *const ElementVtbl,
    element: *mut c_void,
) -> Option<bool> {
    let mut unknown: *mut c_void = std::ptr::null_mut();
    let hr =
        unsafe { ((*elem_vtbl).get_current_pattern)(element, UIA_VALUE_PATTERN_ID, &mut unknown) };
    if hr < 0 || unknown.is_null() {
        return None;
    }
    let unknown_guard = ComPtr(unknown);
    let unk_vtbl = vtable::<IUnknownVtbl>(unknown_guard.0);
    let mut value: *mut c_void = std::ptr::null_mut();
    let hr = unsafe {
        ((*unk_vtbl).query_interface)(
            unknown_guard.0,
            &IID_IUIAUTOMATION_VALUE_PATTERN,
            &mut value,
        )
    };
    if hr < 0 || value.is_null() {
        return None;
    }
    let value_guard = ComPtr(value);
    let value_vtbl = vtable::<ValuePatternVtbl>(value_guard.0);
    let mut read_only = 0i32;
    let hr = unsafe { ((*value_vtbl).get_current_is_read_only)(value_guard.0, &mut read_only) };
    if hr < 0 { None } else { Some(read_only != 0) }
}

fn uia_focus(need_bounds: bool) -> Option<UiaFocus> {
    with_automation(|automation| unsafe {
        let auto_vtbl = vtable::<AutomationVtbl>(automation);
        let mut element: *mut c_void = std::ptr::null_mut();
        let hr = ((*auto_vtbl).get_focused_element)(automation, &mut element);
        if hr < 0 || element.is_null() {
            return None;
        }
        let element_guard = ComPtr(element);
        let elem_vtbl = vtable::<ElementVtbl>(element_guard.0);
        let bounds = if need_bounds {
            let mut rect: RECT = std::mem::zeroed();
            let hr = ((*elem_vtbl).get_current_bounding_rectangle)(element_guard.0, &mut rect);
            (hr >= 0).then_some((rect.left, rect.top, rect.right, rect.bottom))
        } else {
            None
        };
        let mut control_type = 0i32;
        let hr = ((*elem_vtbl).get_current_control_type)(element_guard.0, &mut control_type);
        if hr < 0 {
            return None;
        }
        if control_type == UIA_DOCUMENT_CONTROL_TYPE {
            return Some(UiaFocus::Document { bounds });
        }
        if control_type != UIA_EDIT_CONTROL_TYPE {
            return Some(UiaFocus::Other);
        }
        let mut is_password = 0i32;
        let hr = ((*elem_vtbl).get_current_is_password)(element_guard.0, &mut is_password);
        if hr >= 0 && is_password != 0 {
            return Some(UiaFocus::Edit {
                editable: false,
                bounds,
            });
        }
        let editable = value_pattern_read_only(elem_vtbl, element_guard.0) != Some(true);
        Some(UiaFocus::Edit { editable, bounds })
    })
}

fn click_in_bounds(click: Option<(i32, i32)>, bounds: Option<Bounds>) -> bool {
    match click {
        None => true,
        Some((x, y)) => bounds.is_some_and(|b| rect_contains(b, x, y)),
    }
}

fn resolve(class: ClassFocus, click: Option<(i32, i32)>, foreground: Option<HWND>) -> bool {
    let in_foreground =
        |x: i32, y: i32| foreground.is_some_and(|fg| click_targets_foreground(fg, x, y));
    match class {
        ClassFocus::Text { control } => match click {
            None => true,
            Some((x, y)) => native_control_contains(control, x, y),
        },
        ClassFocus::NotText => false,
        ClassFocus::Inconclusive {
            fallback,
            document_ok,
        } => match uia_focus(click.is_some()) {
            Some(UiaFocus::Edit { editable, bounds }) => {
                if !editable {
                    return false;
                }
                match (click, bounds) {
                    (None, _) => true,
                    (Some(_), Some(bounds)) => click_in_bounds(click, Some(bounds)),
                    // UIA knows the focused control belongs to an app; a
                    // click in the foreground window is accepted when the
                    // toolkit reports no rectangle for it.
                    (Some((x, y)), None) => fallback && in_foreground(x, y),
                }
            }
            Some(UiaFocus::Document { bounds }) => {
                if !document_ok {
                    return false;
                }
                match (click, bounds) {
                    (None, _) => true,
                    (Some(_), Some(bounds)) => click_in_bounds(click, Some(bounds)),
                    (Some((x, y)), None) => fallback && in_foreground(x, y),
                }
            }
            Some(UiaFocus::Other) => false,
            None => match click {
                None => fallback,
                Some((x, y)) => fallback && in_foreground(x, y),
            },
        },
    }
}

pub(super) fn text_input_focused(hwnd: HWND) -> bool {
    resolve(classify(hwnd), None, None)
}

/// True when `(x, y)` is a click on the currently focused text input and
/// not on Kibo's own window (for example its close button).
pub(super) fn text_input_clicked(hwnd: HWND, x: i32, y: i32) -> bool {
    if own_window_at(x, y) {
        return false;
    }
    resolve(classify(hwnd), Some((x, y)), Some(hwnd))
}

/// True when the window under `(x, y)` belongs to this Kibo process.
fn own_window_at(x: i32, y: i32) -> bool {
    unsafe {
        let under = WindowFromPoint(POINT { x, y });
        if under.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(under, &mut pid);
        pid == GetCurrentProcessId()
    }
}

/// True when a physical click at `(x, y)` landed on the foreground window
/// (not on the taskbar, tray or another window).
pub(super) fn click_targets_foreground(fg: HWND, x: i32, y: i32) -> bool {
    unsafe {
        let fg_root = {
            let root = GetAncestor(fg, GA_ROOT);
            if root.is_null() { fg } else { root }
        };
        let under = WindowFromPoint(POINT { x, y });
        if under.is_null() {
            return false;
        }
        let under_root = {
            let root = GetAncestor(under, GA_ROOT);
            if root.is_null() { under } else { root }
        };
        under_root == fg_root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_bounds_require_a_point_inside_the_control() {
        assert!(rect_contains((10, 20, 110, 70), 10, 20));
        assert!(rect_contains((10, 20, 110, 70), 109, 69));
        assert!(!rect_contains((10, 20, 110, 70), 110, 20));
        assert!(!rect_contains((10, 20, 110, 70), 10, 70));
        assert!(click_in_bounds(None, None));
        assert!(click_in_bounds(Some((5, 5)), Some((0, 0, 10, 10))));
        assert!(!click_in_bounds(Some((5, 5)), None));
    }
}
