//! `kibo emoji`: search emoji and kaomoji, favorites and skin tones (KBoard port K5).

use std::process::ExitCode;

use clap::Subcommand;
use kibo_core::digits::latin_digits;
use kibo_core::emoji::{EmojiPrefs, SEARCH_LIMIT, search, search_kaomoji};

#[derive(Debug, Subcommand)]
pub(crate) enum EmojiCommand {
    /// Search emoji in English or Arabic (empty query lists popular emoji)
    Search {
        /// Words to search for (Arabic or English)
        query: Vec<String>,
        /// Maximum number of results
        #[arg(long, default_value_t = 24)]
        limit: usize,
    },
    /// Search kaomoji by text or English keywords
    Kaomoji {
        /// Words to search for
        query: Vec<String>,
        /// Maximum number of results
        #[arg(long, default_value_t = 24)]
        limit: usize,
    },
    /// List recent emoji
    Recent,
    /// List favorite emoji
    Favorites,
    /// Add or remove an emoji from favorites
    Favorite {
        /// Emoji glyph
        glyph: String,
    },
    /// Choose a skin tone for an emoji (0 clears, 1 to 5 picks a variant)
    Skin {
        /// Emoji glyph (base form, for example 👍)
        glyph: String,
        /// Skin tone index
        index: usize,
    },
}

fn clean_limit(limit: usize) -> usize {
    limit.clamp(1, SEARCH_LIMIT)
}

pub(crate) fn run(command: EmojiCommand) -> ExitCode {
    match execute(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("kibo: {message}");
            ExitCode::from(1)
        }
    }
}

fn execute(command: EmojiCommand) -> Result<(), String> {
    match command {
        EmojiCommand::Search { query, limit } => {
            let query = latin_digits(&query.join(" "));
            let found = search(&query, clean_limit(limit));
            for entry in &found {
                println!("{}\t{}", entry.glyph, entry.name);
            }
            println!(
                "KIBO emoji query=\"{}\" results={}",
                query.replace('"', "'"),
                found.len()
            );
        }
        EmojiCommand::Kaomoji { query, limit } => {
            let query = latin_digits(&query.join(" "));
            let found = search_kaomoji(&query, clean_limit(limit));
            for (text, _) in &found {
                println!("{text}");
            }
            println!(
                "KIBO emoji kaomoji query=\"{}\" results={}",
                query.replace('"', "'"),
                found.len()
            );
        }
        EmojiCommand::Recent => {
            let prefs = EmojiPrefs::load();
            for glyph in &prefs.recent {
                println!("{}", latin_digits(&prefs.resolve(glyph)));
            }
            println!("KIBO emoji recent={}", prefs.recent.len());
        }
        EmojiCommand::Favorites => {
            let prefs = EmojiPrefs::load();
            for glyph in &prefs.favorites {
                println!("{}", latin_digits(&prefs.resolve(glyph)));
            }
            println!("KIBO emoji favorites={}", prefs.favorites.len());
        }
        EmojiCommand::Favorite { glyph } => {
            let glyph = latin_digits(glyph.trim());
            if glyph.is_empty() {
                return Err("emoji glyph is empty".to_string());
            }
            let mut prefs = EmojiPrefs::load();
            let now = prefs.toggle_favorite(&glyph);
            prefs
                .save()
                .then_some(())
                .ok_or_else(|| "cannot save emoji favorites".to_string())?;
            println!("KIBO emoji favorite glyph=\"{glyph}\" saved={now}");
        }
        EmojiCommand::Skin { glyph, index } => {
            let glyph = latin_digits(glyph.trim());
            if glyph.is_empty() {
                return Err("emoji glyph is empty".to_string());
            }
            let mut prefs = EmojiPrefs::load();
            if !prefs.set_skin(&glyph, index) {
                return Err(format!("emoji '{glyph}' has no skin tone {index}"));
            }
            prefs
                .save()
                .then_some(())
                .ok_or_else(|| "cannot save skin tone".to_string())?;
            println!(
                "KIBO emoji skin glyph=\"{glyph}\" resolved=\"{}\"",
                prefs.resolve(&glyph)
            );
        }
    }
    Ok(())
}
