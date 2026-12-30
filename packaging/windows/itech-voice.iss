; Isolated, unsigned preview installer. No official Hex receipt, updater, PATH,
; service, or data migration. Inno tracks only the files this installer owns.
#ifndef AppVersion
  #error Pass /DAppVersion=<version>
#endif
#ifndef Executable
  #error Pass /DExecutable=<path>
#endif
#ifndef Console
  #error Pass /DConsole=<path>
#endif

[Setup]
AppId={{932B8F37-04FA-4C5B-AE62-19D29750EA7C}
AppName=iTech Voice Preview
AppVersion={#AppVersion}
AppVerName=iTech Voice Preview {#AppVersion}
AppPublisher=iTech
AppSupportURL=https://github.com/itechbg/hex/issues
AppUpdatesURL=https://github.com/itechbg/hex/actions
PrivilegesRequired=lowest
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
DefaultDirName={localappdata}\Programs\iTech Voice
DisableDirPage=yes
UsePreviousAppDir=no
DisableProgramGroupPage=yes
UninstallDisplayName=iTech Voice Preview
UninstallDisplayIcon={app}\itech-voice.exe
SetupIconFile=..\..\resources\windows\hex.ico
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir={#OutputDir}
OutputBaseFilename=itech-voice-setup-{#AppVersion}-windows-x64
CloseApplications=yes
RestartApplications=no
MinVersion=10.0

[Files]
Source: "{#Executable}"; DestDir: "{app}"; DestName: "itech-voice.exe"; Flags: ignoreversion
Source: "{#Console}"; DestDir: "{app}"; DestName: "itech-voice.com"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\docs\ITECH_PREVIEW.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\docs\ITECH_GOOGLE_SETUP.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\iTech Voice Preview"; Filename: "{app}\itech-voice.exe"; Parameters: "app"; WorkingDir: "{app}"; Comment: "iTech Voice preview, based on Hex"

[Run]
Filename: "{app}\itech-voice.exe"; Parameters: "app"; Description: "Open iTech Voice Preview"; Flags: postinstall nowait skipifsilent

[Registry]
; Remove only this app's optional login registration when uninstalling.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "iTech Voice"; Flags: uninsdeletevalue

; User settings, history, credentials, and downloaded models remain on uninstall.
; There is intentionally no recursive delete and no official Hex registration.
