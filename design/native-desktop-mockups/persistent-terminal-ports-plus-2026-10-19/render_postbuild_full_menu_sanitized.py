from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit(
            "Usage: render_postbuild_full_menu_sanitized.py <capture-native.png> <output.png>"
        )

    capture_path, output_path = map(Path, sys.argv[1:])
    capture = Image.open(capture_path).convert("RGB")
    if capture.size != (1920, 1028):
        raise SystemExit(
            f"Capture attendue : 1920x1028, reçue : {capture.width}x{capture.height}"
        )

    # Keep the real global button and menu; omit the project-specific workspace body.
    image = capture.crop((1595, 36, 1850, 435))
    image.save(output_path, format="PNG", optimize=True)


if __name__ == "__main__":
    main()
