//! Kibo Phase 0 spike S7: observe AT-SPI focus events on text fields.
//!
//! The watcher only asks the accessible source for its role and state flags
//! (editable, sensitive, showing). It never reads accessible names, text
//! contents or attributes, so it cannot leak what the user typed.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use async_io::Timer;
use atspi::connection::AccessibilityConnection;
use atspi::events::focus::FocusEvent;
use atspi::events::object::StateChangedEvent;
use atspi::proxy::accessible::ObjectRefExt;
use atspi::{Event, FocusEvents, ObjectEvents, ObjectRefOwned, Role, State, StateSet};
use clap::Parser;
use futures_lite::future;
use futures_lite::stream::StreamExt;

#[derive(Parser, Debug)]
#[command(name = "kibo-atspi", about = "Kibo Phase 0 AT-SPI focus watcher (S7)")]
struct Args {
    /// Watch focus events on the AT-SPI bus.
    #[arg(long)]
    watch: bool,
    /// How many seconds to watch before printing the summary.
    #[arg(long, default_value_t = 10)]
    seconds: u64,
    /// Print every received AT-SPI event, including ignored ones.
    #[arg(long)]
    debug: bool,
}

#[derive(Debug, Default)]
struct Stats {
    focus_gained: u32,
    focus_lost: u32,
    editable: u32,
    password: u32,
    aux_focus: u32,
    query_failures: u32,
    errors: u32,
}

#[derive(Debug)]
struct FieldInfo {
    role: Role,
    editable: bool,
    password: bool,
    sensitive: bool,
    showing: bool,
}

fn timestamp() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() % 86_400;
    let ms = now.subsec_millis();
    format!(
        "{:02}:{:02}:{:02}.{:03}Z",
        secs / 3600,
        (secs / 60) % 60,
        secs % 60,
        ms
    )
}

/// Query only role and state bits of the event source. No text is read.
async fn describe_source(
    conn: &AccessibilityConnection,
    item: &ObjectRefOwned,
) -> Result<FieldInfo, atspi::AtspiError> {
    let proxy = item.as_accessible_proxy(conn.connection()).await?;
    let role = proxy.get_role().await?;
    let states = proxy
        .get_state()
        .await
        .unwrap_or_else(|_| StateSet::empty());
    Ok(FieldInfo {
        role,
        editable: states.contains(State::Editable),
        password: role == Role::PasswordText,
        sensitive: states.contains(State::Sensitive),
        showing: states.contains(State::Showing),
    })
}

async fn on_state_changed(
    conn: &AccessibilityConnection,
    ev: &StateChangedEvent,
    stats: &mut Stats,
    debug: bool,
) {
    let bus = ev.item.name_as_str().unwrap_or("?");
    let path = ev.item.path_as_str();

    if ev.state != State::Focused {
        if debug {
            println!(
                "[{}] debug object:state-changed state={:?} enabled={} source={} {}",
                timestamp(),
                ev.state,
                ev.enabled,
                bus,
                path
            );
        }
        return;
    }

    if !ev.enabled {
        stats.focus_lost += 1;
        println!("[{}] FOCUS_LOST source={} {}", timestamp(), bus, path);
        return;
    }

    stats.focus_gained += 1;
    // GTK4 can emit the first focus event while the accessible object is still
    // being registered; retry briefly before reporting the role as unavailable.
    let mut info = None;
    let mut last_err = None;
    for attempt in 0..3 {
        match describe_source(conn, &ev.item).await {
            Ok(found) => {
                info = Some(found);
                break;
            }
            Err(err) => {
                last_err = Some(err);
                if attempt < 2 {
                    Timer::after(Duration::from_millis(80)).await;
                }
            }
        }
    }
    match info {
        Some(info) => {
            if info.editable {
                stats.editable += 1;
            }
            if info.password {
                stats.password += 1;
            }
            println!(
                "[{}] FOCUS role={} editable={} password={} sensitive={} showing={} source={} {}",
                timestamp(),
                info.role.name(),
                info.editable,
                info.password,
                info.sensitive,
                info.showing,
                bus,
                path
            );
        }
        None => {
            stats.query_failures += 1;
            let reason = last_err.map(|e| e.to_string()).unwrap_or_default();
            println!(
                "[{}] FOCUS role=unavailable editable=unknown password=unknown source={} {} ({})",
                timestamp(),
                bus,
                path,
                reason
            );
        }
    }
}

async fn run(args: Args) -> Result<()> {
    if !args.watch {
        bail!("nothing to do: pass --watch --seconds N");
    }

    let conn = AccessibilityConnection::new()
        .await
        .context("connect to the AT-SPI bus (is at-spi-bus-launcher running?)")?;
    conn.register_event::<StateChangedEvent>()
        .await
        .context("register object:state-changed events")?;
    conn.register_event::<FocusEvent>()
        .await
        .context("register focus: events")?;
    println!(
        "[{}] kibo-atspi: registered object:state-changed and focus:focus; watching {}s",
        timestamp(),
        args.seconds
    );

    let started = Instant::now();
    let deadline = started + Duration::from_secs(args.seconds);
    let mut stream = conn.event_stream();
    let mut stats = Stats::default();

    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        let item = future::or(stream.next(), async {
            Timer::after(remaining).await;
            None
        })
        .await;

        let Some(result) = item else {
            break;
        };
        match result {
            Ok(event) => match event {
                Event::Object(ObjectEvents::StateChanged(ev)) => {
                    on_state_changed(&conn, &ev, &mut stats, args.debug).await;
                }
                Event::Focus(FocusEvents::Focus(ev)) => {
                    if !ev.item.is_null() {
                        stats.aux_focus += 1;
                        if args.debug {
                            println!(
                                "[{}] debug focus:focus source={} {}",
                                timestamp(),
                                ev.item.name_as_str().unwrap_or("?"),
                                ev.item.path_as_str()
                            );
                        }
                    }
                }
                other => {
                    if args.debug {
                        println!("[{}] debug ignored event: {:?}", timestamp(), other);
                    }
                }
            },
            Err(err) => {
                stats.errors += 1;
                eprintln!("[{}] event stream error: {}", timestamp(), err);
            }
        }
    }

    println!(
        "SUMMARY focus_events={} focus_lost={} editable={} password={} aux_focus_events={} query_failures={} errors={} seconds={}",
        stats.focus_gained,
        stats.focus_lost,
        stats.editable,
        stats.password,
        stats.aux_focus,
        stats.query_failures,
        stats.errors,
        started.elapsed().as_secs()
    );
    Ok(())
}

fn main() -> Result<()> {
    let args = Args::parse();
    future::block_on(run(args))
}
