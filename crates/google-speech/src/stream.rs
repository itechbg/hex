use std::time::Duration;

use google_cloud_gax::options::RequestOptions;
use google_cloud_speech_v2::{client::Speech, model::StreamingRecognizeRequest};
use itech_speech::{Event, Failure, ProviderEvent, SessionId};
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until, timeout};
use zeroize::Zeroizing;

use crate::{CHANNEL_CAPACITY, Config, ENDPOINT, Error, credentials, encode, response::Mapper};

/// Capture uses a bounded channel and try_send. Closing it means cancellation;
/// finishing always requires an explicit command so dropped audio cannot paste.
pub enum Command {
    Audio(Vec<f32>),
    Finish,
}

/// Runs on the app's network worker, never the microphone/UI thread.
/// Google SDK tracing is deliberately left disabled (its default).
pub async fn run(
    config: Config,
    credential_json: Vec<u8>,
    session_id: SessionId,
    commands: mpsc::Receiver<Command>,
    events: mpsc::Sender<ProviderEvent>,
    cancel: watch::Receiver<bool>,
) -> Result<(), Error> {
    let result = run_inner(
        config,
        credential_json,
        session_id,
        commands,
        &events,
        cancel,
    )
    .await;
    if let Err(error) = result {
        let failure = match error {
            Error::Cancelled => Failure::Cancelled,
            Error::InvalidAudio => Failure::InvalidAudio,
            Error::Timeout => Failure::FinishTimeout,
            _ => Failure::Transport,
        };
        // A stopped consumer must never hold cancellation or shutdown open.
        let _ = events.try_send(ProviderEvent {
            session_id,
            event: Event::Failed(failure),
        });
    }
    result
}

async fn run_inner(
    config: Config,
    credential_json: Vec<u8>,
    session_id: SessionId,
    mut commands: mpsc::Receiver<Command>,
    events: &mpsc::Sender<ProviderEvent>,
    mut cancel: watch::Receiver<bool>,
) -> Result<(), Error> {
    if *cancel.borrow() {
        return Err(Error::Cancelled);
    }
    let secret = Zeroizing::new(credential_json);
    let credentials = credentials(&secret, &config)?;
    drop(secret);
    let client = tokio::select! {
        _ = cancelled(&mut cancel) => return Err(Error::Cancelled),
        result = timeout(Duration::from_secs(10), Speech::builder()
            .with_endpoint(ENDPOINT)
            .with_credentials(credentials)
            .build()) => result.map_err(|_| Error::Timeout)?.map_err(|_| Error::Connection)?,
    };
    let mut options = RequestOptions::default();
    options.set_request_stream_channel_capacity(CHANNEL_CAPACITY);
    let (sender, mut responses) = client.streaming_recognize().with_options(options).build();
    tokio::select! {
        _ = cancelled(&mut cancel) => return Err(Error::Cancelled),
        result = timeout(Duration::from_secs(5), sender.send(config.request())) => {
            result.map_err(|_| Error::Timeout)?.map_err(|_| Error::Connection)?;
        }
    }
    let mut sender = Some(sender);
    let limit = Instant::now() + Duration::from_secs(240);
    let mut finish_deadline = limit;
    let mut mapper = Mapper::default();
    loop {
        tokio::select! {
            biased;
            _ = cancelled(&mut cancel) => return Err(Error::Cancelled),
            _ = sleep_until(limit) => return Err(Error::StreamLimit),
            _ = sleep_until(finish_deadline), if sender.is_none() => return Err(Error::Timeout),
            command = commands.recv(), if sender.is_some() => {
                match command {
                    Some(Command::Audio(samples)) => {
                        if samples.is_empty() {
                            continue;
                        }
                        let audio = encode(&samples)?;
                        let request = StreamingRecognizeRequest::new().set_audio(audio);
                        let active = sender.as_ref().ok_or(Error::Protocol)?;
                        tokio::select! {
                            _ = cancelled(&mut cancel) => return Err(Error::Cancelled),
                            result = timeout(Duration::from_secs(1), active.send(request)) => {
                                result.map_err(|_| Error::Timeout)?.map_err(|_| Error::Connection)?;
                            }
                        }
                    }
                    Some(Command::Finish) => {
                        // Dropping the sender half-closes audio while responses
                        // keep arriving. Never replay a failed stream silently.
                        sender.take();
                        finish_deadline = Instant::now() + Duration::from_secs(15);
                    }
                    None => return Err(Error::Cancelled),
                }
            }
            response = responses.next() => {
                match response {
                    Some(Ok(response)) => {
                        for event in mapper.events(response)? {
                            emit(events, session_id, event).await?;
                        }
                    }
                    Some(Err(_)) => return Err(Error::Connection),
                    None if sender.is_none() => {
                        emit(events, session_id, Event::Complete { segment_count: mapper.count() }).await?;
                        return Ok(());
                    }
                    None => return Err(Error::Connection),
                }
            }
        }
    }
}

async fn emit(
    events: &mpsc::Sender<ProviderEvent>,
    session_id: SessionId,
    event: Event,
) -> Result<(), Error> {
    timeout(
        Duration::from_secs(1),
        events.send(ProviderEvent { session_id, event }),
    )
    .await
    .map_err(|_| Error::ReceiverClosed)?
    .map_err(|_| Error::ReceiverClosed)
}

async fn cancelled(cancel: &mut watch::Receiver<bool>) {
    loop {
        let stopping = *cancel.borrow();
        if stopping || cancel.changed().await.is_err() {
            return;
        }
    }
}
