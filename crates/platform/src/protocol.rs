//! Client bindings for `virtual_keyboard_unstable_v1`.
//!
//! `wayland-protocols` 0.32 (and the system package 1.45) no longer ship this
//! protocol, so the official XML from wlroots 0.17.1 is vendored in
//! `protocols/` and Rust bindings are generated from it with `wayland-scanner`.

pub mod client {
    #![allow(
        dead_code,
        non_camel_case_types,
        unused_unsafe,
        unused_variables,
        non_upper_case_globals,
        non_snake_case,
        unused_imports,
        missing_docs,
        clippy::all
    )]

    use wayland_backend;
    use wayland_client;
    use wayland_client::protocol::*;

    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("./protocols/virtual-keyboard-unstable-v1.xml");
    }
    use self::__interfaces::*;

    wayland_scanner::generate_client_code!("./protocols/virtual-keyboard-unstable-v1.xml");
}
