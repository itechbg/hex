//! Bridge completed remote exchanges into the shared provider-session contract.
//!
//! Existing remote backends upload whole clips. This adapter does not pretend
//! those exchanges stream microphone audio. It gives their final text the same
//! bounded, one-outcome handoff as future streaming backends, without changing
//! the ordered output worker, metadata, or the existing opt-in Labs gate.

use std::time::Instant;

use itech_speech::{AudioFormat, Capabilities, Config, Event, Limits, ProviderEvent, Session};

use super::engine::Transcribed;
use super::remote::{self, RemoteTarget};

pub(crate) struct WholeClipSession {
    session: Session,
}

impl WholeClipSession {
    pub(crate) fn start(target: &RemoteTarget) -> Result<Self, String> {
        let provider = match target {
            RemoteTarget::Console { .. } => "console",
            RemoteTarget::Custom { .. } => "custom",
            RemoteTarget::Opencode { .. } => "opencode",
            RemoteTarget::OpencodeRemote { .. } => "opencode_remote",
        };
        let session = Session::new(Config {
            provider: provider.into(),
            // These exchanges do not accept Hex's local model language choice.
            language: "auto".into(),
            format: AudioFormat::F32Mono16Khz,
            capabilities: Capabilities {
                interim_results: false,
            },
            limits: Limits::default(),
        })
        .map_err(|error| error.to_string())?;
        Ok(Self { session })
    }

    pub(crate) fn finish(
        mut self,
        result: Result<Transcribed, String>,
        cancelled: bool,
    ) -> Result<Transcribed, String> {
        if cancelled {
            self.session.cancel();
            return Err(super::remote_worker::CANCELLED.into());
        }
        let mut transcribed = match result {
            Ok(transcribed) => transcribed,
            Err(error) => {
                self.event(Event::Failed(itech_speech::Failure::Transport));
                return Err(error);
            }
        };
        // Audio already belongs to the existing whole-clip request; copying it
        // into a second queue here would double memory without streaming it.
        self.event(Event::Segment {
            id: 0,
            revision: 0,
            text: std::mem::take(&mut transcribed.text),
            finalized: true,
        });
        self.session.request_finish(Instant::now());
        self.event(Event::Complete { segment_count: 1 });
        transcribed.text = self
            .session
            .take_outcome()
            .ok_or_else(|| remote::failure("provider completed without an outcome"))?
            .map_err(|error| remote::failure(error.to_string()))?;
        Ok(transcribed)
    }

    fn event(&mut self, event: Event) {
        self.session.apply(
            ProviderEvent {
                session_id: self.session.id(),
                event,
            },
            Instant::now(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::engine::Source;
    use crate::transcription::remote::custom::CustomProtocol;

    fn session() -> WholeClipSession {
        WholeClipSession::start(&RemoteTarget::Custom {
            protocol: CustomProtocol::OpenaiTranscriptions,
            base_url: "https://example.invalid/v1".into(),
            model_id: "fixture".into(),
            variant: None,
            extra_body: String::new(),
            provider_id: "fixture".into(),
        })
        .unwrap()
    }

    fn transcript(text: String) -> Transcribed {
        Transcribed {
            model: None,
            text,
            ocr_prompt: None,
            source: Source::Offline,
            finish_ms: 37,
            language: Some("bg".into()),
        }
    }

    #[test]
    fn completed_exchange_preserves_metadata_and_repeated_words() {
        let result = session()
            .finish(Ok(transcript("да да работи".into())), false)
            .unwrap();
        assert_eq!(result.text, "да да работи");
        assert_eq!(result.finish_ms, 37);
        assert_eq!(result.language.as_deref(), Some("bg"));
        assert_eq!(result.model, None);
        assert!(result.ocr_prompt.is_none());
    }

    #[test]
    fn cancellation_beats_a_late_successful_response() {
        let result = session().finish(Ok(transcript("late".into())), true);
        assert_eq!(
            result.err().as_deref(),
            Some(super::super::remote_worker::CANCELLED)
        );
    }

    #[test]
    fn provider_failure_keeps_the_existing_actionable_error() {
        let result = session().finish(Err("fixture provider refused".into()), false);
        assert_eq!(result.err().as_deref(), Some("fixture provider refused"));
    }

    #[test]
    fn oversized_text_never_enters_the_paste_history_pipeline() {
        let text = "x".repeat(Limits::default().transcript_bytes + 1);
        let result = session().finish(Ok(transcript(text)), false);
        assert!(result.err().unwrap().contains("TranscriptLimit"));
    }
}
