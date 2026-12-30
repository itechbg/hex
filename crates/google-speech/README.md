# Google streaming transport

The initial adapter uses the official Google Cloud Rust Speech-to-Text V2 SDK:
`chirp_3`, `bg-BG`, the EU endpoint and an implicit recognizer. It accepts
normalized 16 kHz mono samples and sends 200 ms LINEAR16 chunks (6,400 bytes).
The first request contains configuration only. Interim/final responses become
session-identified events for `itech-speech`.

Call this from Hex's `net` worker only after explicit cloud opt-in. The caller
must use bounded command and event channels, handle the returned task error,
keep its session deadline ticking, and request finish on the session before
sending `Command::Finish`. Dropping commands or the cancellation sender cancels
the operation. No automatic reconnect, local fallback, or replay occurs.

Service-account JSON is bounded and validated in memory. The project must match
the selected project; OAuth URLs and universe are fixed to Google's endpoints.
Google's SDK handles signing and authentication. The input JSON buffer is
zeroized after constructing credentials; no SDK tracing is enabled. Never log
SDK requests, responses, raw errors or credential objects.

This is experimental backend work. The initial stream has an explicit
four-minute ceiling; long-session rollover, application Settings controls and
end-to-end microphone validation remain separate integration work. The Windows
fork has an opt-in WAV diagnostic and protected credential import; see
[setup instructions](../../docs/ITECH_GOOGLE_SETUP.md).
It is not a completed M2. The Windows preview packages this diagnostic alongside
the existing local dictation app; see [preview instructions](../../docs/ITECH_PREVIEW.md).

References checked during implementation:

- [Chirp 3](https://docs.cloud.google.com/speech-to-text/docs/models/chirp-3)
- [Supported languages](https://docs.cloud.google.com/speech-to-text/docs/speech-to-text-supported-languages)
- [Streaming protocol](https://docs.cloud.google.com/speech-to-text/docs/reference/rpc/google.cloud.speech.v2)
- [Service account keys](https://docs.cloud.google.com/iam/docs/keys-create-delete)

Tests are synthetic and never contact Google or use real credentials.
