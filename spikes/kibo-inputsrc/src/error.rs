use std::fmt;

/// Process exit code for an unexpected failure (I/O, protocol, bad usage).
pub const EXIT_ERROR: u8 = 1;
/// Process exit code when the capability is genuinely unavailable in this environment.
pub const EXIT_UNAVAILABLE: u8 = 2;

/// The requested capability or device is not available here.
///
/// This is distinct from an unexpected failure: a missing keyboard in a headless
/// compositor is an honest "unavailable", not a crash.
#[derive(Debug)]
pub struct Unavailable(pub String);

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unavailable {}
