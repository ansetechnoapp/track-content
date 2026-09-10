"""Generate Edge TTS audio and WordBoundary metadata in one pass.

The edge-tts command line defaults to sentence boundaries.  This small local
runner requests WordBoundary events so every visible word can be timed without
an extra speech-to-text pass or a paid service.
"""
import argparse
import asyncio
import json
from pathlib import Path

import edge_tts


def parse_args():
    parser = argparse.ArgumentParser()
    parser.add_argument("--file", required=True)
    parser.add_argument("--voice", required=True)
    parser.add_argument("--rate", default="+0%")
    parser.add_argument("--volume", default="+0%")
    parser.add_argument("--pitch", default="+0Hz")
    parser.add_argument("--write-media", required=True)
    parser.add_argument("--write-metadata", required=True)
    return parser.parse_args()


async def generate(args):
    text = Path(args.file).read_text(encoding="utf-8")
    if not text.strip():
        raise RuntimeError("Le texte de narration est vide.")
    communicate = edge_tts.Communicate(
        text,
        args.voice,
        rate=args.rate,
        volume=args.volume,
        pitch=args.pitch,
        boundary="WordBoundary",
    )
    media_path = Path(args.write_media)
    metadata_path = Path(args.write_metadata)
    media_path.parent.mkdir(parents=True, exist_ok=True)
    cues = []
    with media_path.open("wb") as media:
        async for chunk in communicate.stream():
            if chunk["type"] == "audio":
                media.write(chunk["data"])
            elif chunk["type"] == "WordBoundary":
                cues.append({
                    "index": len(cues),
                    "text": str(chunk.get("text") or "").strip(),
                    "startUs": round(int(chunk.get("offset", 0)) / 10),
                    "durationUs": round(int(chunk.get("duration", 0)) / 10),
                })
    if not cues:
        raise RuntimeError("Edge TTS n’a fourni aucun timecode WordBoundary.")
    metadata_path.write_text(json.dumps({"cues": cues}, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    asyncio.run(generate(parse_args()))
