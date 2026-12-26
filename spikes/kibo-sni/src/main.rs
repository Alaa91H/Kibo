//! Kibo Phase 0 spike S8: tray icon via StatusNotifierItem (`ksni`).
//!
//! Modes:
//!   kibo-sni [--wait] [--event-log FILE]        run the tray item
//!   kibo-sni --check                            report tray capability, exit 0
//!   kibo-sni --mock-watcher [--run-for SECS]    mock watcher + tray in one process
//!   kibo-sni --self-test                        end-to-end check under dbus-run-session

mod check;
mod selftest;
mod tray;
mod watcher;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use clap::Parser;
use ksni::blocking::TrayMethods as _;

use crate::check::check_tray;
use crate::tray::KiboSpikeTray;

#[derive(Parser, Debug)]
#[command(
    name = "kibo-sni",
    about = "Kibo Phase 0 S8 tray spike (StatusNotifierItem via ksni)"
)]
struct Cli {
    /// Report tray capability and exit 0 (also when unsupported)
    #[arg(long)]
    check: bool,
    /// Serve a mock StatusNotifierWatcher and register the tray item against it
    #[arg(long)]
    mock_watcher: bool,
    /// Run the end-to-end self-test (must run on a private dbus-run-session bus)
    #[arg(long)]
    self_test: bool,
    /// Stay alive waiting for a watcher instead of exiting when none exists
    #[arg(long)]
    wait: bool,
    /// Exit after N seconds (for scripted runs)
    #[arg(long)]
    run_for: Option<u64>,
    /// Append tray action events to this file (one line per event)
    #[arg(long)]
    event_log: Option<PathBuf>,
}

fn main() {
    let cli = Cli::parse();
    let code = match run(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("kibo-sni: error: {err:#}");
            1
        }
    };
    std::process::exit(code);
}

fn run(cli: Cli) -> Result<i32> {
    if cli.self_test {
        selftest::run()?;
        return Ok(0);
    }
    if cli.check {
        let status = check_tray()?;
        println!("{}", status.line());
        return Ok(0);
    }

    let assume_available = cli.wait || cli.mock_watcher;
    let _watcher = if cli.mock_watcher {
        Some(watcher::start_mock_watcher().context("start mock StatusNotifierWatcher")?)
    } else {
        None
    };
    if cli.mock_watcher {
        println!(
            "mock-watcher: owned {WATCHER_NAME} (mock host, not a real panel)",
            WATCHER_NAME = watcher::WATCHER_BUS_NAME
        );
    }

    run_tray(cli.event_log, assume_available, cli.run_for)
}

fn run_tray(
    event_log: Option<PathBuf>,
    assume_available: bool,
    run_for: Option<u64>,
) -> Result<i32> {
    let quit = Arc::new(AtomicBool::new(false));
    let tray = KiboSpikeTray::new(quit.clone(), event_log);
    let spawned = if assume_available {
        tray.assume_sni_available(true).spawn()
    } else {
        tray.spawn()
    };

    let handle = match spawned {
        Ok(handle) => handle,
        Err(ksni::Error::NoWatcher) => {
            println!("tray: unsupported (no StatusNotifierWatcher)");
            return Ok(0);
        }
        Err(ksni::Error::NoHost) => {
            println!("tray: unsupported (no StatusNotifierHost)");
            return Ok(0);
        }
        Err(ksni::Error::Dbus(err)) => return Err(anyhow::anyhow!("session D-Bus error: {err}")),
        Err(other) => return Err(anyhow::anyhow!("ksni failed: {other}")),
    };

    println!(
        "tray: registered (StatusNotifierItem via ksni; mock data; AR/EN/DE/ZH sources are simulated)"
    );
    let start = Instant::now();
    loop {
        if quit.load(Ordering::Relaxed) {
            println!("tray: quit requested from menu");
            break;
        }
        if let Some(secs) = run_for
            && start.elapsed() >= Duration::from_secs(secs)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    handle.shutdown().wait();
    println!("tray: shutdown complete");
    Ok(0)
}
