#!/usr/bin/env python3
"""Create the two user-approved voice timbre variants with Praat PSOLA."""

import argparse
import gc
import json
from pathlib import Path

import numpy as np
import parselmouth
from parselmouth.praat import call


def pitch_summary(sound: parselmouth.Sound) -> dict[str, object]:
    pitch = sound.to_pitch_ac(time_step=0.01, pitch_floor=60, pitch_ceiling=400)
    values = pitch.selected_array["frequency"]
    voiced = values[values > 0]
    if len(voiced) == 0:
        raise ValueError(
            "Aucune hauteur vocale exploitable n’a été détectée dans la prise. "
            "Essaie un passage parlé plus clair, sans musique dominante."
        )
    return {
        "p10_p50_p90_hz": np.percentile(voiced, [10, 50, 90]).tolist(),
        "voiced_fraction": float(len(voiced) / len(values)),
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", required=True, type=Path)
    parser.add_argument("--grave", type=Path)
    parser.add_argument("--claire", type=Path)
    args = parser.parse_args()

    source = parselmouth.Sound(str(args.input))
    if source.duration <= 0:
        raise ValueError("La prise audio est vide.")
    if not np.isfinite(source.values).all():
        raise ValueError("La prise contient des valeurs audio invalides.")

    before = pitch_summary(source)
    variants = []
    selected = [
        ("grave", args.grave, -3.0),
        ("claire", args.claire, 3.0),
    ]
    selected = [variant for variant in selected if variant[1] is not None]
    if not selected:
        raise ValueError("Sélectionne au moins un profil.")

    for name, destination, semitones in selected:
        if destination is None:
            continue
        factor = 2 ** (semitones / 12)
        changed = call(
            source,
            "Change speaker",
            60,
            400,
            1.0,
            factor,
            1.0,
            1.0,
        ).resample(48000)
        if abs(changed.duration - source.duration) > 0.02:
            raise ValueError(f"La durée du profil {name} a changé au-delà de 20 ms.")
        if not np.isfinite(changed.values).all():
            raise ValueError(f"Le profil {name} contient des valeurs audio invalides.")

        after = pitch_summary(changed)
        median_ratio = after["p10_p50_p90_hz"][1] / before["p10_p50_p90_hz"][1]
        measured_shift = float(12 * np.log2(median_ratio))
        if abs(measured_shift - semitones) > 1.0:
            raise ValueError(
                f"Le décalage de hauteur du profil {name} ({measured_shift:.2f} demi-tons) "
                "s’éloigne trop de la valeur validée."
            )

        changed.save(str(destination), "WAV_24")
        variants.append(
            {
                "name": name,
                "nominal_shift_semitones": semitones,
                "formant_factor": 1.0,
                "pitch_range_factor": 1.0,
                "duration_factor": 1.0,
                "pitch_after": after,
                "measured_median_shift_semitones": measured_shift,
                "duration_seconds": changed.duration,
            }
        )
        del changed
        gc.collect()

    print(
        json.dumps(
            {
                "engine": "Praat/Parselmouth PSOLA",
                "parselmouth_version": parselmouth.__version__,
                "source_duration_seconds": source.duration,
                "pitch_before": before,
                "variants": variants,
            },
            ensure_ascii=False,
        )
    )


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        raise SystemExit(str(error)) from error
