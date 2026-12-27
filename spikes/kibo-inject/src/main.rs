//! CLI for the Kibo Phase 0 injection spike.

use std::time::Duration;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use kibo_inject::keymap::LayoutKeymap;
use kibo_inject::text_for_keysym;
use kibo_inject::vkbd::Vkbd;
use kibo_inject::xtest::Xtest;
use xkbcommon::xkb;

#[derive(Parser)]
#[command(name = "kibo-inject", about = "Kibo Phase 0 key injection spike")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Inject text through zwp_virtual_keyboard_v1 with a temporary Unicode keymap.
    VkbdText {
        #[arg(long)]
        text: String,
        #[arg(long, default_value_t = 8)]
        delay_ms: u64,
    },
    /// Keep one persistent virtual keyboard and read commands from stdin.
    /// Commands: `text <string>`, `raw <layout> <keysym> [shift]`,
    /// `key <layout> <keysym> [shift]`, `quit`.
    VkbdServe {
        #[arg(long, default_value_t = 8)]
        delay_ms: u64,
    },
    /// Type the raw key of a layout through zwp_virtual_keyboard_v1.
    VkbdKey {
        #[arg(long)]
        layout: String,
        #[arg(long, default_value = "")]
        variant: String,
        #[arg(long)]
        keysym: String,
        #[arg(long)]
        shift: bool,
        /// Inject exactly what the layout key produces (no lam-alef decomposition).
        #[arg(long)]
        raw: bool,
        #[arg(long, default_value_t = 8)]
        delay_ms: u64,
    },
    /// Inject text through XTest (X11).
    XtestText {
        #[arg(long)]
        text: String,
        #[arg(long, default_value_t = 60)]
        delay_ms: u64,
    },
    /// Type the raw key of a layout through XTest (X11).
    XtestKey {
        #[arg(long)]
        layout: String,
        #[arg(long, default_value = "")]
        variant: String,
        #[arg(long)]
        keysym: String,
        #[arg(long)]
        shift: bool,
    },
    /// Click or drag with a wlr virtual pointer (headless test helper).
    PointerClick {
        #[arg(long)]
        x: i32,
        #[arg(long)]
        y: i32,
        #[arg(long, default_value_t = 1280)]
        screen_width: u32,
        #[arg(long, default_value_t = 720)]
        screen_height: u32,
    },
    /// Press and hold the left button at one point (long-press helper).
    PointerHold {
        #[arg(long)]
        x: i32,
        #[arg(long)]
        y: i32,
        #[arg(long, default_value_t = 600)]
        ms: u64,
        #[arg(long, default_value_t = 1280)]
        screen_width: u32,
        #[arg(long, default_value_t = 720)]
        screen_height: u32,
    },
    /// Drag from one point to another with the wlr virtual pointer.
    PointerDrag {
        #[arg(long)]
        x1: i32,
        #[arg(long)]
        y1: i32,
        #[arg(long)]
        x2: i32,
        #[arg(long)]
        y2: i32,
        #[arg(long, default_value_t = 1280)]
        screen_width: u32,
        #[arg(long, default_value_t = 720)]
        screen_height: u32,
    },
    /// Inspect a layout key without injecting anything.
    Info {
        #[arg(long)]
        layout: String,
        #[arg(long, default_value = "")]
        variant: String,
        #[arg(long)]
        keysym: String,
        #[arg(long)]
        shift: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let delay = |ms: u64| Duration::from_millis(ms);
    match cli.command {
        Command::VkbdText { text, delay_ms } => {
            let mut vkbd = Vkbd::connect()?;
            vkbd.type_text(&text, delay(delay_ms))
                .context("virtual keyboard text injection failed")?;
            println!(
                "inject backend=vkbd mode=text chars={} codepoints={}",
                text.chars().count(),
                codepoints(&text)
            );
        }
        Command::VkbdServe { delay_ms } => {
            serve_vkbd(delay(delay_ms))?;
        }
        Command::VkbdKey {
            layout,
            variant,
            keysym,
            shift,
            raw,
            delay_ms,
        } => {
            let mut vkbd = Vkbd::connect()?;
            if raw {
                let (raw_sym, _) =
                    vkbd.type_layout_key(&layout, &variant, &keysym, shift, delay(delay_ms))?;
                println!(
                    "inject backend=vkbd mode=raw keysym={keysym} raw={raw_sym:#x} layout={layout}"
                );
            } else {
                let sym = xkb::keysym_from_name(&keysym, xkb::KEYSYM_NO_FLAGS);
                if sym == xkb::Keysym::new(0) {
                    anyhow::bail!("unknown keysym name '{keysym}'");
                }
                let text = text_for_keysym(sym)
                    .with_context(|| format!("keysym '{keysym}' produces no text"))?;
                vkbd.type_text(&text, delay(delay_ms))
                    .context("virtual keyboard text injection failed")?;
                println!(
                    "inject backend=vkbd mode=text keysym={keysym} raw={:#x} produced=\"{text}\" codepoints={} layout={layout}",
                    sym.raw(),
                    codepoints(&text)
                );
            }
        }
        Command::XtestText { text, delay_ms } => {
            let mut xtest = Xtest::connect()?;
            xtest
                .type_text(&text, delay(delay_ms))
                .context("XTest text injection failed")?;
            println!(
                "inject backend=xtest mode=text chars={} codepoints={}",
                text.chars().count(),
                codepoints(&text)
            );
        }
        Command::XtestKey {
            layout,
            variant,
            keysym,
            shift,
        } => {
            let mut xtest = Xtest::connect()?;
            let raw_sym = xtest.type_layout_key(&layout, &variant, &keysym, shift)?;
            println!(
                "inject backend=xtest mode=raw keysym={keysym} raw={raw_sym:#x} layout={layout}"
            );
        }
        Command::PointerClick {
            x,
            y,
            screen_width,
            screen_height,
        } => {
            let mut pointer =
                kibo_inject::vptr::VirtualPointer::connect(screen_width, screen_height)?;
            pointer.click_at(x, y)?;
            println!("pointer click x={x} y={y} screen={screen_width}x{screen_height}");
        }
        Command::PointerHold {
            x,
            y,
            ms,
            screen_width,
            screen_height,
        } => {
            let mut pointer =
                kibo_inject::vptr::VirtualPointer::connect(screen_width, screen_height)?;
            pointer.hold_at(x, y, ms)?;
            println!("pointer hold x={x} y={y} ms={ms} screen={screen_width}x{screen_height}");
        }
        Command::PointerDrag {
            x1,
            y1,
            x2,
            y2,
            screen_width,
            screen_height,
        } => {
            let mut pointer =
                kibo_inject::vptr::VirtualPointer::connect(screen_width, screen_height)?;
            pointer.drag((x1, y1), (x2, y2), 8)?;
            println!(
                "pointer drag from=({x1},{y1}) to=({x2},{y2}) screen={screen_width}x{screen_height}"
            );
        }
        Command::Info {
            layout,
            variant,
            keysym,
            shift,
        } => {
            let keymap = LayoutKeymap::load(&layout, &variant)?;
            let (sym, xkb_keycode) = keymap
                .find_keysym_name(&keysym, shift)
                .with_context(|| format!("keysym '{keysym}' not found on layout '{layout}'"))?;
            let text = text_for_keysym(sym);
            println!(
                "info layout={layout} keysym={keysym} raw={:#x} xkb_keycode={xkb_keycode} evdev={} produced_text={:?} codepoints={}",
                sym.raw(),
                xkb_keycode - 8,
                text,
                text.as_deref().map(codepoints).unwrap_or_default()
            );
        }
    }
    Ok(())
}

/// Persistent virtual keyboard: one Wayland connection for many commands.
fn serve_vkbd(delay: Duration) -> Result<()> {
    use std::io::{BufRead, Write};

    let mut vkbd = Vkbd::connect()?;
    println!("serve ready backend=vkbd");
    let _ = std::io::stdout().flush();
    let stdin = std::io::stdin();
    let mut seq = 0u32;
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(_) => break,
        };
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            continue;
        }
        seq += 1;
        let (cmd, rest) = match line.split_once(' ') {
            Some((cmd, rest)) => (cmd, rest),
            None => (line, ""),
        };
        let result: Result<String> = match cmd {
            "quit" => {
                println!("serve bye");
                break;
            }
            "text" => vkbd.type_text(rest, delay).map(|()| {
                format!(
                    "chars={} codepoints={}",
                    rest.chars().count(),
                    codepoints(rest)
                )
            }),
            "raw" | "key" => {
                let mut parts = rest.split_whitespace();
                let layout = parts
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("missing layout"))?;
                let keysym = parts
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("missing keysym"))?;
                let shift = matches!(parts.next(), Some("shift") | Some("--shift"));
                if cmd == "raw" {
                    vkbd.type_layout_key(layout, "", keysym, shift, delay)
                        .map(|(raw, _)| format!("raw={raw:#x}"))
                } else {
                    let sym = xkb::keysym_from_name(keysym, xkb::KEYSYM_NO_FLAGS);
                    if sym == xkb::Keysym::new(0) {
                        Err(anyhow::anyhow!("unknown keysym name '{keysym}'"))
                    } else {
                        match text_for_keysym(sym) {
                            Some(text) => vkbd.type_text(&text, delay).map(|()| {
                                format!(
                                    "raw={:#x} produced=\"{text}\" codepoints={}",
                                    sym.raw(),
                                    codepoints(&text)
                                )
                            }),
                            None => Err(anyhow::anyhow!("keysym '{keysym}' produces no text")),
                        }
                    }
                }
            }
            _ => Err(anyhow::anyhow!("unknown command '{cmd}'")),
        };
        match result {
            Ok(info) => println!("serve ok {seq} {cmd} {info}"),
            Err(err) => println!("serve error {seq} {cmd} {err:#}"),
        }
        let _ = std::io::stdout().flush();
    }
    Ok(())
}

fn codepoints(text: &str) -> String {
    text.chars()
        .map(|ch| format!("U+{:04X}", ch as u32))
        .collect::<Vec<_>>()
        .join(",")
}
