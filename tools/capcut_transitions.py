#!/usr/bin/env python3
"""Apply a restrained, repeatable transition plan to a local CapCut draft.

The script edits CapCut's local JSON only. It never uploads media and never
installs anything. By default it is read-only; ``apply`` requires CapCut to be
fully closed, a supported 9.2.x/360000 draft, synchronized timeline mirrors,
and creates a complete backup before replacing any timeline file.

The plan is intentionally short-form friendly: most edits remain hard cuts,
while a small sequence of free transitions is placed at evenly distributed,
usable cut points on every video track (foreground and blurred background).
"""

from __future__ import annotations

import argparse
import copy
import json
import os
import sys
import uuid
from pathlib import Path
from typing import Any


TOOLS_DIR = Path(__file__).resolve().parent
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

from capcut_split import (  # noqa: E402
    CapCutError,
    choose_canonical,
    compact_json,
    create_backup,
    discover_project_directory,
    discover_timeline_candidates,
    running_capcut_processes,
    sha256_file,
    validate_project,
    write_atomic,
)


SUPPORTED_SCHEMA = 360000
SUPPORTED_MAJOR_MINOR = (9, 2)
DEFAULT_PROJECT = Path(
    os.environ.get(
        "LOCALAPPDATA",
        r"C:\Users\kevin\AppData\Local",
    )
) / "CapCut" / "User Data" / "Projects" / "com.lveditor.draft" / "0820-copie"


# Metadata comes from the CapCut namespace catalogue. All entries selected by
# the plan are marked free/non-Pro in that catalogue.
TRANSITIONS: dict[str, dict[str, Any]] = {
    "dissolve": {
        "name": "Dissolve",
        "effect_id": "392FD26E-A514-4d0f-8950-EA4A20CB407C",
        "resource_id": "6724846004274729480",
        "default_duration": 466666,
        "is_overlap": False,
        "md5": "986161b2af25f7aa752278aa8b39c7b7",
    },
    "horizontal-blur": {
        "name": "Horizontal Blur",
        "effect_id": "63C1D344-D734-4945-A2D8-867AE7559ABC",
        "resource_id": "7451535587812594193",
        "default_duration": 466666,
        "is_overlap": True,
        "md5": "38f584c24f4383e9d10037ad4ce6fa00",
    },
    "white-flash": {
        "name": "White Flash",
        "effect_id": "B5F63066-4B98-4c8a-B4AD-1398E1D313F2",
        "resource_id": "6724845376098013708",
        "default_duration": 466666,
        "is_overlap": False,
        "md5": "b033ea56618d5b0f098071fb326bb02a",
    },
}


# One transition about every 8–10 seconds. The order avoids repeated flashy
# effects and gives the edit a consistent visual grammar.
STYLE_SEQUENCE = (
    "white-flash",
    "dissolve",
    "horizontal-blur",
    "dissolve",
    "dissolve",
    "horizontal-blur",
    "white-flash",
    "dissolve",
    "horizontal-blur",
    "dissolve",
    "dissolve",
    "white-flash",
)
TARGET_FRACTIONS = (0.06, 0.14, 0.22, 0.30, 0.39, 0.47, 0.56, 0.64, 0.73, 0.81, 0.90, 0.96)
PREFERRED_DURATION_US = {
    "dissolve": 180000,
    "horizontal-blur": 220000,
    "white-flash": 100000,
}


def read_json(path: Path) -> dict[str, Any]:
    try:
        with path.open("r", encoding="utf-8-sig") as handle:
            value = json.load(handle)
    except (OSError, json.JSONDecodeError) as exc:
        raise CapCutError(f"Impossible de lire {path}: {exc}") from exc
    if not isinstance(value, dict):
        raise CapCutError(f"Le fichier {path} ne contient pas un objet JSON.")
    return value


def require_supported_draft(data: dict[str, Any]) -> None:
    platform = data.get("platform") if isinstance(data.get("platform"), dict) else {}
    source = platform.get("app_source")
    operating_system = str(platform.get("os") or "").lower()
    version = str(platform.get("app_version") or "")
    if source != "cc" or operating_system != "windows":
        raise CapCutError("Le brouillon n'est pas un projet CapCut Desktop Windows international.")
    if data.get("version") != SUPPORTED_SCHEMA:
        raise CapCutError(
            f"Schéma CapCut non couvert: {data.get('version')!r}; attendu {SUPPORTED_SCHEMA}."
        )
    parts = version.split(".")
    try:
        major_minor = (int(parts[0]), int(parts[1]))
    except (IndexError, ValueError):
        major_minor = None
    if major_minor != SUPPORTED_MAJOR_MINOR:
        raise CapCutError(
            f"Version CapCut non couverte: {version!r}; attendu 9.2.x."
        )


def video_tracks(data: dict[str, Any]) -> list[dict[str, Any]]:
    tracks = data.get("tracks")
    if not isinstance(tracks, list):
        raise CapCutError("La timeline ne contient pas de liste de pistes valide.")
    result = [
        track
        for track in tracks
        if isinstance(track, dict)
        and track.get("type") == "video"
        and isinstance(track.get("segments"), list)
    ]
    if not result:
        raise CapCutError("Aucune piste vidéo exploitable n'a été trouvée.")
    if any(len(track["segments"]) < 2 for track in result):
        raise CapCutError("Une piste vidéo ne contient pas assez de segments pour des raccords.")
    return result


def validate_aligned_video_tracks(tracks: list[dict[str, Any]]) -> None:
    reference = tracks[0]["segments"]
    for index, track in enumerate(tracks[1:], start=1):
        segments = track["segments"]
        if len(segments) != len(reference):
            raise CapCutError(
                f"Les pistes vidéo ne sont pas alignées: piste 0={len(reference)} segments, "
                f"piste {index}={len(segments)}."
            )
        for position, (left, right) in enumerate(zip(reference, segments), start=1):
            left_range = left.get("target_timerange", {})
            right_range = right.get("target_timerange", {})
            if (
                left_range.get("start") != right_range.get("start")
                or left_range.get("duration") != right_range.get("duration")
            ):
                raise CapCutError(
                    f"Les pistes vidéo divergent au segment {position}; écriture refusée."
                )


def segment_duration_us(segment: dict[str, Any]) -> int:
    try:
        return int(segment.get("target_timerange", {}).get("duration", 0))
    except (TypeError, ValueError):
        return 0


def usable_boundaries(segments: list[dict[str, Any]]) -> list[int]:
    # Boundary i joins segments i and i+1. Keep tiny clips as clean cuts; a
    # transition there would consume nearly the entire shot.
    result = []
    for index in range(len(segments) - 1):
        if min(segment_duration_us(segments[index]), segment_duration_us(segments[index + 1])) >= 600000:
            result.append(index)
    if not result:
        raise CapCutError("Aucun raccord ne dispose d'une durée suffisante pour une transition.")
    return result


def choose_boundaries(segments: list[dict[str, Any]]) -> list[int]:
    available = usable_boundaries(segments)
    wanted = max(1, min(len(STYLE_SEQUENCE), len(available)))
    max_boundary = len(segments) - 2
    selected: list[int] = []
    for fraction in TARGET_FRACTIONS[:wanted]:
        target = round(max_boundary * fraction)
        candidates = sorted(available, key=lambda value: abs(value - target))
        chosen = next(
            (
                value
                for value in candidates
                if value not in selected and all(abs(value - other) >= 2 for other in selected)
            ),
            None,
        )
        if chosen is not None:
            selected.append(chosen)
    if len(selected) < wanted:
        for value in available:
            if value not in selected and all(abs(value - other) >= 2 for other in selected):
                selected.append(value)
            if len(selected) == wanted:
                break
    return sorted(selected)


def transition_duration_us(slug: str, outgoing: dict[str, Any], incoming: dict[str, Any]) -> int:
    preferred = PREFERRED_DURATION_US[slug]
    usable = min(segment_duration_us(outgoing), segment_duration_us(incoming))
    duration = min(preferred, max(100000, int(usable * 0.35)))
    frame_us = 33333
    rounded = max(frame_us * 3, round(duration / frame_us) * frame_us)
    return min(rounded, max(frame_us * 3, usable // 3))


def transition_ref_ids(data: dict[str, Any]) -> set[str]:
    materials = data.get("materials")
    values = materials.get("transitions", []) if isinstance(materials, dict) else []
    return {
        str(item.get("id"))
        for item in values
        if isinstance(item, dict) and item.get("id")
    }


def existing_transition_count(data: dict[str, Any]) -> int:
    ids = transition_ref_ids(data)
    count = 0
    for track in data.get("tracks", []):
        if not isinstance(track, dict):
            continue
        for segment in track.get("segments", []):
            if isinstance(segment, dict):
                count += sum(1 for ref in segment.get("extra_material_refs", []) if ref in ids)
    return count


def make_plan(data: dict[str, Any]) -> dict[str, Any]:
    require_supported_draft(data)
    tracks = video_tracks(data)
    validate_aligned_video_tracks(tracks)
    segments = tracks[0]["segments"]
    boundaries = choose_boundaries(segments)
    assignments = []
    for sequence_index, boundary in enumerate(boundaries):
        slug = STYLE_SEQUENCE[sequence_index % len(STYLE_SEQUENCE)]
        outgoing = segments[boundary]
        incoming = segments[boundary + 1]
        start_us = int(incoming.get("target_timerange", {}).get("start", 0))
        assignments.append(
            {
                "boundary_index": boundary,
                "raccord_number": boundary + 1,
                "at_seconds": round(start_us / 1_000_000, 3),
                "slug": slug,
                "name": TRANSITIONS[slug]["name"],
                "duration_us": transition_duration_us(slug, outgoing, incoming),
            }
        )
    cuts = len(segments) - 1
    return {
        "segment_count_per_video_track": len(segments),
        "cut_count": cuts,
        "transition_count": len(assignments),
        "hard_cut_count": cuts - len(assignments),
        "video_track_count": len(tracks),
        "existing_transition_count": existing_transition_count(data),
        "assignments": assignments,
        "required_downloads": [
            {"slug": slug, "name": TRANSITIONS[slug]["name"], "free": True}
            for slug in sorted({item["slug"] for item in assignments})
        ],
    }


def insert_transition_ref(segment: dict[str, Any], transition_id: str, placeholder_ids: set[str]) -> None:
    refs = list(segment.get("extra_material_refs") or [])
    if transition_id in refs:
        return
    placeholder_index = next((index for index, ref in enumerate(refs) if ref in placeholder_ids), None)
    insert_at = placeholder_index + 1 if placeholder_index is not None else min(2, len(refs))
    refs.insert(insert_at, transition_id)
    segment["extra_material_refs"] = refs


def remove_existing_transitions(data: dict[str, Any]) -> None:
    ids = transition_ref_ids(data)
    if not ids:
        return
    for track in data.get("tracks", []):
        if not isinstance(track, dict):
            continue
        for segment in track.get("segments", []):
            if isinstance(segment, dict):
                refs = segment.get("extra_material_refs")
                if isinstance(refs, list):
                    segment["extra_material_refs"] = [ref for ref in refs if ref not in ids]
    materials = data.get("materials")
    if isinstance(materials, dict):
        materials["transitions"] = []


def apply_plan(data: dict[str, Any], plan: dict[str, Any], replace_existing: bool) -> dict[str, Any]:
    planned = copy.deepcopy(data)
    if plan["existing_transition_count"] and not replace_existing:
        raise CapCutError(
            "Le projet contient déjà des transitions. Utilise --replace-existing pour les remplacer."
        )
    if replace_existing:
        remove_existing_transitions(planned)

    materials = planned.setdefault("materials", {})
    materials.setdefault("transitions", [])
    placeholder_ids = {
        str(item.get("id"))
        for item in materials.get("placeholder_infos", [])
        if isinstance(item, dict) and item.get("id")
    }
    tracks = video_tracks(planned)
    for track in tracks:
        segments = track["segments"]
        for assignment in plan["assignments"]:
            boundary = assignment["boundary_index"]
            slug = assignment["slug"]
            transition = TRANSITIONS[slug]
            transition_id = str(uuid.uuid4()).upper()
            materials["transitions"].append(
                {
                    "id": transition_id,
                    "type": "transition",
                    "name": transition["name"],
                    "effect_id": transition["effect_id"],
                    "resource_id": transition["resource_id"],
                    "duration": assignment["duration_us"],
                    "is_overlap": transition["is_overlap"],
                    "category_id": "",
                    "category_name": "",
                    "platform": "cc",
                    "md5": transition["md5"],
                }
            )
            insert_transition_ref(segments[boundary], transition_id, placeholder_ids)
    return planned


def ensure_mirrors_unchanged(candidates: list[Any], expected: dict[str, str]) -> None:
    current = {str(item.path.resolve()): sha256_file(item.path) for item in candidates}
    if current != expected:
        raise CapCutError("Le projet a changé après le contrôle; relance le plan avant l'écriture.")


def apply(project_dir: Path, replace_existing: bool) -> dict[str, Any]:
    processes = running_capcut_processes()
    if processes:
        raise CapCutError(
            "CapCut est encore ouvert (" + ", ".join(processes) + "). Ferme-le manuellement puis relance le script."
        )
    candidates = discover_timeline_candidates(project_dir)
    canonical = choose_canonical(candidates)
    require_supported_draft(canonical.data)
    if len({item.sha256 for item in candidates}) != 1:
        raise CapCutError("Les copies de timeline ne sont pas synchronisées; écriture refusée.")
    plan = make_plan(canonical.data)
    expected_hashes = {str(item.path.resolve()): item.sha256 for item in candidates}
    planned_data = apply_plan(canonical.data, plan, replace_existing)
    planned_content = compact_json(planned_data)
    backup = create_backup(project_dir)
    originals = {item.path: item.path.read_bytes() for item in candidates}
    try:
        ensure_mirrors_unchanged(discover_timeline_candidates(project_dir), expected_hashes)
        for item in candidates:
            if sha256_file(item.path) != expected_hashes[str(item.path.resolve())]:
                raise CapCutError(f"Le fichier a changé juste avant l'écriture: {item.path}")
            write_atomic(item.path, planned_content)
        written = discover_timeline_candidates(project_dir)
        if len({item.sha256 for item in written}) != 1:
            raise CapCutError("Les miroirs de timeline ne sont plus synchronisés après écriture.")
        for item in written:
            errors = validate_project(item.data)
            if errors:
                raise CapCutError(f"Validation échouée après écriture: {item.path}: {'; '.join(errors[:3])}")
    except Exception:
        for path, content in originals.items():
            write_atomic(path, content)
        raise
    return {
        "project": str(project_dir),
        "backup": str(backup),
        "plan": plan,
        "timeline_files_updated": [str(item.path) for item in candidates],
        "transition_materials_written": len(planned_data.get("materials", {}).get("transitions", [])),
    }


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Planifier ou appliquer des transitions CapCut localement.")
    sub = parser.add_subparsers(dest="command", required=True)
    for command in ("inspect", "plan"):
        item = sub.add_parser(command, help="Afficher le nombre de coupes et le plan sans modifier le projet.")
        item.add_argument("project", nargs="?", default=str(DEFAULT_PROJECT))
        item.add_argument("--json", action="store_true")
    apply_parser = sub.add_parser("apply", help="Appliquer le plan après fermeture complète de CapCut.")
    apply_parser.add_argument("project", nargs="?", default=str(DEFAULT_PROJECT))
    apply_parser.add_argument("--replace-existing", action="store_true")
    apply_parser.add_argument("--json", action="store_true")
    return parser


def print_plan(plan: dict[str, Any], as_json: bool) -> None:
    if as_json:
        print(json.dumps(plan, ensure_ascii=False, indent=2))
        return
    print(f"Segments par piste vidéo : {plan['segment_count_per_video_track']}")
    print(f"Raccords/coupes uniques : {plan['cut_count']}")
    print(f"Transitions prévues : {plan['transition_count']}")
    print(f"Cuts nets conservés : {plan['hard_cut_count']}")
    print("Téléchargements gratuits nécessaires :")
    for item in plan["required_downloads"]:
        print(f"  - {item['name']} ({item['slug']})")
    print("Plan :")
    for item in plan["assignments"]:
        print(
            f"  raccord {item['raccord_number']:02d} à {item['at_seconds']:>6.3f}s : "
            f"{item['name']} {item['duration_us'] / 1_000_000:.3f}s"
        )


def main() -> int:
    try:
        args = build_parser().parse_args()
        project_dir = discover_project_directory(args.project)
        candidates = discover_timeline_candidates(project_dir)
        canonical = choose_canonical(candidates)
        if args.command in {"inspect", "plan"}:
            plan = make_plan(canonical.data)
            print_plan(plan, args.json)
            return 0
        result = apply(project_dir, args.replace_existing)
        if args.json:
            print(json.dumps(result, ensure_ascii=False, indent=2))
        else:
            print("Transitions appliquées et vérifiées dans CapCut.")
            print(f"Sauvegarde complète : {result['backup']}")
            print(f"Fichiers synchronisés : {len(result['timeline_files_updated'])}")
            print_plan(result["plan"], False)
        return 0
    except CapCutError as exc:
        print(f"ERREUR: {exc}", file=sys.stderr)
        return 2
    except KeyboardInterrupt:
        print("Interrompu.", file=sys.stderr)
        return 130


if __name__ == "__main__":
    raise SystemExit(main())
