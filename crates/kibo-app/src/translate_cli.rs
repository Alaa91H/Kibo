//! `kibo translate`: translate text with the configured provider.

use std::io::Read;
use std::process::ExitCode;

use kibo_core::config::Config;
use kibo_core::translate_ext::{LanguageFavorites, search_languages};
use kibo_platform::translate::{self, Request};

/// Parsed `kibo translate` options.
pub(crate) struct TranslateArgs {
    pub text: Vec<String>,
    pub to: Option<String>,
    pub from: Option<String>,
    pub provider: Option<String>,
    pub url: Option<String>,
    pub list_providers: bool,
    pub check_provider: bool,
    pub allow_network: bool,
    pub json: bool,
    pub search_languages: Option<String>,
    pub favorite: Option<String>,
}

/// One line of `--list-providers`: id, display name and whether a server URL
/// is required.
fn provider_list_line(info: &kibo_core::translate::ProviderInfo) -> String {
    format!(
        "{}\t{}\t{}",
        info.id,
        info.name,
        if info.needs_url {
            "needs-url"
        } else {
            "keyless"
        }
    )
}

/// One line of `--check-provider`; error details stay on the same line.
fn availability_line(id: &str, result: &Result<(), String>) -> String {
    match result {
        Ok(()) => format!("{id}\tavailable"),
        Err(err) => {
            let detail: String = err
                .chars()
                .map(|ch| if ch.is_whitespace() { ' ' } else { ch })
                .filter(|ch| !ch.is_control())
                .collect();
            let detail = detail.trim();
            let clipped: String = if detail.chars().count() <= 140 {
                detail.to_string()
            } else {
                let mut out: String = detail.chars().take(139).collect();
                out.push('…');
                out
            };
            format!("{id}\tunavailable\t{clipped}")
        }
    }
}

/// Normalize a CLI `--provider` value the same way for normal translation and
/// availability checks (trimmed, lowercase).
fn normalize_provider(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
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
    // Language helpers do not need a provider or any text.
    if let Some(query) = &args.search_languages {
        let found = search_languages(query);
        for lang in &found {
            println!("{}\t{}", lang.code, lang.name_en);
        }
        println!("KIBO translate languages results={}", found.len());
        return Ok(());
    }
    if let Some(code) = &args.favorite {
        let mut favorites = LanguageFavorites::load();
        let Some(on) = favorites.toggle(code) else {
            return Err(format!("unknown language code '{code}'"));
        };
        let saved = favorites.save();
        println!(
            "KIBO translate favorite code={} on={} saved={}",
            code.trim().to_ascii_lowercase(),
            on,
            saved
        );
        return Ok(());
    }
    if args.list_providers {
        for info in kibo_core::translate::PROVIDERS {
            println!("{}", provider_list_line(info));
        }
        println!(
            "KIBO translate providers count={}",
            kibo_core::translate::PROVIDERS.len()
        );
        return Ok(());
    }
    let config = Config::load();
    let tr = &config.translation;
    if args.check_provider {
        let ids: Vec<&str> = match args.provider.as_deref() {
            Some(id) => {
                let id = normalize_provider(id);
                let Some(info) = kibo_core::translate::provider_info(&id) else {
                    return Err(format!(
                        "unknown translation provider '{id}' (available: {})",
                        kibo_core::translate::PROVIDER_IDS.join(", ")
                    ));
                };
                vec![info.id]
            }
            None => kibo_core::translate::PROVIDER_IDS.to_vec(),
        };
        let single = args.provider.is_some();
        let mut available = 0usize;
        let mut failures = 0usize;
        for id in &ids {
            let result = translate::provider_from_translation_config(id, tr, args.url.as_deref())
                .and_then(|provider| provider.probe())
                .map_err(|err| err.to_string());
            if result.is_ok() {
                available += 1;
            } else {
                failures += 1;
            }
            println!("{}", availability_line(id, &result));
        }
        println!(
            "KIBO translate check providers={} available={} unavailable={}",
            ids.len(),
            available,
            failures
        );
        if single && failures > 0 {
            return Err(format!(
                "translation provider '{}' is not available",
                ids[0]
            ));
        }
        if available == 0 {
            return Err("no translation provider is available".to_string());
        }
        return Ok(());
    }
    // Resolve and validate the provider before reading stdin, so a missing
    // provider or a bad URL fails at once instead of waiting on input.
    let provider_id = match args.provider.as_deref() {
        Some(raw) => normalize_provider(raw),
        None => tr.provider.clone().ok_or_else(|| {
            format!(
                "no translation provider configured; choose one with --provider <id> ({}) \
                 or set translation.provider in config.json",
                kibo_core::translate::PROVIDER_IDS.join(", ")
            )
        })?,
    };
    let provider =
        translate::provider_from_translation_config(&provider_id, tr, args.url.as_deref())
            .map_err(|err| err.to_string())?;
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

    #[test]
    fn provider_list_lines_name_all_ids_and_url_requirements() {
        let lines: Vec<String> = kibo_core::translate::PROVIDERS
            .iter()
            .map(provider_list_line)
            .collect();
        assert_eq!(lines.len(), kibo_core::translate::PROVIDER_IDS.len());
        assert!(lines.iter().any(|line| line == "google\tGoogle\tkeyless"));
        assert!(
            lines
                .iter()
                .any(|line| line == "libretranslate\tLibreTranslate\tneeds-url")
        );
        let mut ids: Vec<&str> = kibo_core::translate::PROVIDERS
            .iter()
            .map(|info| info.id)
            .collect();
        ids.sort_unstable();
        let mut expected = kibo_core::translate::PROVIDER_IDS.to_vec();
        expected.sort_unstable();
        assert_eq!(ids, expected);
    }

    #[test]
    fn provider_arguments_are_trimmed_and_lowercased() {
        assert_eq!(normalize_provider("  GOOGLE "), "google");
        assert_eq!(normalize_provider("DuckDuckGo"), "duckduckgo");
    }

    #[test]
    fn availability_lines_are_single_line_reports() {
        assert_eq!(availability_line("google", &Ok(())), "google\tavailable");
        let err = Err("network error: line1\nline2\tbad".to_string());
        assert_eq!(
            availability_line("deepl", &err),
            "deepl\tunavailable\tnetwork error: line1 line2 bad"
        );
        let long = Err("y".repeat(300));
        let line = availability_line("lingva", &long);
        assert_eq!(
            line.chars().count(),
            "lingva\tunavailable\t".chars().count() + 140
        );
        assert!(line.ends_with('…'));
    }
}
