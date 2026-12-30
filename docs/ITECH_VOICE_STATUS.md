# iTech Voice implementation status

This tracks the [development plan](ITECH_VOICE_PLAN.md). It is a status record,
not a claim that streaming cloud recognition or a separate installer exists.

## Restart decision

The owner confirmed that the earlier development work was on another computer
and cannot be recovered. Start from the existing fork; do not make recovery of
that work a prerequisite for new development.

Source baseline: `a0e668f6a8273b3dfac16b78e531aca6d06cfe03` on `dev`.
The original plan commit is `f5bcc8954965424e372228d606d73f79024ff438`.

Source review and small file edits may happen on the workstation. Compilation,
native SDK setup, automated application tests and packaging must run on
GitHub-hosted runners. Installation follows testing on a separate machine.

## M0 Windows baseline

The existing [Check Windows workflow](../.github/workflows/check-windows.yml)
was dispatched on `dev` at the source baseline:

- [Baseline run 52806053660](https://github.com/itechbg/hex/actions/runs/52806053660)
- x64 with Vulkan: failed at Clippy with 29 inherited warnings treated as errors.
- ARM64 with CPU inference: running.
- Overall result: no passing baseline is claimed. The ARM64 job is still pending.
- No local Rust build, SDK installation or application launch was used.

The workflow has read-only repository permissions, actions pinned by commit,
dependency caching and 90-minute job timeouts. Its x64 job runs formatting,
Clippy, nextest, a locked release build and executable dependency/subsystem
checks. Its ARM64 job runs nextest and a locked release build. Build steps do
not reference repository secrets.

Before calling M0 complete, record both job results and any failures against
the exact revision. Retain the run link even if a fix requires a new run.

Remaining CI work for a dedicated change: cancellation/concurrency limits,
explicit artifact retention and SHA-256 manifests, and recording the resolved
Rust toolchain. The inherited workflow selects moving `stable`; this alone
does not establish reproducibility. Follow the repository's review rules for
workflow changes. Do not invoke inherited signing, release or deployment jobs
to test a fork.

## Source audit for M1

The following findings are from the pinned source, not a live microphone test.

| Responsibility | Existing implementation | Consequence for streaming providers |
| --- | --- | --- |
| Windows capture and shortcut loop | [windows/dictation.rs](../src/windows/dictation.rs) | Keep capture independent from network and output waits. |
| Capture completion and backend pinning | [windows/dictation/finish.rs](../src/windows/dictation/finish.rs), [remote/capture.rs](../src/transcription/remote/capture.rs) | Select one backend at capture start and keep it through finish or interruption. |
| Remote exchange | [transcription/remote.rs](../src/transcription/remote.rs) | Current remote requests are whole-clip exchanges; adding a provider label does not provide streaming. |
| Ordered remote work | [transcription/remote_worker.rs](../src/transcription/remote_worker.rs) | Reuse ordering and immediate queue rejection; the existing queue allows two waiting jobs plus the running job. |
| Final output, History and Paste Last | [windows/dictation/output.rs](../src/windows/dictation/output.rs) | Deliver one completed transcript through the established output path. |
| Provisional live text | [dictation/live_text.rs](../src/dictation/live_text.rs) | Reuse the recording-owned publisher; provisional text is display-only and cleared when its publisher drops. |
| Local API streaming lifecycle | [transcription/stream.rs](../src/transcription/stream.rs), [streams documentation](streams.md) | Reuse lifecycle concepts; preserve the local API's model ownership, lease and queue semantics. |
| Persisted remote choices | [app_settings/remote_transcription.rs](../src/app_settings/remote_transcription.rs) | Preserve the existing Labs gate, managed-policy checks and explicit routing defaults. |
| Existing remote secrets | [remote/secrets.rs](../src/transcription/remote/secrets.rs) | This is an owner-only JSON file, not the OS credential store required for new cloud credentials. |

### First implementation slice

Implement a provider-neutral session contract and simulated provider tests before
connecting a real service or exposing new UI:

1. Pin provider capabilities, language and audio format at session creation.
2. Bound audio/event buffers and reject overflow without blocking capture.
3. Replace interim hypotheses in the HUD; identify final segments by stable
   segment IDs and revision/order metadata.
4. Assemble final text once, rejecting stale or repeated events. Preserve
   intentional repeated words; do not deduplicate by matching transcript text.
5. Give finish, cancellation, timeout, failure and shutdown one terminal outcome.
   Ignore late events and clear live text. Do not silently switch providers.
6. Deliver successful finalized text through the existing output path; exercise
   History fallback without bypassing existing focus and clipboard safeguards.

Remote tests must cover revised partials, repeated final events, out-of-order
events, legitimate repeated words, queue overflow, cancellation during finish,
network failure, late events and independent sequential sessions. Keep fixtures
synthetic and avoid live audio, credentials or provider requests in CI.

Google streaming Bulgarian comes after this contract. Verify its supported
model, region, authentication and language capabilities against official
documentation during that integration; no Google endpoint is implemented here.

## Milestone state

| Milestone | State |
| --- | --- |
| M0 recovery decision | Resolved: restart from the fork, as requested by the owner. |
| M0 baseline and CI hardening | In progress; baseline results and the remaining CI changes are outstanding. |
| M1 provider sessions | Session core implemented in PR #3; remote verification and application integration are outstanding. |
| M2 Google streaming Bulgarian | Official SDK transport and opt-in WAV diagnostic implemented in draft PR #3; hotkey/Settings routing and live validation remain. |
| M3 other providers | Not started; ElevenLabs excluded. |
| M4 independent application and release | Not started; current Hex artifacts are not side-by-side iTech Voice releases. |


## Implementation started

- [PR #2](https://github.com/itechbg/hex/pull/2) fixes the inherited Windows all-target Clippy failures. The x64 job has passed formatting and Clippy in [run 52809142615](https://github.com/itechbg/hex/actions/runs/52809142615); full tests and the release build are still pending.
- [PR #3](https://github.com/itechbg/hex/pull/3) adds the dependency-free speech-session core with 19 synthetic tests. It bounds audio/text, orders final segments, preserves repeated words, handles cancellation and finish deadlines, and rejects callbacks from older recordings. Formatting passed in [run 52810373377](https://github.com/itechbg/hex/actions/runs/52810373377); compilation and tests are pending.
- The independent core does not change Hex recognition, UI, routing, paste, settings or History behavior. Provider workers, credential storage, Labs integration and the live Google adapter remain to be built. M1 is not complete.

## Google backend and credential setup

PR #3 now includes the official Google Cloud Speech-to-Text V2 transport (Bulgarian, Chirp 3, EU), bounded audio messages, interim/final normalization, and an opt-in Windows WAV diagnostic. Existing remote dictation output is connected to the provider-session core.

The owner explicitly approved the fork-specific provider CI workflow. Its first Google run, 52834017139, passed all 25 synthetic provider tests. The final review gate failed because generated lockfile and formatter changes had not yet been committed; those artifacts have been reviewed and retained. The new Windows DPAPI test and application integration are not yet verified on the current revision. Latest verification is queued while GitHub reports degraded Actions performance. No live Google request, microphone test, installer or signed release is claimed.

[Credential setup instructions](https://github.com/itechbg/hex/blob/feature/itech-voice-provider-sessions/docs/ITECH_GOOGLE_SETUP.md) cover browser-only Cloud project setup, the Cloud Speech Client role and private JSON import. Real keys must stay outside chat, GitHub and CI. The compiled import path protects credentials for the Windows user in a separate iTech Voice folder.

Global-shortcut Google streaming, Settings import/connection controls, long-session rollover and independent app packaging remain outstanding. PR #2 was closed because all its fixes are included in PR #3.
