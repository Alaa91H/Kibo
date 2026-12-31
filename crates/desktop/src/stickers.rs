//! Local sticker gallery shown in the emoji bottom bar.
//!
//! Stickers are ordinary image files stored in the user's data folder
//! (`<data>/kibo/stickers/`), so they can be added from a file picker, from
//! an image or copied file path on the clipboard, or by dropping files into
//! that folder. Picking a sticker copies the image as a file drop to the
//! system clipboard and sends one paste chord to the focused window.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use gtk4 as gtk;
use gtk4::prelude::*;

use crate::app::{KeyboardApp, Page, escape};

/// Largest sticker file accepted from a file or the clipboard.
const MAX_STICKER_BYTES: u64 = 25 * 1024 * 1024;
/// Image extensions recognised by the gallery.
const EXTENSIONS: &[&str] = &["png", "gif", "webp", "jpg", "jpeg", "bmp"];

static IMPORT_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sticker {
    pub path: PathBuf,
    pub name: String,
}

/// Folder where user stickers are kept.
pub(crate) fn store_dir() -> Option<PathBuf> {
    Some(domain::paths::data_home()?.join("kibo").join("stickers"))
}

/// True for a file with an image extension the gallery can display.
pub(crate) fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn sticker_from_path(path: PathBuf) -> Sticker {
    let name = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("sticker")
        .to_string();
    Sticker { path, name }
}

/// Load every sticker in the store folder, newest first.
pub(crate) fn load() -> Vec<Sticker> {
    let Some(dir) = store_dir() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut files: Vec<(SystemTime, Sticker)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_image_path(path))
        .map(|path| {
            let modified = std::fs::metadata(&path)
                .and_then(|meta| meta.modified())
                .unwrap_or(UNIX_EPOCH);
            (modified, sticker_from_path(path))
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    files.into_iter().map(|(_, sticker)| sticker).collect()
}

fn unique_target(dir: &Path, ext: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis())
        .unwrap_or(0);
    let counter = IMPORT_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut name = format!("sticker-{stamp}-{counter}.{ext}");
    let mut attempt = 1u32;
    while dir.join(&name).exists() {
        name = format!("sticker-{stamp}-{counter}-{attempt}.{ext}");
        attempt += 1;
    }
    dir.join(name)
}

fn write_sticker(bytes: &[u8], ext: &str) -> Result<Sticker, String> {
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    if !EXTENSIONS.contains(&ext.as_str()) {
        return Err("unsupported image type".into());
    }
    if bytes.is_empty() {
        return Err("empty image".into());
    }
    if bytes.len() as u64 > MAX_STICKER_BYTES {
        return Err("image is too large".into());
    }
    let dir = store_dir().ok_or_else(|| "no data folder".to_string())?;
    std::fs::create_dir_all(&dir).map_err(|err| format!("sticker folder: {err}"))?;
    let target = unique_target(&dir, &ext);
    std::fs::write(&target, bytes).map_err(|err| format!("sticker save: {err}"))?;
    Ok(sticker_from_path(target))
}

/// Copy one image file into the sticker store.
pub(crate) fn import_path(path: &Path) -> Result<Sticker, String> {
    if !path.is_file() || !is_image_path(path) {
        return Err("not an image file".into());
    }
    let meta = std::fs::metadata(path).map_err(|err| format!("sticker file: {err}"))?;
    if meta.len() > MAX_STICKER_BYTES {
        return Err("image is too large".into());
    }
    let bytes = std::fs::read(path).map_err(|err| format!("sticker read: {err}"))?;
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("png");
    write_sticker(&bytes, ext)
}

/// Store image bytes saved from the clipboard as a PNG sticker.
pub(crate) fn import_png(bytes: &[u8]) -> Result<Sticker, String> {
    write_sticker(bytes, "png")
}

fn refresh(state: &Rc<RefCell<KeyboardApp>>) {
    let loaded = load();
    state.borrow_mut().stickers = loaded;
}

fn report_result(state: &Rc<RefCell<KeyboardApp>>, added: usize, failed: usize) {
    {
        let mut st = state.borrow_mut();
        if failed > 0 && added == 0 {
            let failed_label = st.strings.emoji_sticker_failed;
            st.set_status(failed_label);
        } else if added > 0 {
            st.set_status("");
            st.emoji_view = crate::emoji_ui::EmojiView::Stickers;
        }
        st.emit(&format!("VKBD sticker add ok={added} failed={failed}"));
    }
    refresh(state);
    crate::rows::request_rebuild(state);
}

/// Refresh the gallery when the sticker tab opens.
pub(crate) fn reload(state: &Rc<RefCell<KeyboardApp>>) {
    refresh(state);
}

/// Decode one ANSI path from a `CF_HDROP` payload using the Windows system
/// code page (`CP_ACP`).
#[cfg(target_os = "windows")]
fn decode_ansi(bytes: &[u8]) -> String {
    use windows_sys::Win32::Globalization::{CP_ACP, MultiByteToWideChar};

    if bytes.is_empty() || bytes.len() > i32::MAX as usize {
        return String::new();
    }
    let mut wide = vec![0u16; bytes.len()];
    let written = unsafe {
        MultiByteToWideChar(
            CP_ACP,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            wide.as_mut_ptr(),
            wide.len() as i32,
        )
    };
    if written <= 0 {
        return String::new();
    }
    wide.truncate(written as usize);
    String::from_utf16_lossy(&wide)
}

#[cfg(not(target_os = "windows"))]
fn decode_ansi(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Parse one Windows `CF_HDROP` payload (a `DROPFILES` header followed by a
/// NUL-separated list of paths, UTF-16 or ANSI in the system code page).
pub(crate) fn parse_cf_hdrop(data: &[u8]) -> Vec<PathBuf> {
    if data.len() < 20 {
        return Vec::new();
    }
    let offset = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let wide = u32::from_le_bytes([data[16], data[17], data[18], data[19]]) != 0;
    let Some(body) = data.get(offset..) else {
        return Vec::new();
    };
    let mut paths = Vec::new();
    if wide {
        let units: Vec<u16> = body
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        for part in units.split(|unit| *unit == 0) {
            if part.is_empty() {
                if paths.is_empty() {
                    continue;
                }
                break;
            }
            paths.push(PathBuf::from(String::from_utf16_lossy(part)));
        }
    } else {
        for part in body.split(|byte| *byte == 0) {
            if part.is_empty() {
                if paths.is_empty() {
                    continue;
                }
                break;
            }
            paths.push(PathBuf::from(decode_ansi(part)));
        }
    }
    paths
}

/// On Windows, GTK exposes Explorer's `CF_HDROP` as the MIME type
/// `application/x.windows.CF_HDROP`. Register a deserializer from that MIME
/// type to `GdkFileList` so the regular file drop target accepts files dragged
/// from Explorer even when no `text/uri-list` format is offered.
#[cfg(target_os = "windows")]
fn register_cf_hdrop_deserializer() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        gtk::gdk::ffi::gdk_content_register_deserializer(
            c"application/x.windows.CF_HDROP".as_ptr(),
            gtk::gdk::ffi::gdk_file_list_get_type(),
            Some(deserialize_cf_hdrop),
            std::ptr::null_mut(),
            None,
        );
    });
}

#[cfg(target_os = "windows")]
unsafe extern "C" fn deserialize_cf_hdrop(
    deserializer: *mut gtk::gdk::ffi::GdkContentDeserializer,
) {
    use gtk::glib::translate::from_glib_none;
    use std::io::Read as _;

    unsafe {
        let deserializer: gtk::gdk::ContentDeserializer = from_glib_none(deserializer);
        let stream = deserializer.input_stream();
        let mut bytes = Vec::new();
        let read = stream
            .into_read()
            .take(2 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .is_ok();
        let paths = if read {
            parse_cf_hdrop(&bytes)
        } else {
            Vec::new()
        };
        if paths.is_empty() {
            deserializer.return_error(gtk::glib::Error::new(
                gtk::gio::IOErrorEnum::InvalidData,
                "invalid CF_HDROP data",
            ));
            return;
        }
        let files: Vec<gtk::gio::File> = paths.iter().map(gtk::gio::File::for_path).collect();
        let list = gtk::gdk::FileList::from_array(&files);
        deserializer.set_value(list.to_value());
        deserializer.return_success();
    }
}

/// Accept image files dragged from Explorer or any file manager onto the
/// keyboard window and add them to the sticker gallery.
pub(crate) fn wire_drop_target(state: &Rc<RefCell<KeyboardApp>>) {
    #[cfg(target_os = "windows")]
    register_cf_hdrop_deserializer();
    let drop = gtk::DropTarget::new(
        gtk::gdk::FileList::static_type(),
        gtk::gdk::DragAction::COPY,
    );
    let st = Rc::clone(state);
    drop.connect_drop(move |_, value, _, _| {
        let Ok(list) = value.get::<gtk::gdk::FileList>() else {
            return false;
        };
        let paths: Vec<PathBuf> = list
            .files()
            .into_iter()
            .filter_map(|file| file.path())
            .filter(|path| is_image_path(path))
            .collect();
        if paths.is_empty() {
            return false;
        }
        add_files(&st, &paths);
        true
    });
    // On Windows GTK ends and restarts the drop when the pointer crosses
    // from one child widget to another (key to key). The default enter and
    // motion handlers read the current drop actions, which are cleared at
    // that moment, so every key crossing rejected the drop. Returning COPY
    // explicitly for this copy-only target restores acceptance on each move.
    drop.connect_enter(|_, _, _| gtk::gdk::DragAction::COPY);
    drop.connect_motion(|_, _, _| gtk::gdk::DragAction::COPY);
    state.borrow().window.add_controller(drop);
}

/// Add every supported image file from `paths`.
pub(crate) fn add_files(state: &Rc<RefCell<KeyboardApp>>, paths: &[PathBuf]) {
    let mut added = 0usize;
    let mut failed = 0usize;
    for path in paths {
        if import_path(path).is_ok() {
            added += 1;
        } else {
            failed += 1;
        }
    }
    report_result(state, added, failed);
}

/// Open the native image picker (multi-select) and add the chosen files.
pub(crate) fn open_picker(state: &Rc<RefCell<KeyboardApp>>) {
    let (window, title) = {
        let st = state.borrow();
        (st.window.clone(), st.strings.emoji_sticker_add)
    };
    let dialog = gtk::FileDialog::builder().title(title).modal(true).build();
    let images = gtk::FileFilter::new();
    images.set_name(Some(title));
    images.add_mime_type("image/*");
    for pattern in [
        "*.png", "*.gif", "*.webp", "*.jpg", "*.jpeg", "*.bmp", "*.PNG", "*.GIF",
    ] {
        images.add_pattern(pattern);
    }
    let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&images);
    dialog.set_filters(Some(&filters));
    dialog.set_default_filter(Some(&images));
    let st = Rc::clone(state);
    dialog.open_multiple(
        Some(&window),
        None::<&gtk::gio::Cancellable>,
        move |result| {
            let Ok(files) = result else {
                return;
            };
            let mut paths = Vec::new();
            for index in 0..files.n_items() {
                if let Some(file) = files
                    .item(index)
                    .and_then(|item| item.downcast::<gtk::gio::File>().ok())
                    && let Some(path) = file.path()
                {
                    paths.push(path);
                }
            }
            if !paths.is_empty() {
                add_files(&st, &paths);
            }
        },
    );
}

/// Add a sticker from the clipboard: files copied in a file manager
/// (Windows CF_HDROP), an image file path copied as text, or an
/// image/screenshot copied as pixels.
pub(crate) fn paste_clipboard(state: &Rc<RefCell<KeyboardApp>>) {
    #[cfg(not(target_os = "linux"))]
    let dropped: Vec<PathBuf> = platform::clipboard::read_file_list()
        .into_iter()
        .filter(|path| is_image_path(path))
        .collect();
    #[cfg(target_os = "linux")]
    let dropped: Vec<PathBuf> = Vec::new();
    if !dropped.is_empty() {
        add_files(state, &dropped);
        return;
    }
    let Some(display) = gtk::gdk::Display::default() else {
        report_result(state, 0, 1);
        return;
    };
    let clipboard = display.clipboard();
    let st = Rc::clone(state);
    let texture_clipboard = clipboard.clone();
    clipboard.read_text_async(None::<&gtk::gio::Cancellable>, move |result| {
        if let Ok(Some(text)) = result {
            let trimmed = text.trim();
            if !trimmed.is_empty() && !trimmed.contains('\n') {
                let path = PathBuf::from(trimmed.trim_matches('"'));
                if path.is_file() && is_image_path(&path) {
                    add_files(&st, &[path]);
                    return;
                }
            }
        }
        let st = Rc::clone(&st);
        texture_clipboard.read_texture_async(None::<&gtk::gio::Cancellable>, move |result| {
            match result {
                Ok(Some(texture)) => {
                    let bytes = texture.save_to_png_bytes();
                    let added = import_png(&bytes).is_ok();
                    report_result(&st, usize::from(added), usize::from(!added));
                }
                _ => report_result(&st, 0, 1),
            }
        });
    });
}

/// Pick one sticker: copy its file to the clipboard as a file drop and send
/// one paste chord to the focused window.
pub(crate) fn pick(state: &Rc<RefCell<KeyboardApp>>, path: &Path) {
    let path = PathBuf::from(path);
    match platform::gif::copy_file_to_clipboard(&path) {
        Ok(()) => {
            state.borrow().emit(&format!(
                "VKBD sticker pick file=\"{}\"",
                escape(&path.to_string_lossy())
            ));
            crate::edit::paste_copied_file(state);
        }
        Err(err) => {
            let failed = state.borrow().strings.emoji_sticker_failed;
            {
                let mut st = state.borrow_mut();
                st.set_status(failed);
                let _ = st.set_page(Page::Emoji);
            }
            state.borrow().emit(&format!(
                "VKBD sticker pick failed error=\"{}\"",
                escape(&err)
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_extensions_are_recognised() {
        assert!(is_image_path(Path::new("cat.PNG")));
        assert!(is_image_path(Path::new("anim.gif")));
        assert!(is_image_path(Path::new("meme.webp")));
        assert!(!is_image_path(Path::new("notes.txt")));
        assert!(!is_image_path(Path::new("noext")));
    }

    #[test]
    fn empty_or_unsupported_data_is_rejected_before_writing() {
        assert!(write_sticker(&[], "png").is_err());
        assert!(write_sticker(&[1, 2, 3], "exe").is_err());
    }

    #[test]
    fn cf_hdrop_parses_wide_and_ansi_paths() {
        let mut wide = Vec::new();
        wide.extend_from_slice(&20u32.to_le_bytes());
        wide.extend_from_slice(&[0u8; 12]);
        wide.extend_from_slice(&1u32.to_le_bytes());
        for unit in "C:\\a.png\0C:\\b.gif\0\0".encode_utf16() {
            wide.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(
            parse_cf_hdrop(&wide),
            vec![PathBuf::from("C:\\a.png"), PathBuf::from("C:\\b.gif")]
        );
        let mut ansi = Vec::new();
        ansi.extend_from_slice(&20u32.to_le_bytes());
        ansi.extend_from_slice(&[0u8; 16]);
        ansi.extend_from_slice(b"C:\\a.png\0C:\\b.gif\0\0");
        assert_eq!(
            parse_cf_hdrop(&ansi),
            vec![PathBuf::from("C:\\a.png"), PathBuf::from("C:\\b.gif")]
        );
        assert!(parse_cf_hdrop(&[0u8; 8]).is_empty());
    }
}
