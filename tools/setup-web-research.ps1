$ErrorActionPreference = "Stop"

$projectRoot = Split-Path -Parent $PSScriptRoot
$venvPath = Join-Path $projectRoot ".venv-web-research"
$pythonPath = Join-Path $venvPath "Scripts\python.exe"

if (-not (Get-Command py -ErrorAction SilentlyContinue)) {
  throw "Le lanceur Python 'py' est introuvable. Installez Python 3.13 gratuitement depuis python.org."
}

if (-not (Test-Path -LiteralPath $pythonPath)) {
  & py -3.13 -m venv $venvPath
  if ($LASTEXITCODE -ne 0) { throw "Python 3.13 est requis pour l'environnement web-research." }
}

& $pythonPath -m pip install --disable-pip-version-check --upgrade yt-dlp youtube-transcript-api ddgs trafilatura imagehash scenedetect
if ($LASTEXITCODE -ne 0) { throw "Les paquets web-research n'ont pas pu être installés dans $venvPath." }

& $pythonPath -c "import yt_dlp, youtube_transcript_api, ddgs, trafilatura, imagehash, scenedetect; print('WEB_RESEARCH_READY')"
if ($LASTEXITCODE -ne 0) { throw "L'environnement web-research est installé mais un module ne charge pas." }

Write-Host "Environnement web-research prêt dans $venvPath"
