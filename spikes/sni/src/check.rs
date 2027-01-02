//! Tray capability check: is a StatusNotifierWatcher host available?

use anyhow::{Context as _, Result, anyhow};
use zbus::OwnedVariant as OwnedValue;

use crate::watcher::{WATCHER_BUS_NAME, WATCHER_INTERFACE, WATCHER_PATH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayStatus {
    Supported,
    NoWatcher,
    NoHost,
}

impl TrayStatus {
    pub fn line(&self) -> String {
        match self {
            TrayStatus::Supported => {
                "tray: supported (StatusNotifierWatcher present, host registered)".into()
            }
            TrayStatus::NoWatcher => "tray: unsupported (no StatusNotifierWatcher)".into(),
            TrayStatus::NoHost => "tray: unsupported (no StatusNotifierHost)".into(),
        }
    }
}

/// Connect to the session bus and inspect the watcher.
pub fn check_tray() -> Result<TrayStatus> {
    let conn = futures_executor::block_on(zbus::Connection::session())
        .context("connect to the session D-Bus")?;

    let reply = futures_executor::block_on(conn.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "NameHasOwner",
        &(WATCHER_BUS_NAME,),
    ))
    .context("call org.freedesktop.DBus.NameHasOwner")?;
    let has_watcher: bool = reply
        .body()
        .deserialize()
        .context("decode NameHasOwner reply")?;
    if !has_watcher {
        return Ok(TrayStatus::NoWatcher);
    }

    let reply = futures_executor::block_on(conn.call_method(
        Some(WATCHER_BUS_NAME),
        WATCHER_PATH,
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &(WATCHER_INTERFACE, "IsStatusNotifierHostRegistered"),
    ))
    .map_err(|e| anyhow!("read watcher property: {e}"))?;
    let value: OwnedValue = reply
        .body()
        .deserialize()
        .context("decode property reply")?;
    let host_registered = bool::try_from(value).unwrap_or(false);
    Ok(if host_registered {
        TrayStatus::Supported
    } else {
        TrayStatus::NoHost
    })
}
