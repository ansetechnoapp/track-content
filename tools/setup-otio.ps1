$ErrorActionPreference = "Stop"

$projectRoot = Split-Path -Parent $PSScriptRoot
$venvPath = Join-Path $projectRoot ".venv-otio"
$pythonPath = Join-Path $venvPath "Scripts\python.exe"

if (-not (Get-Command py -ErrorAction SilentlyContinue)) {
  throw "Le lanceur Python 'py' est introuvable. Installez Python 3.13 gratuitement depuis python.org."
}

if (-not (Test-Path -LiteralPath $pythonPath)) {
  & py -3.13 -m venv $venvPath
  if ($LASTEXITCODE -ne 0) { throw "Python 3.13 est requis pour l’environnement OpenTimelineIO." }
}

& $pythonPath -m pip install --disable-pip-version-check --upgrade OpenTimelineIO
if ($LASTEXITCODE -ne 0) { throw "OpenTimelineIO n’a pas pu être installé dans $venvPath." }

& $pythonPath -c "import opentimelineio as otio; print('OpenTimelineIO', getattr(otio, '__version__', 'inconnu')); print(otio.__file__)"
if ($LASTEXITCODE -ne 0) { throw "OpenTimelineIO est installé mais ne peut pas être importé." }

Write-Host "OpenTimelineIO est prêt dans $venvPath"
Write-Host "Utilisez .\.venv-otio\Scripts\python.exe pour les scripts OTIO du projet."
