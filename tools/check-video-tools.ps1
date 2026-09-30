$ErrorActionPreference = "Stop"

$projectRoot = Split-Path -Parent $PSScriptRoot
$otioPython = Join-Path $projectRoot ".venv-otio\Scripts\python.exe"
$ffmpeg = Get-Command ffmpeg -ErrorAction SilentlyContinue
$ffprobe = Get-Command ffprobe -ErrorAction SilentlyContinue
$ok = $true

if ($ffmpeg) {
  Write-Host "FFmpeg   : READY - $($ffmpeg.Source)"
} else {
  Write-Host "FFmpeg   : MISSING - conversions and technical media checks are unavailable."
  $ok = $false
}

if ($ffprobe) {
  Write-Host "FFprobe  : READY - $($ffprobe.Source)"
} else {
  Write-Host "FFprobe  : MISSING - media manifests cannot inspect video streams."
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
Write-Host "Video prerequisites are ready. CapCut remains the project's editing application."
