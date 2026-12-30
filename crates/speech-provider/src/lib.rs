//! Provider-neutral state for a single streaming dictation session.
//!
//! No network, microphone, disk, model or UI work happens here. An adapter
//! drains bounded audio, feeds normalized events, and takes one final outcome.
//! Interim text is display-only. Audio, events and sessions deliberately do
//! not implement Debug, so diagnostics cannot print their contents by accident.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

/// Local routing identity, not a credential. Never reuse an earlier session's
/// event channel or identity when starting a new recording.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SessionId(u64);

/// Audio accepted by this contract, after the application's resampler.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AudioFormat {
    F32Mono16Khz,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Capabilities {
    pub interim_results: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub audio_samples: usize,
    pub segments: u32,
    pub transcript_bytes: usize,
    pub finish_timeout: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            audio_samples: 32_000,
            segments: 1_024,
            transcript_bytes: 1024 * 1024,
            finish_timeout: Duration::from_secs(15),
        }
    }
}

/// A selection pinned for this session. Credentials belong to the adapter's
/// protected credential store, never this configuration.
pub struct Config {
    pub provider: String,
    pub language: String,
    pub format: AudioFormat,
    pub capabilities: Capabilities,
    pub limits: Limits,
}

/// Only safe error categories cross the session boundary. An adapter must
/// map service errors here without exposing response bodies or credentials.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    InvalidConfig,
    Closed,
    InvalidAudio,
    AudioBacklogFull,
    TranscriptLimit,
    SegmentLimit,
    ConflictingSegment,
    MissingFinalSegment,
    UnexpectedCompletion,
    UnsupportedInterim,
    Transport,
    FinishTimeout,
    Cancelled,
    Shutdown,
}

impl fmt::Display for Failure {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "speech session: {self:?}")
    }
}

impl std::error::Error for Failure {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    Recording,
    Finishing,
    Complete,
    Failed(Failure),
}

/// IDs are zero-based, contiguous within a session, and assigned by the
/// adapter from its provider's segment boundaries, never from matching words.
/// Revisions increase when a hypothesis changes. Final text is immutable.
pub enum Event {
    Segment {
        id: u32,
        revision: u32,
        text: String,
        finalized: bool,
    },
    /// Sent only after audio has drained and the provider has finalized it.
    Complete {
        segment_count: u32,
    },
    Failed(Failure),
}

/// Every provider callback carries the identity captured when it started.
pub struct ProviderEvent {
    pub session_id: SessionId,
    pub event: Event,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Update {
    Applied,
    Ignored,
}

struct Segment {
    revision: u32,
    text: String,
    finalized: bool,
}

pub struct Session {
    id: SessionId,
    config: Config,
    status: Status,
    audio: VecDeque<f32>,
    segments: BTreeMap<u32, Segment>,
    text_bytes: usize,
    deadline: Option<Instant>,
    outcome: Option<Result<String, Failure>>,
}

impl Session {
    pub fn new(config: Config) -> Result<Self, Failure> {
        if config.provider.trim().is_empty()
            || config.language.trim().is_empty()
            || config.limits.audio_samples == 0
            || config.limits.segments == 0
            || config.limits.transcript_bytes == 0
            || config.limits.finish_timeout.is_zero()
        {
            return Err(Failure::InvalidConfig);
        }
        let mut id = NEXT_SESSION.load(Ordering::Relaxed);
        loop {
            let next = id.checked_add(1).ok_or(Failure::InvalidConfig)?;
            match NEXT_SESSION.compare_exchange_weak(id, next, Ordering::Relaxed, Ordering::Relaxed)
            {
                Ok(_) => break,
                Err(current) => id = current,
            }
        }
        Ok(Self {
            id: SessionId(id),
            config,
            status: Status::Recording,
            audio: VecDeque::new(),
            segments: BTreeMap::new(),
            text_bytes: 0,
            deadline: None,
            outcome: None,
        })
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn id(&self) -> SessionId {
        self.id
    }

    pub fn status(&self) -> Status {
        self.status
    }

    /// Never waits for queue space. Overflow fails the session rather than
    /// silently dropping audio or blocking the microphone thread.
    pub fn push_audio(&mut self, samples: &[f32]) -> Result<(), Failure> {
        if self.status != Status::Recording {
            return Err(Failure::Closed);
        }
        let failure = if samples.len() > self.config.limits.audio_samples - self.audio.len() {
            Some(Failure::AudioBacklogFull)
        } else if samples.iter().any(|sample| !(-1.0..=1.0).contains(sample)) {
            Some(Failure::InvalidAudio)
        } else {
            None
        };
        if let Some(failure) = failure {
            self.abort(failure);
            return Err(failure);
        }
        self.audio.extend(samples.iter().copied());
        Ok(())
    }

    /// The adapter drains audio in bounded batches, including during finish.
    pub fn take_audio(&mut self, max_samples: usize) -> Vec<f32> {
        let count = max_samples.min(self.audio.len());
        self.audio.drain(..count).collect()
    }

    pub fn queued_audio_samples(&self) -> usize {
        self.audio.len()
    }

    /// Idempotent: a repeated stop must not extend the finish deadline.
    pub fn request_finish(&mut self, now: Instant) -> bool {
        if self.status != Status::Recording {
            return false;
        }
        let Some(deadline) = now.checked_add(self.config.limits.finish_timeout) else {
            self.abort(Failure::InvalidConfig);
            return false;
        };
        self.status = Status::Finishing;
        self.deadline = Some(deadline);
        true
    }

    /// The coordinator calls this while waiting for provider completion.
    /// Explicit time makes deadline behavior testable without sleeping.
    pub fn tick(&mut self, now: Instant) {
        if self.deadline.is_some_and(|deadline| now >= deadline) {
            self.abort(Failure::FinishTimeout);
        }
    }

    pub fn apply(&mut self, event: ProviderEvent, now: Instant) -> Update {
        if event.session_id != self.id {
            return Update::Ignored;
        }
        self.tick(now);
        if !self.active() {
            return Update::Ignored;
        }
        match event.event {
            Event::Segment {
                id,
                revision,
                text,
                finalized,
            } => match self.segment(id, revision, text, finalized) {
                Ok(update) => update,
                Err(failure) => {
                    self.abort(failure);
                    Update::Applied
                }
            },
            Event::Complete { segment_count } => {
                self.complete(segment_count);
                Update::Applied
            }
            Event::Failed(failure) => {
                self.abort(failure);
                Update::Applied
            }
        }
    }

    /// Provisional display text only. It must never enter paste or History.
    pub fn preview(&self) -> String {
        self.segments
            .values()
            .map(|segment| segment.text.as_str())
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The sole output handoff. A second call returns None, even on failure.
    pub fn take_outcome(&mut self) -> Option<Result<String, Failure>> {
        self.outcome.take()
    }

    pub fn cancel(&mut self) {
        self.abort(Failure::Cancelled);
    }

    pub fn shutdown(&mut self) {
        self.abort(Failure::Shutdown);
    }

    fn active(&self) -> bool {
        matches!(self.status, Status::Recording | Status::Finishing)
    }

    fn segment(
        &mut self,
        id: u32,
        revision: u32,
        text: String,
        finalized: bool,
    ) -> Result<Update, Failure> {
        if id >= self.config.limits.segments {
            return Err(Failure::SegmentLimit);
        }
        if !finalized && !self.config.capabilities.interim_results {
            return Err(Failure::UnsupportedInterim);
        }
        let text = text.trim();
        let previous = self.segments.get(&id);
        if let Some(previous) = previous {
            if revision < previous.revision || (previous.finalized && !finalized) {
                return Ok(Update::Ignored);
            }
            if previous.finalized || revision == previous.revision {
                if previous.text != text {
                    return Err(Failure::ConflictingSegment);
                }
                if previous.finalized || !finalized {
                    return Ok(Update::Ignored);
                }
            }
        }
        let count = self.segments.len() + usize::from(previous.is_none());
        let old_bytes = previous.map_or(0, |segment| segment.text.len());
        let next_bytes = (self.text_bytes - old_bytes)
            .checked_add(text.len())
            .ok_or(Failure::TranscriptLimit)?;
        if next_bytes
            .checked_add(count.saturating_sub(1))
            .is_none_or(|bytes| bytes > self.config.limits.transcript_bytes)
        {
            return Err(Failure::TranscriptLimit);
        }
        self.segments.insert(
            id,
            Segment {
                revision,
                text: text.to_owned(),
                finalized,
            },
        );
        self.text_bytes = next_bytes;
        Ok(Update::Applied)
    }

    fn complete(&mut self, segment_count: u32) {
        if self.status != Status::Finishing || !self.audio.is_empty() {
            self.abort(Failure::UnexpectedCompletion);
            return;
        }
        if self.segments.len() != segment_count as usize
            || self
                .segments
                .iter()
                .enumerate()
                .any(|(index, (&id, segment))| id as usize != index || !segment.finalized)
        {
            self.abort(Failure::MissingFinalSegment);
            return;
        }
        self.outcome = Some(Ok(self.preview()));
        self.status = Status::Complete;
        self.clear();
    }

    fn abort(&mut self, failure: Failure) {
        if self.active() {
            self.status = Status::Failed(failure);
            self.outcome = Some(Err(failure));
            self.clear();
        }
    }

    fn clear(&mut self) {
        self.audio.clear();
        self.segments.clear();
        self.text_bytes = 0;
        self.deadline = None;
    }
}

#[cfg(test)]
mod tests;
