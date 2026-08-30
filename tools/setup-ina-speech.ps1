$ErrorActionPreference = "Stop"

$projectRoot = Split-Path -Parent $PSScriptRoot
$venvPath = Join-Path $projectRoot ".venv-ina-speech"
$pythonPath = Join-Path $venvPath "Scripts\python.exe"

& py -3.13 -m venv $venvPath
if ($LASTEXITCODE -ne 0) { throw "Python 3.13 est requis pour inaSpeechSegmenter." }

& $pythonPath -m pip install --upgrade pip
if ($LASTEXITCODE -ne 0) { throw "La mise à jour de pip a échoué." }

# Install the Windows CPU runtime explicitly. Do not install the package's
# tensorflow[and-cuda] or onnxruntime-gpu extras on this Intel-only machine.
# The remaining upstream runtime dependencies are installed explicitly because
# inaSpeechSegmenter is installed with --no-deps to avoid those GPU extras.
& $pythonPath -m pip install --no-cache-dir "tensorflow==2.20.0" numpy pandas scikit-image pyannote.core matplotlib Pyro4 pytextgrid soundfile onnxruntime
if ($LASTEXITCODE -ne 0) { throw "Les dépendances CPU de inaSpeechSegmenter n’ont pas pu être installées." }

& $pythonPath -m pip install --no-cache-dir --no-deps "inaSpeechSegmenter==0.8.0"
if ($LASTEXITCODE -ne 0) { throw "inaSpeechSegmenter n’a pas pu être installé." }

& $pythonPath -c "import inaSpeechSegmenter, onnxruntime, tensorflow; print('inaSpeechSegmenter', inaSpeechSegmenter.__version__); print('tensorflow', tensorflow.__version__); print('onnxruntime', onnxruntime.__version__)"
if ($LASTEXITCODE -ne 0) { throw "Le chargement de inaSpeechSegmenter a échoué après installation." }

Write-Host "inaSpeechSegmenter CPU est prêt. Relancez pnpm run dev puis analysez une courte vidéo de test."
