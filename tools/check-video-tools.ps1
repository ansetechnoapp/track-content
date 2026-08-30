$ErrorActionPreference = "Stop"

$projectRoot = Split-Path -Parent $PSScriptRoot
$kdenliveCandidates = @(
  $env:KDENLIVE_PATH,
  "C:\Program Files\Kdenlive\bin\kdenlive.exe",
  "C:\Program Files (x86)\Kdenlive\bin\kdenlive.exe",
  (Join-Path $env:LOCALAPPDATA "Programs\Kdenlive\bin\kdenlive.exe")
) | Where-Object { $_ -and $_.Trim() } | Select-Object -Unique

$kdenlivePath = $kdenliveCandidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
$otioPython = Join-Path $projectRoot ".venv-otio\Scripts\python.exe"
$ffmpeg = Get-Command ffmpeg -ErrorAction SilentlyContinue
$ok = $true

if ($kdenlivePath) {
  $version = (& $kdenlivePath --version 2>&1 | Select-Object -First 1)
  Write-Host "Kdenlive : READY - $kdenlivePath - $version"
} else {
  Write-Host "Kdenlive : MISSING - run pnpm run video:setup-kdenlive or set KDENLIVE_PATH."
  $ok = $false
}

if ($ffmpeg) {
  Write-Host "FFmpeg   : READY - $($ffmpeg.Source)"
} else {
  Write-Host "FFmpeg   : MISSING - local video rendering will not work."
  $ok = $false
}

if (Test-Path -LiteralPath $otioPython) {
  $otioCode = "import opentimelineio as otio; print(getattr(otio, '__version__', 'unknown'))"
  $otioVersion = (& $otioPython -c $otioCode 2>&1)
  if ($LASTEXITCODE -eq 0) {
    Write-Host "OTIO     : READY - $otioPython - version $otioVersion"
  } else {
    Write-Host "OTIO     : ERROR - the environment exists but the module cannot load."
    $ok = $false
  }
} else {
  Write-Host "OTIO     : MISSING - run pnpm run video:setup-otio."
  $ok = $false
}

if (-not $ok) { exit 1 }
Write-Host "All required local video tools are ready."
