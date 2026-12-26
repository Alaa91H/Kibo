//! Kibo Phase 0 spike S6: watch clipboard changes without focus.
//!
//! Subcommands:
//!   kibo-clip watch --seconds N      Wayland data-control (zwlr_data_control_manager_v1)
//!   kibo-clip x11-watch --seconds N  X11 XFixes (CLIPBOARD)

mod wayland;
mod x11;

use std::process::ExitCode;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "kibo-clip",
    version,
    about = "Kibo Phase 0 clipboard watcher spike (no focus required)"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Watch the Wayland clipboard through data-control (wlr-data-control).
    Watch {
        /// How long to watch, in seconds.
        #[arg(long, default_value_t = 5)]
        seconds: u64,
    },
    /// Watch the X11 CLIPBOARD selection through XFixes.
    X11Watch {
        /// How long to watch, in seconds.
        #[arg(long, default_value_t = 5)]
        seconds: u64,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result: Result<bool> = match cli.command {
        Command::Watch { seconds } => run_wayland(seconds),
        Command::X11Watch { seconds } => run_x11(seconds),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(3),
        Err(err) => {
            eprintln!("kibo-clip: error: {err:#}");
            ExitCode::from(1)
        }
    }
}

fn run_wayland(seconds: u64) -> Result<bool> {
    match wayland::watch(seconds, false)? {
        Some(summary) => {
            println!(
                "watcher-summary: selections={} elapsed={:.2}s",
                summary.selections, summary.seconds
            );
            println!("clipboard-watch: supported (wlr-data-control)");
            Ok(true)
        }
        None => {
            eprintln!(
                "clipboard-watch: unsupported — this Wayland compositor does not expose \
                 zwlr_data_control_manager_v1 or ext_data_control_manager_v1"
            );
            Ok(false)
        }
    }
}

fn run_x11(seconds: u64) -> Result<bool> {
    if !x11::probe()? {
        eprintln!("clipboard-watch: unsupported — the X server has no XFIXES extension");
        return Ok(false);
    }
    let summary = x11::watch(seconds, false)?;
    println!(
        "watcher-summary: selections={} elapsed={:.2}s",
        summary.selections, summary.seconds
    );
    println!("clipboard-watch: supported (x11-xfixes)");
    Ok(true)
}
