# iTech Voice Preview for Windows x64

This experimental fork is based on Hex and preserves its local model catalog,
dictation shortcut, HUD, History, and paste behavior. Download a local model
in the app before dictating. Local recognition is the default; cloud services
require an explicit Labs opt-in. The inherited interface still uses Hex's name
in some text and its icon. The installed application is iTech Voice Preview.

The installer is unsigned. Windows may block it under Smart App Control or an
organization's software policy. No signing certificate is available for this
preview. Do not disable your security policy to install it.

## Install and remove

Use the versioned setup executable from the fork's successful **iTech Voice
Windows preview** Actions run, together with `SHA256SUMS.txt`. Extract the
artifact ZIP before opening setup. Compare its SHA256 with
`Get-FileHash .\itech-voice-setup-<version>-windows-x64.exe`.
Install and try it first on a noncritical Windows 10/11 x64 computer.

Setup installs for the current user without administrator access in
`%LOCALAPPDATA%\Programs\iTech Voice`, and adds an **iTech Voice Preview** Start
Menu shortcut. The terminal entry point is `itech-voice.com` in that folder;
setup does not change PATH. Close the app before reinstalling or removing it.
Uninstall through Windows Settings > Apps > iTech Voice Preview.

Settings and History live in `%APPDATA%\itech-voice`; models and logs live in
`%LOCALAPPDATA%\itech-voice`; personal transforms live in
`%USERPROFILE%\.config\itech-voice`. Uninstall preserves these user files.
The official Hex install and its settings are separate. Avoid running both
apps with the same dictation shortcut at the same time.
Windows previews use `ITECH_VOICE_APPLICATION_SUPPORT_DIR` for an explicit
data override and ignore Hex's `HEX_APPLICATION_SUPPORT_DIR` override.

Automatic updates and adoption of legacy Hex installations are disabled in
this fork. Install subsequent preview builds manually from this repository.
No official Hex update feed is used. A preview installer can replace a newer
preview with an older one, but settings compatibility across downgrades is
not guaranteed.

## First local dictation

Open the Start Menu entry, select a local model and wait for its download to
finish. For Bulgarian, choose **Bulgarian** and a multilingual Whisper model
such as large-v3 turbo. An English-only model will not recognize Bulgarian.
Check the dictation shortcut shown in the app, focus a blank Notepad document,
and dictate one short sentence. Verify the HUD, pasted result and History
before using the preview in other applications. Local dictation needs no
Google account or cloud credentials.

## Google experiment

The Google Cloud Speech-to-Text V2 transport targets Bulgarian (`bg-BG`) with
Chirp 3 in the EU region. Follow [Google setup](ITECH_GOOGLE_SETUP.md).
Credentials use Windows current-user DPAPI; no credentials are bundled.
The initial diagnostic streams an explicitly chosen WAV, with consent,
and prints only final text. Google global-shortcut streaming and graphical
credential controls are under development; this preview retains local
dictation as the usable default.

Hosted checks cover synthetic speech sessions, credentials storage, desktop
regressions, executable dependencies, and silent install/uninstall. A person
must still verify microphone capture, the global shortcut, HUD, clipboard
paste, and recognition on the test computer. No live Google request is part
of CI, and this preview makes no claim of live Google validation.
