#!/usr/bin/env python3
"""Détection CPU légère de présence humaine dans une vidéo.

Le script ne fait pas de reconnaissance faciale et ne cherche pas à lire les
lèvres. Il répond uniquement à la question : « une personne est-elle visible
dans cette image ? ». Les images sont décodées par FFmpeg à une cadence faible
et envoyées directement à ONNX Runtime, sans extraire toute la vidéo sur disque.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import queue
from pathlib import Path
import subprocess
import sys
import threading
import time
from typing import Iterable

import numpy as np
import onnxruntime as ort


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Détecte les plages où une personne est visible.")
    parser.add_argument("video", type=Path)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--ffmpeg", default="ffmpeg")
    parser.add_argument("--sample-fps", type=float, default=1.0)
    parser.add_argument("--confidence", type=float, default=0.42)
    parser.add_argument("--padding", type=float, default=0.75)
    parser.add_argument("--merge-gap", type=float, default=1.25)
    parser.add_argument("--start-time", type=float, default=0.0)
    parser.add_argument("--duration", type=float, default=None)
    parser.add_argument("--json", type=Path, required=True)
    return parser.parse_args()


def run_probe(ffmpeg: str, video: Path) -> tuple[float, int, int, float]:
    # FFmpeg, not ffprobe, is deliberately used for decoding. Reading the
    # short metadata banner keeps this tool compatible with the bundled
    # ffmpeg-static binary as well as a system FFmpeg installation.
    probe = subprocess.run(
        [
            ffmpeg,
            "-hide_banner",
            "-i",
            str(video),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    text = f"{probe.stdout}\n{probe.stderr}"
    duration = 0.0
    width = 0
    height = 0
    import re

    duration_match = re.search(r"Duration:\s+(\d+):(\d+):(\d+(?:\.\d+)?)", text)
    if duration_match:
        duration = int(duration_match.group(1)) * 3600 + int(duration_match.group(2)) * 60 + float(duration_match.group(3))
    video_match = re.search(r"Video:.*?,\s*(\d+)x(\d+)", text)
    if video_match:
        width = int(video_match.group(1))
        height = int(video_match.group(2))
    fps_match = re.search(r"(\d+(?:\.\d+)?)\s*tbr", text)
    source_fps = float(fps_match.group(1)) if fps_match else 0.0
    if duration <= 0 or width <= 0 or height <= 0:
        raise RuntimeError("FFmpeg n'a pas pu lire la durée ou la résolution de la vidéo.")
    return duration, width, height, source_fps


def frame_reader(ffmpeg: str, video: Path, sample_fps: float, size: int, start_time: float, duration: float) -> tuple[subprocess.Popen[bytes], int]:
    # The model is exported with a fixed 640x640 input. Padding is done by
    # FFmpeg, which is faster and avoids a full-resolution frame in Python.
    filter_graph = f"fps={sample_fps:g},scale={size}:{size}:force_original_aspect_ratio=decrease,pad={size}:{size}:(ow-iw)/2:(oh-ih)/2:color=gray"
    process = subprocess.Popen(
        [
            ffmpeg,
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            f"{start_time:.6f}",
            "-i",
            str(video),
            "-t",
            f"{duration:.6f}",
            "-an",
            "-sn",
            "-dn",
            "-vf",
            filter_graph,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "pipe:1",
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        bufsize=0,
    )
    return process, size * size * 3


def read_frames(process: subprocess.Popen[bytes], frame_bytes: int) -> Iterable[bytes]:
    if process.stdout is None:
        raise RuntimeError("La sortie vidéo FFmpeg est indisponible.")
    while True:
        chunks: list[bytes] = []
        remaining = frame_bytes
        while remaining > 0:
            chunk = process.stdout.read(remaining)
            if not chunk:
                break
            chunks.append(chunk)
            remaining -= len(chunk)
        if not chunks:
            break
        if remaining:
            raise RuntimeError("FFmpeg a produit une image vidéo incomplète.")
        yield b"".join(chunks)


def read_frames_with_timeout(
    process: subprocess.Popen[bytes], frame_bytes: int, timeout_seconds: float = 120.0
) -> Iterable[bytes]:
    """Read frames without letting a stalled FFmpeg pipe block the UI forever."""
    events: queue.Queue[tuple[str, object]] = queue.Queue(maxsize=1)
    stopped = threading.Event()

    def publish(event: tuple[str, object]) -> bool:
        while not stopped.is_set():
            try:
                events.put(event, timeout=0.25)
                return True
            except queue.Full:
                continue
        return False

    def produce() -> None:
        try:
            for frame in read_frames(process, frame_bytes):
                if not publish(("frame", frame)):
                    return
        except Exception as error:
            publish(("error", error))
        finally:
            publish(("end", None))

    reader = threading.Thread(target=produce, name="visual-frame-reader", daemon=True)
    reader.start()
    try:
        while True:
            try:
                kind, value = events.get(timeout=timeout_seconds)
            except queue.Empty as error:
                process.kill()
                raise TimeoutError(
                    f"FFmpeg n’a produit aucune image depuis {timeout_seconds:.0f} secondes."
                ) from error
            if kind == "frame":
                if not isinstance(value, bytes):
                    raise RuntimeError("Le lecteur FFmpeg a transmis une image invalide.")
                yield value
            elif kind == "error":
                process.kill()
                if isinstance(value, BaseException):
                    raise value
                raise RuntimeError("Le lecteur FFmpeg s’est arrêté avec une erreur inconnue.")
            else:
                return
    finally:
        stopped.set()
        reader.join(timeout=5)


def create_session(model: Path) -> tuple[ort.InferenceSession, int]:
    options = ort.SessionOptions()
    configured_threads = int(os.environ.get("TRACK_CONTENT_RESERVED_CPU_THREADS", "2"))
    options.intra_op_num_threads = max(1, min(4, configured_threads, os.cpu_count() or 1))
    options.inter_op_num_threads = 1
    options.execution_mode = ort.ExecutionMode.ORT_SEQUENTIAL
    session = ort.InferenceSession(str(model), options, providers=["CPUExecutionProvider"])
    input_shape = session.get_inputs()[0].shape
    size = int(input_shape[-1]) if isinstance(input_shape[-1], int) else 640
    return session, size


def person_score(session: ort.InferenceSession, frame: bytes, size: int) -> float:
    image = np.frombuffer(frame, dtype=np.uint8).reshape((size, size, 3))
    tensor = image.transpose(2, 0, 1)[None].astype(np.float32) / 255.0
    output = session.run(None, {session.get_inputs()[0].name: tensor})[0]
    # YOLOv8 detection exports use [1, 84, 8400]: xywh followed by 80 class
    # scores. COCO class 0 is person. Presence only needs the highest score;
    # NMS would not change the boolean result and would waste CPU time.
    values = np.asarray(output)[0]
    if values.shape[0] < values.shape[1]:
        values = values.T
    if values.shape[1] < 5:
        return 0.0
    return float(np.max(values[:, 4]))


def merge_ranges(detections: list[dict[str, float]], duration: float, sample_fps: float, padding: float, merge_gap: float) -> list[dict[str, float]]:
    sample_interval = 1.0 / sample_fps
    ranges = [
        {
            "start": max(0.0, item["time"] - padding),
            "end": min(duration, item["time"] + sample_interval + padding),
        }
        for item in detections
    ]
    ranges.sort(key=lambda item: item["start"])
    merged: list[dict[str, float]] = []
    for current in ranges:
        if merged and current["start"] <= merged[-1]["end"] + merge_gap:
            merged[-1]["end"] = max(merged[-1]["end"], current["end"])
        else:
            merged.append(current)
    return [{"start": round(item["start"], 3), "end": round(item["end"], 3)} for item in merged if item["end"] > item["start"]]


def main() -> int:
    args = parse_args()
    if not args.video.exists():
        raise FileNotFoundError(f"Vidéo introuvable : {args.video}")
    if not args.model.exists():
        raise FileNotFoundError(f"Modèle introuvable : {args.model}")
    if args.sample_fps <= 0:
        raise ValueError("--sample-fps doit être supérieur à zéro.")

    started = time.perf_counter()
    duration, width, height, source_fps = run_probe(args.ffmpeg, args.video)
    if not math.isfinite(args.start_time) or args.start_time < 0 or args.start_time >= duration:
        raise ValueError("--start-time doit se trouver dans la durée de la vidéo.")
    requested_duration = args.duration if args.duration is not None else duration - args.start_time
    if not math.isfinite(requested_duration) or requested_duration <= 0:
        raise ValueError("--duration doit être supérieur à zéro.")
    if args.start_time + requested_duration > duration + 0.5:
        raise ValueError("La plage demandée dépasse la durée de la vidéo.")
    analysis_duration = min(requested_duration, duration - args.start_time)
    session, size = create_session(args.model)
    process, frame_bytes = frame_reader(
        args.ffmpeg,
        args.video,
        args.sample_fps,
        size,
        args.start_time,
        analysis_duration,
    )
    expected = max(1, math.ceil(analysis_duration * args.sample_fps - 1e-9))
    detections: list[dict[str, float]] = []
    processed = 0
    try:
        for index, frame in enumerate(read_frames_with_timeout(process, frame_bytes)):
            processed = index + 1
            score = person_score(session, frame, size)
            if score >= args.confidence:
                detections.append({"time": round(index / args.sample_fps, 3), "confidence": round(score, 4)})
            if processed == 1 or processed % 30 == 0:
                print(f"VISUAL {processed}/{expected} images · {len(detections)} positives", file=sys.stderr, flush=True)
    finally:
        if process.stdout is not None:
            process.stdout.close()
        try:
            process.wait(timeout=30)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
    if process.returncode != 0:
        details = process.stderr.read().decode("utf-8", errors="replace") if process.stderr else ""
        raise RuntimeError(f"FFmpeg a échoué pendant l'analyse visuelle : {details[-500:]}")
    if processed == 0:
        raise RuntimeError("FFmpeg n'a décodé aucune image exploitable pour la détection visuelle.")
    if processed < expected:
        raise RuntimeError(
            f"FFmpeg n'a couvert qu'une partie du clip pour la détection visuelle ({processed}/{expected} images)."
        )

    result = {
        "schema": "visual-human-v1",
        "video": str(args.video),
        "model": str(args.model),
        "duration": round(analysis_duration, 3),
        "width": width,
        "height": height,
        "sourceFps": source_fps,
        "sampleFps": args.sample_fps,
        "sampleCount": processed,
        "positiveCount": len(detections),
        "confidenceThreshold": args.confidence,
        "detections": detections,
        "ranges": merge_ranges(detections, analysis_duration, args.sample_fps, args.padding, args.merge_gap),
        "elapsedSeconds": round(time.perf_counter() - started, 3),
    }
    args.json.parent.mkdir(parents=True, exist_ok=True)
    args.json.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(result, ensure_ascii=False), flush=True)
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as error:  # pragma: no cover - CLI boundary
        print(f"visual-human-detection: {error}", file=sys.stderr)
        raise SystemExit(1)
