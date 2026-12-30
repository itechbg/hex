//! Google Cloud Speech-to-Text V2 transport, invoked by Hex's net adapter.
//! No credentials, audio, responses or transcripts are logged or persisted.

#[cfg(windows)]
pub mod protected_store;
mod response;
mod stream;

use google_cloud_auth::credentials::{Credentials, service_account};
use google_cloud_speech_v2::model::{
    ExplicitDecodingConfig, RecognitionConfig, RecognitionFeatures, StreamingRecognitionConfig,
    StreamingRecognitionFeatures, StreamingRecognizeRequest,
    explicit_decoding_config::AudioEncoding,
};

pub use stream::{Command, run};

pub const AUDIO_SAMPLES_PER_MESSAGE: usize = 3_200;
pub const CHANNEL_CAPACITY: usize = 8;
pub const LANGUAGE: &str = "bg-BG";
pub const MODEL: &str = "chirp_3";
pub const ENDPOINT: &str = "https://eu-speech.googleapis.com";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Configuration,
    Credentials,
    Connection,
    InvalidAudio,
    Cancelled,
    Timeout,
    StreamLimit,
    ReceiverClosed,
    Protocol,
}

impl std::fmt::Display for Error {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::Configuration => "Google Cloud project ID is invalid",
            Self::Credentials => "Google service-account credentials are invalid",
            Self::Connection => {
                "Google speech connection failed; check credentials, billing and network"
            }
            Self::InvalidAudio => "Google speech received invalid or oversized audio",
            Self::Cancelled => "Google speech was cancelled",
            Self::Timeout => "Google speech timed out",
            Self::StreamLimit => "This experimental Google stream reached its four-minute limit",
            Self::ReceiverClosed => "Google speech session closed",
            Self::Protocol => "Google speech returned an inconsistent result",
        };
        out.write_str(message)
    }
}

impl std::error::Error for Error {}

/// Initial experimental configuration: Bulgarian, Chirp 3, EU endpoint.
/// Other combinations need capability verification before they are exposed.
pub struct Config {
    project: String,
}

impl Config {
    pub fn new(project: String) -> Result<Self, Error> {
        let valid = (6..=30).contains(&project.len())
            && project.as_bytes()[0].is_ascii_lowercase()
            && project
                .as_bytes()
                .last()
                .is_some_and(u8::is_ascii_alphanumeric)
            && project
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
        if !valid {
            return Err(Error::Configuration);
        }
        Ok(Self { project })
    }

    pub fn project(&self) -> &str {
        &self.project
    }

    pub fn request(&self) -> StreamingRecognizeRequest {
        let decoding = ExplicitDecodingConfig::new()
            .set_encoding(AudioEncoding::Linear16)
            .set_sample_rate_hertz(16_000)
            .set_audio_channel_count(1);
        let recognition = RecognitionConfig::new()
            .set_explicit_decoding_config(decoding)
            .set_language_codes([LANGUAGE])
            .set_model(MODEL)
            .set_features(RecognitionFeatures::new().set_enable_automatic_punctuation(true));
        let streaming = StreamingRecognitionConfig::new()
            .set_config(recognition)
            .set_streaming_features(StreamingRecognitionFeatures::new().set_interim_results(true));
        StreamingRecognizeRequest::new()
            .set_recognizer(format!(
                "projects/{}/locations/eu/recognizers/_",
                self.project
            ))
            .set_streaming_config(streaming)
    }
}

/// Parse only a bounded service-account document, fixing the OAuth destination
/// and universe rather than trusting credential-file URLs. The SDK validates
/// the actual signing key. Error strings never include key material.
pub fn credentials(bytes: &[u8], config: &Config) -> Result<Credentials, Error> {
    if bytes.len() > 32 * 1024 {
        return Err(Error::Credentials);
    }
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| Error::Credentials)?;
    if value["type"] != "service_account" || value["project_id"] != config.project {
        return Err(Error::Credentials);
    }
    let mut sanitized = serde_json::Map::new();
    for field in [
        "project_id",
        "client_email",
        "private_key_id",
        "private_key",
    ] {
        let text = value[field]
            .as_str()
            .filter(|text| !text.is_empty())
            .ok_or(Error::Credentials)?;
        sanitized.insert(field.into(), text.into());
    }
    sanitized.insert("type".into(), "service_account".into());
    sanitized.insert("universe_domain".into(), "googleapis.com".into());
    sanitized.insert(
        "token_uri".into(),
        "https://oauth2.googleapis.com/token".into(),
    );
    service_account::Builder::new(sanitized.into())
        .with_universe_domain("googleapis.com")
        .build()
        .map_err(|_| Error::Credentials)
}

fn encode(samples: &[f32]) -> Result<Vec<u8>, Error> {
    if samples.len() > AUDIO_SAMPLES_PER_MESSAGE
        || samples.iter().any(|sample| !(-1.0..=1.0).contains(sample))
    {
        return Err(Error::InvalidAudio);
    }
    let mut bytes = Vec::with_capacity(samples.len() * 2);
    for &sample in samples {
        let value = (sample * 32768.0).round().clamp(-32768.0, 32767.0) as i16;
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_ids_cannot_inject_recognizer_paths_or_endpoints() {
        for project in [
            "",
            "short",
            "../project",
            "UPPERCASE",
            "valid-project/other",
            "project-",
        ] {
            assert!(Config::new(project.into()).is_err());
        }
        assert!(Config::new("voice-fixture-123".into()).is_ok());
    }

    #[test]
    fn initial_request_is_configuration_only_and_bulgarian() {
        let request = Config::new("voice-fixture-123".into()).unwrap().request();
        assert!(request.audio().is_none());
        assert!(request.recognizer.ends_with("/locations/eu/recognizers/_"));
        let recognition = request.streaming_config().unwrap().config.as_ref().unwrap();
        assert_eq!(recognition.model, MODEL);
        assert_eq!(recognition.language_codes, [LANGUAGE]);
        assert!(
            request
                .streaming_config()
                .unwrap()
                .streaming_features
                .as_ref()
                .unwrap()
                .interim_results
        );
    }

    #[test]
    fn pcm_encoding_is_little_endian_and_below_both_documented_request_caps() {
        assert_eq!(encode(&[-1.0, 0.0, 1.0]).unwrap(), [0, 128, 0, 0, 255, 127]);
        assert!(encode(&vec![0.1; AUDIO_SAMPLES_PER_MESSAGE]).unwrap().len() < 15_000);
        assert_eq!(encode(&[f32::NAN]).err(), Some(Error::InvalidAudio));
        assert_eq!(
            encode(&vec![0.0; AUDIO_SAMPLES_PER_MESSAGE + 1]).err(),
            Some(Error::InvalidAudio)
        );
    }

    #[test]
    fn malformed_or_wrong_project_credentials_fail_without_a_network_request() {
        let config = Config::new("voice-fixture-123".into()).unwrap();
        for bytes in [
            b"not json".as_slice(),
            b"{}".as_slice(),
            b"{\"type\":\"authorized_user\"}".as_slice(),
        ] {
            assert!(credentials(bytes, &config).is_err());
        }
    }
}
