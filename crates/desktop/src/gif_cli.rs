//! `kibo gif search`: GIF search through the configured provider.
//!
//! Needs `gifs.enabled=true` and network consent
//! (`gifs.network_consent=true` or `--consent`). The default provider,
//! gifs.so, and its GifSnap fallback are free and keyless; KLIPY and GIPHY
//! still need an API key (`gifs.api_key` or `KIBO_KLIPY_KEY`). The key is
//! never printed or logged.

use std::process::ExitCode;

use clap::Subcommand;
use domain::config::Config;
use domain::gif::{GifPolicy, check_search};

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
        provider: config.gifs.provider.clone(),
        api_key: config.gifs.api_key.clone().or(env_key),
    };
    check_search(&policy)?;
    let query = domain::digits::latin_digits(&query.join(" "));
    let key = policy.api_key.clone().unwrap_or_default();
    let outcome = platform::gif::search_gifs(
        &config.gifs.provider,
        config.gifs.endpoint.as_deref(),
        &key,
        &query,
        "",
        limit,
    );
    let results = outcome.result?;
    for result in &results {
        println!("{}\t{}", result.title, result.url);
    }
    println!("VKBD gif results={}", results.len());
    Ok(())
}
