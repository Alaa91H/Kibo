//! Minimal in-process StatusNotifierWatcher mock (D-Bus).
//!
//! This is a test double for the KDE/GNOME panel watcher: it owns
//! `org.kde.StatusNotifierWatcher`, accepts `RegisterStatusNotifierItem` and
//! `RegisterStatusNotifierHost`, exposes the watcher properties and emits the
//! registration signals. It is not a tray host: it does not render anything.

use std::sync::{Arc, Mutex};

use anyhow::{Context as _, Result};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;

pub const WATCHER_BUS_NAME: &str = "org.kde.StatusNotifierWatcher";
pub const WATCHER_PATH: &str = "/StatusNotifierWatcher";
pub const WATCHER_INTERFACE: &str = "org.kde.StatusNotifierWatcher";

#[derive(Default)]
pub struct WatcherState {
    pub items: Vec<String>,
    pub hosts: Vec<String>,
    pub host_registered: bool,
}

pub struct MockWatcher {
    state: Arc<Mutex<WatcherState>>,
}

impl MockWatcher {
    pub fn new() -> Self {
        // The mock watcher and the tray share one process, so the mock counts
        // itself as a registered host (what a real panel does on startup).
        Self {
            state: Arc::new(Mutex::new(WatcherState {
                host_registered: true,
                hosts: vec!["kibo-mock-host".into()],
                items: Vec::new(),
            })),
        }
    }
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl MockWatcher {
    /// `service` is a bus name, or an object path starting with '/'.
    async fn register_status_notifier_item(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        service: &str,
    ) -> zbus::fdo::Result<()> {
        let sender = header.sender().map(|s| s.to_string());
        let entry = if service.starts_with('/') {
            let Some(sender) = sender else {
                return Err(zbus::fdo::Error::Failed(
                    "path registration without a sender".into(),
                ));
            };
            format!("{sender}{service}")
        } else {
            service.to_string()
        };
        {
            let mut state = self
                .state
                .lock()
                .map_err(|_| zbus::fdo::Error::Failed("watcher state lock poisoned".into()))?;
            if !state.items.iter().any(|item| item == &entry) {
                state.items.push(entry.clone());
            }
        }
        Self::status_notifier_item_registered(&emitter, &entry)
            .await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        Ok(())
    }

    async fn register_status_notifier_host(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        service: &str,
    ) -> zbus::fdo::Result<()> {
        let host = if service.starts_with('/') {
            let sender = header
                .sender()
                .map(|s| s.to_string())
                .unwrap_or_else(|| service.to_string());
            format!("{sender}{service}")
        } else {
            service.to_string()
        };
        {
            let mut state = self
                .state
                .lock()
                .map_err(|_| zbus::fdo::Error::Failed("watcher state lock poisoned".into()))?;
            if !state.hosts.iter().any(|h| h == &host) {
                state.hosts.push(host);
            }
            state.host_registered = true;
        }
        Self::status_notifier_host_registered(&emitter)
            .await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        Ok(())
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        self.state
            .lock()
            .map(|s| s.host_registered)
            .unwrap_or(false)
    }

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.state
            .lock()
            .map(|s| s.items.clone())
            .unwrap_or_default()
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_host_registered(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_host_unregistered(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

pub struct RunningWatcher {
    /// Kept alive for the process lifetime: dropping the connection would
    /// remove the well-known name and unregister the mock watcher.
    _connection: zbus::Connection,
}

/// Start the mock watcher on the session bus (blocking until the name is owned).
pub fn start_mock_watcher() -> Result<RunningWatcher> {
    let connection = futures_executor::block_on(async {
        zbus::connection::Builder::session()
            .name(WATCHER_BUS_NAME)
            .serve_at(WATCHER_PATH, MockWatcher::new())
            .build()
            .await
            .context("serve mock StatusNotifierWatcher")
    })?;
    Ok(RunningWatcher {
        _connection: connection,
    })
}
