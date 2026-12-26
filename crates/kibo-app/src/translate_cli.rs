//! `kibo translate`: translate text with the configured provider.

use std::io::Read;
use std::process::ExitCode;

use kibo_core::config::Config;
use kibo_platform::translate::{self, Request};

/// Parsed `kibo translate` options.
pub(crate) struct TranslateArgs {
    pub text: Vec<String>,
    pub to: Option<String>,
    pub from: Option<String>,
    pub provider: Option<String>,
    pub url: Option<String>,
    pub allow_network: bool,
    pub json: bool,
}

fn fail(message: impl std::fmt::Display) -> ExitCode {
    eprintln!("kibo translate: {message}");
    ExitCode::from(2)
}

fn input_text(parts: &[String]) -> Result<String, String> {
    if !parts.is_empty() {
        return Ok(parts.join(" "));
    }
    let mut buffer = String::new();
    std::io::stdin()
        .read_to_string(&mut buffer)
        .map_err(|err| format!("reading stdin: {err}"))?;
    Ok(buffer)
}

pub(crate) fn run(args: TranslateArgs) -> ExitCode {
    match run_inner(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => fail(err),
    }
}

fn run_inner(args: TranslateArgs) -> Result<(), String> {
    let config = Config::load();
    let tr = &config.translation;
    // Resolve and validate the provider before reading stdin, so a missing
    // provider or a bad URL fails at once instead of waiting on input.
    let provider_id = args
        .provider
        .clone()
        .or_else(|| tr.provider.clone())
        .ok_or_else(|| {
            "no translation provider configured; choose one with --provider \
             libretranslate --url http://127.0.0.1:5000 (self-hosted server) or \
             --provider mymemory (network, needs --allow-network), or set \
             translation.provider in config.json"
                .to_string()
        })?;
    let url = args.url.as_deref().or(tr.libretranslate_url.as_deref());
    let provider =
        translate::provider_from_config(&provider_id, url).map_err(|err| err.to_string())?;
    let text = input_text(&args.text)?;
    let target = args.to.clone().unwrap_or_else(|| tr.target.clone());
    let source = args.from.clone().or_else(|| {
        if tr.source.eq_ignore_ascii_case("auto") {
            None
        } else {
            Some(tr.source.clone())
        }
    });
    let consent = args.allow_network || tr.network_consent;
    let outcome = translate::run(Request {
        text: &text,
        source: source.as_deref(),
        target: &target,
        provider: provider.as_ref(),
        consent,
    })
    .map_err(|err| err.to_string())?;
    if args.json {
        let value = serde_json::json!({
            "text": outcome.text,
            "source": outcome.source.code,
            "target": outcome.target.code,
            "provider": outcome.provider,
        });
        println!("{value}");
    } else {
        println!("{}", outcome.text);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_text_joins_arguments() {
        let parts = vec!["hello".to_string(), "world".to_string()];
        assert_eq!(input_text(&parts).expect("text"), "hello world");
    }
}
