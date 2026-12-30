use std::path::PathBuf;

use clap::Subcommand;

pub(super) fn preview_info() -> u8 {
    let paths = (|| -> color_eyre::Result<serde_json::Value> {
        Ok(serde_json::json!({
            "application": "iTech Voice",
            "version": crate::VERSION,
            "support_dir": crate::app_paths::support_dir()?,
            "models_dir": crate::app_paths::models_dir()?,
            "config_dir": crate::app_paths::personal_commands_workspace()?,
            "official_updates_disabled": crate::app_paths::is_local_build(),
        }))
    })();
    match paths {
        Ok(value) => {
            println!("{value}");
            0
        }
        Err(_) => {
            eprintln!("itech-voice: application paths are unavailable");
            1
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Validate and encrypt a service-account JSON file for this Windows user.
    /// Does not contact Google or change the selected dictation provider.
    ImportCredentials { file: PathBuf },
    /// Show whether a protected credential document has been imported.
    Status,
    /// Stream a short 16 kHz mono PCM WAV in real time; print only final text.
    /// Audio goes to Google and can incur billing. No paste or History writes.
    Transcribe {
        wav: PathBuf,
        /// Explicitly allow sending this recording to Google Cloud.
        #[arg(long, required = true)]
        allow_cloud: bool,
    },
}

pub(super) fn run(command: Command) -> u8 {
    let result = run_inner(command);
    match result {
        Ok(Some(text)) => {
            println!("{text}");
            0
        }
        Ok(None) => 0,
        Err(error) => {
            eprintln!("hex: {error}");
            1
        }
    }
}

fn run_inner(command: Command) -> Result<Option<String>, String> {
    let settings =
        crate::app_settings::AppSettings::load().map_err(|_| "Could not load the Labs settings")?;
    if !crate::app_settings::remote_dictation_available(&settings) {
        return Err(
            "Enable Labs > Remote dictation before using experimental Google speech".into(),
        );
    }
    match command {
        Command::ImportCredentials { file } => {
            crate::net::google_speech::import(&file)?;
            Ok(Some(
                "Google credentials imported with Windows user protection".into(),
            ))
        }
        Command::Status => Ok(Some(if crate::net::google_speech::configured() {
            "Google credentials are configured; connection has not been tested".into()
        } else {
            "Google credentials are not configured".into()
        })),
        Command::Transcribe { wav, allow_cloud } => {
            if !allow_cloud {
                return Err("Sending audio requires --allow-cloud".into());
            }
            crate::net::google_speech::transcribe(&wav).map(Some)
        }
    }
}
