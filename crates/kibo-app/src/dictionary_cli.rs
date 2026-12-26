//! `kibo dictionary`: manage the local personal dictionary (WA-08).
//!
//! The dictionary is stored as one word per line in
//! `$XDG_DATA_HOME/kibo/dictionary.txt` and feeds the word-suggestion bar.
//! Only explicit commands change it; nothing is learned from typed text.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context as _, Result, bail};
use clap::Subcommand;
use kibo_core::dictionary::{Dictionary, dictionary_path};

#[derive(Debug, Subcommand)]
pub(crate) enum DictionaryCommand {
    /// List all personal dictionary words
    List,
    /// Add a word (Latin words are stored lowercase)
    Add {
        /// Word to add
        word: String,
    },
    /// Remove a word
    Remove {
        /// Word to remove
        word: String,
    },
    /// Merge words from a text file (one word per line)
    Import {
        /// File to read
        file: PathBuf,
    },
    /// Write all words to a text file
    Export {
        /// File to write
        file: PathBuf,
    },
    /// Remove all words
    Reset,
    /// Print the dictionary file path
    Path,
}

fn dictionary_file() -> Result<PathBuf> {
    dictionary_path().context("no data directory (HOME is not set)")
}

pub(crate) fn run(command: DictionaryCommand) -> ExitCode {
    match execute(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("kibo: {err:#}");
            ExitCode::from(1)
        }
    }
}

fn execute(command: DictionaryCommand) -> Result<()> {
    let path = dictionary_file()?;
    match command {
        DictionaryCommand::Path => {
            println!("{}", path.display());
            Ok(())
        }
        DictionaryCommand::List => {
            let dict = Dictionary::load(&path)?;
            for word in dict.words() {
                println!("{word}");
            }
            Ok(())
        }
        DictionaryCommand::Add { word } => {
            let mut dict = Dictionary::load(&path)?;
            let (word, added) = dict.add(&word)?;
            if added {
                dict.save(&path)?;
                println!("added: {word}");
            } else {
                println!("unchanged: {word}");
            }
            Ok(())
        }
        DictionaryCommand::Remove { word } => {
            let mut dict = Dictionary::load(&path)?;
            let (word, removed) = dict.remove(&word)?;
            if removed {
                dict.save(&path)?;
                println!("removed: {word}");
                Ok(())
            } else {
                bail!("not found: {word}")
            }
        }
        DictionaryCommand::Import { file } => {
            let text = std::fs::read_to_string(&file)
                .with_context(|| format!("read {}", file.display()))?;
            let mut dict = Dictionary::load(&path)?;
            let added = dict.import(&text)?;
            dict.save(&path)?;
            println!("imported: {added} new words (total {})", dict.len());
            Ok(())
        }
        DictionaryCommand::Export { file } => {
            let dict = Dictionary::load(&path)?;
            if let Some(parent) = file.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("create {}", parent.display()))?;
            }
            std::fs::write(&file, dict.to_text())
                .with_context(|| format!("write {}", file.display()))?;
            println!("exported: {} words to {}", dict.len(), file.display());
            Ok(())
        }
        DictionaryCommand::Reset => {
            let mut dict = Dictionary::load(&path)?;
            let count = dict.clear();
            dict.save(&path)?;
            println!("cleared: {count} words");
            Ok(())
        }
    }
}
