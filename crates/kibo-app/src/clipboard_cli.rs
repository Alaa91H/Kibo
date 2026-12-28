//! `kibo clipboard`: manage the clipboard history (Phase 4, KBoard port K0).
//!
//! The store lives in `$XDG_DATA_HOME/kibo/clipboard.json` (owner-only, 0600,
//! encrypted with `clipboard.key`). Pinned items are always saved; unpinned
//! items are memory-only by default and `persist on` keeps them on disk. A
//! running keyboard reloads the file when the clipboard page opens and on
//! every new copy, so offline changes apply without a restart.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context as _, Result, bail};
use clap::Subcommand;
use kibo_core::clipboard_store::{ClipboardStore, clipboard_path};
use kibo_core::history::summarize;

#[derive(Debug, Subcommand)]
pub(crate) enum ClipboardCommand {
    /// List stored clipboard items (number, pin mark, preview)
    List,
    /// Add manual text as a pinned item
    Add {
        /// Text to keep
        text: String,
    },
    /// Pin an item by its number in `list`
    Pin {
        /// Item number (1-based)
        index: usize,
    },
    /// Unpin an item by its number in `list`
    Unpin {
        /// Item number (1-based)
        index: usize,
    },
    /// Delete an item by its number in `list`
    Delete {
        /// Item number (1-based)
        index: usize,
    },
    /// Delete several items at once by their numbers in `list`
    DeleteMany {
        /// Item numbers (1-based)
        #[arg(required = true)]
        indices: Vec<usize>,
    },
    /// Show one page of the history (on-demand loading for large histories)
    Page {
        /// Number of matching items to skip
        #[arg(long, default_value_t = 0)]
        offset: usize,
        /// Maximum items to show
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Filter: all, text, links or otp
        #[arg(long)]
        filter: Option<String>,
        /// Case-insensitive text to find
        #[arg(long)]
        query: Option<String>,
    },
    /// Delete every unpinned item (pinned items stay)
    ClearUnpinned,
    /// List items that contain the query text
    Search {
        /// Text to find (case-insensitive)
        query: String,
    },
    /// Write the history to a JSON file
    Export {
        /// File to write
        file: PathBuf,
    },
    /// Merge a JSON store or a one-item-per-line text file into the history
    Import {
        /// File to read
        file: PathBuf,
    },
    /// Set automatic expiry for unpinned items in days (0 turns it off)
    Expiry {
        /// Days before an unpinned item expires; 0 keeps items forever
        days: u32,
    },
    /// Pause watching (on) or resume (off)
    Pause {
        /// on or off
        state: String,
    },
    /// Keep unpinned items on disk (on) or in memory only (off)
    Persist {
        /// on or off
        state: String,
    },
    /// Print the history file path
    Path,
    /// Inspect text and print its clipboard kind (link, otp, email, phone, text)
    Detect {
        /// Text to inspect
        text: String,
    },
}

fn store_path() -> Result<PathBuf> {
    clipboard_path().context("no data directory (HOME is not set)")
}

fn print_items(store: &ClipboardStore, indices: &[usize]) {
    for &index in indices {
        if let Some(item) = store.items.get(index) {
            let mark = if item.pinned { "[pin] " } else { "" };
            println!("{}. {mark}{}", index + 1, summarize(&item.text, 60));
        }
    }
}

fn one_based(index: usize) -> Result<usize> {
    index
        .checked_sub(1)
        .ok_or_else(|| anyhow::anyhow!("item numbers start at 1"))
}

pub(crate) fn run(command: ClipboardCommand) -> ExitCode {
    match execute(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("kibo: {err:#}");
            ExitCode::from(1)
        }
    }
}

fn execute(command: ClipboardCommand) -> Result<()> {
    let path = store_path()?;
    let mut store = ClipboardStore::load(&path);
    match command {
        ClipboardCommand::Path => {
            println!("{}", path.display());
            Ok(())
        }
        ClipboardCommand::List => {
            let indices: Vec<usize> = (0..store.len()).collect();
            print_items(&store, &indices);
            if store.paused {
                println!("(paused)");
            }
            if store.persist_unpinned {
                println!("(unpinned items saved)");
            } else {
                println!("(unpinned items stay in memory)");
            }
            if store.expiry_days > 0 {
                println!("(expiry {} days)", store.expiry_days);
            }
            Ok(())
        }
        ClipboardCommand::Add { text } => {
            if !store.add_pinned(&text) {
                bail!("text is empty");
            }
            store.save(&path)?;
            println!("KIBO clipboard added pinned=true entries={}", store.len());
            Ok(())
        }
        ClipboardCommand::Pin { index } => {
            let index = one_based(index)?;
            if !store.set_pinned(index, true) {
                bail!("no clipboard item with number {}", index + 1);
            }
            store.save(&path)?;
            println!(
                "KIBO clipboard pinned=true number={} entries={}",
                index + 1,
                store.len()
            );
            Ok(())
        }
        ClipboardCommand::Unpin { index } => {
            let index = one_based(index)?;
            if !store.set_pinned(index, false) {
                bail!("no clipboard item with number {}", index + 1);
            }
            store.save(&path)?;
            println!(
                "KIBO clipboard pinned=false number={} entries={}",
                index + 1,
                store.len()
            );
            Ok(())
        }
        ClipboardCommand::Delete { index } => {
            let index = one_based(index)?;
            if store.delete(index).is_none() {
                bail!("no clipboard item with number {}", index + 1);
            }
            store.save(&path)?;
            println!("KIBO clipboard deleted=true entries={}", store.len());
            Ok(())
        }
        ClipboardCommand::DeleteMany { indices } => {
            let mut zero_based = Vec::with_capacity(indices.len());
            for index in indices {
                zero_based.push(one_based(index)?);
            }
            let removed = store.delete_many(&zero_based);
            if removed == 0 {
                bail!("no clipboard item with those numbers");
            }
            store.save(&path)?;
            println!(
                "KIBO clipboard deleted_many={removed} entries={}",
                store.len()
            );
            Ok(())
        }
        ClipboardCommand::Page {
            offset,
            limit,
            filter,
            query,
        } => {
            let filter = match filter.as_deref() {
                None => kibo_core::clipboard_detect::ClipFilter::All,
                Some(name) => match kibo_core::clipboard_detect::ClipFilter::from_name(name) {
                    Some(filter) => filter,
                    None => bail!("invalid filter '{name}' (use all, text, links or otp)"),
                },
            };
            let query = query.unwrap_or_default();
            let (total, page) = store.page(filter, &query, offset, limit);
            for (position, item) in page.iter().enumerate() {
                let mark = if item.pinned { "[pin] " } else { "" };
                println!(
                    "{}. {mark}{}",
                    offset + position + 1,
                    summarize(&item.text, 60)
                );
            }
            println!(
                "KIBO clipboard page total={total} offset={offset} shown={} filter={}",
                page.len(),
                filter.name()
            );
            Ok(())
        }
        ClipboardCommand::ClearUnpinned => {
            let removed = store.clear_unpinned();
            store.save(&path)?;
            println!(
                "KIBO clipboard cleared_unpinned={removed} entries={}",
                store.len()
            );
            Ok(())
        }
        ClipboardCommand::Search { query } => {
            let indices = store.search(&query);
            print_items(&store, &indices);
            Ok(())
        }
        ClipboardCommand::Export { file } => {
            store.export(&file)?;
            println!(
                "KIBO clipboard exported={} file=\"{}\"",
                store.len(),
                file.display()
            );
            Ok(())
        }
        ClipboardCommand::Import { file } => {
            let changed = store.import(&file)?;
            store.save(&path)?;
            println!("KIBO clipboard imported={changed} entries={}", store.len());
            Ok(())
        }
        ClipboardCommand::Expiry { days } => {
            let removed = store.set_expiry(days);
            store.save(&path)?;
            println!(
                "KIBO clipboard expiry_days={days} expired={removed} entries={}",
                store.len()
            );
            Ok(())
        }
        ClipboardCommand::Pause { state } => {
            let paused = match state.as_str() {
                "on" | "true" | "1" => true,
                "off" | "false" | "0" => false,
                other => bail!("invalid pause state '{other}' (use on or off)"),
            };
            store.paused = paused;
            store.save(&path)?;
            println!("KIBO clipboard paused={paused}");
            Ok(())
        }
        ClipboardCommand::Detect { text } => {
            // Fixed digits rule (ADR-0015): inspect the Latin-digit form.
            let text = kibo_core::digits::latin_digits(&text);
            let det = kibo_core::clipboard_detect::detect(&text);
            let kind = match det.kind {
                kibo_core::clipboard_detect::ClipKind::Text => "text",
                kibo_core::clipboard_detect::ClipKind::Link => "link",
                kibo_core::clipboard_detect::ClipKind::Otp => "otp",
                kibo_core::clipboard_detect::ClipKind::Email => "email",
                kibo_core::clipboard_detect::ClipKind::Phone => "phone",
            };
            println!(
                "KIBO clipboard kind={kind} host=\"{}\" digits=\"{}\" badge=\"{}\"",
                kibo_core::digits::latin_digits(det.host.as_deref().unwrap_or("")),
                kibo_core::digits::latin_digits(det.digits.as_deref().unwrap_or("")),
                kibo_core::clipboard_detect::badge(&det).unwrap_or_default()
            );
            Ok(())
        }
        ClipboardCommand::Persist { state } => {
            let persist = match state.as_str() {
                "on" | "true" | "1" => true,
                "off" | "false" | "0" => false,
                other => bail!("invalid persist state '{other}' (use on or off)"),
            };
            store.persist_unpinned = persist;
            store.save(&path)?;
            println!(
                "KIBO clipboard persist_unpinned={} entries={}",
                u8::from(persist),
                store.disk_len()
            );
            Ok(())
        }
    }
}
