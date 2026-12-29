param(
    [string]$Version = "3.0.0"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

Write-Host "1/4 Running workspace tests..." -ForegroundColor Cyan
cargo test --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "2/4 Building release binary..." -ForegroundColor Cyan
cargo build --release -p cmdgui-app
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$distDir = Join-Path $root "dist"
New-Item -ItemType Directory -Path $distDir -Force | Out-Null

$exePath = Join-Path $root "target\release\cmdgui-app.exe"
$portablePath = Join-Path $distDir "CmdGUI_${Version}_x64-portable.exe"
Copy-Item -Path $exePath -Destination $portablePath -Force

$makensisCmd = Get-Command makensis -ErrorAction SilentlyContinue
$makensisPath = if ($makensisCmd) {
    $makensisCmd.Source
} else {
    @(
        'C:\Program Files (x86)\NSIS\makensis.exe',
        'C:\Program Files\NSIS\makensis.exe',
        (Join-Path $env:LOCALAPPDATA 'tauri\NSIS\makensis.exe')
    ) | Where-Object { Test-Path $_ } | Select-Object -First 1
}

$installerPath = Join-Path $distDir "CmdGUI_${Version}_x64-setup.exe"
if ($makensisPath) {
    Write-Host "3/4 Building NSIS installer..." -ForegroundColor Cyan
    & $makensisPath "/DVERSION=$Version" (Join-Path $root "packaging\installer.nsi")
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} else {
    Write-Host "3/4 Skipping NSIS installer (makensis not found). Install with: winget install NSIS.NSIS" -ForegroundColor Yellow
}

$hashTarget = if (Test-Path $installerPath) { $installerPath } else { $portablePath }
$hash = (Get-FileHash -Path $hashTarget -Algorithm SHA256).Hash.ToLowerInvariant()

Write-Host "4/4 Generating dist/latest.json..." -ForegroundColor Cyan
$manifest = @{
    version      = $Version
    notes        = "CmdGUI v$Version"
    pub_date     = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    download_url = "https://github.com/Harrys-HQ/CMDGui/releases/download/v$Version/CmdGUI_${Version}_x64-setup.exe"
    sha256       = $hash
} | ConvertTo-Json -Depth 4

Set-Content -Path (Join-Path $distDir "latest.json") -Value $manifest -Encoding UTF8

Write-Host "Done! Portable: $portablePath (SHA-256: $hash)" -ForegroundColor Green
