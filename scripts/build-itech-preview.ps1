[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string]$Executable,
    [Parameter(Mandatory)] [string]$Console,
    [Parameter(Mandatory)] [string]$Version,
    [Parameter(Mandatory)] [string]$OutDir
)
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^0\.1\.0-alpha\.\d+$') { throw 'Expected 0.1.0-alpha.<build>.' }
$executablePath = (Resolve-Path -LiteralPath $Executable).Path
$consolePath = (Resolve-Path -LiteralPath $Console).Path
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$outputPath = (Resolve-Path -LiteralPath $OutDir).Path
$compilerPath = @(
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
    (Get-Command ISCC.exe -ErrorAction SilentlyContinue | ForEach-Object Source)
) | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
if (-not $compilerPath) {
    throw 'The hosted Windows image must provide Inno Setup 6. No local SDK installation is performed.'
}
Write-Host "Packaging with Inno Setup $((Get-Item -LiteralPath $compilerPath).VersionInfo.ProductVersion)"
$rootPath = Split-Path -Parent $PSScriptRoot
$installerPath = Join-Path $rootPath 'packaging\windows\itech-voice.iss'
& $compilerPath /Qp "/DAppVersion=$Version" "/DExecutable=$executablePath" "/DConsole=$consolePath" "/DOutputDir=$outputPath" $installerPath
if ($LASTEXITCODE -ne 0) { throw 'iTech Voice preview packaging failed.' }
$setupPath = Join-Path $outputPath "itech-voice-setup-$Version-windows-x64.exe"
if (-not (Test-Path -LiteralPath $setupPath)) { throw 'The installer is missing.' }
Get-FileHash -LiteralPath $setupPath -Algorithm SHA256
