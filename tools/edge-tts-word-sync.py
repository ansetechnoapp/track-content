"""Generate Edge TTS audio and WordBoundary metadata in one pass.

The edge-tts command line defaults to sentence boundaries.  This small local
runner requests WordBoundary events so every visible word can be timed without
an extra speech-to-text pass or a paid service.
"""
import argparse
import asyncio
import json
import sys
from pathlib import Path

import aiohttp
import edge_tts
from edge_tts.exceptions import WebSocketError


MAX_CONNECTION_ATTEMPTS = 2
CONNECTION_RETRY_DELAY_SECONDS = 1.0
TRANSIENT_CONNECTION_ERRORS = (aiohttp.ClientConnectionError, asyncio.TimeoutError, WebSocketError)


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
    media_path = Path(args.write_media)
    metadata_path = Path(args.write_metadata)
    media_path.parent.mkdir(parents=True, exist_ok=True)
    cues = []
    for attempt in range(1, MAX_CONNECTION_ATTEMPTS + 1):
        cues = []
        audio_bytes = 0
        communicate = edge_tts.Communicate(
            text,
            args.voice,
            rate=args.rate,
            volume=args.volume,
            pitch=args.pitch,
            boundary="WordBoundary",
        )
        try:
            with media_path.open("wb") as media:
                async for chunk in communicate.stream():
                    if chunk["type"] == "audio":
                        media.write(chunk["data"])
                        audio_bytes += len(chunk["data"])
                    elif chunk["type"] == "WordBoundary":
                        cues.append({
                            "index": len(cues),
                            "text": str(chunk.get("text") or "").strip(),
                            "startUs": round(int(chunk.get("offset", 0)) / 10),
                            "durationUs": round(int(chunk.get("duration", 0)) / 10),
                        })
            break
        except TRANSIENT_CONNECTION_ERRORS as error:
            media_path.unlink(missing_ok=True)
            metadata_path.unlink(missing_ok=True)
            can_retry_without_restarting_audio = audio_bytes == 0 and not cues
            if attempt < MAX_CONNECTION_ATTEMPTS and can_retry_without_restarting_audio:
                print(
                    f"Edge TTS: connexion échouée avant le premier audio; nouvelle tentative unique "
                    f"({type(error).__name__}).",
                    file=sys.stderr,
                )
                await asyncio.sleep(CONNECTION_RETRY_DELAY_SECONDS)
                continue
            reason = "avant réception de l’audio" if can_retry_without_restarting_audio else "après réception partielle de l’audio"
            raise RuntimeError(
                f"Edge TTS a échoué {reason} ({type(error).__name__}: {error}). "
                "Aucun moteur vocal de remplacement n’a été lancé."
            ) from error
    if not cues:
        raise RuntimeError("Edge TTS n’a fourni aucun timecode WordBoundary.")
    metadata_path.write_text(json.dumps({"cues": cues}, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    asyncio.run(generate(parse_args()))
