//! kibo-inputsrc: Phase 0 spike for requirement S5 / IN-01..IN-07.
//!
//! Exit codes: 0 = done, 1 = unexpected error, 2 = capability unavailable here.

mod detect;
mod error;
mod sway;
mod text;
mod x11;

use clap::{Args, Parser, Subcommand};
use error::{EXIT_ERROR, EXIT_UNAVAILABLE, Unavailable};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "kibo-inputsrc",
    version,
    about = "Kibo Phase 0 input-source spike: read, switch and watch the active keyboard layout"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print environment facts and the adapter selected by capability rules
    Detect,
    /// Sway IPC adapter (swayipc crate)
    Sway(SwayArgs),
    /// X11 XKB adapter (x11rb XKB extension)
    X11(X11Args),
}

#[derive(Args)]
struct SwayArgs {
    /// Print keyboards, their active layout and configured layouts
    #[arg(long)]
    check: bool,
    /// Switch one keyboard to its next layout and verify by re-reading
    #[arg(long)]
    next: bool,
    /// Subscribe to Sway IPC input events and print layout changes
    #[arg(long)]
    watch: bool,
    /// Keyboard identifier for --next (default: first keyboard)
    #[arg(long)]
    identifier: Option<String>,
    /// Seconds to watch for events
    #[arg(long, default_value_t = 3)]
    seconds: u64,
}

#[derive(Args)]
struct X11Args {
    /// Print the active group and the configured XKB group names
    #[arg(long)]
    check: bool,
    /// Lock the core keyboard to the next XKB group and verify by re-reading
    #[arg(long)]
    next: bool,
    /// Select XKB StateNotify events and print group changes
    #[arg(long)]
    watch: bool,
    /// Seconds to watch for events
    #[arg(long, default_value_t = 3)]
    seconds: u64,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Detect => detect::run(),
        Command::Sway(args) => run_sway(args),
        Command::X11(args) => run_x11(args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            if let Some(unavailable) = err.downcast_ref::<Unavailable>() {
                println!(
                    "status=unavailable reason=\"{}\"",
                    text::quote(&unavailable.0)
                );
                ExitCode::from(EXIT_UNAVAILABLE)
            } else {
                eprintln!("error: {err:#}");
                ExitCode::from(EXIT_ERROR)
            }
        }
    }
}

fn run_sway(args: SwayArgs) -> anyhow::Result<()> {
    let selected = [args.check, args.next, args.watch]
        .iter()
        .filter(|flag| **flag)
        .count();
    if selected != 1 {
        anyhow::bail!("pass exactly one of --check, --next or --watch");
    }
    if args.check {
        return sway::check();
    }
    if args.next {
        return sway::next(args.identifier.as_deref());
    }
    sway::watch(args.seconds)
}

fn run_x11(args: X11Args) -> anyhow::Result<()> {
    let selected = [args.check, args.next, args.watch]
        .iter()
        .filter(|flag| **flag)
        .count();
    if selected != 1 {
        anyhow::bail!("pass exactly one of --check, --next or --watch");
    }
    if args.check {
        return x11::check();
    }
    if args.next {
        return x11::next();
    }
    x11::watch(args.seconds)
}
