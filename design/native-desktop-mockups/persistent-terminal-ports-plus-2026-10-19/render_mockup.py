from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def font(size: int, *, bold: bool = False) -> ImageFont.FreeTypeFont:
    filename = "segoeuib.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(str(Path("C:/Windows/Fonts") / filename), size)


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit("Usage: render_mockup.py <capture-native.jpg> <mockup.png>")

    source_path, output_path = map(Path, sys.argv[1:])
    image = Image.open(source_path).convert("RGB")
    if image.size != (1280, 820):
        raise SystemExit(f"Capture attendue : 1280x820, reçue : {image.width}x{image.height}")

    regular = font(14)
    small = font(10)
    title = font(18)
    menu_head = font(10, bold=True)
    draw = ImageDraw.Draw(image)

    # Keep the real title bar and workspace toolbar; replace project content.
    toolbar_color = image.getpixel((900, 54))
    browser_icon = image.crop((930, 42, 961, 76))
    context_icon = image.crop((971, 42, 1002, 76))
    draw.rectangle((0, 79, 1279, 819), fill=(15, 22, 23))
    draw.rectangle((0, 39, 1007, 78), fill=toolbar_color)
    image.paste(browser_icon, (890, 42))
    image.paste(context_icon, (930, 42))
    draw = ImageDraw.Draw(image)
    draw.line((817, 79, 817, 819), fill=(55, 72, 73), width=1)

    # Synthetic Studio body: project-specific pixels from the live capture are omitted.
    draw.text((8, 90), "Studio de montage", font=title, fill=(204, 210, 207))
    draw.text((171, 88), "PROJET ACTIF", font=small, fill=(107, 145, 130))
    draw.rounded_rectangle((171, 104, 394, 134), 4, fill=(32, 39, 39), outline=(67, 83, 81))
    draw.text((183, 111), "Projet de démonstration", font=regular, fill=(192, 198, 195))
    draw.text((8, 151), "ÉDITEUR PROPOSÉ", font=small, fill=(92, 166, 142))
    draw.rounded_rectangle((8, 198, 452, 251), 9, fill=(21, 31, 32), outline=(54, 74, 75))
    draw.text((33, 217), "Frames de conception", font=regular, fill=(145, 160, 154))
    draw.rounded_rectangle((192, 205, 359, 245), 7, fill=(22, 91, 75), outline=(23, 170, 134))
    draw.text((218, 217), "Frame sélectionnée", font=regular, fill=(183, 221, 207))
    draw.text((395, 217), "Lecteur vidéo", font=regular, fill=(145, 160, 154))
    draw.rounded_rectangle((8, 268, 452, 808), 9, fill=(16, 24, 25), outline=(50, 69, 70))
    draw.rounded_rectangle((25, 291, 435, 593), 7, fill=(14, 21, 22), outline=(52, 70, 71))
    draw.text((111, 430), "Contenu du Studio omis", font=regular, fill=(113, 128, 124))
    draw.rounded_rectangle((469, 268, 806, 721), 9, fill=(21, 30, 31), outline=(52, 70, 71))
    draw.text((486, 284), "Commentaires", font=title, fill=(188, 198, 193))
    draw.text((486, 330), "Corriger    Refaire    Remarque", font=regular, fill=(133, 152, 145))
    draw.text((486, 376), "Données de démonstration omises", font=regular, fill=(117, 135, 129))

    draw.rectangle((818, 79, 1279, 145), fill=(48, 35, 54))
    draw.ellipse((832, 96, 852, 116), fill=(34, 123, 90))
    draw.text((861, 97), "FLOW", font=small, fill=(218, 209, 225))
    draw.text((921, 90), "PROJET CIBLE", font=small, fill=(183, 171, 190))
    draw.text((921, 108), "Projet de démonstration", font=regular, fill=(226, 217, 231))
    draw.rectangle((818, 145, 1279, 779), fill=(250, 250, 250))
    draw.text((952, 438), "Navigateur intégré", font=regular, fill=(117, 119, 122))
    draw.rectangle((818, 779, 1279, 819), fill=(255, 246, 226))
    draw.text((829, 792), "MAQUETTE SYNTHÉTIQUE — contenu métier masqué", font=small, fill=(153, 103, 46))

    # New persistent plus button, placed between Context and the right dock control.
    draw.rounded_rectangle((971, 43, 1003, 74), 5, fill=(248, 250, 248), outline=(174, 184, 176))
    draw.text((980, 42), "+", font=ImageFont.truetype("C:/Windows/Fonts/segoeuib.ttf", 24), fill=(35, 118, 91))

    # Proposed dropdown and exact menu labels.
    draw.rounded_rectangle((955, 83, 1198, 239), 7, fill=(42, 49, 47))
    draw.rounded_rectangle((951, 79, 1194, 235), 7, fill=(249, 250, 249), outline=(157, 168, 160))
    draw.text((966, 91), "OUTILS LOCAUX", font=menu_head, fill=(99, 116, 106))
    draw.line((960, 116, 1185, 116), fill=(220, 225, 221), width=1)
    draw.text((966, 127), "Terminal", font=regular, fill=(40, 48, 43))
    draw.text((966, 158), "Ports locaux", font=regular, fill=(40, 48, 43))
    draw.line((960, 184, 1185, 184), fill=(220, 225, 221), width=1)
    draw.text((966, 197), "Nouveau terminal PowerShell", font=regular, fill=(40, 48, 43))

    image.save(output_path, format="PNG", optimize=True)


if __name__ == "__main__":
    main()

