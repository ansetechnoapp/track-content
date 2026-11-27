#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
project_root="$(cd "$script_dir/.." && pwd)"
venv_path="$project_root/.venv-ina-speech"

if command -v py >/dev/null 2>&1; then
  py -3.13 -m venv "$venv_path" || { echo "Python 3.13 est requis pour inaSpeechSegmenter." >&2; exit 1; }
elif command -v python3.13 >/dev/null 2>&1; then
  python3.13 -m venv "$venv_path" || { echo "Python 3.13 est requis pour inaSpeechSegmenter." >&2; exit 1; }
elif command -v python3 >/dev/null 2>&1; then
  python3 -m venv "$venv_path" || { echo "Python 3.13 est requis pour inaSpeechSegmenter." >&2; exit 1; }
else
  echo "Python 3.13 est requis pour inaSpeechSegmenter." >&2
  exit 1
fi

if [ -f "$venv_path/Scripts/python.exe" ]; then
  python_path="$venv_path/Scripts/python.exe"
else
  python_path="$venv_path/bin/python"
fi

"$python_path" -m pip install --upgrade pip || { echo "La mise à jour de pip a échoué." >&2; exit 1; }

# Install the CPU runtime explicitly. Do not install the package's
# tensorflow[and-cuda] or onnxruntime-gpu extras on Intel-only machines.
# The remaining upstream runtime dependencies are installed explicitly because
# inaSpeechSegmenter is installed with --no-deps to avoid those GPU extras.
"$python_path" -m pip install --no-cache-dir "tensorflow==2.20.0" numpy pandas scikit-image pyannote.core matplotlib Pyro4 pytextgrid soundfile onnxruntime \
  || { echo "Les dépendances CPU de inaSpeechSegmenter n’ont pas pu être installées." >&2; exit 1; }

"$python_path" -m pip install --no-cache-dir --no-deps "inaSpeechSegmenter==0.8.0" \
  || { echo "inaSpeechSegmenter n’a pas pu être installé." >&2; exit 1; }

"$python_path" -c "import inaSpeechSegmenter, onnxruntime, tensorflow; print('inaSpeechSegmenter', inaSpeechSegmenter.__version__); print('tensorflow', tensorflow.__version__); print('onnxruntime', onnxruntime.__version__)" \
  || { echo "Le chargement de inaSpeechSegmenter a échoué après installation." >&2; exit 1; }

echo "inaSpeechSegmenter CPU est prêt. Relancez pnpm run dev puis analysez une courte vidéo de test."
