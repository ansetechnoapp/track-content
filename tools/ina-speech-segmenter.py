#!/usr/bin/env python3
"""Run inaSpeechSegmenter as a local speech/music/noise classifier.

The Node speech-removal server calls this small adapter instead of relying on
the package's batch CLI.  It deliberately disables gender classification: the
only labels needed by this project are speech, music, noise and noEnergy.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
from pathlib import Path


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Classify local media as speech, music, noise or silence.")
    parser.add_argument("--input", required=True, help="Input media path")
    parser.add_argument("--output", required=True, help="Output JSON path")
    parser.add_argument("--ffmpeg", required=True, help="FFmpeg executable path")
    parser.add_argument("--batch-size", type=int, default=32)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    input_path = Path(args.input).resolve()
    output_path = Path(args.output).resolve()
    output_path.parent.mkdir(parents=True, exist_ok=True)

    ffmpeg_value = str(args.ffmpeg)
    ffmpeg_path = Path(ffmpeg_value)
    if not ffmpeg_path.is_absolute():
        resolved_ffmpeg = shutil.which(ffmpeg_value)
        if not resolved_ffmpeg:
            raise FileNotFoundError(f"FFmpeg introuvable dans le PATH : {ffmpeg_value}")
        ffmpeg_path = Path(resolved_ffmpeg)
    else:
        ffmpeg_path = ffmpeg_path.resolve()

    # Keep downloaded INA model files with the project instead of scattering
    # them in a global cache. The folder is ignored alongside other models.
    project_root = Path(__file__).resolve().parents[1]
    os.environ.setdefault("KERAS_HOME", str(project_root / "models"))
    os.environ.setdefault("TF_CPP_MIN_LOG_LEVEL", "2")

    from inaSpeechSegmenter import Segmenter

    segmenter = Segmenter(
        vad_engine="smn",
        detect_gender=False,
        ffmpeg=str(ffmpeg_path),
        batch_size=max(1, args.batch_size),
        energy_ratio=0.03,
    )
    raw_segments = segmenter(str(input_path))
    segments = [
        {"label": str(label), "start": float(start), "end": float(end)}
        for label, start, end in raw_segments
        if float(end) > float(start)
    ]
    payload = {"engine": "inaSpeechSegmenter", "vadEngine": "smn", "segments": segments}
    output_path.write_text(json.dumps(payload, ensure_ascii=False), encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
