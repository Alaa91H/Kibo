//! `kibo voice`: offline voice input through an external whisper.cpp CLI.
//!
//! Kibo does not bundle a speech model. `status` reports what is available,
//! `fetch-engine` downloads the official whisper.cpp CLI on Windows with
//! explicit consent, `fetch-model` downloads a Whisper model, and `transcribe`
//! runs the installed `whisper-cli` on a WAV file. Missing tools or models
//! fail with a reason (never a fake success).

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Subcommand;
use domain::config::Config;
use domain::voice::{MODELS, installed_model, model, model_path, voice_status};
use platform::voice::{
    download_engine, download_model, expected_bytes, transcribe, whisper_cli_path,
};

#[derive(Debug, Subcommand)]
pub(crate) enum VoiceCommand {
    /// Show whether whisper-cli and the Whisper model are available
    Status,
    /// Download and install the official whisper.cpp CLI (needs --consent)
    FetchEngine {
        /// Explicit consent to download whisper.cpp from GitHub
        #[arg(long)]
        consent: bool,
    },
    /// Download a Whisper model (needs --consent; https link only)
    FetchModel {
        /// Model id: tiny, base or small (default: voice.model or base)
        #[arg(long)]
        model: Option<String>,
        /// Direct https:// link to the ggml model file
        #[arg(long)]
        url: String,
        /// Explicit consent to download the model from the network
        #[arg(long)]
        consent: bool,
    },
    /// Transcribe a WAV file offline with whisper-cli and print Latin digits
    Transcribe {
        /// WAV file to transcribe
        wav: PathBuf,
        /// Model id: tiny, base or small (default: voice.model or base)
        #[arg(long)]
        model: Option<String>,
        /// Spoken language code (for example ar or en; default: auto)
        #[arg(long)]
        lang: Option<String>,
    },
}

pub(crate) fn run(command: VoiceCommand) -> ExitCode {
    match execute(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("kibo voice: {message}");
            ExitCode::from(1)
        }
    }
}

fn execute(command: VoiceCommand) -> Result<(), String> {
    let config = Config::load();
    match command {
        VoiceCommand::Status => {
            let cli = whisper_cli_path();
            let cli_ok = cli.is_some();
            let selected = config.voice.model.as_str();
            let installed = model(selected).is_some_and(|entry| {
                model_path(entry).is_some_and(|path| installed_model(&path, entry))
            });
            let (status, detail) = voice_status(installed, cli_ok);
            let mut models = Vec::new();
            for entry in MODELS {
                let present = model_path(entry).is_some_and(|path| installed_model(&path, entry));
                models.push(format!("{}={}", entry.id, u8::from(present)));
            }
            println!(
                "VKBD voice status={status} cli={} selected={selected} model_installed={} models=\"{}\"",
                u8::from(cli_ok),
                u8::from(installed),
                models.join(",")
            );
            println!("detail: {detail}");
            if let Some(path) = cli {
                println!("whisper-cli: {}", path.display());
            }
        }
        VoiceCommand::FetchEngine { consent } => {
            let consent = consent || config.voice.network_consent;
            let bytes = download_engine(consent)?;
            println!("VKBD voice engine_downloaded=true bytes={bytes}");
        }
        VoiceCommand::FetchModel {
            model: model_id,
            url,
            consent,
        } => {
            let id = model_id.unwrap_or_else(|| config.voice.model.clone());
            let entry = model(&id)
                .ok_or_else(|| format!("unknown voice model '{id}' (use tiny, base or small)"))?;
            let dest = model_path(entry)
                .ok_or_else(|| "no data directory (HOME is not set)".to_string())?;
            let consent = consent || config.voice.network_consent;
            let bytes = download_model(&url, &dest, consent, expected_bytes(entry))?;
            println!(
                "VKBD voice model_downloaded=true id={} bytes={bytes}",
                entry.id
            );
        }
        VoiceCommand::Transcribe {
            wav,
            model: model_id,
            lang,
        } => {
            let id = model_id.unwrap_or_else(|| config.voice.model.clone());
            let entry = model(&id)
                .ok_or_else(|| format!("unknown voice model '{id}' (use tiny, base or small)"))?;
            let model_file = model_path(entry)
                .ok_or_else(|| "no data directory (HOME is not set)".to_string())?;
            if !installed_model(&model_file, entry) {
                return Err(format!(
                    "Whisper model '{}' is not installed (run kibo voice fetch-model --model {} --url https://... --consent)",
                    entry.id, entry.id
                ));
            }
            let text = transcribe(&wav, &model_file, lang.as_deref())?;
            println!("{text}");
            println!("VKBD voice transcribed=true chars={}", text.chars().count());
        }
    }
    Ok(())
}
