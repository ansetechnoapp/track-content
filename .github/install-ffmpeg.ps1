# Installs the FFmpeg build used on the development machine (winget BtbN.FFmpeg.LGPL.8.1).
# The Chocolatey package has no libopenh264, the encoder the app relies on.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$url = 'https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-10-31-12-59/ffmpeg-n8.1.3-27-g8dca1586f4-win64-lgpl-8.1.zip'
$sha256 = 'd4c2a42673917b4a97104a3e9f082729a9730796b98664e37c0b7eba6c6c613d'

$archive = Join-Path $env:RUNNER_TEMP 'ffmpeg.zip'
$folder = Join-Path $env:RUNNER_TEMP 'ffmpeg'
Invoke-WebRequest -Uri $url -OutFile $archive -MaximumRetryCount 3 -RetryIntervalSec 5
$actual = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash
if ($actual -ne $sha256) { throw "Unexpected FFmpeg archive: $actual" }
Expand-Archive -LiteralPath $archive -DestinationPath $folder -Force
$ffmpeg = (Get-ChildItem -LiteralPath $folder -Recurse -Filter ffmpeg.exe | Select-Object -First 1).FullName
Split-Path -Parent $ffmpeg | Out-File -FilePath $env:GITHUB_PATH -Append -Encoding utf8
# pnpm does not run the ffmpeg-static download: this variable replaces its binary.
"FFMPEG_BIN=$ffmpeg" | Out-File -FilePath $env:GITHUB_ENV -Append -Encoding utf8
& $ffmpeg -hide_banner -version | Select-Object -First 1
