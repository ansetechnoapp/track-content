#!/usr/bin/env python3
"""Apply or remove transitions in a local CapCut timeline.

The full apply pass is deliberately separate from the restrained transition
script. It is for the user's explicit "every cut" pass: aligned cuts are
populated on both video tracks, while Pro/business packages are excluded.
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
DEFAULT_PROJECT = (
    Path(os.environ.get("LOCALAPPDATA", r"C:\Users\kevin\AppData\Local"))
    / "CapCut"
    / "User Data"
    / "Projects"
    / "com.lveditor.draft"
    / "0820-copie"
)
CACHE_ROOT = (
    Path(os.environ.get("LOCALAPPDATA", r"C:\Users\kevin\AppData\Local"))
    / "CapCut"
    / "User Data"
    / "Cache"
    / "effect"
)


# These IDs were found in CapCut's local transition cache and catalogued as
# non-VIP/non-business.  Each package is already downloaded on this machine.
# Vortex and other Pro/business packages are intentionally not included.
FREE_TRANSITIONS: dict[str, dict[str, Any]] = {
    "bandes-dynamiques": {
        "name": "Bandes dynamiques",
        "resource_id": "7676301975536848149",
        "md5": "3bb39f9317951140fe10628c4f9954b3",
        "default_duration_s": 2.0,
        "category": "Glissement",
    },
    "balayage-avec-bogue": {
        "name": "Balayage avec bogue",
        "resource_id": "7676964911993474311",
        "md5": "b86edbc347f0f5d222e5f9bb8a423517",
        "default_duration_s": 2.0,
        "category": "Glitch",
    },
    "balayage-avec-zoom": {
        "name": "Balayage avec zoom",
        "resource_id": "7488157742956350737",
        "md5": "b9c75e5e406051bcfda6a1048fbb2677",
        "default_duration_s": 1.0,
        "category": "Glissement",
    },
    "balayage-eclat": {
        "name": "Balayage avec éblouissement",
        "resource_id": "7662425940701498631",
        "md5": "4e3e314f03c4751d827e1d3961351f8a",
        "default_duration_s": 2.0,
        "category": "Lumière",
    },
    "balayage-arc": {
        "name": "Balayage en arc",
        "resource_id": "7667471969280871698",
        "md5": "0178d762135a990b1e60eeb1e27c8c89",
        "default_duration_s": 2.0,
        "category": "Glissement",
    },
    "centre-agrandi": {
        "name": "Centre agrandi",
        "resource_id": "7480764752713534726",
        "md5": "18a3de7b9f814c72a773e274d732508d",
        "default_duration_s": 1.0,
        "category": "Zoom",
    },
    "decalage-echo": {
        "name": "Décalage d'écho",
        "resource_id": "7622004647137512757",
        "md5": "a2cf79821710edf16e0066844a2a79d7",
        "default_duration_s": 2.0,
        "category": "Glitch",
    },
    "decoupage-balayage": {
        "name": "Découpage et balayage",
        "resource_id": "7615264455546473741",
        "md5": "383ddf4650e85a3656bef3ec6a98e786",
        "default_duration_s": 1.0,
        "category": "Glissement",
    },
    "distorsion-cauchemardesque": {
        "name": "Distorsion cauchemardesque",
        "resource_id": "7562059590049795329",
        "md5": "fe3fe260fa919ae48fe6bb317889630c",
        "default_duration_s": 2.0,
        "category": "Distorsion",
    },
    "effacement-ondulant": {
        "name": "Effacement ondulant",
        "resource_id": "7668540116289260807",
        "md5": "87fda5a1a1c0194bf8ebd0850c3f1f0b",
        "default_duration_s": 2.0,
        "category": "Glissement",
    },
    "flash-couleurs": {
        "name": "Flash couleurs canicule",
        "resource_id": "7564617241841437953",
        "md5": "f5d5e52e2a38916174b00844568fb5da",
        "default_duration_s": 1.5,
        "category": "Flash",
    },
    "flou-focalisation": {
        "name": "Flou et focalisation",
        "resource_id": "7496722952331775248",
        "md5": "28aed8ac68e17adc502073e58a9bd0ba",
        "default_duration_s": 1.0,
        "category": "Flou",
    },
    "flux-liquide": {
        "name": "Flux liquide",
        "resource_id": "7676823541848739079",
        "md5": "3591b4ddb37afed0dae48882d1e7dca0",
        "default_duration_s": 2.0,
        "category": "Distorsion",
    },
    "fondu-panneau": {
        "name": "Fondu de panneau",
        "resource_id": "7675584432933424404",
        "md5": "1279bb929daa19f3eae0444cbc528561",
        "default_duration_s": 2.0,
        "category": "Glissement",
    },
    "fonte-rotative": {
        "name": "Fonte rotative",
        "resource_id": "7676551405414485268",
        "md5": "ff6f33cf252b5eec57a774f9bfc95c9e",
        "default_duration_s": 2.0,
        "category": "Rotation",
    },
    "fuite-solaire": {
        "name": "Fuite solaire",
        "resource_id": "7667517446437244180",
        "md5": "6a72786de59e615db4f231a1a1c24f67",
        "default_duration_s": 2.0,
        "category": "Lumière",
    },
    "morphing-rvb": {
        "name": "Morphing RVB",
        "resource_id": "7662678782544760072",
        "md5": "ef00d3e88f1b6d3679456b677e58e869",
        "default_duration_s": 2.0,
        "category": "Glitch",
    },
    "parcours-domino": {
        "name": "Parcours domino",
        "resource_id": "7663106185632943361",
        "md5": "206723e4fc1757f9080769d62c3d2211",
        "default_duration_s": 2.0,
        "category": "3D",
    },
    "pieces-grille": {
        "name": "Pièces de grille",
        "resource_id": "7666014097758063873",
        "md5": "5ed6b066bdc87179c5dd11cf04bcdff1",
        "default_duration_s": 2.0,
        "category": "3D",
    },
    "pixellise": {
        "name": "Pixellisé",
        "resource_id": "7670452154460638484",
        "md5": "b4a61e3cb2152f7d435e687fff674899",
        "default_duration_s": 2.0,
        "category": "Pixel",
    },
    "publier-3d": {
        "name": "Publier sur les réseaux sociaux en 3D",
        "resource_id": "7663485498085674257",
        "md5": "04e15ce55eabfff20ba6e1038e7a1612",
        "default_duration_s": 2.0,
        "category": "3D",
    },
    "rayures-decalees": {
        "name": "Rayures décalées",
        "resource_id": "7662676640153046290",
        "md5": "07ba0ed9c54b3680950ddc29f0288745",
        "default_duration_s": 2.0,
        "category": "Lumière",
    },
    "retournement-collage": {
        "name": "Retournement dans un collage",
        "resource_id": "7666281175543352596",
        "md5": "98aed4a5abe5562a1f0293c53604bc26",
        "default_duration_s": 2.0,
        "category": "3D",
    },
    "retour-bas": {
        "name": "Retourner vers le bas 2x",
        "resource_id": "7675564029770779925",
        "md5": "e23f746b6fa713172476cae6394d6b92",
        "default_duration_s": 2.0,
        "category": "Glissement",
    },
    "rotation-doigt": {
        "name": "Rotation du doigt",
        "resource_id": "7653022133177814279",
        "md5": "3a7d32acce890bf8c19539ba03c46336",
        "default_duration_s": 2.0,
        "category": "Rotation",
    },
    "scintillement-flou": {
        "name": "Scintillement flou",
        "resource_id": "7663741322297232647",
        "md5": "d3b9279ef05b48d5e0ba924347e488de",
        "default_duration_s": 2.0,
        "category": "Flou",
    },
    "vue-bleu-rose": {
        "name": "Vue bleu-rose",
        "resource_id": "7662676423408110866",
        "md5": "709ede5cea48b4ae1aef0e9a00f09340",
        "default_duration_s": 2.0,
        "category": "Lumière",
    },
}


# The sequence is repeated when a project has more boundaries than the base
# rhythm.  3D packages are reserved for the visually stronger chapter
# changes; quick edits use blur, light, glitch, or directional moves.  All
# entries are locally cached free resources from FREE_TRANSITIONS.
SEQUENCE = (
    "fondu-panneau",
    "balayage-avec-zoom",
    "publier-3d",
    "flou-focalisation",
    "scintillement-flou",
    "retournement-collage",
    "flash-couleurs",
    "decoupage-balayage",
    "distorsion-cauchemardesque",
    "morphing-rvb",
    "bandes-dynamiques",
    "parcours-domino",
    "fuite-solaire",
    "pieces-grille",
    "flou-focalisation",
    "vue-bleu-rose",
    "effacement-ondulant",
    "decoupage-balayage",
    "retournement-collage",
    "flux-liquide",
    "publier-3d",
    "balayage-avec-zoom",
    "fondu-panneau",
    "pixellise",
    "distorsion-cauchemardesque",
    "parcours-domino",
    "flou-focalisation",
    "pieces-grille",
    "flash-couleurs",
    "morphing-rvb",
    "bandes-dynamiques",
    "decoupage-balayage",
    "retournement-collage",
    "fuite-solaire",
    "publier-3d",
    "scintillement-flou",
    "flou-focalisation",
    "parcours-domino",
    "retournement-collage",
)


def sequence_for_boundaries(boundary_count: int) -> tuple[str, ...]:
    """Return one locally known transition slug for every timeline boundary."""
    if boundary_count <= 0:
        return ()
    return tuple(SEQUENCE[index % len(SEQUENCE)] for index in range(boundary_count))


def read_json(path: Path) -> dict[str, Any]:
    try:
        value = json.loads(path.read_text(encoding="utf-8-sig"))
    except (OSError, json.JSONDecodeError) as exc:
        raise CapCutError(f"Impossible de lire {path}: {exc}") from exc
    if not isinstance(value, dict):
        raise CapCutError(f"Le fichier {path} ne contient pas un objet JSON.")
    return value


def require_supported_draft(data: dict[str, Any]) -> None:
    platform = data.get("platform") if isinstance(data.get("platform"), dict) else {}
    version = str(platform.get("app_version") or "")
    if platform.get("app_source") != "cc" or str(platform.get("os") or "").lower() != "windows":
        raise CapCutError("Le brouillon n'est pas un projet CapCut Desktop Windows international.")
    if data.get("version") != SUPPORTED_SCHEMA:
        raise CapCutError(f"Schéma CapCut non couvert: {data.get('version')!r}.")
    parts = version.split(".")
    if len(parts) < 2 or (parts[0], parts[1]) != ("9", "2"):
        raise CapCutError(f"Version CapCut non couverte: {version!r}; attendu 9.2.x.")


def video_tracks(data: dict[str, Any]) -> list[dict[str, Any]]:
    tracks = data.get("tracks")
    if not isinstance(tracks, list):
        raise CapCutError("La timeline ne contient pas de liste de pistes valide.")
    result = [
        track for track in tracks
        if isinstance(track, dict)
        and track.get("type") == "video"
        and isinstance(track.get("segments"), list)
    ]
    if len(result) != 2:
        raise CapCutError(f"Deux pistes vidéo alignées sont attendues; trouvées: {len(result)}.")
    if any(len(track["segments"]) < 2 for track in result):
        raise CapCutError("Une piste vidéo ne contient pas assez de segments.")
    return result


def segment_range(segment: dict[str, Any]) -> tuple[int, int]:
    timerange = segment.get("target_timerange")
    if not isinstance(timerange, dict):
        raise CapCutError("Segment vidéo sans target_timerange.")
    try:
        return int(timerange.get("start", 0)), int(timerange.get("duration", 0))
    except (TypeError, ValueError) as exc:
        raise CapCutError("target_timerange invalide.") from exc


def validate_aligned_tracks(tracks: list[dict[str, Any]]) -> None:
    first = tracks[0]["segments"]
    second = tracks[1]["segments"]
    if len(first) != len(second):
        raise CapCutError(f"Pistes non alignées: {len(first)} contre {len(second)} segments.")
    for index, (left, right) in enumerate(zip(first, second), start=1):
        if segment_range(left) != segment_range(right):
            raise CapCutError(f"Pistes divergentes au segment {index}.")
    for index in range(len(first) - 1):
        start, duration = segment_range(first[index])
        next_start, _ = segment_range(first[index + 1])
        if start + duration != next_start:
            raise CapCutError(f"Raccord non contigu au segment {index + 1}.")


def transition_ids(data: dict[str, Any]) -> set[str]:
    materials = data.get("materials")
    values = materials.get("transitions", []) if isinstance(materials, dict) else []
    return {
        str(item.get("id")) for item in values
        if isinstance(item, dict) and item.get("id")
    }


def find_cached_package(info: dict[str, Any]) -> Path:
    resource_id = info["resource_id"]
    md5 = info["md5"]
    exact = CACHE_ROOT / resource_id / md5 / "extra.json"
    candidates = [exact] if exact.is_file() else list((CACHE_ROOT / resource_id).glob("*/extra.json"))
    for extra_path in candidates:
        try:
            extra = read_json(extra_path)
        except CapCutError:
            continue
        if isinstance(extra.get("transition"), dict):
            return extra_path.parent
    raise CapCutError(
        f"Transition locale introuvable: {info['name']} ({resource_id}). "
        "Le téléchargement local est requis avant l'application."
    )


def cached_transition_info(slug: str) -> dict[str, Any]:
    info = copy.deepcopy(FREE_TRANSITIONS[slug])
    package_dir = find_cached_package(info)
    extra = read_json(package_dir / "extra.json").get("transition") or {}
    info["path"] = package_dir.as_posix()
    info["default_duration_s"] = float(extra.get("defaultDura") or info["default_duration_s"])
    info["is_overlap"] = bool(extra.get("isOverlap", True))
    return info


def transition_duration_us(info: dict[str, Any], outgoing: dict[str, Any], incoming: dict[str, Any]) -> int:
    _, outgoing_duration = segment_range(outgoing)
    _, incoming_duration = segment_range(incoming)
    usable = min(outgoing_duration, incoming_duration)
    # Keep the visual transition short enough for rapid vertical-video cuts.
    preferred = min(500000, max(100000, round(info["default_duration_s"] * 250000)))
    frame_us = 33333
    if usable <= frame_us * 3:
        return frame_us * 3
    duration = min(preferred, max(frame_us * 3, usable // 3))
    return max(frame_us * 3, round(duration / frame_us) * frame_us)


def make_plan(
    data: dict[str, Any],
    transition_slug: str | None = None,
    transition_sequence: tuple[str, ...] | None = None,
) -> dict[str, Any]:
    require_supported_draft(data)
    tracks = video_tracks(data)
    validate_aligned_tracks(tracks)
    segments = tracks[0]["segments"]
    if transition_slug and transition_sequence:
        raise CapCutError("Choisissez une transition unique ou une séquence de template, pas les deux.")
    if transition_sequence is not None:
        if not transition_sequence:
            raise CapCutError("Le template de transitions est vide.")
        invalid = [slug for slug in transition_sequence if slug not in FREE_TRANSITIONS]
        if invalid:
            raise CapCutError(f"Transitions inconnues dans le template: {', '.join(invalid)}.")
    if transition_slug is not None and transition_slug not in FREE_TRANSITIONS:
        raise CapCutError(f"Transition inconnue: {transition_slug!r}.")
    if transition_sequence:
        selected_sequence = tuple(transition_sequence[index % len(transition_sequence)] for index in range(max(0, len(segments) - 1)))
    elif transition_slug:
        selected_sequence = (transition_slug,) * max(0, len(segments) - 1)
    else:
        selected_sequence = sequence_for_boundaries(len(segments) - 1)
    assignments = []
    for boundary, slug in enumerate(selected_sequence):
        info = cached_transition_info(slug)
        start, _ = segment_range(segments[boundary + 1])
        assignments.append(
            {
                "boundary_index": boundary,
                "raccord_number": boundary + 1,
                "at_seconds": round(start / 1_000_000, 3),
                "slug": slug,
                "name": info["name"],
                "category": info["category"],
                "duration_us": transition_duration_us(info, segments[boundary], segments[boundary + 1]),
            }
        )
    return {
        "segment_count_per_video_track": len(segments),
        "video_track_count": len(tracks),
        "cut_count": len(segments) - 1,
        "transition_count": len(assignments),
        "transition_reference_count_expected": len(assignments) * len(tracks),
        "hard_cut_count": 0,
        "existing_transition_count": existing_transition_count(data),
        "selected_transition_slug": transition_slug,
        "selected_transition_sequence": list(transition_sequence) if transition_sequence else None,
        "assignments": assignments,
    }


def existing_transition_count(data: dict[str, Any]) -> int:
    ids = transition_ids(data)
    return sum(
        1
        for track in data.get("tracks", [])
        if isinstance(track, dict)
        for segment in track.get("segments", [])
        if isinstance(segment, dict)
        for ref in (segment.get("extra_material_refs") or [])
        if str(ref) in ids
    )


def remove_existing_transitions(data: dict[str, Any]) -> None:
    ids = transition_ids(data)
    for track in data.get("tracks", []):
        if not isinstance(track, dict):
            continue
        for segment in track.get("segments", []):
            if isinstance(segment, dict) and isinstance(segment.get("extra_material_refs"), list):
                segment["extra_material_refs"] = [
                    ref for ref in segment["extra_material_refs"] if str(ref) not in ids
                ]
    materials = data.get("materials")
    if isinstance(materials, dict):
        materials["transitions"] = []


def remove_all_transitions(data: dict[str, Any]) -> tuple[int, int]:
    """Remove every transition reference and material from a draft copy."""
    ids = transition_ids(data)
    removed_references = 0
    for track in data.get("tracks", []):
        if not isinstance(track, dict):
            continue
        for segment in track.get("segments", []):
            if not isinstance(segment, dict) or not isinstance(segment.get("extra_material_refs"), list):
                continue
            kept_refs = []
            for ref in segment["extra_material_refs"]:
                if str(ref) in ids:
                    removed_references += 1
                else:
                    kept_refs.append(ref)
            segment["extra_material_refs"] = kept_refs
    materials = data.get("materials")
    transition_materials = materials.get("transitions", []) if isinstance(materials, dict) else []
    removed_materials = len(transition_materials) if isinstance(transition_materials, list) else 0
    if isinstance(materials, dict):
        materials["transitions"] = []
    return removed_references, removed_materials


def make_remove_all_plan(data: dict[str, Any]) -> dict[str, Any]:
    require_supported_draft(data)
    materials = data.get("materials") if isinstance(data.get("materials"), dict) else {}
    transition_materials = materials.get("transitions", [])
    return {
        "existing_transition_reference_count": existing_transition_count(data),
        "existing_transition_material_count": len(transition_materials) if isinstance(transition_materials, list) else 0,
        "transition_reference_count_after": 0,
        "transition_material_count_after": 0,
    }


def operate_remove_all(project_dir: Path) -> dict[str, Any]:
    processes = running_capcut_processes()
    if processes:
        raise CapCutError(
            "CapCut est encore ouvert (" + ", ".join(processes) + "). Ferme-le manuellement."
        )
    candidates = discover_timeline_candidates(project_dir)
    canonical = choose_canonical(candidates)
    plan = make_remove_all_plan(canonical.data)
    if len({item.sha256 for item in candidates}) != 1:
        raise CapCutError("Les miroirs de timeline ne sont pas synchronisés.")

    expected_hashes = {str(item.path.resolve()): item.sha256 for item in candidates}
    planned = copy.deepcopy(canonical.data)
    removed_references, removed_materials = remove_all_transitions(planned)
    if existing_transition_count(planned) != 0:
        raise CapCutError("La prévalidation n'a pas retiré toutes les références de transitions.")
    content = compact_json(planned)
    backup = create_backup(project_dir)
    originals = {item.path: item.path.read_bytes() for item in candidates}
    try:
        ensure_unchanged(discover_timeline_candidates(project_dir), expected_hashes)
        for item in candidates:
            write_atomic(item.path, content)
        written = discover_timeline_candidates(project_dir)
        if len({item.sha256 for item in written}) != 1:
            raise CapCutError("Les miroirs ne sont plus synchronisés après écriture.")
        for item in written:
            errors = validate_project(item.data)
            if errors:
                raise CapCutError(f"Validation échouée: {item.path}: {'; '.join(errors[:3])}")
        final_data = choose_canonical(written).data
        final_materials = final_data.get("materials") if isinstance(final_data.get("materials"), dict) else {}
        if existing_transition_count(final_data) != 0 or final_materials.get("transitions"):
            raise CapCutError("Vérification finale échouée: des transitions sont encore présentes.")
    except Exception:
        for path, original in originals.items():
            write_atomic(path, original)
        raise
    return {
        "plan": plan,
        "backup": str(backup),
        "removed_transition_reference_count": removed_references,
        "removed_transition_material_count": removed_materials,
        "timeline_files": [str(item.path) for item in candidates],
    }


def apply_plan(data: dict[str, Any], plan: dict[str, Any]) -> dict[str, Any]:
    planned = copy.deepcopy(data)
    remove_existing_transitions(planned)
    materials = planned.setdefault("materials", {})
    transitions = materials.setdefault("transitions", [])
    tracks = video_tracks(planned)
    refs_written = 0
    for track in tracks:
        segments = track["segments"]
        for assignment in plan["assignments"]:
            info = cached_transition_info(assignment["slug"])
            transition_id = str(uuid.uuid4()).upper()
            transitions.append(
                {
                    "id": transition_id,
                    "type": "transition",
                    "name": info["name"],
                    "effect_id": info["resource_id"],
                    "resource_id": info["resource_id"],
                    "third_resource_id": info["resource_id"],
                    "source_platform": 1,
                    "path": info["path"],
                    "duration": assignment["duration_us"],
                    "is_overlap": info["is_overlap"],
                    "platform": "all",
                    "category_id": "2037710487" if info["category"] == "3D" else "",
                    "category_name": info["category"],
                    "request_id": "",
                    "is_ai_transition": False,
                    "video_path": "",
                    "task_id": "",
                    "md5": info["md5"],
                }
            )
            segment = segments[assignment["boundary_index"]]
            refs = list(segment.get("extra_material_refs") or [])
            refs.insert(min(2, len(refs)), transition_id)
            segment["extra_material_refs"] = refs
            refs_written += 1
    if len(transitions) != plan["transition_reference_count_expected"]:
        raise CapCutError("Le nombre de matériaux générés ne correspond pas au plan.")
    if refs_written != plan["transition_reference_count_expected"]:
        raise CapCutError("Le nombre de références générées ne correspond pas au plan.")
    return planned


def verify_applied(data: dict[str, Any], plan: dict[str, Any]) -> list[str]:
    errors = []
    ids = transition_ids(data)
    tracks = video_tracks(data)
    ref_count = 0
    for track_index, track in enumerate(tracks):
        segments = track["segments"]
        for boundary in range(len(segments) - 1):
            hits = [ref for ref in (segments[boundary].get("extra_material_refs") or []) if ref in ids]
            if len(hits) != 1:
                errors.append(
                    f"piste vidéo {track_index}, raccord {boundary + 1}: "
                    f"{len(hits)} transition(s) au lieu de 1"
                )
            ref_count += len(hits)
    if len(ids) != plan["transition_reference_count_expected"]:
        errors.append(f"{len(ids)} matériaux au lieu de {plan['transition_reference_count_expected']}")
    if ref_count != plan["transition_reference_count_expected"]:
        errors.append(f"{ref_count} références au lieu de {plan['transition_reference_count_expected']}")
    return errors


def ensure_unchanged(candidates: list[Any], expected: dict[str, str]) -> None:
    current = {str(item.path.resolve()): sha256_file(item.path) for item in candidates}
    if current != expected:
        raise CapCutError("Le projet a changé après le contrôle; relance le plan.")


def operate(
    project_dir: Path,
    apply: bool,
    transition_slug: str | None = None,
    transition_sequence: tuple[str, ...] | None = None,
) -> dict[str, Any]:
    processes = running_capcut_processes()
    if processes:
        raise CapCutError(
            "CapCut est encore ouvert (" + ", ".join(processes) + "). Ferme-le manuellement."
        )
    candidates = discover_timeline_candidates(project_dir)
    canonical = choose_canonical(candidates)
    require_supported_draft(canonical.data)
    if len({item.sha256 for item in candidates}) != 1:
        raise CapCutError("Les miroirs de timeline ne sont pas synchronisés.")
    plan = make_plan(canonical.data, transition_slug, transition_sequence)
    if not apply:
        return {"plan": plan, "timeline_files": [str(item.path) for item in candidates]}
    expected_hashes = {str(item.path.resolve()): item.sha256 for item in candidates}
    planned = apply_plan(canonical.data, plan)
    applied_errors = verify_applied(planned, plan)
    if applied_errors:
        raise CapCutError("Prévalidation échouée: " + "; ".join(applied_errors[:5]))
    content = compact_json(planned)
    backup = create_backup(project_dir)
    originals = {item.path: item.path.read_bytes() for item in candidates}
    try:
        ensure_unchanged(discover_timeline_candidates(project_dir), expected_hashes)
        for item in candidates:
            write_atomic(item.path, content)
        written = discover_timeline_candidates(project_dir)
        if len({item.sha256 for item in written}) != 1:
            raise CapCutError("Les miroirs ne sont plus synchronisés après écriture.")
        for item in written:
            errors = validate_project(item.data)
            if errors:
                raise CapCutError(f"Validation échouée: {item.path}: {'; '.join(errors[:3])}")
        final_errors = verify_applied(choose_canonical(written).data, plan)
        if final_errors:
            raise CapCutError("Vérification finale échouée: " + "; ".join(final_errors[:5]))
    except Exception:
        for path, original in originals.items():
            write_atomic(path, original)
        raise
    return {
        "plan": plan,
        "backup": str(backup),
        "timeline_files": [str(item.path) for item in candidates],
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Transitions gratuites sur tous les raccords CapCut.")
    parser.add_argument("command", choices=("plan", "apply", "remove-all"))
    parser.add_argument("project", nargs="?", default=str(DEFAULT_PROJECT))
    parser.add_argument("--transition", choices=tuple(FREE_TRANSITIONS), help="Appliquer une seule transition à tous les raccords.")
    parser.add_argument("--transition-sequence", help="Séquence JSON de transitions à répéter sur tous les raccords.")
    parser.add_argument("--json", action="store_true", help="Émet le résultat structuré pour l’interface locale.")
    args = parser.parse_args()
    try:
        project_dir = discover_project_directory(Path(args.project))
        transition_sequence = None
        if args.transition_sequence:
            try:
                parsed_sequence = json.loads(args.transition_sequence)
            except json.JSONDecodeError as exc:
                raise CapCutError("La séquence de template n'est pas un JSON valide.") from exc
            if not isinstance(parsed_sequence, list) or not all(isinstance(slug, str) for slug in parsed_sequence):
                raise CapCutError("La séquence de template doit être une liste JSON de slugs.")
            transition_sequence = tuple(parsed_sequence)
        result = operate_remove_all(project_dir) if args.command == "remove-all" else operate(project_dir, args.command == "apply", args.transition, transition_sequence)
    except CapCutError as exc:
        if args.json:
            print(json.dumps({"ok": False, "error": str(exc)}, ensure_ascii=False))
        else:
            print(f"ERREUR: {exc}", file=sys.stderr)
        return 2
    if args.json:
        print(json.dumps({"ok": True, "command": args.command, **result}, ensure_ascii=False))
        return 0
    plan = result["plan"]
    if args.command == "remove-all":
        print("TOUTES LES TRANSITIONS RETIRÉES ET VÉRIFIÉES")
        print(f"Références retirées : {result['removed_transition_reference_count']}")
        print(f"Matériaux retirés : {result['removed_transition_material_count']}")
        print(f"Sauvegarde complète : {result['backup']}")
        return 0
    if args.command == "plan":
        print("PLAN COMPLET (lecture seule)")
    else:
        print("TRANSITIONS APPLIQUÉES ET VÉRIFIÉES")
        print(f"Sauvegarde complète : {result['backup']}")
    print(f"Pistes vidéo : {plan['video_track_count']}")
    print(f"Segments par piste : {plan['segment_count_per_video_track']}")
    print(f"Raccords uniques : {plan['cut_count']}")
    print(f"Transitions par raccord : {plan['transition_count']}")
    print(f"Références attendues/écrites : {plan['transition_reference_count_expected']}")
    print(f"Coupes nettes : {plan['hard_cut_count']}")
    for item in plan["assignments"]:
        print(
            f"  raccord {item['raccord_number']:02d} à {item['at_seconds']:8.3f}s : "
            f"{item['name']} [{item['category']}] {item['duration_us'] / 1_000_000:.3f}s"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
