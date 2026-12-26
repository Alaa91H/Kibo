//! Adapter selection from capability signals (prompt section 3.2 / IN-06).
//!
//! Capability first: an explicit Sway socket wins, then session/display facts.
//! Adapters that are not implemented in the Phase 0 spike are reported as
//! unsupported with the reason, never faked.

use crate::text::quote;
use anyhow::Result;

fn env_nonempty(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|value| !value.is_empty())
}

pub fn run() -> Result<()> {
    let sway_sock = env_nonempty("SWAYSOCK").or_else(|| env_nonempty("I3SOCK"));
    let hyprland = env_nonempty("HYPRLAND_INSTANCE_SIGNATURE");
    let wayland = env_nonempty("WAYLAND_DISPLAY");
    let display = env_nonempty("DISPLAY");
    let session_type = env_nonempty("XDG_SESSION_TYPE");
    let desktop = env_nonempty("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let desktop_upper = desktop.to_ascii_uppercase();

    println!(
        "env session_type=\"{}\" desktop=\"{}\" wayland_display=\"{}\" display=\"{}\" sway_sock=\"{}\" hyprland=\"{}\"",
        quote(session_type.as_deref().unwrap_or("")),
        quote(&desktop),
        quote(wayland.as_deref().unwrap_or("")),
        quote(display.as_deref().unwrap_or("")),
        quote(sway_sock.as_deref().unwrap_or("")),
        quote(hyprland.as_deref().unwrap_or("")),
    );

    let (adapter, status, reason) = if sway_sock.is_some() {
        (
            "sway",
            "supported",
            "SWAYSOCK/I3SOCK is set; Sway IPC exposes keyboard layouts",
        )
    } else if hyprland.is_some() {
        (
            "none",
            "unsupported",
            "Hyprland IPC adapter is not implemented in the Phase 0 spike",
        )
    } else if desktop_upper.contains("KDE") {
        (
            "none",
            "unsupported",
            "KDE org.kde.keyboard adapter is not implemented in the Phase 0 spike",
        )
    } else if desktop_upper.contains("GNOME") {
        (
            "none",
            "unsupported",
            "GNOME exposes no public layout API without a Shell extension (prompt section 3)",
        )
    } else if display.is_some() && (session_type.as_deref() == Some("x11") || wayland.is_none()) {
        (
            "x11",
            "supported",
            "DISPLAY is set and this is not a Wayland session; XKB groups are used",
        )
    } else if wayland.is_some() {
        (
            "none",
            "unsupported",
            "generic Wayland compositor without a supported input-source adapter",
        )
    } else {
        (
            "none",
            "unsupported",
            "no SWAYSOCK, DISPLAY or WAYLAND_DISPLAY found",
        )
    };
    println!(
        "adapter={adapter} status={status} reason=\"{}\"",
        quote(reason)
    );
    Ok(())
}
