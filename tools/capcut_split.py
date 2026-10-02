#!/usr/bin/env python3
"""Version-aware, local CapCut Desktop timeline splitter.

This tool edits the local CapCut draft only when ``split --apply`` is used.
Without ``--apply`` it performs a read-only inspection and prints the planned
changes.  The first adapter intentionally supports only CapCut for Windows
9.2.x with schema version 360000 and only video-track splits.

No network access or third-party package is required.
"""

from __future__ import annotations

import argparse
import copy
import csv
import hashlib
import json
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
import uuid
from collections import Counter
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path
from typing import Any, Iterable

TOOLS_DIRECTORY = str(Path(__file__).resolve().parent)
if TOOLS_DIRECTORY not in sys.path:
    sys.path.insert(0, TOOLS_DIRECTORY)

from capcut_adapters import AdapterDecision, default_registry, describe_registry


if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")
if hasattr(sys.stderr, "reconfigure"):
    sys.stderr.reconfigure(encoding="utf-8")


SCHEMA_VERSION = 360000
SUPPORTED_ADAPTER = "capcut-windows-9.2.x"
TIMELINE_FILENAMES = {"draft_content.json", "draft_info.json", "template-2.tmp"}
THREE_TRACK_LABELS = (
    "PAROLE DÉTECTÉE + HUMAIN VISIBLE",
    "PAROLE DÉTECTÉE + NON HUMAIN VISIBLE",
    "RESTE",
)
# These shorter labels are deliberately used only for the visible CapCut
# track names.  The long labels above remain the stable machine-readable
# category values exchanged with the speech analysis service.
THREE_TRACK_DISPLAY_LABELS = (
    "PAROLE + HUMAIN",
    "PAROLE + SANS HUMAIN",
    "RESTE",
)
LEGACY_SEPARATION_LABELS = ("À CONSERVER", "À SUPPRIMER")
SEPARATION_MARKERS = THREE_TRACK_LABELS + THREE_TRACK_DISPLAY_LABELS + LEGACY_SEPARATION_LABELS
MIN_BACKUP_FREE_BYTES = 128 * 1024 * 1024
MIRROR_PRIORITY = {
    "draft_content.json": 0,
    "template-2.tmp": 1,
    "draft_info.json": 2,
}
ADAPTER_REGISTRY = default_registry()


class CapCutError(RuntimeError):
    """A safe, user-facing error that should stop before writing."""


@dataclass(frozen=True, order=True)
class AppVersion:
    major: int
    minor: int = 0
    patch: int = 0
    build: int = 0

    def short(self) -> str:
        return f"{self.major}.{self.minor}.{self.patch}"

    def full(self) -> str:
        return f"{self.major}.{self.minor}.{self.patch}.{self.build}"


@dataclass(frozen=True)
class TimelineCandidate:
    path: Path
    sha256: str
    data: dict[str, Any]


@dataclass
class PreflightResult:
    """Read-only plan and immutable file snapshot used before an apply."""

    report: dict[str, Any]
    candidates: list[TimelineCandidate]
    canonical: TimelineCandidate | None
    original_data: dict[str, Any] | None
    planned_data: dict[str, Any] | None
    planned_content: bytes | None

    @property
    def ok(self) -> bool:
        return bool(self.report.get("ok"))

    def require_ok(self) -> None:
        if self.ok:
            return
        failures = [check["detail"] for check in self.report.get("checks", []) if not check["passed"]]
        message = "; ".join(failures[:5]) or "contrôle préliminaire refusé"
        raise CapCutError(f"Contrôle préliminaire refusé: {message}")


def parse_version(value: Any) -> AppVersion | None:
    if value is None:
        return None
    match = re.search(r"(?<!\d)(\d+)(?:\.(\d+))?(?:\.(\d+))?(?:[.-](\d+))?", str(value))
    if not match:
        return None
    numbers = [int(part or 0) for part in match.groups()]
    return AppVersion(*numbers)


def version_text(value: Any) -> str:
    return str(value) if value not in (None, "") else "inconnue"


def read_json(path: Path) -> dict[str, Any]:
    try:
        with path.open("r", encoding="utf-8-sig") as handle:
            value = json.load(handle)
    except (OSError, json.JSONDecodeError) as exc:
        raise CapCutError(f"Impossible de lire le JSON {path}: {exc}") from exc
    if not isinstance(value, dict):
        raise CapCutError(f"Le fichier {path} ne contient pas un objet JSON.")
    return value


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def directory_size_bytes(directory: Path) -> int:
    total = 0
    for path in directory.rglob("*"):
        try:
            if path.is_file():
                total += path.stat().st_size
        except OSError:
            continue
    return total


def timeline_fingerprint(project_dir: Path, candidates: Iterable[TimelineCandidate]) -> str:
    """Create a stable fingerprint for all mirrored timeline files."""
    root = project_dir.resolve()
    manifest = []
    for item in sorted(candidates, key=lambda candidate: str(candidate.path).lower()):
        try:
            relative = item.path.resolve().relative_to(root).as_posix()
        except ValueError:
            relative = item.path.name
        manifest.append({"path": relative, "sha256": item.sha256, "size": item.path.stat().st_size})
    payload = json.dumps(manifest, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")
    return hashlib.sha256(payload).hexdigest()


def is_timeline_json(value: Any) -> bool:
    return isinstance(value, dict) and isinstance(value.get("tracks"), list) and isinstance(value.get("materials"), dict)


def discover_project_directory(value: str | os.PathLike[str]) -> Path:
    path = Path(value).expanduser().resolve()
    if path.is_file():
        path = path.parent
    if not path.is_dir():
        raise CapCutError(f"Dossier de projet introuvable: {path}")
    if not any((path / filename).is_file() for filename in TIMELINE_FILENAMES):
        raise CapCutError(
            f"{path} ne ressemble pas à un projet CapCut. "
            "Passe le dossier du projet, pas le dossier parent de tous les projets."
        )
    return path


def discover_timeline_candidates(project_dir: Path) -> list[TimelineCandidate]:
    candidates: list[TimelineCandidate] = []
    seen: set[Path] = set()
    for path in project_dir.rglob("*"):
        if not path.is_file() or path.name not in TIMELINE_FILENAMES or path.name.endswith(".bak"):
            continue
        resolved = path.resolve()
        if resolved in seen:
            continue
        seen.add(resolved)
        try:
            data = read_json(path)
        except CapCutError:
            continue
        if is_timeline_json(data):
            candidates.append(TimelineCandidate(path=path, sha256=sha256_file(path), data=data))
    if not candidates:
        raise CapCutError(f"Aucune timeline JSON exploitable n'a été trouvée dans {project_dir}.")
    return sorted(candidates, key=lambda item: (MIRROR_PRIORITY.get(item.path.name, 9), str(item.path).lower()))


def choose_canonical(candidates: list[TimelineCandidate]) -> TimelineCandidate:
    hashes = Counter(item.sha256 for item in candidates)
    most_common_hash, _ = hashes.most_common(1)[0]
    matching = [item for item in candidates if item.sha256 == most_common_hash]
    return sorted(matching, key=lambda item: (MIRROR_PRIORITY.get(item.path.name, 9), str(item.path).lower()))[0]


def get_nested_version(data: dict[str, Any], *paths: tuple[str, ...]) -> list[AppVersion]:
    versions: list[AppVersion] = []
    for path in paths:
        current: Any = data
        for key in path:
            if not isinstance(current, dict):
                current = None
                break
            current = current.get(key)
        parsed = parse_version(current)
        if parsed:
            versions.append(parsed)
    return versions


def installed_capcut_version() -> AppVersion | None:
    if os.name != "nt":
        return None
    try:
        import winreg
    except ImportError:
        return None

    hives = (winreg.HKEY_CURRENT_USER, winreg.HKEY_LOCAL_MACHINE)
    registry_paths = (
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    )
    found: list[AppVersion] = []
    for hive in hives:
        for registry_path in registry_paths:
            try:
                with winreg.OpenKey(hive, registry_path) as uninstall_key:
                    for index in range(winreg.QueryInfoKey(uninstall_key)[0]):
                        try:
                            child_name = winreg.EnumKey(uninstall_key, index)
                            with winreg.OpenKey(uninstall_key, child_name) as child:
                                display_name = str(winreg.QueryValueEx(child, "DisplayName")[0])
                                if "capcut" not in display_name.lower():
                                    continue
                                display_version = winreg.QueryValueEx(child, "DisplayVersion")[0]
                                parsed = parse_version(display_version)
                                if parsed:
                                    found.append(parsed)
                        except (OSError, IndexError):
                            continue
            except OSError:
                continue
    return max(found) if found else None


def running_capcut_processes() -> list[str]:
    if os.name != "nt":
        return []
    try:
        completed = subprocess.run(
            ["tasklist", "/FO", "CSV", "/NH"],
            check=False,
            capture_output=True,
            text=True,
            encoding="mbcs",
            errors="replace",
        )
    except OSError:
        return []
    processes: list[str] = []
    for row in csv.reader(completed.stdout.splitlines()):
        if row and "capcut" in row[0].lower():
            processes.append(row[0])
    return processes


def project_versions(data: dict[str, Any], candidates: Iterable[TimelineCandidate]) -> list[AppVersion]:
    versions = get_nested_version(
        data,
        ("platform", "app_version"),
        ("last_modified_platform", "app_version"),
    )
    for candidate in candidates:
        versions.extend(
            get_nested_version(
                candidate.data,
                ("platform", "app_version"),
                ("last_modified_platform", "app_version"),
            )
        )
    return versions


def effective_version(data: dict[str, Any], candidates: list[TimelineCandidate]) -> AppVersion | None:
    versions = project_versions(data, candidates)
    # The draft's embedded version identifies the JSON schema we are about to
    # edit. A newer installed CapCut build must not override it: users can
    # still have older drafts open, and the adapter contract is intentionally
    # based on the project format. Fall back to the installed version only for
    # projects that expose no platform version at all.
    if versions:
        return max(versions)
    return installed_capcut_version()


def adapter_decision(
    data: dict[str, Any],
    candidates: list[TimelineCandidate],
    *,
    operation: str | None = None,
) -> AdapterDecision:
    version = effective_version(data, candidates)
    version_tuple = (version.major, version.minor, version.patch, version.build) if version else None
    return ADAPTER_REGISTRY.resolve(data, version_tuple, operation=operation)


def select_adapter(
    data: dict[str, Any],
    candidates: list[TimelineCandidate],
    *,
    writing: bool,
    operation: str | None = None,
) -> str | None:
    decision = adapter_decision(data, candidates, operation=operation)
    if decision.supported:
        return decision.adapter_id
    if writing:
        raise CapCutError(decision.reason + " Aucune écriture n'est effectuée.")
    return None


def validate_project(data: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    required = ("id", "version", "duration", "fps", "tracks", "materials", "platform")
    for key in required:
        if key not in data:
            errors.append(f"champ racine manquant: {key}")
    if not isinstance(data.get("tracks"), list):
        return errors + ["tracks n'est pas une liste"]
    if not isinstance(data.get("materials"), dict):
        return errors + ["materials n'est pas un objet"]
    for track_index, track in enumerate(data["tracks"]):
        if not isinstance(track, dict):
            errors.append(f"piste {track_index}: objet invalide")
            continue
        if not isinstance(track.get("segments"), list):
            errors.append(f"piste {track_index}: segments n'est pas une liste")
            continue
        track_type = track.get("type")
        for segment_index, segment in enumerate(track["segments"]):
            if not isinstance(segment, dict):
                errors.append(f"piste {track_index}, segment {segment_index}: objet invalide")
                continue
            required_segment_keys = ["id", "material_id", "target_timerange"]
            if track_type in {"video", "audio"}:
                required_segment_keys.append("source_timerange")
            for key in required_segment_keys:
                if key not in segment:
                    errors.append(f"piste {track_index}, segment {segment_index}: champ manquant {key}")
            range_names = ["target_timerange"]
            if track_type in {"video", "audio"}:
                range_names.append("source_timerange")
            for range_name in range_names:
                timerange = segment.get(range_name)
                if not isinstance(timerange, dict) or not all(key in timerange for key in ("start", "duration")):
                    errors.append(f"piste {track_index}, segment {segment_index}: {range_name} invalide")
    return errors


def parse_time_us(value: str, fps: float) -> int:
    normalized = value.strip().replace(",", ".")
    if not normalized:
        raise CapCutError("Timecode vide.")
    try:
        if ":" in normalized:
            parts = normalized.split(":")
            if len(parts) > 3:
                raise ValueError
            seconds = 0.0
            for part in parts:
                seconds = seconds * 60.0 + float(part)
        else:
            seconds = float(normalized)
    except ValueError as exc:
        raise CapCutError(f"Timecode invalide: {value!r}. Utilise des secondes ou HH:MM:SS.mmm.") from exc
    if not math.isfinite(seconds) or seconds < 0:
        raise CapCutError(f"Timecode invalide: {value!r}.")
    frame = math.floor(seconds * fps + 0.5)
    return int(math.floor(frame * 1_000_000 / fps + 0.5))


def new_segment_id() -> str:
    return str(uuid.uuid4()).upper()


def split_timerange(timerange: Any, left_duration: int, total_duration: int) -> tuple[dict[str, int], dict[str, int]]:
    if not isinstance(timerange, dict) or not isinstance(timerange.get("start"), (int, float)):
        raise CapCutError("Timerange invalide pendant la découpe.")
    start = int(timerange["start"])
    total = int(timerange.get("duration", total_duration))
    left = max(0, min(left_duration, total_duration))
    first_duration = int(math.floor(total * left / total_duration + 0.5)) if total_duration else 0
    second_duration = total - first_duration
    first = {"start": start, "duration": first_duration}
    second = {"start": start + first_duration, "duration": second_duration}
    return first, second


def split_segment(segment: dict[str, Any], cut_us: int) -> tuple[dict[str, Any], dict[str, Any]]:
    target = segment.get("target_timerange")
    source = segment.get("source_timerange")
    if not isinstance(target, dict) or not isinstance(source, dict):
        raise CapCutError("Segment sans timerange exploitable.")
    target_start = int(target.get("start", 0))
    target_duration = int(target.get("duration", 0))
    target_end = target_start + target_duration
    if not target_duration or not (target_start < cut_us < target_end):
        raise CapCutError("La coupe ne se trouve pas à l'intérieur du segment.")
    left_duration = cut_us - target_start
    left_target, right_target = split_timerange(target, left_duration, target_duration)
    left_source, right_source = split_timerange(source, left_duration, target_duration)

    left = copy.deepcopy(segment)
    right = copy.deepcopy(segment)
    left["id"] = new_segment_id()
    right["id"] = new_segment_id()
    left["target_timerange"] = left_target
    right["target_timerange"] = right_target
    left["source_timerange"] = left_source
    right["source_timerange"] = right_source

    render = segment.get("render_timerange")
    if isinstance(render, dict) and isinstance(render.get("duration"), (int, float)) and int(render.get("duration", 0)) > 0:
        left_render, right_render = split_timerange(render, left_duration, target_duration)
        left["render_timerange"] = left_render
        right["render_timerange"] = right_render
    return left, right


def split_segment_any(segment: dict[str, Any], cut_us: int) -> tuple[dict[str, Any], dict[str, Any]]:
    """Split a timeline segment, including text/effect segments without source ranges."""
    target = segment.get("target_timerange")
    if not isinstance(target, dict):
        raise CapCutError("Segment sans target_timerange exploitable.")
    target_start = int(target.get("start", 0))
    target_duration = int(target.get("duration", 0))
    target_end = target_start + target_duration
    if not target_duration or not (target_start < cut_us < target_end):
        raise CapCutError("La coupe ne se trouve pas à l'intérieur du segment.")

    left_target, right_target = split_timerange(target, cut_us - target_start, target_duration)
    left = copy.deepcopy(segment)
    right = copy.deepcopy(segment)
    left["id"] = new_segment_id()
    right["id"] = new_segment_id()
    left["target_timerange"] = left_target
    right["target_timerange"] = right_target

    source = segment.get("source_timerange")
    if isinstance(source, dict):
        left_source, right_source = split_timerange(source, cut_us - target_start, target_duration)
        left["source_timerange"] = left_source
        right["source_timerange"] = right_source

    render = segment.get("render_timerange")
    if isinstance(render, dict) and isinstance(render.get("duration"), (int, float)) and int(render.get("duration", 0)) > 0:
        left_render, right_render = split_timerange(render, cut_us - target_start, target_duration)
        left["render_timerange"] = left_render
        right["render_timerange"] = right_render
    return left, right


def normalize_removed_ranges(ranges: Iterable[tuple[int, int]], total_duration: int) -> list[tuple[int, int]]:
    normalized: list[tuple[int, int]] = []
    for start, end in ranges:
        clipped_start = max(0, int(start))
        clipped_end = min(total_duration, int(end))
        if clipped_end > clipped_start:
            normalized.append((clipped_start, clipped_end))
    normalized.sort()
    merged: list[tuple[int, int]] = []
    for start, end in normalized:
        if not merged or start > merged[-1][1]:
            merged.append((start, end))
        else:
            merged[-1] = (merged[-1][0], max(merged[-1][1], end))
    return merged


def normalize_category_ranges(
    ranges: Iterable[tuple[int, int, str]],
    total_duration: int,
) -> list[tuple[int, int, str]]:
    normalized = []
    for start, end, label in ranges:
        clipped_start = max(0, min(int(start), total_duration))
        clipped_end = max(0, min(int(end), total_duration))
        if clipped_end > clipped_start and label:
            normalized.append((clipped_start, clipped_end, str(label)))
    return sorted(set(normalized), key=lambda item: (item[0], item[1], item[2]))


def remove_ripple_track(track: dict[str, Any], removed_ranges: list[tuple[int, int]]) -> tuple[dict[str, Any], int]:
    """Remove ranges and ripple every timeline segment on one CapCut track."""
    segments = track.get("segments")
    if not isinstance(segments, list):
        raise CapCutError("Piste sans liste de segments.")
    boundaries = sorted({boundary for start, end in removed_ranges for boundary in (start, end)})
    pieces: list[dict[str, Any]] = []
    for original in segments:
        if not isinstance(original, dict):
            raise CapCutError("Segment non objet rencontré.")
        current = [copy.deepcopy(original)]
        for boundary in boundaries:
            next_pieces: list[dict[str, Any]] = []
            for piece in current:
                target = piece.get("target_timerange", {})
                start = int(target.get("start", 0))
                end = start + int(target.get("duration", 0))
                if start < boundary < end:
                    next_pieces.extend(split_segment_any(piece, boundary))
                else:
                    next_pieces.append(piece)
            current = next_pieces
        pieces.extend(current)

    removed_total = sum(end - start for start, end in removed_ranges)
    output: list[dict[str, Any]] = []
    for piece in pieces:
        target = piece.get("target_timerange", {})
        start = int(target.get("start", 0))
        duration = int(target.get("duration", 0))
        end = start + duration
        fully_removed = any(removed_start <= start and end <= removed_end for removed_start, removed_end in removed_ranges)
        partial_overlap = any(
            start < removed_end and end > removed_start
            and not (removed_start <= start and end <= removed_end)
            for removed_start, removed_end in removed_ranges
        )
        if partial_overlap:
            raise CapCutError("Une plage à retirer traverse encore un segment après la préparation des limites.")
        if fully_removed:
            continue
        removed_before = sum(removed_end - removed_start for removed_start, removed_end in removed_ranges if removed_end <= start)
        shifted = copy.deepcopy(piece)
        shifted["target_timerange"] = {**target, "start": start - removed_before}
        render = shifted.get("render_timerange")
        if isinstance(render, dict) and isinstance(render.get("start"), (int, float)):
            shifted["render_timerange"] = {**render, "start": int(render["start"]) - removed_before}
        output.append(shifted)
    updated = copy.deepcopy(track)
    updated["segments"] = sorted(output, key=lambda segment: int(segment.get("target_timerange", {}).get("start", 0)))
    return updated, removed_total


def _clone_partition_track(
    track: dict[str, Any],
    label: str,
    segments: list[dict[str, Any]],
    *,
    display_name: str | None = None,
) -> dict[str, Any]:
    """Clone a CapCut track for one review category while keeping clip timing."""
    updated = copy.deepcopy(track)
    original_name = str(track.get("name") or track.get("type") or "Piste")
    updated["id"] = new_segment_id()
    updated["name"] = display_name or f"{original_name} · {label}"
    if "is_default_name" in updated:
        updated["is_default_name"] = False
    updated["segments"] = sorted(
        segments,
        key=lambda segment: int(segment.get("target_timerange", {}).get("start", 0)),
    )
    return updated


def partition_track(
    track: dict[str, Any],
    category_ranges: list[tuple[int, int, str]],
    labels: tuple[str, ...],
    fallback_label: str | None = None,
    track_name_prefix: str | None = None,
) -> tuple[list[dict[str, Any]], int]:
    """Partition one track into named, mutually exclusive timeline tracks."""
    segments = track.get("segments")
    if not isinstance(segments, list):
        raise CapCutError("Piste sans liste de segments.")

    boundaries = sorted({boundary for start, end, _ in category_ranges for boundary in (start, end)})
    pieces: list[dict[str, Any]] = []
    for original in segments:
        if not isinstance(original, dict):
            raise CapCutError("Segment non objet rencontré.")
        current = [copy.deepcopy(original)]
        for boundary in boundaries:
            next_pieces: list[dict[str, Any]] = []
            for piece in current:
                target = piece.get("target_timerange", {})
                start = int(target.get("start", 0))
                end = start + int(target.get("duration", 0))
                if start < boundary < end:
                    next_pieces.extend(split_segment_any(piece, boundary))
                else:
                    next_pieces.append(piece)
            current = next_pieces
        pieces.extend(current)

    partitioned: dict[str, list[dict[str, Any]]] = {label: [] for label in labels}
    for piece in pieces:
        target = piece.get("target_timerange", {})
        start = int(target.get("start", 0))
        duration = int(target.get("duration", 0))
        end = start + duration
        matches = [
            label
            for category_start, category_end, label in category_ranges
            if category_start <= start and end <= category_end
        ]
        if len(matches) > 1:
            raise CapCutError("Une portion de timeline appartient à plusieurs catégories.")
        target_label = matches[0] if matches else (fallback_label or labels[-1])
        if target_label not in partitioned:
            raise CapCutError(f"Catégorie de timeline inconnue: {target_label!r}.")
        partitioned[target_label].append(piece)

    return [
        _clone_partition_track(
            track,
            label,
            partitioned[label],
            display_name=(
                f"[{track_name_prefix} · {position + 1:02d}] {THREE_TRACK_DISPLAY_LABELS[position]}"
                if track_name_prefix and labels == THREE_TRACK_LABELS and position < len(THREE_TRACK_DISPLAY_LABELS)
                else None
            ),
        )
        for position, label in enumerate(labels)
    ], sum(end - start for start, end, _ in category_ranges)


def separate_track(
    track: dict[str, Any],
    removed_ranges: list[tuple[int, int]],
) -> tuple[list[dict[str, Any]], int]:
    """Backward-compatible two-category partition for old CLI callers."""
    category_ranges = [(start, end, "À SUPPRIMER") for start, end in removed_ranges]
    return partition_track(track, category_ranges, LEGACY_SEPARATION_LABELS, fallback_label="À CONSERVER")


def split_track(track: dict[str, Any], cuts_us: list[int]) -> tuple[dict[str, Any], list[int]]:
    segments = track.get("segments")
    if not isinstance(segments, list):
        raise CapCutError("Piste sans liste de segments.")
    output: list[dict[str, Any]] = []
    applied: list[int] = []
    for original in segments:
        if not isinstance(original, dict):
            raise CapCutError("Segment non objet rencontré.")
        pieces = [copy.deepcopy(original)]
        for cut_us in cuts_us:
            next_pieces: list[dict[str, Any]] = []
            did_split = False
            for piece in pieces:
                target = piece.get("target_timerange", {})
                start = int(target.get("start", 0))
                end = start + int(target.get("duration", 0))
                if start < cut_us < end:
                    left, right = split_segment(piece, cut_us)
                    next_pieces.extend((left, right))
                    did_split = True
                else:
                    next_pieces.append(piece)
            pieces = next_pieces
            if did_split:
                applied.append(cut_us)
        output.extend(pieces)
    updated = copy.deepcopy(track)
    updated["segments"] = output
    return updated, applied


def select_video_tracks(data: dict[str, Any], track_index: int | None, track_id: str | None, all_video: bool) -> list[int]:
    video_indices = [index for index, track in enumerate(data.get("tracks", [])) if isinstance(track, dict) and track.get("type") == "video"]
    if not video_indices:
        raise CapCutError("Aucune piste vidéo dans ce projet.")
    if all_video:
        return video_indices
    if track_id:
        for index in video_indices:
            if data["tracks"][index].get("id") == track_id:
                return [index]
        raise CapCutError(f"Piste vidéo introuvable: {track_id}")
    selected_position = 0 if track_index is None else track_index
    if selected_position < 0 or selected_position >= len(video_indices):
        raise CapCutError(f"Index vidéo invalide: {selected_position}. Pistes disponibles: 0 à {len(video_indices) - 1}.")
    return [video_indices[selected_position]]


def timeline_duration(data: dict[str, Any]) -> int:
    maximum = 0
    for track in data.get("tracks", []):
        for segment in track.get("segments", []) if isinstance(track, dict) else []:
            target = segment.get("target_timerange", {}) if isinstance(segment, dict) else {}
            try:
                maximum = max(maximum, int(target.get("start", 0)) + int(target.get("duration", 0)))
            except (TypeError, ValueError):
                continue
    return maximum


def compact_json(data: dict[str, Any]) -> bytes:
    return (json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n").encode("utf-8")


def write_atomic(path: Path, content: bytes) -> None:
    temporary_path: Path | None = None
    try:
        with tempfile.NamedTemporaryFile("wb", delete=False, dir=path.parent, prefix=f".{path.name}.", suffix=".tmp") as handle:
            temporary_path = Path(handle.name)
            handle.write(content)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(temporary_path, path)
    finally:
        if temporary_path and temporary_path.exists():
            temporary_path.unlink(missing_ok=True)


def create_backup(project_dir: Path) -> Path:
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
    project_parent = project_dir.parent
    if project_parent.name.lower() == "com.lveditor.draft" and project_parent.parent.name.lower() == "projects":
        backup_parent = project_parent.parent.parent / "CapCut-Draft-Backups"
    else:
        backup_parent = project_parent
    backup_parent.mkdir(parents=True, exist_ok=True)
    try:
        required_bytes = directory_size_bytes(project_dir) + MIN_BACKUP_FREE_BYTES
        free_bytes = shutil.disk_usage(backup_parent).free
    except OSError:
        free_bytes = None
        required_bytes = 0
    if free_bytes is not None and free_bytes < required_bytes:
        raise CapCutError(
            "Espace disque insuffisant pour créer la sauvegarde CapCut complète "
            f"({required_bytes // (1024 * 1024)} Mo nécessaires)."
        )
    destination = backup_parent / f"{project_dir.name}.capcut-backup-{stamp}"
    suffix = 1
    while destination.exists():
        destination = backup_parent / f"{project_dir.name}.capcut-backup-{stamp}-{suffix}"
        suffix += 1
    shutil.copytree(project_dir, destination)
    return destination


def inspect_project(project_dir: Path) -> dict[str, Any]:
    candidates = discover_timeline_candidates(project_dir)
    canonical = choose_canonical(candidates)
    data = canonical.data
    decision = adapter_decision(data, candidates, operation="inspect")
    adapter = decision.adapter_id if decision.supported else None
    installed = installed_capcut_version()
    candidate_hashes = Counter(item.sha256 for item in candidates)
    tracks: list[dict[str, Any]] = []
    for index, track in enumerate(data.get("tracks", [])):
        if not isinstance(track, dict):
            continue
        tracks.append(
            {
                "index": index,
                "id": track.get("id"),
                "type": track.get("type"),
                "name": track.get("name"),
                "segments": len(track.get("segments", [])) if isinstance(track.get("segments"), list) else None,
            }
        )
    return {
        "project_dir": str(project_dir),
        "canonical_file": str(canonical.path),
        "draft_id": data.get("id"),
        "schema_version": data.get("version"),
        "new_version": data.get("new_version"),
        "project_app_version": data.get("platform", {}).get("app_version"),
        "installed_app_version": installed.full() if installed else None,
        "effective_app_version": effective_version(data, candidates).full() if effective_version(data, candidates) else None,
        "app_source": data.get("platform", {}).get("app_source"),
        "operating_system": data.get("platform", {}).get("os"),
        "adapter": adapter,
        "adapter_decision": decision.to_dict(),
        "registered_adapters": describe_registry(ADAPTER_REGISTRY),
        "duration_us": data.get("duration"),
        "fps": data.get("fps"),
        "track_count": len(data.get("tracks", [])) if isinstance(data.get("tracks"), list) else None,
        "tracks": tracks,
        "timeline_files": [
            {"path": str(item.path), "sha256": item.sha256, "size": item.path.stat().st_size}
            for item in candidates
        ],
        "timeline_fingerprint": timeline_fingerprint(project_dir, candidates),
        "unique_timeline_hashes": len(candidate_hashes),
        "mirrors_in_sync": len(candidate_hashes) == 1,
        "validation_errors": validate_project(data),
    }


def print_inspection(report: dict[str, Any], as_json: bool) -> None:
    if as_json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
        return
    print(f"Projet : {report['project_dir']}")
    print(f"Fichier de référence : {report['canonical_file']}")
    print(f"CapCut du projet : {version_text(report['project_app_version'])}")
    print(f"CapCut installé : {version_text(report['installed_app_version'])}")
    print(f"Schéma : {report['schema_version']} | FPS : {report['fps']} | Durée : {report['duration_us']} µs")
    print(f"Adaptateur : {report['adapter'] or 'aucun'}")
    if report.get("adapter_decision", {}).get("reason"):
        print(f"Contrat adaptateur : {report['adapter_decision']['reason']}")
    print(f"Miroirs synchronisés : {'oui' if report['mirrors_in_sync'] else 'NON'}")
    for track in report["tracks"]:
        label = track["name"] or "sans nom"
        print(f"  piste {track['index']} : {track['type']} | {label} | {track['segments']} segments | {track['id']}")
    if report["validation_errors"]:
        print("Erreurs de structure :")
        for error in report["validation_errors"]:
            print(f"  - {error}")


def build_split_preflight(
    project_dir: Path,
    cuts_us: list[int],
    track_index: int | None,
    track_id: str | None,
    all_video: bool,
    *,
    require_capcut_closed: bool = False,
) -> PreflightResult:
    """Build a complete, read-only split plan.

    This function is deliberately called again by ``apply_split``. A dry-run
    is informative, but it is never treated as permission to write later.
    The apply path must obtain a fresh snapshot immediately before creating a
    backup and then re-check every file hash immediately before replacing it.
    """

    checks: list[dict[str, Any]] = []

    def check(name: str, passed: bool, detail: str) -> None:
        checks.append({"name": name, "passed": passed, "detail": detail})

    report: dict[str, Any] = {
        "operation": "split",
        "project": str(project_dir),
        "ok": False,
        "checks": checks,
        "adapter": None,
        "adapter_decision": None,
        "timeline_files": [],
        "plan": None,
    }
    candidates: list[TimelineCandidate] = []
    canonical: TimelineCandidate | None = None

    processes = running_capcut_processes()
    check(
        "capcut_closed",
        not require_capcut_closed or not processes,
        "CapCut est fermé."
        if not processes
        else "CapCut est ouvert, mais la simulation reste en lecture seule."
        if not require_capcut_closed
        else "CapCut est encore ouvert: " + ", ".join(processes),
    )

    try:
        candidates = discover_timeline_candidates(project_dir)
        canonical = choose_canonical(candidates)
    except CapCutError as exc:
        check("timeline_discovered", False, str(exc))
        return PreflightResult(report, candidates, canonical, None, None, None)

    report["canonical_file"] = str(canonical.path)
    report["timeline_files"] = [
        {"path": str(item.path), "sha256": item.sha256, "size": item.path.stat().st_size}
        for item in candidates
    ]
    report["timeline_fingerprint"] = timeline_fingerprint(project_dir, candidates)
    hashes = {item.sha256 for item in candidates}
    mirrors_in_sync = len(hashes) == 1
    report["mirrors_in_sync"] = mirrors_in_sync
    check(
        "mirrors_in_sync",
        mirrors_in_sync,
        "Les copies de timeline sont synchronisées."
        if mirrors_in_sync
        else "Les copies de timeline divergent; aucune écriture n'est sûre.",
    )

    data = copy.deepcopy(canonical.data)
    structure_errors = validate_project(data)
    check(
        "structure_valid",
        not structure_errors,
        "La structure JSON est valide."
        if not structure_errors
        else "Structure invalide: " + "; ".join(structure_errors[:5]),
    )

    compatibility = adapter_decision(data, candidates)
    operation_decision = adapter_decision(data, candidates, operation="split")
    report["adapter"] = operation_decision.adapter_id or compatibility.adapter_id
    report["adapter_decision"] = operation_decision.to_dict()
    check("adapter_supported", compatibility.supported, compatibility.reason)
    check(
        "operation_supported",
        operation_decision.supported and operation_decision.operation_supported,
        operation_decision.reason,
    )

    fps = float(data.get("fps") or 30)
    project_duration = int(data.get("duration") or timeline_duration(data))
    cuts_valid = bool(cuts_us) and all(0 <= cut <= project_duration for cut in cuts_us)
    if not cuts_us:
        cuts_detail = "Aucune position de coupe fournie."
    elif any(cut < 0 for cut in cuts_us):
        cuts_detail = "Une position de coupe est négative."
    elif any(cut > project_duration for cut in cuts_us):
        cuts_detail = "Une position de coupe dépasse la durée du projet."
    else:
        cuts_detail = "Les positions sont dans la durée du projet."
    check("cuts_valid", cuts_valid, cuts_detail)

    selected_indices: list[int] = []
    try:
        if not structure_errors:
            selected_indices = select_video_tracks(data, track_index, track_id, all_video)
            check("tracks_selected", True, f"Pistes vidéo sélectionnées: {selected_indices}.")
        else:
            check("tracks_selected", False, "Impossible de sélectionner une piste sur une structure invalide.")
    except CapCutError as exc:
        check("tracks_selected", False, str(exc))

    planned_data: dict[str, Any] | None = None
    planned_content: bytes | None = None
    original_counts: dict[str, int] = {}
    new_counts: dict[str, int] = {}
    applied: dict[str, list[int]] = {}
    duration_preserved = False

    if not structure_errors and selected_indices and cuts_valid:
        planned_data = copy.deepcopy(data)
        try:
            for index in selected_indices:
                track = planned_data["tracks"][index]
                track_id_value = str(track.get("id", index))
                original_counts[track_id_value] = len(track.get("segments", []))
                updated, track_applied = split_track(track, cuts_us)
                planned_data["tracks"][index] = updated
                new_counts[track_id_value] = len(updated.get("segments", []))
                applied[track_id_value] = sorted(set(track_applied))
            duration_preserved = timeline_duration(planned_data) == project_duration
            check(
                "duration_preserved",
                duration_preserved,
                "La durée globale est inchangée."
                if duration_preserved
                else "La découpe modifierait la durée globale; écriture refusée.",
            )
            if duration_preserved:
                planned_content = compact_json(planned_data)
        except CapCutError as exc:
            check("transformation_valid", False, str(exc))
    else:
        check("transformation_valid", False, "Le plan n'est pas calculable tant que les contrôles précédents échouent.")

    report["plan"] = {
        "fps": fps,
        "cuts_us": cuts_us,
        "cuts_seconds": [round(cut / 1_000_000, 6) for cut in cuts_us],
        "selected_track_indices": selected_indices,
        "original_segment_counts": original_counts,
        "new_segment_counts": new_counts,
        "applied_cuts_by_track": applied,
    }
    report["ok"] = all(check["passed"] for check in checks)
    return PreflightResult(report, candidates, canonical, data, planned_data, planned_content)


def build_remove_preflight(
    project_dir: Path,
    removed_ranges: list[tuple[int, int]],
    *,
    require_capcut_closed: bool = False,
) -> PreflightResult:
    """Build a read-only plan that removes ranges from video-only drafts.

    A ripple cut changes the global duration.  Leaving audio, effect or text
    tracks in place would make them drift or overrun the shortened timeline,
    so direct removal is intentionally refused when such tracks contain
    segments.  Projects with mixed tracks use the duration-preserving three
    track separation instead.
    """
    checks: list[dict[str, Any]] = []

    def check(name: str, passed: bool, detail: str) -> None:
        checks.append({"name": name, "passed": passed, "detail": detail})

    report: dict[str, Any] = {
        "operation": "remove-ripple",
        "project": str(project_dir),
        "ok": False,
        "checks": checks,
        "adapter": None,
        "adapter_decision": None,
        "timeline_files": [],
        "plan": None,
    }
    candidates: list[TimelineCandidate] = []
    canonical: TimelineCandidate | None = None
    processes = running_capcut_processes()
    check(
        "capcut_closed",
        not require_capcut_closed or not processes,
        "CapCut est fermé."
        if not processes
        else "CapCut est ouvert, mais la simulation reste en lecture seule."
        if not require_capcut_closed
        else "CapCut est encore ouvert: " + ", ".join(processes),
    )

    try:
        candidates = discover_timeline_candidates(project_dir)
        canonical = choose_canonical(candidates)
    except CapCutError as exc:
        check("timeline_discovered", False, str(exc))
        return PreflightResult(report, candidates, canonical, None, None, None)

    report["canonical_file"] = str(canonical.path)
    report["timeline_files"] = [
        {"path": str(item.path), "sha256": item.sha256, "size": item.path.stat().st_size}
        for item in candidates
    ]
    report["timeline_fingerprint"] = timeline_fingerprint(project_dir, candidates)
    hashes = {item.sha256 for item in candidates}
    mirrors_in_sync = len(hashes) == 1
    report["mirrors_in_sync"] = mirrors_in_sync
    check(
        "mirrors_in_sync",
        mirrors_in_sync,
        "Les copies de timeline sont synchronisées."
        if mirrors_in_sync
        else "Les copies de timeline divergent; aucune écriture n'est sûre.",
    )

    data = copy.deepcopy(canonical.data)
    structure_errors = validate_project(data)
    check(
        "structure_valid",
        not structure_errors,
        "La structure JSON est valide."
        if not structure_errors
        else "Structure invalide: " + "; ".join(structure_errors[:5]),
    )
    compatibility = adapter_decision(data, candidates)
    operation_decision = adapter_decision(data, candidates, operation="remove-ripple")
    report["adapter"] = operation_decision.adapter_id or compatibility.adapter_id
    report["adapter_decision"] = operation_decision.to_dict()
    check("adapter_supported", compatibility.supported, compatibility.reason)
    check(
        "operation_supported",
        operation_decision.supported and operation_decision.operation_supported,
        operation_decision.reason,
    )

    project_duration = int(data.get("duration") or timeline_duration(data))
    normalized_ranges = normalize_removed_ranges(removed_ranges, project_duration)
    ranges_valid = bool(removed_ranges) and all(
        0 <= start < end <= project_duration for start, end in removed_ranges
    )
    check(
        "ranges_valid",
        ranges_valid,
        "Les plages à retirer sont dans la durée du projet."
        if ranges_valid
        else f"Au moins une plage dépasse la durée CapCut ({project_duration / 1_000_000:.3f}s) ou est invalide.",
    )

    planned_data: dict[str, Any] | None = None
    planned_content: bytes | None = None
    original_counts: dict[str, int] = {}
    new_counts: dict[str, int] = {}
    selected_indices: list[int] = []
    removed_total = sum(end - start for start, end in normalized_ranges) if ranges_valid else 0
    new_duration = project_duration - removed_total
    non_video_indices = [
        index
        for index, track in enumerate(data.get("tracks", []))
        if isinstance(track, dict) and track.get("type") != "video" and isinstance(track.get("segments"), list) and track.get("segments")
    ]
    non_video_safe = not non_video_indices
    check(
        "non_video_tracks_safe",
        non_video_safe,
        "Aucune piste non vidéo ne sera désynchronisée."
        if non_video_safe
        else "Découpe directe refusée: le projet contient des pistes audio, effet ou texte. Utilisez la séparation sur une copie de travail.",
    )
    try:
        if not structure_errors:
            selected_indices = select_video_tracks(data, None, None, True)
            check("tracks_selected", True, f"Pistes vidéo sélectionnées: {selected_indices}.")
        else:
            check("tracks_selected", False, "Impossible de sélectionner les pistes vidéo sur une structure invalide.")
    except CapCutError as exc:
        check("tracks_selected", False, str(exc))

    if not structure_errors and ranges_valid and non_video_safe and selected_indices:
        planned_data = copy.deepcopy(data)
        try:
            for index in selected_indices:
                track = planned_data["tracks"][index]
                track_id_value = str(track.get("id", index))
                original_counts[track_id_value] = len(track["segments"])
                updated, _ = remove_ripple_track(track, normalized_ranges)
                planned_data["tracks"][index] = updated
                new_counts[track_id_value] = len(updated.get("segments", []))
            planned_data["duration"] = new_duration
            duration_updated = timeline_duration(planned_data) == new_duration
            check(
                "duration_updated",
                duration_updated,
                "La durée globale est réduite et cohérente."
                if duration_updated
                else "La nouvelle durée ne correspond pas aux segments décalés.",
            )
            if duration_updated:
                planned_content = compact_json(planned_data)
        except CapCutError as exc:
            check("transformation_valid", False, str(exc))
    else:
        check("transformation_valid", False, "Le plan n'est pas calculable tant que les contrôles précédents échouent.")

    report["plan"] = {
        "fps": float(data.get("fps") or 30),
        "removed_ranges_us": [[start, end] for start, end in normalized_ranges],
        "removed_ranges_seconds": [[round(start / 1_000_000, 6), round(end / 1_000_000, 6)] for start, end in normalized_ranges],
        "removed_duration_us": removed_total,
        "original_duration_us": project_duration,
        "new_duration_us": new_duration,
        "selected_track_indices": selected_indices,
        "original_segment_counts": original_counts,
        "new_segment_counts": new_counts,
    }
    report["ok"] = all(check["passed"] for check in checks)
    return PreflightResult(report, candidates, canonical, data, planned_data, planned_content)


def build_separate_preflight(
    project_dir: Path,
    removed_ranges: list[tuple[int, int]],
    *,
    category_ranges: list[tuple[int, int, str]] | None = None,
    require_capcut_closed: bool = False,
    preserve_original_tracks: bool = False,
) -> PreflightResult:
    """Build a read-only plan that separates timeline categories."""
    checks: list[dict[str, Any]] = []

    def check(name: str, passed: bool, detail: str) -> None:
        checks.append({"name": name, "passed": passed, "detail": detail})

    report: dict[str, Any] = {
        "operation": "separate",
        "project": str(project_dir),
        "ok": False,
        "checks": checks,
        "adapter": None,
        "adapter_decision": None,
        "timeline_files": [],
        "plan": None,
    }
    candidates: list[TimelineCandidate] = []
    canonical: TimelineCandidate | None = None
    processes = running_capcut_processes()
    check(
        "capcut_closed",
        not require_capcut_closed or not processes,
        "CapCut est fermé."
        if not processes
        else "CapCut est ouvert, mais la simulation reste en lecture seule."
        if not require_capcut_closed
        else "CapCut est encore ouvert: " + ", ".join(processes),
    )

    try:
        candidates = discover_timeline_candidates(project_dir)
        canonical = choose_canonical(candidates)
    except CapCutError as exc:
        check("timeline_discovered", False, str(exc))
        return PreflightResult(report, candidates, canonical, None, None, None)

    report["canonical_file"] = str(canonical.path)
    report["timeline_files"] = [
        {"path": str(item.path), "sha256": item.sha256, "size": item.path.stat().st_size}
        for item in candidates
    ]
    report["timeline_fingerprint"] = timeline_fingerprint(project_dir, candidates)
    mirrors_in_sync = len({item.sha256 for item in candidates}) == 1
    report["mirrors_in_sync"] = mirrors_in_sync
    check(
        "mirrors_in_sync",
        mirrors_in_sync,
        "Les copies de timeline sont synchronisées."
        if mirrors_in_sync
        else "Les copies de timeline divergent; aucune écriture n'est sûre.",
    )

    data = copy.deepcopy(canonical.data)
    structure_errors = validate_project(data)
    check(
        "structure_valid",
        not structure_errors,
        "La structure JSON est valide."
        if not structure_errors
        else "Structure invalide: " + "; ".join(structure_errors[:5]),
    )
    compatibility = adapter_decision(data, candidates)
    operation_decision = adapter_decision(data, candidates, operation="separate")
    report["adapter"] = operation_decision.adapter_id or compatibility.adapter_id
    report["adapter_decision"] = operation_decision.to_dict()
    check("adapter_supported", compatibility.supported, compatibility.reason)
    check(
        "operation_supported",
        operation_decision.supported and operation_decision.operation_supported,
        operation_decision.reason,
    )

    project_duration = int(data.get("duration") or timeline_duration(data))
    using_three_categories = category_ranges is not None
    requested_categories = (
        list(category_ranges)
        if using_three_categories
        else [(start, end, "À SUPPRIMER") for start, end in removed_ranges]
    )
    category_labels = THREE_TRACK_LABELS if using_three_categories else LEGACY_SEPARATION_LABELS
    normalized_category_ranges = normalize_category_ranges(requested_categories, project_duration)
    ranges_valid = (using_three_categories or bool(requested_categories)) and all(
        len(item) == 3
        and 0 <= int(item[0]) < int(item[1]) <= project_duration
        and str(item[2]) in category_labels
        for item in requested_categories
    )
    ordered_ranges = sorted((int(start), int(end), str(label)) for start, end, label in requested_categories)
    ranges_valid = ranges_valid and all(
        start >= previous_end
        for (_, previous_end, _), (start, _, _) in zip(ordered_ranges, ordered_ranges[1:])
    )
    normalized_ranges = [(start, end) for start, end, _ in normalized_category_ranges]
    check(
        "ranges_valid",
        ranges_valid,
        "Les plages à classer sont valides et ne se chevauchent pas."
        if ranges_valid
        else f"Au moins une plage dépasse la durée CapCut ({project_duration / 1_000_000:.3f}s) ou est invalide.",
    )

    existing_category_tracks = [
        str(track.get("name") or "")
        for track in data.get("tracks", [])
        if isinstance(track, dict)
        and any(label.casefold() in str(track.get("name") or "").casefold() for label in SEPARATION_MARKERS)
    ]
    already_separated = bool(existing_category_tracks)
    check(
        "not_already_separated",
        not already_separated,
        "Aucune séparation précédente détectée dans les noms de pistes."
        if not already_separated
        else "Une séparation catégorisée existe déjà; restaurez la sauvegarde avant de recommencer.",
    )

    planned_data: dict[str, Any] | None = None
    planned_content: bytes | None = None
    original_counts: dict[str, int] = {}
    new_counts: dict[str, dict[str, int]] = {}
    selected_indices: list[int] = []
    marked_total = sum(end - start for start, end in normalized_ranges) if ranges_valid else 0
    category_durations = {label: 0 for label in category_labels}
    for start, end, label in normalized_category_ranges:
        category_durations[label] += end - start
    created_track_count = 0

    try:
        if not structure_errors:
            selected_indices = select_video_tracks(data, None, None, True)
            check("video_tracks_available", True, f"Pistes vidéo conservées et classées: {selected_indices}.")
        else:
            check("video_tracks_available", False, "Impossible de sélectionner les pistes vidéo sur une structure invalide.")
    except CapCutError as exc:
        check("video_tracks_available", False, str(exc))

    if not structure_errors and ranges_valid and not already_separated and selected_indices:
        planned_data = copy.deepcopy(data)
        planned_tracks: list[dict[str, Any]] = []
        try:
            for index, track in enumerate(data.get("tracks", [])):
                if index not in selected_indices:
                    # Audio, effect, text and any other non-video track remain
                    # byte-for-byte equivalent in the planned timeline.  The
                    # speech operation classifies video content only.
                    if not preserve_original_tracks:
                        planned_tracks.append(copy.deepcopy(track))
                    continue
                if not isinstance(track, dict) or not isinstance(track.get("segments"), list):
                    raise CapCutError("Piste vidéo sans liste de segments.")
                track_id_value = str(track.get("id", index))
                original_counts[track_id_value] = len(track["segments"])
                track_name_prefix = f"V{selected_indices.index(index) + 1}" if using_three_categories else None
                partitioned, _ = partition_track(
                    track,
                    normalized_category_ranges,
                    category_labels,
                    fallback_label=category_labels[-1] if using_three_categories else "À CONSERVER",
                    track_name_prefix=track_name_prefix,
                )
                planned_tracks.extend(partitioned)
                new_counts[track_id_value] = {
                    label: len(partitioned[position].get("segments", []))
                    for position, label in enumerate(category_labels)
                }
                created_track_count += len(partitioned)
            if preserve_original_tracks:
                # The originals keep every identifier, field and position. All
                # appended segments need new IDs, including pieces not split.
                for track in planned_tracks:
                    for segment in track.get("segments", []):
                        segment["id"] = new_segment_id()
                planned_tracks = copy.deepcopy(data["tracks"]) + planned_tracks
                check("existing_tracks_preserved", planned_tracks[:len(data["tracks"])] == data["tracks"], "Les pistes existantes sont conservées avant les nouvelles pistes.")
            planned_data["tracks"] = planned_tracks
            duration_preserved = timeline_duration(planned_data) == project_duration
            check(
                "duration_preserved",
                duration_preserved,
                "La durée globale est conservée pour la vérification."
                if duration_preserved
                else "La séparation modifierait la durée globale; écriture refusée.",
            )
            if duration_preserved:
                planned_content = compact_json(planned_data)
        except CapCutError as exc:
            check("transformation_valid", False, str(exc))
    else:
        check("transformation_valid", False, "Le plan n'est pas calculable tant que les contrôles précédents échouent.")

    report["plan"] = {
        "fps": float(data.get("fps") or 30),
        "removed_ranges_us": [[start, end] for start, end in normalized_ranges],
        "removed_ranges_seconds": [[round(start / 1_000_000, 6), round(end / 1_000_000, 6)] for start, end in normalized_ranges],
        "category_ranges": [[start, end, label] for start, end, label in normalized_category_ranges],
        "category_labels": list(category_labels),
        "category_count": len(category_labels),
        "category_duration_us": category_durations,
        "marked_duration_us": marked_total,
        "removed_duration_us": 0,
        "original_duration_us": project_duration,
        "new_duration_us": project_duration,
        "selected_track_indices": selected_indices,
        "original_segment_counts": original_counts,
        "new_segment_counts": new_counts,
        "created_track_count": created_track_count,
        "preserve_original_tracks": preserve_original_tracks,
    }
    report["ok"] = all(check["passed"] for check in checks)
    return PreflightResult(report, candidates, canonical, data, planned_data, planned_content)


def _apply_range_preflight(project_dir: Path, preflight: PreflightResult) -> dict[str, Any]:
    """Safely write either a removal or a categorized separation plan."""
    preflight.require_ok()
    if not preflight.canonical or preflight.planned_content is None or not preflight.planned_data:
        raise CapCutError("Le contrôle préliminaire n'a pas produit de plan d'écriture.")
    if running_capcut_processes():
        raise CapCutError("CapCut a été rouvert après le contrôle; aucune écriture n'est effectuée.")
    current_candidates = discover_timeline_candidates(project_dir)
    expected_hashes = {str(item.path.resolve()): item.sha256 for item in preflight.candidates}
    current_hashes = {str(item.path.resolve()): item.sha256 for item in current_candidates}
    if current_hashes != expected_hashes:
        raise CapCutError("Le projet a changé après le contrôle préliminaire; relancez la simulation avant l'écriture.")

    backup = create_backup(project_dir)
    originals = {item.path: item.path.read_bytes() for item in current_candidates}
    try:
        for item in current_candidates:
            expected_hash = expected_hashes.get(str(item.path.resolve()))
            if expected_hash is None or sha256_file(item.path) != expected_hash:
                raise CapCutError(f"Le fichier a changé juste avant l'écriture: {item.path}")
            write_atomic(item.path, preflight.planned_content)
        written_candidates = discover_timeline_candidates(project_dir)
        if len({item.sha256 for item in written_candidates}) != 1:
            raise CapCutError("Échec de synchronisation des copies de timeline.")
        for item in written_candidates:
            if validate_project(item.data):
                raise CapCutError(f"Validation échouée après écriture: {item.path}")
        expected_duration = int((preflight.report.get("plan") or {}).get("new_duration_us") or 0)
        if timeline_duration(written_candidates[0].data) != expected_duration:
            raise CapCutError("La durée finale de la timeline ne correspond pas au plan.")
        written_fingerprint = timeline_fingerprint(project_dir, written_candidates)
    except Exception:
        for path, content in originals.items():
            try:
                write_atomic(path, content)
            except OSError:
                pass
        raise

    plan = preflight.report["plan"]
    return {
        "operation": "separate" if preflight.report.get("operation") == "separate" else "remove",
        "adapter": preflight.report.get("adapter"),
        "backup": str(backup),
        "timeline_files_updated": [str(item.path) for item in current_candidates],
        "timeline_fingerprint_before": preflight.report.get("timeline_fingerprint"),
        "timeline_fingerprint_after": written_fingerprint,
        "preflight": preflight.report,
        "removed_ranges_us": plan.get("removed_ranges_us", []),
        "removed_duration_us": plan.get("removed_duration_us", 0),
        "marked_duration_us": plan.get("marked_duration_us", plan.get("removed_duration_us", 0)),
        "original_duration_us": plan.get("original_duration_us", 0),
        "new_duration_us": plan.get("new_duration_us", 0),
        "tracks": plan.get("selected_track_indices", []),
        "original_segment_counts": plan.get("original_segment_counts", {}),
        "new_segment_counts": plan.get("new_segment_counts", {}),
        "category_labels": plan.get("category_labels", []),
        "category_count": plan.get("category_count", 0),
        "category_duration_us": plan.get("category_duration_us", {}),
        "created_track_count": plan.get("created_track_count", 0),
        "existing_tracks_preserved": plan.get("preserve_original_tracks", False),
    }


def apply_remove_ripple(project_dir: Path, removed_ranges: list[tuple[int, int]]) -> dict[str, Any]:
    preflight = build_remove_preflight(project_dir, removed_ranges, require_capcut_closed=True)
    return _apply_range_preflight(project_dir, preflight)


def apply_separate(
    project_dir: Path,
    removed_ranges: list[tuple[int, int]],
    category_ranges: list[tuple[int, int, str]] | None = None,
    *,
    preserve_original_tracks: bool = False,
) -> dict[str, Any]:
    preflight = build_separate_preflight(
        project_dir,
        removed_ranges,
        category_ranges=category_ranges,
        require_capcut_closed=True,
        preserve_original_tracks=preserve_original_tracks,
    )
    return _apply_range_preflight(project_dir, preflight)


def restore_capcut_backup(project_dir: Path, backup_dir: Path) -> dict[str, Any]:
    """Restore the timeline mirrors from a known complete CapCut backup."""
    if running_capcut_processes():
        raise CapCutError("CapCut est ouvert; fermez-le avant de restaurer la sauvegarde.")
    project_dir = discover_project_directory(project_dir)
    backup_dir = discover_project_directory(backup_dir)
    current_candidates = discover_timeline_candidates(project_dir)
    backup_candidates = discover_timeline_candidates(backup_dir)
    current_by_relative = {
        item.path.resolve().relative_to(project_dir.resolve()).as_posix(): item
        for item in current_candidates
    }
    backup_by_relative = {
        item.path.resolve().relative_to(backup_dir.resolve()).as_posix(): item
        for item in backup_candidates
    }
    if set(current_by_relative) != set(backup_by_relative):
        raise CapCutError("La sauvegarde et le projet actuel ne contiennent pas les mêmes miroirs de timeline.")
    backup_errors = validate_project(choose_canonical(backup_candidates).data)
    if backup_errors:
        raise CapCutError("La sauvegarde est invalide: " + "; ".join(backup_errors[:5]))

    before_fingerprint = timeline_fingerprint(project_dir, current_candidates)
    restored_fingerprint = timeline_fingerprint(backup_dir, backup_candidates)
    originals = {item.path: item.path.read_bytes() for item in current_candidates}
    try:
        for relative, backup_item in backup_by_relative.items():
            destination = project_dir / Path(relative)
            write_atomic(destination, backup_item.path.read_bytes())
        written_candidates = discover_timeline_candidates(project_dir)
        after_fingerprint = timeline_fingerprint(project_dir, written_candidates)
        if after_fingerprint != restored_fingerprint:
            raise CapCutError("La restauration n'a pas reproduit exactement les miroirs de la sauvegarde.")
        for item in written_candidates:
            errors = validate_project(item.data)
            if errors:
                raise CapCutError(f"Validation échouée après restauration: {item.path}: {'; '.join(errors[:3])}")
    except Exception:
        for path, content in originals.items():
            try:
                write_atomic(path, content)
            except OSError:
                pass
        raise

    return {
        "operation": "restore",
        "backup": str(backup_dir),
        "timeline_files_updated": [str(item.path) for item in current_candidates],
        "timeline_fingerprint_before": before_fingerprint,
        "timeline_fingerprint_after": after_fingerprint,
        "timeline_fingerprint_restored": restored_fingerprint,
    }


def apply_split(
    project_dir: Path,
    cuts_us: list[int],
    track_index: int | None,
    track_id: str | None,
    all_video: bool,
) -> dict[str, Any]:
    preflight = build_split_preflight(
        project_dir,
        cuts_us,
        track_index,
        track_id,
        all_video,
        require_capcut_closed=True,
    )
    preflight.require_ok()
    if not preflight.canonical or preflight.planned_content is None or preflight.planned_data is None:
        raise CapCutError("Le contrôle préliminaire n'a pas produit de plan d'écriture.")

    # Re-read the directory after preflight. Another process may have changed
    # the draft while the plan was being displayed or calculated.
    if running_capcut_processes():
        raise CapCutError("CapCut a été rouvert après le contrôle; aucune écriture n'est effectuée.")
    current_candidates = discover_timeline_candidates(project_dir)
    expected_hashes = {str(item.path.resolve()): item.sha256 for item in preflight.candidates}
    current_hashes = {str(item.path.resolve()): item.sha256 for item in current_candidates}
    if current_hashes != expected_hashes:
        raise CapCutError("Le projet a changé après le contrôle préliminaire; relance la simulation avant l'écriture.")

    adapter = preflight.report.get("adapter")
    plan = preflight.report["plan"] or {}
    new_content = preflight.planned_content
    backup = create_backup(project_dir)
    originals = {item.path: item.path.read_bytes() for item in current_candidates}
    try:
        for item in current_candidates:
            # This check is intentionally inside the loop: every replacement
            # has its own last-moment guard, not only one guard for the batch.
            expected_hash = expected_hashes.get(str(item.path.resolve()))
            if expected_hash is None or sha256_file(item.path) != expected_hash:
                raise CapCutError(f"Le fichier a changé juste avant l'écriture: {item.path}")
            write_atomic(item.path, new_content)
        written_candidates = discover_timeline_candidates(project_dir)
        if len({item.sha256 for item in written_candidates}) != 1:
            raise CapCutError("Échec de synchronisation des copies de timeline.")
        for item in written_candidates:
            if validate_project(item.data):
                raise CapCutError(f"Validation échouée après écriture: {item.path}")
    except Exception:
        for path, content in originals.items():
            try:
                write_atomic(path, content)
            except OSError:
                pass
        raise
    return {
        "adapter": adapter,
        "backup": str(backup),
        "timeline_files_updated": [str(item.path) for item in current_candidates],
        "preflight": preflight.report,
        "fps": plan.get("fps"),
        "cuts_us": plan.get("cuts_us", cuts_us),
        "tracks": plan.get("selected_track_indices", []),
        "original_segment_counts": plan.get("original_segment_counts", {}),
        "new_segment_counts": plan.get("new_segment_counts", {}),
        "applied_cuts_by_track": plan.get("applied_cuts_by_track", {}),
    }


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Découpe versionnée d'une timeline CapCut Desktop locale.")
    subparsers = parser.add_subparsers(dest="command", required=True)

    inspect_parser = subparsers.add_parser("inspect", help="Inspecter un projet sans le modifier.")
    inspect_parser.add_argument("project", help="Dossier du projet CapCut ou chemin vers draft_content.json.")
    inspect_parser.add_argument("--json", action="store_true", help="Afficher le rapport en JSON.")

    adapters_parser = subparsers.add_parser("adapters", help="Lister les adaptateurs versionnés connus.")
    adapters_parser.add_argument("--json", action="store_true", help="Afficher le registre en JSON.")

    def add_split_arguments(split_parser: argparse.ArgumentParser, *, allow_apply: bool) -> None:
        split_parser.add_argument("project", help="Dossier du projet CapCut ou chemin vers draft_content.json.")
        split_parser.add_argument("--at", dest="cut_values", required=True, help="Positions en secondes, séparées par des virgules.")
        split_parser.add_argument("--track-index", type=int, help="Position parmi les pistes vidéo; défaut: 0.")
        split_parser.add_argument("--track-id", help="Identifiant exact de la piste vidéo.")
        split_parser.add_argument("--all-video-tracks", action="store_true", help="Appliquer les mêmes coupes à toutes les pistes vidéo.")
        if allow_apply:
            split_parser.add_argument("--apply", action="store_true", help="Écrire réellement dans le projet; sans ce drapeau, simulation uniquement.")
        split_parser.add_argument("--json", action="store_true", help="Afficher le résultat en JSON.")

    split_parser = subparsers.add_parser("split", help="Préparer ou appliquer des séparations vidéo.")
    add_split_arguments(split_parser, allow_apply=True)

    preflight_parser = subparsers.add_parser("preflight", help="Contrôler et calculer un plan sans modifier le projet.")
    add_split_arguments(preflight_parser, allow_apply=False)

    remove_parser = subparsers.add_parser("remove", help="Retirer des plages et décaler la timeline CapCut.")
    remove_parser.add_argument("project", help="Dossier du projet CapCut ou chemin vers draft_content.json.")
    remove_parser.add_argument("--segments", required=True, help="Plages start-end en secondes ou HH:MM:SS.mmm, séparées par des virgules.")
    remove_parser.add_argument("--apply", action="store_true", help="Écrire réellement dans le projet; sans ce drapeau, simulation uniquement.")
    remove_parser.add_argument("--require-capcut-closed", action="store_true", help="Refuser aussi la simulation si CapCut est ouvert.")
    remove_parser.add_argument("--json", action="store_true", help="Afficher le résultat en JSON.")

    separate_parser = subparsers.add_parser("separate", help="Séparer la timeline en trois catégories CapCut.")
    separate_parser.add_argument("project", help="Dossier du projet CapCut ou chemin vers draft_content.json.")
    separate_parser.add_argument("--segments", required=True, help="Plages start-end en secondes ou HH:MM:SS.mmm, séparées par des virgules.")
    separate_parser.add_argument("--categories", required=True, help="JSON des plages classées: [{\"start\":0,\"end\":1,\"category\":\"speech-human\"}]. Utilisez [] si toute la timeline doit aller dans RESTE.")
    separate_parser.add_argument("--apply", action="store_true", help="Écrire réellement dans le projet; sans ce drapeau, simulation uniquement.")
    separate_parser.add_argument("--require-capcut-closed", action="store_true", help="Refuser aussi la simulation si CapCut est ouvert.")
    separate_parser.add_argument("--preserve-original-tracks", action="store_true", help="Ajouter les pistes classées à la fin sans modifier les pistes existantes.")
    separate_parser.add_argument("--json", action="store_true", help="Afficher le résultat en JSON.")

    restore_parser = subparsers.add_parser("restore", help="Restaurer les miroirs de timeline depuis une sauvegarde CapCut.")
    restore_parser.add_argument("project", help="Dossier du projet CapCut à restaurer.")
    restore_parser.add_argument("--backup", required=True, help="Dossier de sauvegarde CapCut connu.")
    restore_parser.add_argument("--apply", action="store_true", help="Restaurer réellement les fichiers; sans ce drapeau, contrôle uniquement.")
    restore_parser.add_argument("--require-capcut-closed", action="store_true", help="Refuser aussi le contrôle si CapCut est ouvert.")
    restore_parser.add_argument("--json", action="store_true", help="Afficher le résultat en JSON.")
    return parser


def parse_cut_values(raw: str, fps: float) -> list[int]:
    values = [item.strip() for item in raw.split(",") if item.strip()]
    cuts = sorted({parse_time_us(value, fps) for value in values})
    if not cuts:
        raise CapCutError("Aucune coupe valide.")
    return cuts


def parse_removed_ranges(raw: str, fps: float) -> list[tuple[int, int]]:
    ranges: list[tuple[int, int]] = []
    for value in (item.strip() for item in raw.split(",")):
        if not value:
            continue
        parts = value.split("-", 1)
        if len(parts) != 2:
            raise CapCutError(f"Plage invalide: {value!r}. Utilise start-end.")
        start = parse_time_us(parts[0], fps)
        end = parse_time_us(parts[1], fps)
        if end <= start:
            raise CapCutError(f"Plage invalide: {value!r}: la fin doit dépasser le début.")
        ranges.append((start, end))
    if not ranges:
        raise CapCutError("Aucune plage à retirer.")
    return ranges


def parse_category_ranges(raw: str | None, fps: float) -> list[tuple[int, int, str]] | None:
    if not raw:
        return None
    try:
        values = json.loads(raw)
    except json.JSONDecodeError as exc:
        raise CapCutError("Les catégories de timeline ne sont pas un JSON valide.") from exc
    if not isinstance(values, list):
        raise CapCutError("Les catégories de timeline doivent être une liste JSON.")
    category_names = {
        "speech-human": THREE_TRACK_LABELS[0],
        "speech-non-human": THREE_TRACK_LABELS[1],
        "rest": THREE_TRACK_LABELS[2],
    }
    parsed = []
    for item in values:
        if not isinstance(item, dict):
            raise CapCutError("Chaque catégorie de timeline doit être un objet JSON.")
        category = str(item.get("category") or "")
        label = category_names.get(category, str(item.get("label") or ""))
        if not label:
            raise CapCutError(f"Catégorie de timeline inconnue: {category!r}.")
        parsed.append((
            parse_time_us(str(item.get("start", "")), fps),
            parse_time_us(str(item.get("end", "")), fps),
            label,
        ))
    return parsed


def run(args: argparse.Namespace) -> int:
    if args.command == "adapters":
        adapters = describe_registry(ADAPTER_REGISTRY)
        if args.json:
            print(json.dumps(adapters, ensure_ascii=False, indent=2))
        else:
            for adapter in adapters:
                print(f"{adapter['adapter_id']} | CapCut {adapter['min_app_version']}–{adapter['max_app_version']} | schémas {adapter['schema_versions']}")
                print(f"  opérations : {', '.join(adapter['operations'])}")
                print(f"  {adapter['description']}")
        return 0

    project_dir = discover_project_directory(args.project)
    report = inspect_project(project_dir)
    if args.command == "inspect":
        print_inspection(report, args.json)
        return 0 if not report["validation_errors"] else 2

    if args.command == "restore":
        backup_dir = discover_project_directory(args.backup)
        backup_report = inspect_project(backup_dir)
        processes = running_capcut_processes()
        closed = not processes
        if args.require_capcut_closed and not closed:
            raise CapCutError("CapCut est encore ouvert: " + ", ".join(processes))
        planned = {
            "mode": "apply" if args.apply else "dry-run",
            "operation": "restore",
            "project": str(project_dir),
            "backup": str(backup_dir),
            "backup_fingerprint": backup_report.get("timeline_fingerprint"),
            "backup_validation_errors": backup_report.get("validation_errors", []),
            "capcut_closed": closed,
        }
        if not args.apply:
            if args.json:
                print(json.dumps(planned, ensure_ascii=False, indent=2))
            else:
                print("Contrôle de restauration uniquement : aucun fichier n'a été modifié.")
                print(f"Projet : {project_dir}")
                print(f"Sauvegarde : {backup_dir}")
                print(f"Résultat du contrôle : {'OK' if not planned['backup_validation_errors'] else 'REFUS'}")
                print("Pour restaurer : ajoute --apply; CapCut doit être fermé.")
            return 0 if not planned["backup_validation_errors"] else 2
        result = restore_capcut_backup(project_dir, backup_dir)
        if args.json:
            print(json.dumps(result, ensure_ascii=False, indent=2))
        else:
            print("Sauvegarde CapCut restaurée et vérifiée.")
            print(f"Sauvegarde : {result['backup']}")
            print(f"Fichiers synchronisés : {len(result['timeline_files_updated'])}")
        return 0

    if args.command in {"remove", "separate"}:
        candidates = discover_timeline_candidates(project_dir)
        canonical = choose_canonical(candidates)
        fps = float(canonical.data.get("fps") or 30)
        removed_ranges = (
            []
            if args.command == "separate" and not str(args.segments or "").strip()
            else parse_removed_ranges(args.segments, fps)
        )
        category_ranges = parse_category_ranges(args.categories, fps) if args.command == "separate" else None
        preflight = (
            build_separate_preflight(project_dir, removed_ranges, category_ranges=category_ranges, require_capcut_closed=args.require_capcut_closed, preserve_original_tracks=args.preserve_original_tracks)
            if args.command == "separate"
            else build_remove_preflight(project_dir, removed_ranges, require_capcut_closed=args.require_capcut_closed)
        )
        planned = {
            "mode": "apply" if args.apply else "dry-run",
            "operation": args.command,
            "project": str(project_dir),
            "adapter": preflight.report.get("adapter"),
            "removed_ranges_us": removed_ranges,
            "preflight": preflight.report,
        }
        if not args.apply:
            if args.json:
                print(json.dumps(planned, ensure_ascii=False, indent=2))
            else:
                plan = preflight.report.get("plan") or {}
                print("Contrôle préliminaire uniquement : aucun fichier n'a été modifié.")
                print(f"Projet : {project_dir}")
                print(f"Adaptateur détecté : {preflight.report.get('adapter') or 'aucun — écriture refusée'}")
                if args.command == "separate":
                    print(f"Durée classée sur {plan.get('category_count', 0)} catégories : {plan.get('marked_duration_us', 0) / 1_000_000:.3f}s")
                    print(f"Pistes créées : {plan.get('created_track_count', 0)}")
                else:
                    print(f"Durée retirée : {plan.get('removed_duration_us', 0) / 1_000_000:.3f}s")
                print(f"Nouvelle durée : {plan.get('new_duration_us', 0) / 1_000_000:.3f}s")
                print(f"Résultat du contrôle : {'OK' if preflight.ok else 'REFUS'}")
                print("Pour appliquer : ajoute --apply; le contrôle sera relancé juste avant l'écriture.")
            return 0 if preflight.ok else 2
        result = (
            apply_separate(project_dir, removed_ranges, category_ranges, preserve_original_tracks=args.preserve_original_tracks)
            if args.command == "separate"
            else apply_remove_ripple(project_dir, removed_ranges)
        )
        if args.json:
            print(json.dumps(result, ensure_ascii=False, indent=2))
        else:
            print(
                "Trois catégories écrites dans la timeline CapCut."
                if args.command == "separate"
                else "Retrait et décalage appliqués dans la timeline CapCut."
            )
            print(f"Sauvegarde complète : {result['backup']}")
            print(f"Durée : {result['original_duration_us'] / 1_000_000:.3f}s → {result['new_duration_us'] / 1_000_000:.3f}s")
            if args.command == "separate":
                print(f"Pistes créées : {result.get('created_track_count', 0)} · catégories : {', '.join(result.get('category_labels', []))}")
            print(f"Fichiers synchronisés : {len(result['timeline_files_updated'])}")
        return 0

    candidates = discover_timeline_candidates(project_dir)
    canonical = choose_canonical(candidates)
    fps = float(canonical.data.get("fps") or 30)
    cuts_us = parse_cut_values(args.cut_values, fps)
    preflight = build_split_preflight(project_dir, cuts_us, args.track_index, args.track_id, args.all_video_tracks)
    planned = {
        "mode": "preflight" if args.command == "preflight" else ("apply" if args.apply else "dry-run"),
        "project": str(project_dir),
        "adapter": preflight.report.get("adapter"),
        "cuts_us": cuts_us,
        "cuts_seconds": [round(cut / 1_000_000, 6) for cut in cuts_us],
        "selected_track_indices": (preflight.report.get("plan") or {}).get("selected_track_indices", []),
        "mirrors_in_sync": report["mirrors_in_sync"],
        "preflight": preflight.report,
    }
    if args.command == "preflight" or not args.apply:
        if args.json:
            print(json.dumps(planned, ensure_ascii=False, indent=2))
        else:
            print("Contrôle préliminaire uniquement : aucun fichier n'a été modifié.")
            print(f"Projet : {project_dir}")
            print(f"Adaptateur détecté : {preflight.report.get('adapter') or 'aucun — écriture refusée'}")
            print(f"Coupes : {', '.join(f'{cut / 1_000_000:.6f}s' for cut in cuts_us)}")
            print(f"Pistes vidéo : {', '.join(str(index) for index in planned['selected_track_indices'])}")
            print(f"Résultat du contrôle : {'OK' if preflight.ok else 'REFUS'}")
            if args.command == "split":
                print("Pour appliquer : ajoute --apply; le contrôle sera relancé juste avant l'écriture.")
        return 0 if preflight.ok else 2

    result = apply_split(project_dir, cuts_us, args.track_index, args.track_id, args.all_video_tracks)
    if args.json:
        print(json.dumps(result, ensure_ascii=False, indent=2))
    else:
        print("Découpe appliquée dans la timeline CapCut.")
        print(f"Sauvegarde complète : {result['backup']}")
        print(f"Pistes modifiées : {', '.join(str(index) for index in result['tracks'])}")
        print(f"Fichiers synchronisés : {len(result['timeline_files_updated'])}")
        for track_id_value, count in result["new_segment_counts"].items():
            old_count = result["original_segment_counts"][track_id_value]
            print(f"  {track_id_value}: {old_count} → {count} segments")
    return 0


def main() -> int:
    try:
        return run(build_parser().parse_args())
    except CapCutError as exc:
        print(f"ERREUR: {exc}", file=sys.stderr)
        return 2
    except KeyboardInterrupt:
        print("Interrompu.", file=sys.stderr)
        return 130


if __name__ == "__main__":
    raise SystemExit(main())
