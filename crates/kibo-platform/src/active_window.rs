//! Focused application identity: `app_id` on Sway and `WM_CLASS` on X11.
//!
//! The identity is used by the external layout watcher, the window-identity
//! check for translation results and per-application rules. It is read on
//! demand (no background thread here); a missing or unknown window returns
//! `None` so callers never guess.

use std::cell::RefCell;

use swayipc::{Connection as SwayConnection, Node};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, Window};
use x11rb::rust_connection::RustConnection;

/// Identity of the focused application window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveWindow {
    /// Normalized application id: Wayland app_id or X11 WM_CLASS class name.
    pub app_id: String,
    /// Window title when the session exposes it (never logged by default).
    pub title: Option<String>,
}

fn env_nonempty(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|value| !value.is_empty())
}

fn sway_focused(node: &Node) -> Option<(String, Option<String>)> {
    if node.focused
        && let Some(app) = node
            .app_id
            .clone()
            .or_else(|| {
                node.window_properties
                    .as_ref()
                    .and_then(|p| p.class.clone())
            })
            .or_else(|| {
                node.window_properties
                    .as_ref()
                    .and_then(|p| p.instance.clone())
            })
        && !app.trim().is_empty()
    {
        return Some((app, node.name.clone()));
    }
    for child in node.nodes.iter().chain(node.floating_nodes.iter()) {
        if let Some(found) = sway_focused(child) {
            return Some(found);
        }
    }
    None
}

fn sway_active_window() -> Option<ActiveWindow> {
    thread_local! {
        static CACHE: RefCell<Option<SwayConnection>> = const { RefCell::new(None) };
    }
    CACHE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = SwayConnection::new().ok();
        }
        let tree = match slot.as_mut().and_then(|conn| conn.get_tree().ok()) {
            Some(tree) => tree,
            None => {
                *slot = None;
                return None;
            }
        };
        let (app_id, title) = sway_focused(&tree)?;
        Some(ActiveWindow {
            app_id: kibo_core::app_rules::normalize_app_id(&app_id),
            title,
        })
    })
}

/// One persistent X11 connection with the atoms needed on every watcher tick.
/// Reconnecting and interning atoms once per second was measurable idle CPU;
/// the connection is reopened only when a request fails.
struct X11ActiveCache {
    conn: RustConnection,
    root: Window,
    active_atom: u32,
    class_atom: u32,
}

fn x11_open_active_cache() -> Option<X11ActiveCache> {
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let active_atom = conn
        .intern_atom(false, b"_NET_ACTIVE_WINDOW")
        .ok()?
        .reply()
        .ok()?
        .atom;
    let class_atom = conn
        .intern_atom(false, b"WM_CLASS")
        .ok()?
        .reply()
        .ok()?
        .atom;
    Some(X11ActiveCache {
        conn,
        root,
        active_atom,
        class_atom,
    })
}

fn parse_wm_class(value: &[u8]) -> Option<String> {
    let parts: Vec<String> = value
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).trim().to_string())
        .filter(|part| !part.is_empty())
        .collect();
    parts.get(1).or_else(|| parts.first()).cloned()
}

fn x11_query_active(cache: &X11ActiveCache) -> Result<Option<ActiveWindow>, ()> {
    let reply = cache
        .conn
        .get_property(false, cache.root, cache.active_atom, AtomEnum::WINDOW, 0, 1)
        .map_err(|_| ())?
        .reply()
        .map_err(|_| ())?;
    let Some(window) = reply.value32().and_then(|mut values| values.next()) else {
        return Ok(None);
    };
    if window == 0 {
        return Ok(None);
    }
    let class_reply = cache
        .conn
        .get_property(false, window, cache.class_atom, AtomEnum::STRING, 0, 128)
        .map_err(|_| ())?
        .reply()
        .map_err(|_| ())?;
    let Some(app) = parse_wm_class(&class_reply.value) else {
        return Ok(None);
    };
    let name_reply = cache
        .conn
        .get_property(false, window, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 256)
        .map_err(|_| ())?
        .reply()
        .map_err(|_| ())?;
    let title = String::from_utf8_lossy(&name_reply.value)
        .trim()
        .to_string();
    Ok(Some(ActiveWindow {
        app_id: kibo_core::app_rules::normalize_app_id(&app),
        title: (!title.is_empty()).then_some(title),
    }))
}

fn x11_active_window() -> Option<ActiveWindow> {
    thread_local! {
        static CACHE: RefCell<Option<X11ActiveCache>> = const { RefCell::new(None) };
    }
    CACHE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = x11_open_active_cache();
        }
        let result = match slot.as_ref() {
            Some(cache) => x11_query_active(cache),
            None => Err(()),
        };
        match result {
            Ok(window) => window,
            Err(()) => {
                *slot = None;
                None
            }
        }
    })
}

/// Focused application window, or `None` when the session cannot report it.
pub fn active_window() -> Option<ActiveWindow> {
    if env_nonempty("SWAYSOCK").is_some() || env_nonempty("I3SOCK").is_some() {
        return sway_active_window();
    }
    if env_nonempty("DISPLAY").is_some() {
        return x11_active_window();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> &'static str {
        r#"{"x":0,"y":0,"width":100,"height":100}"#
    }

    fn node_json(id: i64, name: &str, kind: &str, focused: bool, children: &str) -> String {
        let r = rect();
        format!(
            r#"{{"id":{id},"name":"{name}","type":"{kind}","border":"normal","current_border_width":0,"layout":"splith","orientation":"vertical","percent":null,"rect":{r},"window_rect":{r},"deco_rect":{r},"geometry":{r},"urgent":false,"focused":{focused},"focus":[],"floating_nodes":[],"sticky":false,"nodes":[{children}]}}"#
        )
    }

    #[test]
    fn wm_class_prefers_the_class_name_and_skips_empty_parts() {
        assert_eq!(
            parse_wm_class(b"firefox\0Firefox\0").as_deref(),
            Some("Firefox")
        );
        assert_eq!(parse_wm_class(b"kitty\0").as_deref(), Some("kitty"));
        assert_eq!(parse_wm_class(b"\0\0").as_deref(), None);
    }

    #[test]
    fn focused_sway_node_wins_over_parent() {
        let child = node_json(2, "editor", "con", true, "").replace(
            r#""type":"con""#,
            r#""type":"con","app_id":"org.example.Editor""#,
        );
        let root = node_json(1, "root", "root", false, &child);
        let node: Node = serde_json::from_str(&root).expect("node json");
        let (app, title) = sway_focused(&node).expect("focused child");
        assert_eq!(app, "org.example.Editor");
        assert_eq!(title.as_deref(), Some("editor"));
    }

    #[test]
    fn xwayland_class_is_used_when_app_id_is_missing() {
        let window = node_json(3, "Firefox", "con", true, "").replace(
            r#""type":"con""#,
            r#""type":"con","window_properties":{"class":"firefox","instance":"Navigator","title":"Firefox","window_role":null,"window_type":null,"transient_for":null}"#,
        );
        let root = node_json(1, "root", "root", false, &window);
        let node: Node = serde_json::from_str(&root).expect("node json");
        let (app, _) = sway_focused(&node).expect("xwayland window");
        assert_eq!(kibo_core::app_rules::normalize_app_id(&app), "firefox");
    }
}
