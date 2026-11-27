#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
project_root="$(cd "$script_dir/.." && pwd)"
venv_path="$project_root/.venv-otio"

if [ -f "$venv_path/Scripts/python.exe" ]; then
  python_path="$venv_path/Scripts/python.exe"
elif [ -f "$venv_path/bin/python" ]; then
  python_path="$venv_path/bin/python"
else
  if command -v py >/dev/null 2>&1; then
    py -3.13 -m venv "$venv_path" || { echo "Python 3.13 est requis pour l’environnement OpenTimelineIO." >&2; exit 1; }
  elif command -v python3.13 >/dev/null 2>&1; then
    python3.13 -m venv "$venv_path" || { echo "Python 3.13 est requis pour l’environnement OpenTimelineIO." >&2; exit 1; }
  elif command -v python3 >/dev/null 2>&1; then
    python3 -m venv "$venv_path" || { echo "Python 3.13 est requis pour l’environnement OpenTimelineIO." >&2; exit 1; }
  else
    echo "Python 3.13 est introuvable. Installez Python 3.13 depuis python.org." >&2
    exit 1
  fi

  if [ -f "$venv_path/Scripts/python.exe" ]; then
    python_path="$venv_path/Scripts/python.exe"
  else
    python_path="$venv_path/bin/python"
  fi
fi

"$python_path" -m pip install --disable-pip-version-check --upgrade OpenTimelineIO \
  || { echo "OpenTimelineIO n’a pas pu être installé dans $venv_path." >&2; exit 1; }

"$python_path" -c "import opentimelineio as otio; print('OpenTimelineIO', getattr(otio, '__version__', 'inconnu')); print(otio.__file__)" \
  || { echo "OpenTimelineIO est installé mais ne peut pas être importé." >&2; exit 1; }

echo "OpenTimelineIO est prêt dans $venv_path"
echo "Utilisez $python_path pour les scripts OTIO du projet."
