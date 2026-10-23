from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit("Usage: render_postbuild_sanitized.py <capture-native.jpg> <capture-sanitisee.png>")

    source_path, output_path = map(Path, sys.argv[1:])
    source = Image.open(source_path).convert("RGB")
    if source.size != (1280, 820):
        raise SystemExit(f"Capture attendue : 1280x820, reçue : {source.width}x{source.height}")

    # The open native menu is retained; the project and browser pixels behind it are omitted.
    menu_overlay = source.crop((974, 73, 1194, 238))
    image = source.copy()
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 79, 817, 819), fill=(15, 22, 23))
    draw.rectangle((818, 79, 1279, 819), fill=(15, 22, 23))
    draw.line((817, 79, 817, 819), fill=(55, 72, 73), width=1)

    font_path = Path("C:/Windows/Fonts/segoeui.ttf")
    regular = ImageFont.truetype(str(font_path), 15)
    small = ImageFont.truetype(str(font_path), 10)
    title = ImageFont.truetype(str(font_path), 19)

    draw.text((8, 92), "Studio de montage", font=title, fill=(204, 210, 207))
    draw.text((171, 89), "PROJET ACTIF", font=small, fill=(107, 145, 130))
    draw.rounded_rectangle((171, 104, 394, 134), 4, fill=(32, 39, 39), outline=(67, 83, 81))
    draw.text((183, 111), "Projet de démonstration", font=regular, fill=(192, 198, 195))
    draw.rounded_rectangle((8, 198, 452, 808), 9, fill=(16, 24, 25), outline=(50, 69, 70))
    draw.rounded_rectangle((469, 198, 806, 721), 9, fill=(21, 30, 31), outline=(52, 70, 71))
    draw.text((486, 214), "Commentaires", font=title, fill=(188, 198, 193))

    draw.rectangle((818, 79, 1279, 145), fill=(48, 35, 54))
    draw.ellipse((832, 96, 852, 116), fill=(34, 123, 90))
    draw.text((861, 97), "FLOW", font=small, fill=(218, 209, 225))
    draw.text((921, 90), "PROJET CIBLE", font=small, fill=(183, 171, 190))
    draw.text((921, 108), "Projet de démonstration", font=regular, fill=(226, 217, 231))
    draw.rectangle((818, 145, 1279, 779), fill=(250, 250, 250))
    draw.text((952, 438), "Navigateur intégré", font=regular, fill=(117, 119, 122))
    draw.rectangle((818, 779, 1279, 819), fill=(255, 246, 226))
    draw.text((829, 792), "CAPTURE POST-BUILD — contenu métier masqué", font=small, fill=(153, 103, 46))

    image.paste(menu_overlay, (974, 73))
    image.save(output_path, format="PNG", optimize=True)


if __name__ == "__main__":
    main()
