#!/usr/bin/env python3
"""Helper Python autonome pour recherche web, extraction d'articles, YouTube et analyse vidéo/image.

N'utilise aucun navigateur externe. Prévu pour être lancé avec .venv-web-research/Scripts/python.exe
(ou python système / venv de test si les paquets y sont installés).
"""
import argparse
import json
import sys
import urllib.parse
import urllib.request
from pathlib import Path


def extract_youtube_id(url_or_id: str) -> str:
    value = url_or_id.strip()
    if len(value) == 11 and "/" not in value and "?" not in value:
        return value
    parsed = urllib.parse.urlparse(value)
    if parsed.hostname in {"youtu.be"}:
        return parsed.path.strip("/").split("/")[0]
    qs = urllib.parse.parse_qs(parsed.query)
    if "v" in qs and qs["v"]:
        return qs["v"][0]
    if "/shorts/" in parsed.path:
        return parsed.path.split("/shorts/")[-1].split("/")[0]
    raise ValueError(f"Impossible d'extraire l'identifiant YouTube depuis : {url_or_id}")


def cmd_yt_search(args):
    import yt_dlp

    opts = {"quiet": True, "no_warnings": True, "extract_flat": True, "skip_download": True, "socket_timeout": 12}
    with yt_dlp.YoutubeDL(opts) as ydl:
        res = ydl.extract_info(f"ytsearch{args.limit}:{args.query}", download=False)
    entries = []
    for e in res.get("entries") or []:
        vid = e.get("id")
        entries.append({
            "id": vid,
            "title": e.get("title"),
            "uploader": e.get("uploader") or e.get("channel"),
            "duration_seconds": e.get("duration"),
            "url": e.get("url") or (f"https://www.youtube.com/watch?v={vid}" if vid else None),
        })
    print(json.dumps({"schema_version": 1, "action": "yt-search", "query": args.query, "items": entries}, ensure_ascii=False, indent=2))


def cmd_yt_info(args):
    import yt_dlp

    opts = {"quiet": True, "no_warnings": True, "skip_download": True, "socket_timeout": 15}
    with yt_dlp.YoutubeDL(opts) as ydl:
        info = ydl.extract_info(args.url, download=False)
    print(json.dumps({
        "schema_version": 1,
        "action": "yt-info",
        "id": info.get("id"),
        "title": info.get("title"),
        "uploader": info.get("uploader"),
        "channel_url": info.get("channel_url"),
        "duration_seconds": info.get("duration"),
        "upload_date": info.get("upload_date"),
        "license": info.get("license"),
        "description": (info.get("description") or "")[:1500],
        "subtitle_langs": sorted((info.get("subtitles") or {}).keys()),
        "auto_caption_langs_count": len(info.get("automatic_captions") or {}),
    }, ensure_ascii=False, indent=2))


def cmd_yt_transcript(args):
    from youtube_transcript_api import YouTubeTranscriptApi

    video_id = extract_youtube_id(args.url)
    langs = [lang.strip() for lang in args.langs.split(",") if lang.strip()]
    api = YouTubeTranscriptApi()
    fetched = api.fetch(video_id, languages=langs)
    segments = [
        {"start_seconds": round(s.start, 3), "duration_seconds": round(s.duration, 3), "text": s.text}
        for s in fetched
    ]
    print(json.dumps({
        "schema_version": 1,
        "action": "yt-transcript",
        "video_id": video_id,
        "language": getattr(fetched, "language_code", None),
        "is_generated": getattr(fetched, "is_generated", None),
        "segment_count": len(segments),
        "segments": segments,
    }, ensure_ascii=False, indent=2))


def cmd_web_search(args):
    from ddgs import DDGS

    results = []
    used_backend = None
    last_error = None
    for backend in ["auto", "bing", "wikipedia"]:
        try:
            items = list(DDGS(timeout=10).text(args.query, max_results=args.limit, backend=backend))
            if items:
                results = items
                used_backend = backend
                break
        except Exception as exc:
            last_error = str(exc)
    print(json.dumps({
        "schema_version": 1,
        "action": "web-search",
        "query": args.query,
        "backend": used_backend,
        "count": len(results),
        "items": results,
        **({"warning": last_error} if last_error and not results else {}),
    }, ensure_ascii=False, indent=2))


def cmd_web_extract(args):
    import trafilatura

    req = urllib.request.Request(
        args.url,
        headers={"User-Agent": "TrackContentMediaResearch/1.0 (local research helper)"},
    )
    html = urllib.request.urlopen(req, timeout=20).read().decode("utf-8", errors="replace")
    extracted = trafilatura.extract(html, output_format="json", with_metadata=True, include_comments=False)
    parsed = json.loads(extracted) if extracted else {}
    print(json.dumps({
        "schema_version": 1,
        "action": "web-extract",
        "url": args.url,
        "title": parsed.get("title"),
        "author": parsed.get("author"),
        "date": parsed.get("date"),
        "sitename": parsed.get("sitename"),
        "text": (parsed.get("text") or "")[:args.max_chars],
        "truncated": len(parsed.get("text") or "") > args.max_chars,
    }, ensure_ascii=False, indent=2))


def cmd_image_phash(args):
    import imagehash
    from PIL import Image

    hashes = []
    for raw in args.files:
        p = Path(raw)
        with Image.open(p) as im:
            hashes.append({"file": str(p), "phash": str(imagehash.phash(im)), "width": im.width, "height": im.height})
    print(json.dumps({"schema_version": 1, "action": "image-phash", "items": hashes}, ensure_ascii=False, indent=2))


def cmd_scene_detect(args):
    from scenedetect import ContentDetector, detect

    scenes = detect(args.video, ContentDetector(threshold=args.threshold))
    items = [
        {"index": i + 1, "start_seconds": round(s[0].get_seconds(), 3), "end_seconds": round(s[1].get_seconds(), 3)}
        for i, s in enumerate(scenes)
    ]
    print(json.dumps({"schema_version": 1, "action": "scene-detect", "video": args.video, "count": len(items), "scenes": items}, ensure_ascii=False, indent=2))


def main():
    parser = argparse.ArgumentParser(description="Track Content web & media research helper")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_ys = sub.add_parser("yt-search")
    p_ys.add_argument("--query", required=True)
    p_ys.add_argument("--limit", type=int, default=5)
    p_ys.set_defaults(func=cmd_yt_search)

    p_yi = sub.add_parser("yt-info")
    p_yi.add_argument("--url", required=True)
    p_yi.set_defaults(func=cmd_yt_info)

    p_yt = sub.add_parser("yt-transcript")
    p_yt.add_argument("--url", required=True)
    p_yt.add_argument("--langs", default="fr,en")
    p_yt.set_defaults(func=cmd_yt_transcript)

    p_ws = sub.add_parser("web-search")
    p_ws.add_argument("--query", required=True)
    p_ws.add_argument("--limit", type=int, default=5)
    p_ws.set_defaults(func=cmd_web_search)

    p_we = sub.add_parser("web-extract")
    p_we.add_argument("--url", required=True)
    p_we.add_argument("--max-chars", type=int, default=12000)
    p_we.set_defaults(func=cmd_web_extract)

    p_ph = sub.add_parser("image-phash")
    p_ph.add_argument("--files", nargs="+", required=True)
    p_ph.set_defaults(func=cmd_image_phash)

    p_sd = sub.add_parser("scene-detect")
    p_sd.add_argument("--video", required=True)
    p_sd.add_argument("--threshold", type=float, default=27.0)
    p_sd.set_defaults(func=cmd_scene_detect)

    args = parser.parse_args()
    args.func(args)


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        print(json.dumps({"schema_version": 1, "ok": False, "error": str(exc)}, ensure_ascii=False), file=sys.stderr)
        sys.exit(1)
