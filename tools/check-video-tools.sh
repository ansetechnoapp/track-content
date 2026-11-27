#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
project_root="$(cd "$script_dir/.." && pwd)"

if [ -f "$project_root/.venv-otio/Scripts/python.exe" ]; then
  otio_python="$project_root/.venv-otio/Scripts/python.exe"
elif [ -f "$project_root/.venv-otio/bin/python" ]; then
  otio_python="$project_root/.venv-otio/bin/python"
else
  otio_python=""
fi

ok=1

if ffmpeg_path="$(command -v ffmpeg 2>/dev/null)"; then
  echo "FFmpeg   : READY - $ffmpeg_path"
else
  echo "FFmpeg   : MISSING - conversions and technical media checks are unavailable."
  ok=0
fi

if ffprobe_path="$(command -v ffprobe 2>/dev/null)"; then
  echo "FFprobe  : READY - $ffprobe_path"
else
  echo "FFprobe  : MISSING - media manifests cannot inspect video streams."
  ok=0
fi

if [ -n "$otio_python" ]; then
  if otio_version="$("$otio_python" -c "import opentimelineio as otio; print(getattr(otio, '__version__', 'unknown'))" 2>&1)"; then
    echo "OTIO     : READY - $otio_python - version $otio_version"
  else
    echo "OTIO     : ERROR - the environment exists but the module cannot load."
    ok=0
  fi
else
  echo "OTIO     : MISSING - run pnpm run video:setup-otio."
  ok=0
fi

if [ "$ok" -ne 1 ]; then
  exit 1
fi

echo "Video prerequisites are ready. CapCut remains the project's editing application."
