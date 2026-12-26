//! Kibo domain logic.
//!
//! * [`keys`]: keysym -> text resolution (KB-02, KB-04) and physical key rows.
//! * [`layout`]: keyboard rows built from the system XKB layout (KB-01).
//! * [`config`]: user configuration (`$XDG_CONFIG_HOME/kibo/config.json`).

pub mod config;
pub mod keys;
pub mod layout;
