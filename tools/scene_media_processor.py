#!/usr/bin/env python3
"""Processeur média permanent Track Content (.venv-web-research + FFmpeg/FFprobe).

Remplace définitivement les scripts Python jetables dans %TEMP% pour :
1. clip-video     : découpe rapide HTTP Range / locale (B-roll muet ou A-roll avec audio conservé)
                    + détection optionnelle de plan continu sans coupure interne (PySceneDetect).
2. clean-aroll    : détection des silences d'un rush A-roll (style Auto-Editor EDL non destructif)
                    avec export optionnel d'un MP4 nettoyé.
3. inspect-sheet  : contrôle qualité visuel (dimensions, durée, SHA-256, ImageHash pHash sur images
                    ET vidéos, détection d'images vides ou à contraste illisible) + génération d'une
                    planche-contact PNG annotée pour revue immédiate par l'agent et l'humain.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any


REPO_ROOT = Path(__file__).resolve().parent.parent
RUNTIME_DIR = REPO_ROOT / "native" / "track-content-desktop" / "runtime"
# Aucune console surgissante sous Windows (valeur neutre ailleurs).
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def is_strict_cc_by(license_text: str) -> bool:
    """Attribution seule : toute clause NC, ND ou SA est refusée."""
    text = (license_text or "").lower()
    if re.search(r"non[\s-]*commercial|no[\s-]*deriv|share[\s-]*alike|\b(?:nc|nd|sa)\b", text):
        return False
    return bool(re.search(r"creative\s*commons\s+attribution|\bcc[\s-]by\b", text))


def resolve_binary(env_key: str, exe_name: str) -> str:
    override = os.environ.get(env_key, "").strip()
    if override and Path(override).is_file():
        return override
    bundled = RUNTIME_DIR / (f"{exe_name}.exe" if os.name == "nt" else exe_name)
    if bundled.is_file():
        return str(bundled)
    found = shutil.which(exe_name)
    if found:
        return found
    raise FileNotFoundError(f"Binaire requis introuvable : {exe_name}")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def probe_media(path: Path) -> dict[str, Any]:
    ffprobe = resolve_binary("TRACK_CONTENT_DESKTOP_FFPROBE_PATH", "ffprobe")
    proc = subprocess.run(
        [
            ffprobe,
            "-v",
            "error",
            "-show_entries",
            "format=duration,size:stream=codec_type,codec_name,width,height,avg_frame_rate",
            "-of",
            "json",
            str(path),
        ],
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
        creationflags=NO_WINDOW,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"ffprobe a échoué sur {path}: {proc.stderr.strip()}")
    data = json.loads(proc.stdout or "{}")
    streams = data.get("streams") or []
    vstream = next((s for s in streams if s.get("codec_type") == "video"), {})
    astream = next((s for s in streams if s.get("codec_type") == "audio"), None)
    fps_raw = str(vstream.get("avg_frame_rate") or "0/1")
    num_str, _, den_str = fps_raw.partition("/")
    fps_num = int(num_str or 0)
    fps_den = max(1, int(den_str or 1))
    duration_sec = float((data.get("format") or {}).get("duration") or 0.0)
    return {
        "width": int(vstream.get("width") or 0),
        "height": int(vstream.get("height") or 0),
        "video_codec": vstream.get("codec_name"),
        "has_audio": astream is not None,
        "audio_codec": astream.get("codec_name") if astream else None,
        "fps_num": fps_num,
        "fps_den": fps_den,
        "fps": round(fps_num / fps_den, 3) if fps_num > 0 else 0.0,
        "duration_sec": round(duration_sec, 3),
        "duration_us": int(round(duration_sec * 1_000_000)),
        "bytes": path.stat().st_size,
    }


def pick_video_encoder(ffmpeg: str) -> str:
    proc = subprocess.run(
        [ffmpeg, "-hide_banner", "-encoders"],
        capture_output=True,
        text=True,
        timeout=15,
        check=False,
        creationflags=NO_WINDOW,
    )
    out = proc.stdout or ""
    for candidate in ("libx264", "libopenh264", "h264_mf", "mpeg4"):
        if re.search(rf"\b{re.escape(candidate)}\b", out):
            return candidate
    return "libx264"


def extract_representative_pil(path: Path, is_video: bool, duration_sec: float = 0.0):
    from PIL import Image

    if not is_video:
        with Image.open(path) as im:
            return im.convert("RGB")

    ffmpeg = resolve_binary("TRACK_CONTENT_DESKTOP_FFMPEG_PATH", "ffmpeg")
    seek_sec = max(0.0, round(duration_sec * 0.45, 3)) if duration_sec > 0.3 else 0.0
    with tempfile.NamedTemporaryFile(suffix=".jpg", delete=False) as tmp:
        tmp_path = Path(tmp.name)
    try:
        cmd = [
            ffmpeg,
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-ss",
            str(seek_sec),
            "-i",
            str(path),
            "-frames:v",
            "1",
            "-q:v",
            "2",
            str(tmp_path),
        ]
        subprocess.run(cmd, check=True, capture_output=True, timeout=30, creationflags=NO_WINDOW)
        with Image.open(tmp_path) as im:
            return im.convert("RGB")
    finally:
        tmp_path.unlink(missing_ok=True)


def analyze_visual_quality(rgb_image) -> dict[str, Any]:
    import imagehash
    from PIL import ImageStat

    phash = str(imagehash.phash(rgb_image))
    gray = rgb_image.convert("L")
    stat = ImageStat.Stat(gray)
    mean_luma = round(float(stat.mean[0]), 2)
    stddev_luma = round(float(stat.stddev[0]), 2)
    warnings: list[str] = []
    if stddev_luma < 6.0:
        warnings.append(f"blank_or_solid_frame (stddev={stddev_luma})")
    elif mean_luma > 242.0 and stddev_luma < 18.0:
        warnings.append(f"washed_out_white_on_white_risk (mean={mean_luma}, stddev={stddev_luma})")
    elif mean_luma < 10.0 and stddev_luma < 14.0:
        warnings.append(f"near_black_frame_risk (mean={mean_luma}, stddev={stddev_luma})")
    return {
        "phash": phash,
        "mean_luma": mean_luma,
        "stddev_luma": stddev_luma,
        "quality_ok": len(warnings) == 0,
        "quality_warnings": warnings,
    }


def trim_to_longest_single_shot(video_path: Path, min_duration_sec: float = 1.8) -> dict[str, Any] | None:
    from scenedetect import ContentDetector, SceneManager, open_video

    video = open_video(str(video_path))
    manager = SceneManager()
    manager.add_detector(ContentDetector(threshold=27.0))
    manager.detect_scenes(video)
    scenes = manager.get_scene_list()
    if len(scenes) <= 1:
        return {"scene_count": max(1, len(scenes)), "trimmed": False}

    candidates = [
        (s[0].get_seconds(), s[1].get_seconds(), s[1].get_seconds() - s[0].get_seconds())
        for s in scenes
    ]
    best = max(candidates, key=lambda c: c[2])
    if best[2] < min_duration_sec:
        return {"scene_count": len(scenes), "trimmed": False}

    # Add 40ms safety margin inside shot boundaries so no adjacent frame flashes.
    sub_start = round(best[0] + 0.04, 3)
    sub_dur = round(max(min_duration_sec, best[2] - 0.08), 3)
    ffmpeg = resolve_binary("TRACK_CONTENT_DESKTOP_FFMPEG_PATH", "ffmpeg")
    vcodec = pick_video_encoder(ffmpeg)
    tmp_out = video_path.with_suffix(".shot.mp4")
    cmd = [
        ffmpeg,
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-ss",
        str(sub_start),
        "-t",
        str(sub_dur),
        "-i",
        str(video_path),
        "-c:v",
        vcodec,
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "copy",
        str(tmp_out),
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=60, check=False, creationflags=NO_WINDOW)
    if proc.returncode == 0 and tmp_out.is_file() and tmp_out.stat().st_size > 0:
        tmp_out.replace(video_path)
        return {
            "scene_count": len(scenes),
            "trimmed": True,
            "kept_shot_start_sec": sub_start,
            "kept_shot_duration_sec": sub_dur,
        }
    tmp_out.unlink(missing_ok=True)
    return {"scene_count": len(scenes), "trimmed": False}


def cmd_clip_video(args: argparse.Namespace) -> None:
    out_path = Path(args.output).resolve()
    out_path.parent.mkdir(parents=True, exist_ok=True)
    ffmpeg = resolve_binary("TRACK_CONTENT_DESKTOP_FFMPEG_PATH", "ffmpeg")
    vcodec = pick_video_encoder(ffmpeg)
    keep_audio = args.role == "a_roll" or bool(args.keep_audio)
    duration = max(0.5, float(args.duration_sec))
    start_sec = max(0.0, float(args.start_sec))
    source = args.source.strip()
    license_detected = None

    if args.use_ytdlp:
        import yt_dlp

        info_opts = {"quiet": True, "no_warnings": True, "skip_download": True, "socket_timeout": 15}
        with yt_dlp.YoutubeDL(info_opts) as ydl:
            info = ydl.extract_info(source, download=False)
        license_detected = str(info.get("license") or "").strip()
        if not is_strict_cc_by(license_detected) and not args.allow_reference_only:
            raise PermissionError(
                f"Licence non libre détectée ({license_detected or 'Standard copyright'}) : "
                "réutilisation production refusée (passer --allow-reference-only uniquement pour repérage)."
            )
        end_sec = round(start_sec + duration, 3)
        tmp_target = out_path.with_suffix(".ytdlp.mp4")
        tmp_target.unlink(missing_ok=True)
        dl_opts = {
            "quiet": True,
            "no_warnings": True,
            "format": "bv*[height<=1080][ext=mp4]+ba[ext=m4a]/b[height<=1080][ext=mp4]/best[height<=1080]",
            "merge_output_format": "mp4",
            "outtmpl": str(tmp_target),
            "download_ranges": yt_dlp.utils.download_range_func(None, [(start_sec, end_sec)]),
            "force_keyframes_at_cuts": True,
        }
        with yt_dlp.YoutubeDL(dl_opts) as ydl:
            ydl.download([source])
        if not tmp_target.is_file():
            raise RuntimeError("yt-dlp n'a pas produit de segment vidéo.")
        if not keep_audio:
            subprocess.run(
                [ffmpeg, "-hide_banner", "-loglevel", "error", "-y", "-i", str(tmp_target), "-c:v", "copy", "-an", str(out_path)],
                check=True,
                timeout=60,
                creationflags=NO_WINDOW,
            )
            tmp_target.unlink(missing_ok=True)
        else:
            tmp_target.replace(out_path)
    else:
        tmp_part = out_path.with_suffix(".part.mp4")
        tmp_part.unlink(missing_ok=True)
        cmd = [
            ffmpeg,
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            *(["-headers", "User-Agent: TrackContentMediaResearch/1.0\r\n"] if source.startswith("https://") else []),
            "-ss",
            str(start_sec),
            "-t",
            str(duration),
            "-i",
            source,
            "-c:v",
            vcodec,
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
        ]
        if keep_audio:
            cmd.extend(["-c:a", "aac", "-b:a", "160k", "-ar", "48000"])
        else:
            cmd.append("-an")
        cmd.append(str(tmp_part))
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=120, check=False, creationflags=NO_WINDOW)
        if proc.returncode != 0 or not tmp_part.is_file() or tmp_part.stat().st_size == 0:
            tmp_part.unlink(missing_ok=True)
            raise RuntimeError(f"Échec découpe FFmpeg : {proc.stderr.strip()}")
        tmp_part.replace(out_path)

    shot_info = None
    if args.single_shot and args.role == "b_roll":
        shot_info = trim_to_longest_single_shot(out_path)

    meta = probe_media(out_path)
    digest = sha256_file(out_path)
    rep_frame = extract_representative_pil(out_path, is_video=True, duration_sec=meta["duration_sec"])
    qa = analyze_visual_quality(rep_frame)

    print(
        json.dumps(
            {
                "schema_version": 1,
                "action": "clip-video",
                "ok": True,
                "role": args.role,
                "output": str(out_path),
                "sha256": digest,
                "keep_audio": keep_audio,
                "detected_license": license_detected,
                "shot_hygiene": shot_info,
                **meta,
                **qa,
            },
            ensure_ascii=False,
            indent=2,
        )
    )


def cmd_clean_aroll(args: argparse.Namespace) -> None:
    src = Path(args.input).resolve()
    if not src.is_file():
        raise FileNotFoundError(f"Rush A-roll introuvable : {src}")
    meta = probe_media(src)
    total_dur = meta["duration_sec"]
    ffmpeg = resolve_binary("TRACK_CONTENT_DESKTOP_FFMPEG_PATH", "ffmpeg")
    proc = subprocess.run(
        [
            ffmpeg,
            "-hide_banner",
            "-i",
            str(src),
            "-af",
            f"silencedetect=noise={args.noise_db}dB:d={args.min_silence_sec}",
            "-f",
            "null",
            "-",
        ],
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
        creationflags=NO_WINDOW,
    )
    log = proc.stderr or ""
    starts = [float(m.group(1)) for m in re.finditer(r"silence_start:\s*([0-9.]+)", log)]
    ends = [float(m.group(1)) for m in re.finditer(r"silence_end:\s*([0-9.]+)", log)]
    silences: list[tuple[float, float]] = []
    for idx, s_start in enumerate(starts):
        s_end = ends[idx] if idx < len(ends) else total_dur
        if s_end > s_start:
            silences.append((s_start, s_end))

    margin = max(0.0, float(args.margin_sec))
    keep_segments: list[dict[str, Any]] = []
    cursor = 0.0
    for s_start, s_end in silences:
        seg_end = min(total_dur, s_start + margin)
        if seg_end - cursor >= 0.25:
            keep_segments.append({"start_sec": round(cursor, 3), "end_sec": round(seg_end, 3)})
        cursor = max(cursor, max(0.0, s_end - margin))
    if total_dur - cursor >= 0.25:
        keep_segments.append({"start_sec": round(cursor, 3), "end_sec": round(total_dur, 3)})

    # Merge overlapping or ultra-close segments (< 0.08s gap)
    merged: list[dict[str, Any]] = []
    for seg in keep_segments:
        if merged and seg["start_sec"] - merged[-1]["end_sec"] < 0.08:
            merged[-1]["end_sec"] = max(merged[-1]["end_sec"], seg["end_sec"])
        else:
            merged.append(dict(seg))

    edl = []
    kept_total = 0.0
    for i, seg in enumerate(merged, start=1):
        dur = round(seg["end_sec"] - seg["start_sec"], 3)
        kept_total += dur
        edl.append(
            {
                "index": i,
                "start_sec": seg["start_sec"],
                "end_sec": seg["end_sec"],
                "duration_sec": dur,
                "start_us": int(round(seg["start_sec"] * 1_000_000)),
                "end_us": int(round(seg["end_sec"] * 1_000_000)),
                "duration_us": int(round(dur * 1_000_000)),
            }
        )

    rendered_out = None
    if args.output_video and edl:
        out_video = Path(args.output_video).resolve()
        out_video.parent.mkdir(parents=True, exist_ok=True)
        vcodec = pick_video_encoder(ffmpeg)
        filter_parts = []
        concat_inputs = []
        for idx, seg in enumerate(edl):
            filter_parts.append(
                f"[0:v]trim=start={seg['start_sec']}:end={seg['end_sec']},setpts=PTS-STARTPTS[v{idx}];"
                f"[0:a]atrim=start={seg['start_sec']}:end={seg['end_sec']},asetpts=PTS-STARTPTS[a{idx}]"
            )
            concat_inputs.append(f"[v{idx}][a{idx}]")
        filter_complex = ";".join(filter_parts) + f";{''.join(concat_inputs)}concat=n={len(edl)}:v=1:a=1[outv][outa]"
        subprocess.run(
            [
                ffmpeg,
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-i",
                str(src),
                "-filter_complex",
                filter_complex,
                "-map",
                "[outv]",
                "-map",
                "[outa]",
                "-c:v",
                vcodec,
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-b:a",
                "160k",
                str(out_video),
            ],
            check=True,
            timeout=180,
            creationflags=NO_WINDOW,
        )
        rendered_out = str(out_video)

    # Dimensions et durée réellement produites, jamais supposées.
    out_meta = probe_media(Path(rendered_out)) if rendered_out else None

    print(
        json.dumps(
            {
                "schema_version": 1,
                "action": "clean-aroll",
                "ok": True,
                "input": str(src),
                "original_duration_sec": total_dur,
                "kept_duration_sec": round(kept_total, 3),
                "removed_silence_sec": round(max(0.0, total_dur - kept_total), 3),
                "segment_count": len(edl),
                "keep_segments": edl,
                "output_video": rendered_out,
                "width": out_meta["width"] if out_meta else meta["width"],
                "height": out_meta["height"] if out_meta else meta["height"],
                "duration_us": out_meta["duration_us"] if out_meta else 0,
            },
            ensure_ascii=False,
            indent=2,
        )
    )


def hamming_hex(a: str, b: str) -> int:
    return bin(int(a, 16) ^ int(b, 16)).count("1")


def render_contact_sheet(entries: list[dict[str, Any]], frames: list[Any], out_path: Path) -> None:
    from PIL import Image, ImageDraw, ImageFont

    if not frames:
        return
    cols = min(3, max(1, len(frames)))
    rows = math.ceil(len(frames) / cols)
    tile_w, tile_h = 560, 315
    label_h = 58
    pad = 18
    sheet_w = pad + cols * (tile_w + pad)
    sheet_h = pad + rows * (tile_h + label_h + pad)
    sheet = Image.new("RGB", (sheet_w, sheet_h), (14, 20, 30))
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.load_default()

    for idx, (entry, frame) in enumerate(zip(entries, frames)):
        r = idx // cols
        c = idx % cols
        x = pad + c * (tile_w + pad)
        y = pad + r * (tile_h + label_h + pad)

        thumb = frame.copy()
        src_ratio = thumb.width / max(1, thumb.height)
        dst_ratio = tile_w / tile_h
        if src_ratio > dst_ratio:
            new_h = tile_h
            new_w = max(tile_w, int(round(tile_h * src_ratio)))
        else:
            new_w = tile_w
            new_h = max(tile_h, int(round(tile_w / max(0.01, src_ratio))))
        thumb = thumb.resize((new_w, new_h), Image.Resampling.LANCZOS)
        left = (new_w - tile_w) // 2
        top = (new_h - tile_h) // 2
        thumb = thumb.crop((left, top, left + tile_w, top + tile_h))
        sheet.paste(thumb, (x, y))

        badge_color = (16, 185, 129) if entry["kind"] == "video" else (56, 189, 248)
        if entry.get("role") == "a_roll":
            badge_color = (245, 158, 11)
        if not entry.get("quality_ok", True):
            badge_color = (239, 68, 68)

        draw.rectangle([x, y + tile_h, x + tile_w, y + tile_h + label_h], fill=(24, 33, 48))
        draw.rectangle([x, y + tile_h, x + 6, y + tile_h + label_h], fill=badge_color)
        kind_tag = (
            f"A-ROLL {entry['duration_sec']}s"
            if entry.get("role") == "a_roll" and entry["kind"] == "video"
            else f"VIDEO {entry['duration_sec']}s"
            if entry["kind"] == "video"
            else "IMAGE"
        )
        line1 = f"#{idx + 1:02d} [{kind_tag}] {entry.get('scene_id') or entry.get('id')} ({entry['width']}x{entry['height']})"
        line2 = f"{entry.get('provider', '?')} | {entry.get('license', '?')} | {str(entry.get('title', ''))[:42]}"
        draw.text((x + 14, y + tile_h + 10), line1[:68], fill=(241, 245, 249), font=font)
        draw.text((x + 14, y + tile_h + 31), line2[:68], fill=(148, 163, 184), font=font)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out_path, format="PNG", optimize=True)


def cmd_inspect_sheet(args: argparse.Namespace) -> None:
    payload = json.loads(Path(args.input_json).read_text(encoding="utf-8"))
    raw_items = payload if isinstance(payload, list) else (payload.get("items") or payload.get("assets") or [])
    inspected: list[dict[str, Any]] = []
    frames: list[Any] = []
    seen_phashes: list[tuple[str, str]] = []
    warnings: list[str] = []

    for item in raw_items:
        file_path = Path(item["filePath"]).resolve()
        if not file_path.is_file():
            raise FileNotFoundError(f"Fichier média absent pour inspection : {file_path}")
        is_video = item.get("kind") == "video" or file_path.suffix.lower() in {".mp4", ".webm", ".ogv", ".mov"}
        meta = probe_media(file_path)
        digest = sha256_file(file_path)
        frame = extract_representative_pil(file_path, is_video=is_video, duration_sec=meta["duration_sec"])
        qa = analyze_visual_quality(frame)

        near_dup_of = None
        for prev_id, prev_hash in seen_phashes:
            if len(prev_hash) == len(qa["phash"]) and hamming_hex(prev_hash, qa["phash"]) <= 6:
                near_dup_of = prev_id
                warnings.append(f"Quasi-doublon visuel détecté : {item.get('id')} ≈ {prev_id}")
                break
        seen_phashes.append((str(item.get("id")), qa["phash"]))
        for w in qa["quality_warnings"]:
            warnings.append(f"{item.get('id')}: {w}")

        entry = {
            "id": item.get("id"),
            "scene_id": item.get("sceneId"),
            "role": item.get("role", "b_roll"),
            "kind": "video" if is_video else "image",
            "provider": item.get("provider"),
            "title": item.get("title"),
            "license": item.get("licenseName") or item.get("license"),
            "file_path": str(file_path),
            "sha256": digest,
            "near_duplicate_of": near_dup_of,
            **meta,
            **qa,
        }
        inspected.append(entry)
        frames.append(frame)

    sheet_path = None
    if args.contact_sheet and frames:
        out_sheet = Path(args.contact_sheet).resolve()
        render_contact_sheet(inspected, frames, out_sheet)
        sheet_path = str(out_sheet)

    print(
        json.dumps(
            {
                "schema_version": 1,
                "action": "inspect-sheet",
                "ok": True,
                "count": len(inspected),
                "contact_sheet": sheet_path,
                "warnings": warnings,
                "items": inspected,
            },
            ensure_ascii=False,
            indent=2,
        )
    )


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Track Content permanent scene media processor")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_clip = sub.add_parser("clip-video")
    p_clip.add_argument("--source", required=True, help="Chemin vidéo local ou URL HTTPS directe")
    p_clip.add_argument("--output", required=True, help="Chemin MP4 de sortie")
    p_clip.add_argument("--start-sec", type=float, default=0.0)
    p_clip.add_argument("--duration-sec", type=float, default=5.0)
    p_clip.add_argument("--role", choices=["b_roll", "a_roll"], default="b_roll")
    p_clip.add_argument("--keep-audio", action="store_true")
    p_clip.add_argument("--single-shot", action="store_true", help="Garde le plan continu le plus propre via PySceneDetect")
    p_clip.add_argument("--use-ytdlp", action="store_true", help="Extrait une plage sur source CC-BY vérifiée via yt-dlp")
    p_clip.add_argument("--allow-reference-only", action="store_true")
    p_clip.set_defaults(func=cmd_clip_video)

    p_aroll = sub.add_parser("clean-aroll")
    p_aroll.add_argument("--input", required=True)
    p_aroll.add_argument("--noise-db", type=float, default=-32.0)
    p_aroll.add_argument("--min-silence-sec", type=float, default=0.35)
    p_aroll.add_argument("--margin-sec", type=float, default=0.15)
    p_aroll.add_argument("--output-video", default="")
    p_aroll.set_defaults(func=cmd_clean_aroll)

    p_sheet = sub.add_parser("inspect-sheet")
    p_sheet.add_argument("--input-json", required=True)
    p_sheet.add_argument("--contact-sheet", default="")
    p_sheet.set_defaults(func=cmd_inspect_sheet)

    return parser


def main() -> None:
    parser = build_parser()
    args = parser.parse_args()
    args.func(args)


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        print(json.dumps({"schema_version": 1, "ok": False, "error": str(exc)}, ensure_ascii=False), file=sys.stderr)
        sys.exit(1)
