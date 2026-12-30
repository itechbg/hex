# Google Cloud speech setup

This experimental integration uses Google Cloud Speech-to-Text V2, not a
Gemini/AI Studio API key. Billing must be enabled. Start with a separate
Windows test machine and a small recording you consent to send to Google.
Use the isolated [iTech Voice Preview](ITECH_PREVIEW.md) from a successful
Windows preview workflow run.

## Browser-only credential setup

1. In [Google Cloud Console](https://console.cloud.google.com/), create a
   project and enable billing, then enable **Cloud Speech-to-Text API**.
   [Google's setup guide](https://docs.cloud.google.com/speech-to-text/docs/streaming-recognize).
2. Open **IAM & Admin > Service Accounts**, create `itech-voice`, and grant
   **Cloud Speech Client** in this project. The integration uses an implicit
   recognizer and does not need Owner or Editor access.
   [Speech IAM roles](https://docs.cloud.google.com/speech-to-text/docs/iam).
3. Open this account's **Keys > Add key > Create new key > JSON**. Save it
   outside every source checkout, shared folder and repository. Do not send
   it in chat or upload it to GitHub. Google recommends keyless alternatives
   where practical; a long-lived service-account key must be kept private
   and revoked when no longer needed.
   [Google's key instructions](https://docs.cloud.google.com/iam/docs/keys-create-delete).

No local Google Cloud SDK or Rust tools are required for these browser steps.
If an organization blocks key creation, respect that policy; a different
authentication flow will be needed.

## Experimental compiled-command workflow

These commands are for a verified compiled fork on a test machine. They do
not invoke Cargo or install developer tools. Turn on **Labs > Remote
dictation** in that fork before using them.

```powershell
$voice = Join-Path $env:LOCALAPPDATA 'Programs\iTech Voice\itech-voice.com'
& $voice google-speech import-credentials "C:\private\google-speech.json"
& $voice google-speech status
& $voice google-speech transcribe "C:\private\consented-short-sample.wav" --allow-cloud
```

Import validates the JSON and signing key without contacting Google, then
stores a DPAPI-protected copy for the current Windows user under the separate
`%APPDATA%\itech-voice` folder. No private key enters `settings.json`, the
source checkout, History, or diagnostic logs. The original downloaded JSON
is not removed automatically: keep control of that original and revoke the
key in Google Cloud if it is exposed.

The diagnostic requires a mono, 16 kHz, 16-bit PCM WAV shorter than 230 seconds.
It streams in real time using `bg-BG`, `chirp_3` and the EU endpoint, and
prints only the final transcript. Audio is sent only by the explicit
`transcribe ... --allow-cloud` command. It does not open the microphone,
paste text, save History, or change Hex's default local model.

Google global-shortcut routing, Settings connection controls, and long-session
rollover are not complete yet. Do not describe
this diagnostic as the completed live-dictation feature.
