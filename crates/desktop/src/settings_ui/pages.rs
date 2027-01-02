use super::*;

mod appearance;
mod keyboard;
mod typing;

pub(super) use appearance::appearance_page;
pub(super) use keyboard::keyboard_page;
pub(super) use typing::typing_page;

/// Message strings shown while one voice model or engine download runs.
struct VoiceDownloadText {
    downloading: &'static str,
    downloaded: &'static str,
    failed: &'static str,
}

/// Run one voice model or engine download on a worker thread, show its
/// progress in the shared status label and log the result. A shared `busy`
/// flag ignores extra clicks while a download runs. On success the installed
/// message stays visible briefly before the page reopens to refresh labels.
fn wire_voice_download<F>(
    state: &Rc<RefCell<KeyboardApp>>,
    status: &Label,
    label: &str,
    log_event: &'static str,
    text: VoiceDownloadText,
    busy: Rc<std::cell::Cell<bool>>,
    task: F,
) where
    F: FnOnce() -> Result<u64, String> + Send + 'static,
{
    if busy.replace(true) {
        return;
    }
    let label = label.to_string();
    status.set_text(&format!("{} ({label})", text.downloading));
    let (tx, rx) = std::sync::mpsc::channel::<Result<u64, String>>();
    let worker_state = Rc::clone(state);
    let done_status = status.clone();
    let done_label = label.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
        match rx.try_recv() {
            Ok(result) => {
                let message = match &result {
                    Ok(bytes) => {
                        let st = worker_state.borrow();
                        st.emit(&format!(
                            "VKBD voice {log_event}=true label={done_label} bytes={bytes}"
                        ));
                        text.downloaded.to_string()
                    }
                    Err(err) => {
                        let st = worker_state.borrow();
                        st.emit(&format!(
                            "VKBD voice {log_event}_failed label={done_label} error=\"{}\"",
                            escape(err)
                        ));
                        format!("{}: {err}", text.failed)
                    }
                };
                done_status.set_text(&message);
                if result.is_ok() {
                    let reopen_state = Rc::clone(&worker_state);
                    let reopen_busy = Rc::clone(&busy);
                    glib::timeout_add_local_once(
                        std::time::Duration::from_millis(1200),
                        move || {
                            reopen_busy.set(false);
                            reopen_on_page(&reopen_state, SettingsPage::Keyboard.name());
                        },
                    );
                } else {
                    busy.set(false);
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                busy.set(false);
                glib::ControlFlow::Break
            }
        }
    });
    std::thread::spawn(move || {
        let _ = tx.send(task());
    });
}

/// Localized label of a configurable toolbar button (`keyboard.toolbar_items`).
fn toolbar_label(strings: &Strings, id: &str) -> &'static str {
    match id {
        "keypad" => strings.toolbar_item_keypad,
        "expand" => strings.toolbar_item_expand,
        "clip" => strings.toolbar_item_clip,
        "edit" => strings.toolbar_item_edit,
        "translate" => strings.toolbar_item_translate,
        "voice" => strings.toolbar_item_voice,
        "emoji" => strings.toolbar_item_emoji,
        "private" => strings.private_mode,
        "fn" => strings.toolbar_item_fn,
        "phone" => strings.toolbar_item_phone,
        "settings" => strings.toolbar_item_settings,
        _ => "",
    }
}

/// Human-readable byte size for model and engine rows (for example `148 MB`).
fn format_bytes(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let mb = bytes as f64 / MB;
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else if mb >= 10.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{mb:.1} MB")
    }
}
