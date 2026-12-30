# iTech Voice speech-session core

This dependency-free library implements one bounded streaming session. It
does not open a microphone or connection, load a model, store credentials,
change settings, draw UI or insert text. Hex's existing dictation path remains
unchanged. Google and other service adapters are not implemented yet.

Each session pins its provider, language, normalized audio format and
capabilities. Its audio queue rejects overflow without waiting. The adapter
drains audio and supplies segment events with session-local IDs and revisions.
Revised interim text replaces previous hypotheses. Final segments are immutable
and assembled in ID order, preserving intentional repetitions across segments.
Each provider event also carries its recording's unique local session ID, so
a delayed callback from an earlier recording cannot alter the next one.

An explicit stop closes audio input and starts a deadline. Completion requires
all queued audio to drain and every declared segment to be final. Cancellation,
shutdown, overflow, transport errors or finish timeout produce one typed error
and clear the audio queue and preview. Late events cannot replace that outcome.
Only `take_outcome` hands off final text, once; `preview` is for display only.

The caller owns the session and must call `tick` while waiting for completion.
It must keep any transport channels bounded, wake the provider on stop/cancel,
and translate provider segment boundaries and reconnect offsets into IDs. Do
not deduplicate by matching transcript text. Nothing in this library silently
switches providers or replays audio after a connection error.

Next integration: an adapter/worker behind the existing opt-in Labs gate,
with finalized output delivered through Hex's ordered paste/History pipeline.
This library alone does not provide streaming dictation in the application.

Tests use synthetic samples and scripted provider events, without live audio
or credentials. The workspace includes this crate in its default members so
the existing Windows nextest checks exercise it alongside Hex. Keep compilation
and tests on the remote runners for this project.
