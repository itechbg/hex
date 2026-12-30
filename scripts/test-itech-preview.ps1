# Disposable GitHub runner only. Never run setup or the app on the development PC.
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$Version
)
$ErrorActionPreference = 'Stop'
# The cloud-gate check below intentionally expects a native exit code of 1.
$PSNativeCommandUseErrorActionPreference = $false
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows' -or -not $env:RUNNER_TEMP) {
    throw 'Install/uninstall smoke tests are restricted to disposable GitHub Windows runners.'
}
$installerPath = (Resolve-Path -LiteralPath $Installer).Path
$installPath = Join-Path $env:LOCALAPPDATA 'Programs\iTech Voice'
$supportPath = Join-Path $env:APPDATA 'itech-voice'
$hexPath = Join-Path $env:APPDATA 'hex'
$hexLocalPath = Join-Path $env:LOCALAPPDATA 'hex'
$runPath = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$shortcutPath = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\iTech Voice Preview.lnk'
$hexShortcutPath = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Hex.lnk'
if ((Test-Path -LiteralPath $installPath) -or (Test-Path -LiteralPath $hexPath) -or
    (Test-Path -LiteralPath $hexShortcutPath) -or (Test-Path -LiteralPath (Join-Path $supportPath 'keep-on-uninstall'))) {
    throw 'The smoke test requires a fresh runner profile.'
}
New-Item -ItemType Directory -Force -Path $hexPath, $hexLocalPath, $supportPath | Out-Null
Set-Content -LiteralPath (Join-Path $hexPath 'settings.json') -Value '{"preview_test":"official-settings"}' -NoNewline
Set-Content -LiteralPath (Join-Path $hexLocalPath 'model-sentinel') -Value 'official-model' -NoNewline
Set-Content -LiteralPath (Join-Path $supportPath 'keep-on-uninstall') -Value 'preview-user-data' -NoNewline
Set-Content -LiteralPath $hexShortcutPath -Value 'official-shortcut-sentinel' -NoNewline
New-Item -Path $runPath -Force | Out-Null
if (Get-ItemProperty -LiteralPath $runPath -Name Hex -ErrorAction SilentlyContinue) {
    throw 'An existing Hex startup registration is unexpected on this runner.'
}
New-ItemProperty -LiteralPath $runPath -Name Hex -Value 'official-startup-sentinel' -PropertyType String | Out-Null
$before = @{}
foreach ($path in @((Join-Path $hexPath 'settings.json'), (Join-Path $hexLocalPath 'model-sentinel'), $hexShortcutPath)) {
    $before[$path] = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
}
function Assert-Isolated {
    foreach ($path in $before.Keys) {
        if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $before[$path]) {
            throw 'An official Hex sentinel changed.'
        }
    }
    if ((Get-ItemPropertyValue -LiteralPath $runPath -Name Hex) -ne 'official-startup-sentinel') {
        throw 'Official Hex startup registration changed.'
    }
}
function Install-Preview {
    $process = Start-Process -FilePath $installerPath -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "Setup failed: $($process.ExitCode)" }
}
Install-Preview
$guiPath = Join-Path $installPath 'itech-voice.exe'
$consolePath = Join-Path $installPath 'itech-voice.com'
if (-not (Test-Path -LiteralPath $guiPath) -or -not (Test-Path -LiteralPath $shortcutPath)) {
    throw 'Setup did not install the application and shortcut.'
}
$reported = & $consolePath --version
if ($LASTEXITCODE -ne 0 -or $reported -notmatch [regex]::Escape($Version)) { throw 'Installed version mismatch.' }
# An inherited Hex override must not redirect this fork into official data.
$env:HEX_APPLICATION_SUPPORT_DIR = $hexPath
$identity = & $consolePath preview-info | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or $identity.application -ne 'iTech Voice' -or
    -not $identity.official_updates_disabled -or
    $identity.support_dir -ne $supportPath -or
    $identity.models_dir -ne (Join-Path $env:LOCALAPPDATA 'itech-voice\models') -or
    $identity.config_dir -ne (Join-Path $env:USERPROFILE '.config\itech-voice')) {
    throw 'Installed application identity or data isolation is incorrect.'
}
& $consolePath google-speech --help | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'The Google diagnostic CLI is missing.' }
# Exercise the compiled cloud gate with a fresh settings root and no secrets.
$env:ITECH_VOICE_APPLICATION_SUPPORT_DIR = Join-Path $env:RUNNER_TEMP 'itech-cloud-gate'
$gateMessage = (& $consolePath google-speech status 2>&1 | Out-String)
if ($LASTEXITCODE -ne 1 -or $gateMessage -notmatch 'Enable Labs > Remote dictation') {
    throw 'The Google diagnostic must refuse to run when its Labs feature is off.'
}
if (Test-Path -LiteralPath (Join-Path $env:ITECH_VOICE_APPLICATION_SUPPORT_DIR 'google-service-account.dpapi')) {
    throw 'The disabled diagnostic created a credential document.'
}
Remove-Item Env:\ITECH_VOICE_APPLICATION_SUPPORT_DIR
Assert-Isolated
# Reinstall the same build to verify the per-user upgrade path.
Install-Preview
Assert-Isolated
$uninstallerPath = Join-Path $installPath 'unins000.exe'
$process = Start-Process -FilePath $uninstallerPath -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -WindowStyle Hidden -Wait -PassThru
if ($process.ExitCode -ne 0) { throw "Uninstall failed: $($process.ExitCode)" }
if ((Test-Path -LiteralPath $guiPath) -or (Test-Path -LiteralPath $consolePath) -or (Test-Path -LiteralPath $shortcutPath)) {
    throw 'Uninstall left the installed program or shortcut behind.'
}
if ((Get-Content -Raw -LiteralPath (Join-Path $supportPath 'keep-on-uninstall')) -ne 'preview-user-data') {
    throw 'Uninstall removed preview user data.'
}
Assert-Isolated
Write-Host 'PASS: version, data isolation, install, reinstall, uninstall, and retained user data.'
exit 0
