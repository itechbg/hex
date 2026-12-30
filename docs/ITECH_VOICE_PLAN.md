# iTech Voice development plan

iTech Voice is a Windows-first fork of [Hex](https://github.com/anomalyco/hex). The first release should let a user select Google streaming recognition for Bulgarian dictation, see live text in the HUD, and insert the final transcript into the active application. Keep local recognition as the default. Preserve Hex features across platforms, including configurable shortcuts, history, vocabulary and output rules.

The public fork starts from `dev` at `a0e668f6a8273b3dfac16b78e531aca6d06cfe03`. Retain the [MIT license](../LICENSE) and [third-party notices](../THIRD_PARTY_NOTICES.md). Review upstream changes before integrating them. Use a separate private repository for any recovered work that requires restricted access.

## M0 — Recover work and establish a Windows baseline

- Review the previous development session, Git changes and backups. Inventory recoverable files and record their source revisions. Preserve the originals and review patches for credentials and private data before importing them.
- Use GitHub-hosted Windows runners for compilation, testing and packaging. Review the existing [Windows checks](../.github/workflows/check-windows.yml) and [build instructions](windows.md). Run the baseline on the pinned revision and record the results before changing recognition.
- Cache Rust dependencies by runner architecture, toolchain and lockfile. Limit concurrent builds, cancel superseded branch runs, set job timeouts and retain diagnostic logs. Use synthetic fixtures and secret-free build jobs.
- Keep the primary workstation free of development builds, SDKs and local build containers. Investigate any prior system failure separately using Windows reliability and event records.

**Exit criteria** — Recovered changes are accounted for and a repeatable Windows build and test run is documented.

## M1 — Integrate speech providers

- Trace the capture, recognition and paste path through `src/audio`, `src/dictation`, `src/recognition` and `src/transcription`. Reuse the existing [stream lifecycle](streams.md) and output pipeline.
- Add an opt-in Windows Labs feature with a provider selector, language settings and connection status. Follow the [agent guide](../AGENTS.md) for settings compatibility, CLI keys, accessibility, translations and Rune UI snapshots.
- Give each dictation session one provider. Support audio input, interim results, final results, cancellation and errors. Keep queues bounded and preserve submission order. Send only finalized text through output rules, paste and history.
- Explain where audio goes before enabling a remote provider. Store credentials in the OS credential store and keep secrets, audio and transcript content out of diagnostic logs. Require explicit selection before sending audio to another provider.

**Exit criteria** — Existing settings load with local recognition selected. A simulated provider can stream, finish, cancel and fail without duplicate insertion or a stalled microphone.

## M2 — Google streaming recognition for Bulgarian

- Confirm the supported Google Cloud Speech-to-Text streaming model, region, authentication method and audio format for `bg-BG`. Add a credential setup flow and a connection check.
- Stream microphone frames while the shortcut is active. Replace interim text in the HUD as revisions arrive. On stop, collect final segments in order and insert the completed transcript once. Handle cancellation, connection loss, timeouts and service limits.
- Exercise hold and tap shortcuts with Bulgarian speech, punctuation, numbers, names and mixed Bulgarian and English. Measure time to first partial result and time from release to insertion. Record accuracy against consented reference samples.

**Exit criteria** — Bulgarian dictation works end to end on a separate Windows test machine. Interrupted sessions release the microphone and show an actionable error. Local dictation works offline with a downloaded model.

## M3 — Additional providers

Add OpenAI, Deepgram and compatible NVIDIA endpoints one at a time. Verify each endpoint's language coverage, streaming behavior and authentication. Expose supported options in settings and document any differences in live feedback. ElevenLabs is excluded.

**Exit criteria** — Each adapter passes the shared session tests and a provider-specific Windows smoke test. Switching providers between sessions preserves settings and history.

## M4 — Test, package and release

- Give iTech Voice its own application identity, executable, installer entry, data directories, instance lock and update channel. Check shortcut conflicts when both applications are installed.
- Test on a separate Windows machine before installing on the primary workstation. Cover microphone permissions, device changes, global shortcuts, live typing, clipboard restoration, history, restart after a crash and offline recovery. Check existing Hex features and platform regression suites.
- Produce a versioned ZIP and Windows installer from the tested revision. Publish release notes, build provenance and SHA-256 checksums. Follow the [Windows signing guide](windows-signing.md) and [release process](releasing.md) for isolated signing and publishing.
- Verify installation alongside Hex, upgrade, uninstall and rollback to the previous verified release. Document how to back up and restore iTech Voice settings and history.

**Release criteria** — The separate test machine passes the installation and recovery checks. Verify the downloaded artifact against the published checksum and signature before installing on the primary workstation.
