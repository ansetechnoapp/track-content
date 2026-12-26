"""Track Content Desktop — Worker Externe Google Colab GPU / Upscaler (Lot L3).

Politique stricte :
- Hors binaire Desktop (0 IA locale, 0 tunnel ComfyUI, 0 script anti-idle).
- Modele exclusivement Apache-2.0 / MIT (Wan 2.2 TI2V-5B ou upscale video batch).
- Depose une paire atomique dans Google Drive :
    TrackContent/<project_folder>/medias/02_generations/ai_videos/<slug>_<sha8>.mp4
    TrackContent/<project_folder>/docs/production/ai-video-jobs/colab-<job_id>.provenance.json
- Cote Desktop, `editing-studio ai-video ingest-receipts <project-id>` verifie SHA-256
  et applique la garde anti-blanchiment sur `inputSha256`.
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import tempfile
from pathlib import Path
from typing import Optional


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def atomic_write_bytes(dest: Path, data: bytes) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(prefix=f".{dest.name}.", suffix=".tmp", dir=str(dest.parent))
    try:
        with os.fdopen(fd, "wb") as fh:
            fh.write(data)
            fh.flush()
            os.fsync(fh.fileno())
        os.replace(tmp_name, dest)
    except Exception:
        if os.path.exists(tmp_name):
            os.remove(tmp_name)
        raise


def publish_colab_artifact_to_drive(
    drive_project_dir: Path,
    local_mp4_path: Path,
    job_id: str,
    beat_slug: str,
    model_id: str = "wan-2.2-ti2v-5b",
    license_spdx: str = "Apache-2.0",
    generation_method: str = "first_frame_i2v",
    input_sha256: Optional[str] = None,
    passage_id: Optional[str] = None,
    ai_role: str = "b_roll_insert",
    notes: str = "",
) -> tuple[Path, Path]:
    """Publie le MP4 et son recu .provenance.json de facon atomique dans le dossier Drive."""
    if license_spdx not in ("Apache-2.0", "MIT"):
        raise ValueError(f"Licence non autorisee pour worker Colab L3 : {license_spdx}")
    if not local_mp4_path.is_file():
        raise FileNotFoundError(f"MP4 local introuvable : {local_mp4_path}")

    out_sha = sha256_file(local_mp4_path)
    safe_slug = "".join(ch if ch.isalnum() or ch in "-_" else "-" for ch in beat_slug.lower()).strip("-") or "clip"
    file_name = f"{safe_slug}_{out_sha[:8]}.mp4"
    rel_media = f"02_generations/ai_videos/{file_name}"

    media_dest = drive_project_dir / "medias" / "02_generations" / "ai_videos" / file_name
    media_dest.parent.mkdir(parents=True, exist_ok=True)
    tmp_media = media_dest.with_suffix(".mp4.tmp")
    shutil.copy2(local_mp4_path, tmp_media)
    os.replace(tmp_media, media_dest)

    receipt = {
        "schemaVersion": 1,
        "providerId": "colab_gpu_notebook",
        "modelId": model_id,
        "licenseSpdx": license_spdx,
        "commercialStatus": "verified_commercial",
        "generationMethod": generation_method,
        "outputRelativeMediaPath": rel_media,
        "outputSha256": out_sha,
        "inputSha256": input_sha256,
        "passageId": passage_id,
        "aiRole": ai_role,
        "hasEmbeddedAiAudio": False,
        "notes": notes,
    }
    receipt_dest = (
        drive_project_dir
        / "docs"
        / "production"
        / "ai-video-jobs"
        / f"colab-{job_id}.provenance.json"
    )
    atomic_write_bytes(receipt_dest, (json.dumps(receipt, indent=2, ensure_ascii=False) + "\n").encode("utf-8"))
    return media_dest, receipt_dest
