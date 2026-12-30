//! Google access passes through Hex's net module. Cloud use is explicit and
//! experimental; importing credentials does not contact Google.

mod store;

use std::io::Read;
use std::path::Path;
use std::time::{Duration, Instant};

use itech_google_speech::{AUDIO_SAMPLES_PER_MESSAGE, CHANNEL_CAPACITY, Command, Config, LANGUAGE};
use itech_speech::{AudioFormat, Capabilities, Limits, Session};
use tokio::sync::{mpsc, watch};
use zeroize::Zeroizing;

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Could not start the Google speech network worker".into())
}

fn configuration(secret: &[u8]) -> Result<Config, String> {
    let document: serde_json::Value = serde_json::from_slice(secret)
        .map_err(|_| "Google credential document is not valid JSON")?;
    let project = document["project_id"]
        .as_str()
        .ok_or("Google credentials have no project ID")?;
    Config::new(project.into()).map_err(|error| error.to_string())
}

pub(crate) fn import(file: &Path) -> Result<(), String> {
    let file = std::fs::File::open(file)
        .map_err(|_| "Could not open the selected Google credential file")?;
    let mut secret = Zeroizing::new(Vec::new());
    file.take(32 * 1024 + 1)
        .read_to_end(&mut secret)
        .map_err(|_| "Could not read Google credentials")?;
    if secret.len() > 32 * 1024 {
        return Err("Google credential document is too large".into());
    }
    let config = configuration(&secret)?;
    runtime()?.block_on(async {
        itech_google_speech::credentials(&secret, &config).map_err(|error| error.to_string())
    })?;
    store::save(&secret)
}

pub(crate) fn configured() -> bool {
    store::present()
}

/// Explicit opt-in diagnostic: a short WAV is paced in real time into the
/// actual streaming API. Nothing is pasted, saved to History, or logged.
pub(crate) fn transcribe(file: &Path) -> Result<String, String> {
    let secret = store::load()?;
    let config = configuration(&secret)?;
    let reader =
        hound::WavReader::open(file).map_err(|_| "Could not read the selected WAV file")?;
    let spec = reader.spec();
    if spec.channels != 1
        || spec.sample_rate != 16_000
        || spec.bits_per_sample != 16
        || spec.sample_format != hound::SampleFormat::Int
    {
        return Err("The Google streaming diagnostic needs a 16 kHz, mono, 16-bit PCM WAV".into());
    }
    if reader.duration() > 16_000 * 230 {
        return Err("Use a WAV shorter than 230 seconds for this experimental diagnostic".into());
    }
    let audio: Result<Vec<f32>, _> = reader
        .into_samples::<i16>()
        .map(|sample| sample.map(|sample| f32::from(sample) / 32768.0))
        .collect();
    let audio = audio.map_err(|_| "The WAV contains invalid audio samples")?;
    runtime()?.block_on(drive(config, secret, audio))
}

async fn drive(
    config: Config,
    secret: Zeroizing<Vec<u8>>,
    audio: Vec<f32>,
) -> Result<String, String> {
    let mut session = Session::new(itech_speech::Config {
        provider: "google-cloud-speech-v2".into(),
        language: LANGUAGE.into(),
        format: AudioFormat::F32Mono16Khz,
        capabilities: Capabilities {
            interim_results: true,
        },
        limits: Limits::default(),
    })
    .map_err(|error| error.to_string())?;
    let (commands, command_input) = mpsc::channel(CHANNEL_CAPACITY);
    let (events, mut event_input) = mpsc::channel(CHANNEL_CAPACITY);
    let (cancel, cancel_input) = watch::channel(false);
    let worker = tokio::spawn(itech_google_speech::run(
        config,
        secret.to_vec(),
        session.id(),
        command_input,
        events,
        cancel_input,
    ));
    drop(secret);
    let mut clock = tokio::time::interval(Duration::from_millis(200));
    clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut offset = 0;
    let mut finishing = false;
    let result = loop {
        tokio::select! {
            _ = clock.tick() => {
                session.tick(Instant::now());
                if !finishing {
                    let end = (offset + AUDIO_SAMPLES_PER_MESSAGE).min(audio.len());
                    if end > offset {
                        if let Err(error) = session.push_audio(&audio[offset..end]) {
                            break Err(error.to_string());
                        }
                        let samples = session.take_audio(AUDIO_SAMPLES_PER_MESSAGE);
                        if commands.try_send(Command::Audio(samples)).is_err() {
                            break Err("Google speech audio queue is full or closed".into());
                        }
                        offset = end;
                    }
                    if offset == audio.len() {
                        session.request_finish(Instant::now());
                        finishing = true;
                        if !matches!(tokio::time::timeout(Duration::from_secs(1), commands.send(Command::Finish))
                            .await, Ok(Ok(()))) {
                            break Err("Google speech could not finish its audio stream".into());
                        }
                    }
                }
            }
            event = event_input.recv() => {
                match event {
                    Some(event) => { session.apply(event, Instant::now()); }
                    None => break Err("Google speech closed without a final transcript".into()),
                }
            }
        }
        if let Some(outcome) = session.take_outcome() {
            break outcome.map_err(|error| error.to_string());
        }
    };
    let _ = cancel.send(true);
    drop(commands);
    match worker.await {
        Ok(Err(error)) if error != itech_google_speech::Error::Cancelled => Err(error.to_string()),
        Err(_) => Err("Google speech network worker stopped".into()),
        _ => result,
    }
}
