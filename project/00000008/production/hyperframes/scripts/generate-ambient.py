from array import array
import argparse
import math
import os
from pathlib import Path
import re
import wave


SAMPLE_RATE = 48_000
FPS = 30
FRAME_COUNT = 1_732
DURATION = FRAME_COUNT / FPS
SAMPLE_COUNT = round(DURATION * SAMPLE_RATE)
CHORDS = (
    (146.832, 174.614, 220.000, 261.626, 329.628),  # Dm9
    (116.541, 146.832, 174.614, 220.000),          # Bbmaj7
    (174.614, 220.000, 261.626, 329.628),          # Fmaj7
    (130.813, 146.832, 195.998, 261.626),          # Csus2
)
CHORD_DURATION = DURATION / len(CHORDS)
CHORD_CROSSFADE = 2.2
CHUNK_SIZE = 4_096
OUTPUT = Path(__file__).resolve().parents[1] / "assets" / "ambient-bed.wav"


def chord_sample(frequencies, time):
    left = 0.0
    right = 0.0
    for index, frequency in enumerate(frequencies):
        phase = (2 * math.pi * frequency * time) + (index * 0.41)
        tone = 0.12 * math.sin(phase) + 0.022 * math.sin(2 * phase)
        pan = (0.76, 0.91, 0.88, 0.72, 0.84)[index]
        left += tone * pan
        right += tone * (1.0 - pan + 0.48)
    return left, right


def soft_edge(position):
    return math.sin(max(0.0, min(1.0, position)) * math.pi / 2)


def sample_at(time):
    chord_index = min(len(CHORDS) - 1, int(time / CHORD_DURATION))
    boundary = (chord_index + 1) * CHORD_DURATION
    blend_start = boundary - CHORD_CROSSFADE / 2
    if chord_index < len(CHORDS) - 1 and time >= blend_start:
        blend = max(0.0, min(1.0, (time - blend_start) / CHORD_CROSSFADE))
        outgoing = chord_sample(CHORDS[chord_index], time)
        incoming = chord_sample(CHORDS[chord_index + 1], time)
        old_gain = math.cos(blend * math.pi / 2)
        new_gain = math.sin(blend * math.pi / 2)
        left = outgoing[0] * old_gain + incoming[0] * new_gain
        right = outgoing[1] * old_gain + incoming[1] * new_gain
    else:
        left, right = chord_sample(CHORDS[chord_index], time)

    fade_in = soft_edge(time / 2.4)
    fade_out = soft_edge((DURATION - time) / 3.2)
    breath = 0.96 + 0.04 * math.sin(2 * math.pi * time / 13.0)
    scale = 0.82 * fade_in * fade_out * breath
    return left * scale, right * scale


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--project-id", required=True)
    args = parser.parse_args()
    project_directory = Path(__file__).resolve().parents[3]
    info_path = project_directory / "Info.md"
    info = info_path.read_text(encoding="utf-8")
    identity = re.search(r"^- Identifiant Studio \(`projectId`\)\s*:\s*`([^`]+)`", info, re.MULTILINE)
    local_identity = re.search(r"^- Identifiant local du dossier\s*:\s*`([^`]+)`", info, re.MULTILINE)
    approved_project_id = os.environ.get("TRACK_AGENT_SCRIPT_PROJECT_ID", args.project_id)
    if not identity or identity.group(1) != args.project_id or approved_project_id != args.project_id:
        raise SystemExit("Le projectId fourni, l’approbation et Info.md doivent désigner le même projet.")
    if not local_identity or local_identity.group(1) != project_directory.name:
        raise SystemExit("Le dossier local et son identité canonique ne concordent pas.")
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(OUTPUT), "wb") as audio:
        audio.setnchannels(2)
        audio.setsampwidth(2)
        audio.setframerate(SAMPLE_RATE)
        for first in range(0, SAMPLE_COUNT, CHUNK_SIZE):
            buffer = array("h")
            last = min(first + CHUNK_SIZE, SAMPLE_COUNT)
            for sample_index in range(first, last):
                left, right = sample_at(sample_index / SAMPLE_RATE)
                buffer.append(round(max(-1.0, min(1.0, left)) * 32_767))
                buffer.append(round(max(-1.0, min(1.0, right)) * 32_767))
            audio.writeframesraw(buffer.tobytes())
    print(f"Wrote {OUTPUT} · {SAMPLE_COUNT} stereo frames · {DURATION:.6f} s · 48 kHz")


if __name__ == "__main__":
    main()
