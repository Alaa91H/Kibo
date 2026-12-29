//! User configuration stored in `$XDG_CONFIG_HOME/kibo/config.json`.

mod io;
mod parse;
mod types;
mod validate;

#[allow(unused_imports)]
pub(crate) use io::*;
#[allow(unused_imports)]
pub(crate) use parse::*;
pub use types::*;
pub use validate::{LANGUAGE_SYSTEM, UI_LANGUAGES, config_path, valid_hex_color};

#[cfg(test)]
mod tests;
