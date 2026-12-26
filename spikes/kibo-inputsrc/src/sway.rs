//! Sway IPC adapter (test S5, prompt section 3): read keyboards, switch the
//! active layout and observe external layout changes through IPC events.
//!
//! Sway's `get_inputs` exposes `xkb_active_layout_index`,
//! `xkb_active_layout_name` and `xkb_layout_names`. A switch is requested with
//! the official command `input <identifier> xkb_switch_layout next`; Sway then
//! emits an `input` event with change `xkb_layout` to subscribers.

use crate::error::Unavailable;
use crate::text::quote;
use anyhow::{Context, Result, anyhow};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use swayipc::{Connection, Event, EventType, Input, InputChange};

fn connect() -> Result<Connection> {
    Connection::new().context("cannot connect to Sway IPC (SWAYSOCK/I3SOCK is not usable)")
}

fn is_keyboard(input: &Input) -> bool {
    input.input_type == "keyboard"
}

fn change_name(change: InputChange) -> &'static str {
    match change {
        InputChange::Added => "added",
        InputChange::Removed => "removed",
        InputChange::XkbKeymap => "xkb_keymap",
        InputChange::XkbLayout => "xkb_layout",
        InputChange::LibinputConfig => "libinput_config",
        _ => "other",
    }
}

fn index_text(index: Option<i32>) -> String {
    index.map_or_else(|| "none".to_string(), |i| i.to_string())
}

fn print_keyboard(prefix: &str, kb: &Input) {
    println!(
        "{prefix} identifier=\"{}\" name=\"{}\" active_layout=\"{}\" active_index={} layouts=\"{}\"",
        quote(&kb.identifier),
        quote(&kb.name),
        quote(kb.xkb_active_layout_name.as_deref().unwrap_or("")),
        index_text(kb.xkb_active_layout_index),
        quote(&kb.xkb_layout_names.join("|")),
    );
}

/// Escape a keyboard identifier for use inside a double-quoted Sway command argument.
fn command_arg(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// `--check`: print every keyboard with its active and configured layouts.
pub fn check() -> Result<()> {
    let mut conn = connect()?;
    let sock = std::env::var("SWAYSOCK")
        .or_else(|_| std::env::var("I3SOCK"))
        .unwrap_or_default();
    let version = conn.get_version().context("sway get_version failed")?;
    println!(
        "adapter=sway sock=\"{}\" sway_version=\"{}\"",
        quote(&sock),
        quote(&version.human_readable)
    );
    let inputs = conn.get_inputs().context("sway get_inputs failed")?;
    let keyboards: Vec<&Input> = inputs.iter().filter(|kb| is_keyboard(kb)).collect();
    println!("status=supported keyboards={}", keyboards.len());
    for kb in &keyboards {
        print_keyboard("keyboard", kb);
    }
    if keyboards.is_empty() {
        println!(
            "note=\"no keyboard device is present; the read path works, layout switching needs a real keyboard\""
        );
    }
    Ok(())
}

/// `--next`: ask Sway to switch the chosen keyboard to its next layout, then
/// verify the result from the system state (Sway is the source of truth).
pub fn next(identifier: Option<&str>) -> Result<()> {
    let mut conn = connect()?;
    let inputs = conn.get_inputs().context("sway get_inputs failed")?;
    let keyboards: Vec<Input> = inputs.into_iter().filter(is_keyboard).collect();
    let keyboard = match identifier {
        Some(wanted) => keyboards
            .iter()
            .find(|kb| kb.identifier == wanted)
            .cloned()
            .ok_or_else(|| Unavailable(format!("no keyboard with identifier \"{wanted}\"")))?,
        None => keyboards.into_iter().next().ok_or_else(|| {
            Unavailable("no keyboard device is present; cannot switch the layout".to_string())
        })?,
    };
    let command = format!(
        "input \"{}\" xkb_switch_layout next",
        command_arg(&keyboard.identifier)
    );
    let outcomes = conn
        .run_command(&command)
        .with_context(|| format!("sway command failed: {command}"))?;
    let failures: Vec<String> = outcomes
        .into_iter()
        .filter_map(Result::err)
        .map(|err| err.to_string())
        .collect();
    if !failures.is_empty() {
        return Err(anyhow!(
            "sway rejected \"{command}\": {}",
            failures.join("; ")
        ));
    }
    let inputs_after = conn
        .get_inputs()
        .context("sway get_inputs after the switch failed")?;
    let after = inputs_after
        .into_iter()
        .find(|kb| kb.identifier == keyboard.identifier)
        .ok_or_else(|| {
            anyhow!(
                "keyboard \"{}\" disappeared after the switch command",
                keyboard.identifier
            )
        })?;
    let changed = after.xkb_active_layout_index != keyboard.xkb_active_layout_index;
    println!(
        "status=switched identifier=\"{}\" command=\"{}\" before={} after={} changed={} active_layout=\"{}\" configured_layouts=\"{}\"",
        quote(&keyboard.identifier),
        quote(&command),
        index_text(keyboard.xkb_active_layout_index),
        index_text(after.xkb_active_layout_index),
        changed,
        quote(after.xkb_active_layout_name.as_deref().unwrap_or("")),
        quote(&after.xkb_layout_names.join("|")),
    );
    Ok(())
}

/// `--watch`: subscribe to Sway IPC input events and print layout changes.
pub fn watch(seconds: u64) -> Result<()> {
    let conn = connect()?;
    let events = conn
        .subscribe([EventType::Input])
        .context("sway subscribe to input events failed")?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for event in events {
            match event {
                Ok(Event::Input(input_event)) => {
                    let kb = &input_event.input;
                    let line = format!(
                        "event change={} identifier=\"{}\" active_layout=\"{}\" active_index={} layouts=\"{}\"",
                        change_name(input_event.change),
                        quote(&kb.identifier),
                        quote(kb.xkb_active_layout_name.as_deref().unwrap_or("")),
                        index_text(kb.xkb_active_layout_index),
                        quote(&kb.xkb_layout_names.join("|")),
                    );
                    if tx.send(line).is_err() {
                        break;
                    }
                }
                Ok(_) => {}
                Err(err) => {
                    let _ = tx.send(format!("event error=\"{}\"", quote(&err.to_string())));
                    break;
                }
            }
        }
    });
    println!("status=watching adapter=sway seconds={seconds}");
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        match rx.recv_timeout(deadline.saturating_duration_since(now)) {
            Ok(line) => println!("{line}"),
            Err(mpsc::RecvTimeoutError::Timeout) => break,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                println!("status=stream-closed");
                break;
            }
        }
    }
    println!("status=watch-finished adapter=sway");
    Ok(())
}
