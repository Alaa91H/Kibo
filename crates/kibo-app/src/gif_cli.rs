//! `kibo gif search`: optional GIF search through KLIPY.
//!
//! Off by default. A search needs `gifs.enabled=true`, explicit network
//! consent (`gifs.network_consent=true` or `--consent`) and an API key
//! (`gifs.api_key` or `KIBO_KLIPY_KEY`). The key is never printed or logged.

use std::process::ExitCode;

use clap::Subcommand;
use kibo_core::config::Config;
use kibo_core::gif::{DEFAULT_ENDPOINT, GifPolicy, check_search};

#[derive(Debug, Subcommand)]
pub(crate) enum GifCommand {
    /// Search GIFs (prints title and URL; never prints the API key)
    Search {
        /// Words to search for
        query: Vec<String>,
        /// Maximum number of results (1 to 50)
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Consent to send this search to the GIF service (this call)
        #[arg(long)]
        consent: bool,
    },
}

pub(crate) fn run(command: GifCommand) -> ExitCode {
    match execute(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("kibo gif: {message}");
            ExitCode::from(1)
        }
    }
}

fn execute(command: GifCommand) -> Result<(), String> {
    let GifCommand::Search {
        query,
        limit,
        consent,
    } = command;
    let config = Config::load();
    // An API key from the environment is kept in memory only.
    let env_key = std::env::var("KIBO_KLIPY_KEY")
        .ok()
        .filter(|key| !key.trim().is_empty());
    let policy = GifPolicy {
        enabled: config.gifs.enabled,
        network_consent: config.gifs.network_consent || consent,
        api_key: config.gifs.api_key.clone().or(env_key),
    };
    check_search(&policy)?;
    let query = kibo_core::digits::latin_digits(&query.join(" "));
    let key = policy
        .api_key
        .as_deref()
        .ok_or_else(|| "no GIF API key configured".to_string())?;
    let endpoint = config.gifs.endpoint.as_deref().unwrap_or(DEFAULT_ENDPOINT);
    let results = kibo_platform::gif::search(endpoint, key, &query, limit)?;
    for result in &results {
        println!("{}\t{}", result.title, result.url);
    }
    println!("KIBO gif results={}", results.len());
    Ok(())
}
