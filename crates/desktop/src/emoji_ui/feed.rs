//! Asynchronous GIF and sticker search, previews and downloads.

use super::*;

/// Start an asynchronous GIF search for `query` (empty means the keyless
/// featured / trending feed). The configured provider is tried first when it
/// can run; gifs.so and GifSnap are automatic keyless fallbacks through the
/// shared platform search plan. The result arrives through the state channel
/// and is applied by [`poll_gif`].
pub(crate) fn start_gif_search(state: &Rc<RefCell<KeyboardApp>>, query: String) {
    let job = {
        let mut st = state.borrow_mut();
        st.gif_seq += 1;
        let seq = st.gif_seq;
        st.gif_query = query.trim().to_string();
        st.gif_results.clear();
        st.gif_previews.clear();
        st.gif_status = None;
        st.cancel_gif_previews();
        if !st.config.gifs.enabled {
            st.gif_pending = false;
            st.gif_status = Some(st.strings.emoji_gif_failed.to_string());
            return;
        }
        let cfg = st.config.gifs.clone();
        let key = cfg
            .api_key
            .clone()
            .filter(|k| !k.trim().is_empty())
            .or_else(|| std::env::var("KIBO_KLIPY_KEY").ok())
            .unwrap_or_default();
        st.gif_pending = true;
        let tx = st.gif_tx.clone();
        let q = st.gif_query.clone();
        let lang = st.lang.code().to_string();
        (seq, q, cfg.provider, cfg.endpoint, key, lang, tx)
    };
    let (seq, query, provider, endpoint, key, lang, tx) = job;
    std::thread::spawn(move || {
        let outcome =
            platform::gif::search_gifs(&provider, endpoint.as_deref(), &key, &query, &lang, 24);
        let _ = tx.send(crate::app::GifEvent::Search {
            seq,
            query,
            provider: outcome.provider,
            result: outcome.result,
        });
    });
}

/// Start an asynchronous online sticker search (`None` or an empty query
/// loads the trending stickers) through the keyless sticker providers
/// (GifSnap, then StickersAPI). Applied by [`poll_gif`].
pub(crate) fn start_sticker_search(state: &Rc<RefCell<KeyboardApp>>, query: Option<String>) {
    let job = {
        let mut st = state.borrow_mut();
        st.sticker_seq += 1;
        let seq = st.sticker_seq;
        st.sticker_query = query.as_deref().unwrap_or("").trim().to_string();
        st.sticker_results.clear();
        st.sticker_previews.clear();
        st.sticker_status = None;
        st.sticker_loaded = false;
        st.cancel_sticker_previews();
        if !st.config.gifs.enabled {
            st.sticker_pending = false;
            st.emit("VKBD sticker online disabled=1");
            return;
        }
        st.sticker_pending = true;
        let tx = st.gif_tx.clone();
        let q = (!st.sticker_query.is_empty()).then(|| st.sticker_query.clone());
        (seq, q, tx)
    };
    let (seq, query, tx) = job;
    std::thread::spawn(move || {
        let outcome = platform::gif::search_sticker_feed(query.as_deref(), 24);
        let _ = tx.send(crate::app::GifEvent::StickerSearch {
            seq,
            query: query.unwrap_or_default(),
            provider: outcome.provider,
            result: outcome.result,
        });
    });
}

/// Thumbnail downloads that run at the same time for one result list.
const PREVIEW_WORKERS: usize = 4;

/// Fetch preview images for `jobs` (media URL, preview URL) with a small
/// worker pool and send one event per downloaded image through `make_event`.
/// Workers stop taking queued jobs when `cancel` is set (a newer search or a
/// settings change) or the UI channel closes, so superseded searches drop
/// queued thumbnails at once; a request already in flight ends at the preview
/// timeout. `fetch` is injected for tests.
pub(crate) fn spawn_preview_workers<F, G>(
    tx: std::sync::mpsc::Sender<crate::app::GifEvent>,
    seq: u64,
    jobs: Vec<(String, String)>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    fetch: G,
    make_event: F,
) where
    F: Fn(u64, String, Vec<u8>) -> crate::app::GifEvent + Send + Sync + 'static,
    G: Fn(&str) -> Result<Vec<u8>, String> + Send + Sync + 'static,
{
    if jobs.is_empty() {
        return;
    }
    let queue = std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::from(
        jobs,
    )));
    let fetch = std::sync::Arc::new(fetch);
    let make_event = std::sync::Arc::new(make_event);
    let workers = queue
        .lock()
        .map(|queue| queue.len())
        .unwrap_or(0)
        .min(PREVIEW_WORKERS);
    for _ in 0..workers {
        let queue = std::sync::Arc::clone(&queue);
        let tx = tx.clone();
        let cancel = std::sync::Arc::clone(&cancel);
        let fetch = std::sync::Arc::clone(&fetch);
        let make_event = std::sync::Arc::clone(&make_event);
        std::thread::spawn(move || {
            loop {
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                let next = queue.lock().ok().and_then(|mut queue| queue.pop_front());
                let Some((url, preview)) = next else {
                    break;
                };
                let Ok(bytes) = fetch(&preview) else {
                    continue;
                };
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                if tx.send((make_event)(seq, url, bytes)).is_err() {
                    break;
                }
            }
        });
    }
}

/// Download one online sticker and copy it as a file drop (falling back to
/// the image link as text when the file clipboard is unavailable); the result
/// is applied by [`poll_gif`], which sends the paste chord on success.
pub(super) fn start_sticker_pick(state: &Rc<RefCell<KeyboardApp>>, url: String) {
    let (tx, backend) = {
        let mut st = state.borrow_mut();
        st.sticker_pick_pending = true;
        (st.gif_tx.clone(), st.backend)
    };
    std::thread::spawn(move || {
        let result = platform::gif::fetch_sticker(&url)
            .and_then(|bytes| platform::gif::copy_sticker_file(&bytes, &url).map(|_| ()))
            .or_else(|_| crate::edit::set_clipboard_text(backend, &url));
        let _ = tx.send(crate::app::GifEvent::StickerPicked { url, result });
    });
}

/// Status line a finished GIF copy may show. A copy that finishes after the
/// user left the GIF tab, while a new search is replacing the results, or
/// for a URL that is no longer shown must not overwrite the current status.
pub(crate) fn gif_copy_status(
    view_is_gif: bool,
    pending: bool,
    url_visible: bool,
    ok: bool,
    copied_label: &str,
    failed_label: &str,
) -> Option<String> {
    if view_is_gif && !pending && url_visible {
        Some(if ok { copied_label } else { failed_label }.to_string())
    } else {
        None
    }
}

/// Copy a picked GIF to the clipboard: the animated file plus its link on
/// Windows; other systems and failed downloads fall back to the link text.
pub(super) fn start_gif_copy(state: &Rc<RefCell<KeyboardApp>>, url: String) {
    let (tx, backend) = {
        let st = state.borrow();
        (st.gif_tx.clone(), st.backend)
    };
    std::thread::spawn(move || {
        let result = platform::gif::fetch_gif(&url)
            .and_then(|bytes| platform::gif::copy_gif_file_and_link(&bytes, &url).map(|_| ()))
            .or_else(|_| crate::edit::set_clipboard_text(backend, &url));
        let _ = tx.send(crate::app::GifEvent::Copied { url, result });
    });
}

/// Drain finished GIF searches and apply the newest one.
pub(crate) fn poll_gif(state: &Rc<RefCell<KeyboardApp>>) {
    let mut events = Vec::new();
    {
        let st = state.borrow();
        while let Ok(ev) = st.gif_rx.try_recv() {
            events.push(ev);
        }
    }
    if events.is_empty() {
        return;
    }
    let mut st = state.borrow_mut();
    let mut changed = false;
    let mut paste = false;
    for ev in events {
        match ev {
            crate::app::GifEvent::Search {
                seq,
                query,
                provider,
                result,
            } => {
                if seq != st.gif_seq || query != st.gif_query {
                    continue;
                }
                st.gif_pending = false;
                match result {
                    Ok(list) => {
                        let count = list.len();
                        let jobs: Vec<(String, String)> = list
                            .iter()
                            .map(|item| {
                                (
                                    item.url.clone(),
                                    item.preview_url.clone().unwrap_or_else(|| item.url.clone()),
                                )
                            })
                            .collect();
                        st.gif_results = list;
                        st.gif_status = if count == 0 {
                            Some(st.strings.emoji_gif_empty.to_string())
                        } else {
                            None
                        };
                        st.emit(&format!("VKBD gif results={count} provider={provider}"));
                        spawn_preview_workers(
                            st.gif_tx.clone(),
                            seq,
                            jobs,
                            std::sync::Arc::clone(&st.gif_preview_cancel),
                            platform::gif::fetch_preview,
                            |seq, url, bytes| crate::app::GifEvent::Preview { seq, url, bytes },
                        );
                    }
                    Err(err) => {
                        let failed = st.strings.emoji_gif_failed;
                        let msg = format!("{failed}: {err}");
                        st.gif_status = Some(msg);
                        st.set_status(failed);
                    }
                }
                changed = true;
            }
            crate::app::GifEvent::Preview { seq, url, bytes } => {
                if seq != st.gif_seq
                    || !matches!(st.emoji_view, EmojiView::Gif(_))
                    || st.gif_previews.contains_key(&url)
                    || !st.gif_results.iter().any(|item| item.url == url)
                {
                    continue;
                }
                if let Ok(texture) =
                    gtk4::gdk::Texture::from_bytes(&gtk4::glib::Bytes::from(bytes.as_slice()))
                {
                    st.gif_previews.insert(url, texture);
                    changed = true;
                }
            }
            crate::app::GifEvent::Copied { url, result } => {
                let url_visible = st.gif_results.iter().any(|item| item.url == url);
                let status = gif_copy_status(
                    matches!(st.emoji_view, EmojiView::Gif(_)),
                    st.gif_pending,
                    url_visible,
                    result.is_ok(),
                    st.strings.emoji_gif_tap,
                    st.strings.emoji_gif_copy_failed,
                );
                match result {
                    Ok(()) => {
                        if status.is_some() {
                            st.gif_status = status;
                            changed = true;
                        }
                        st.emit(&format!(
                            "VKBD gif copy ok url=\"{}\"",
                            crate::app::escape(&url)
                        ))
                    }
                    Err(err) => {
                        // Both the GIF file and the link fallback failed.
                        if status.is_some() {
                            let failed = st.strings.emoji_gif_copy_failed;
                            st.gif_status = status;
                            st.set_status(failed);
                            changed = true;
                        }
                        st.emit(&format!(
                            "VKBD gif copy failed error=\"{}\"",
                            crate::app::escape(&err)
                        ));
                    }
                }
            }
            crate::app::GifEvent::StickerSearch {
                seq,
                query,
                provider,
                result,
            } => {
                if seq != st.sticker_seq || query != st.sticker_query {
                    continue;
                }
                st.sticker_pending = false;
                match result {
                    Ok(list) => {
                        let count = list.len();
                        st.sticker_loaded = true;
                        let jobs: Vec<(String, String)> = list
                            .iter()
                            .map(|item| {
                                (
                                    item.url.clone(),
                                    item.preview_url.clone().unwrap_or_else(|| item.url.clone()),
                                )
                            })
                            .collect();
                        st.sticker_results = list;
                        st.sticker_status = if count == 0 {
                            Some(st.strings.emoji_sticker_no_results.to_string())
                        } else {
                            None
                        };
                        st.emit(&format!(
                            "VKBD sticker online results={count} provider={provider}"
                        ));
                        spawn_preview_workers(
                            st.gif_tx.clone(),
                            seq,
                            jobs,
                            std::sync::Arc::clone(&st.sticker_preview_cancel),
                            platform::gif::fetch_preview,
                            |seq, url, bytes| crate::app::GifEvent::StickerPreview {
                                seq,
                                url,
                                bytes,
                            },
                        );
                    }
                    Err(err) => {
                        let failed = st.strings.emoji_sticker_load_failed;
                        let msg = format!("{failed}: {err}");
                        st.sticker_status = Some(msg);
                        st.emit(&format!(
                            "VKBD sticker online failed error=\"{}\"",
                            crate::app::escape(&err)
                        ));
                    }
                }
                changed = true;
            }
            crate::app::GifEvent::StickerPreview { seq, url, bytes } => {
                if seq != st.sticker_seq
                    || st.sticker_previews.contains_key(&url)
                    || !st.sticker_results.iter().any(|item| item.url == url)
                {
                    continue;
                }
                if let Ok(texture) =
                    gtk4::gdk::Texture::from_bytes(&gtk4::glib::Bytes::from(bytes.as_slice()))
                {
                    // Cache the texture always, but only rebuild while the
                    // sticker tab is visible so background previews never
                    // rebuild the keyboard on other pages.
                    st.sticker_previews.insert(url, texture);
                    if matches!(st.emoji_view, EmojiView::Stickers) {
                        changed = true;
                    }
                }
            }
            crate::app::GifEvent::StickerPicked { url, result } => {
                st.sticker_pick_pending = false;
                match result {
                    Ok(()) => {
                        paste = true;
                        st.emit(&format!(
                            "VKBD sticker online copy ok url=\"{}\"",
                            crate::app::escape(&url)
                        ));
                    }
                    Err(err) => {
                        let failed = st.strings.emoji_sticker_failed;
                        st.set_status(failed);
                        if matches!(st.emoji_view, EmojiView::Stickers) && !st.sticker_pending {
                            st.sticker_status = Some(failed.to_string());
                            changed = true;
                        }
                        st.emit(&format!(
                            "VKBD sticker online copy failed error=\"{}\"",
                            crate::app::escape(&err)
                        ));
                    }
                }
            }
        }
    }
    drop(st);
    if paste {
        crate::edit::paste_copied_file(state);
    }
    if changed {
        crate::rows::request_rebuild(state);
    }
}
