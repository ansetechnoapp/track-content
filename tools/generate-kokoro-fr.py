from __future__ import annotations

import argparse
import json
import os
import re
from pathlib import Path

import numpy as np
import soundfile as sf
from kokoro_onnx import Kokoro
from misaki.espeak import EspeakG2P


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Génère une voix française locale avec Kokoro-82M."
    )
    parser.add_argument("--input", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument(
        "--user-authorization",
        required=True,
        choices=("demande-explicite", "permission-explicite"),
        help="Indique l’autorisation préalable de l’utilisateur pour cette exécution Kokoro.",
    )
    parser.add_argument(
        "--model",
        type=Path,
        default=Path("models/kokoro/kokoro-v1.0.onnx"),
    )
    parser.add_argument(
        "--voices",
        type=Path,
        default=Path("models/kokoro/voices-v1.0.bin"),
    )
    parser.add_argument("--voice", default="ff_siwis")
    parser.add_argument("--speed", type=float, default=0.95)
    parser.add_argument("--pause", type=float, default=0.24)
    return parser.parse_args()


def sentence_chunks(text: str, max_chars: int = 260) -> list[str]:
    sentences = [
        part.strip()
        for part in re.split(r"(?<=[.!?…])\s+", text.strip())
        if part.strip()
    ]
    chunks: list[str] = []
    current = ""
    for sentence in sentences:
        candidate = f"{current} {sentence}".strip()
        if current and len(candidate) > max_chars:
            chunks.append(current)
            current = sentence
        else:
            current = candidate
    if current:
        chunks.append(current)
    return chunks


def require_resource_lease() -> None:
    raw_lease = os.environ.get("TRACK_CONTENT_RESOURCE_LEASE", "")
    try:
        lease = json.loads(raw_lease)
        resources = lease["resources"]
        valid = (
            int(resources["memoryMiB"]) >= 2048
            and int(resources["cpuThreads"]) >= 2
            and "heavy-render" in resources.get("locks", [])
        )
    except (KeyError, TypeError, ValueError, json.JSONDecodeError):
        valid = False
    if not valid:
        raise SystemExit("Bail RAM/CPU absent ou insuffisant. Lancez ce script avec pnpm run voice:kokoro-fr.")


def main() -> None:
    require_resource_lease()
    args = parse_args()
    if not 0.75 <= args.speed <= 1.20:
        raise SystemExit("La vitesse doit être comprise entre 0.75 et 1.20.")
    if not args.model.is_file() or not args.voices.is_file():
        raise SystemExit("Les fichiers du modèle Kokoro sont introuvables.")

    text = args.input.read_text(encoding="utf-8").strip()
    if not text:
        raise SystemExit("Le texte source est vide.")
    print(f"Motif d’autorisation Kokoro déclaré : {args.user_authorization}.")

    engine = Kokoro(str(args.model), str(args.voices))
    g2p = EspeakG2P(language="fr-fr")
    pieces: list[np.ndarray] = []
    sample_rate: int | None = None

    for chunk in sentence_chunks(text):
        phonemes, _ = g2p(chunk)
        audio, current_rate = engine.create(
            phonemes,
            args.voice,
            speed=args.speed,
            is_phonemes=True,
        )
        if sample_rate is None:
            sample_rate = current_rate
        elif sample_rate != current_rate:
            raise RuntimeError("Le moteur a changé de fréquence pendant la génération.")
        pieces.append(audio.astype(np.float32, copy=False))
        pieces.append(np.zeros(int(current_rate * args.pause), dtype=np.float32))

    if not pieces or sample_rate is None:
        raise SystemExit("Aucun audio n’a été produit.")

    args.output.parent.mkdir(parents=True, exist_ok=True)
    combined = np.concatenate(pieces[:-1])
    sf.write(args.output, combined, sample_rate, subtype="PCM_16")
    print(f"Audio créé : {args.output} ({len(combined) / sample_rate:.3f} s)")


if __name__ == "__main__":
    main()
