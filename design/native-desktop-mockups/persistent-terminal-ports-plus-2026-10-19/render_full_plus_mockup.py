from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def font(size: int, *, bold: bool = False) -> ImageFont.FreeTypeFont:
    filename = "segoeuib.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(str(Path("C:/Windows/Fonts") / filename), size)


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit(
            "Usage: render_full_plus_mockup.py <capture-native.png> <mockup.png>"
        )

    source_path, output_path = map(Path, sys.argv[1:])
    source = Image.open(source_path).convert("RGB")
    if source.size != (1920, 1028):
        raise SystemExit(
            f"Capture attendue : 1920x1028, reçue : {source.width}x{source.height}"
        )

    image = source.copy()
    draw = ImageDraw.Draw(image)
    regular = font(14)
    small = font(10)
    title = font(19)
    menu_label = font(14)
    menu_heading = font(10, bold=True)

    # Preserve the live native frame and toolbar; replace project-specific pixels.
    draw.rectangle((0, 79, 1920, 1027), fill=(15, 22, 23))
    draw.rectangle((0, 79, 1185, 151), fill=(15, 22, 23))
    draw.text((20, 91), "Studio de montage", font=title, fill=(204, 210, 207))
    draw.text((352, 89), "PROJET ACTIF", font=small, fill=(107, 145, 130))
    draw.rounded_rectangle(
        (352, 103, 630, 135), 5, fill=(32, 39, 39), outline=(67, 83, 81)
    )
    draw.text((367, 111), "Projet de démonstration", font=regular, fill=(192, 198, 195))
    draw.rounded_rectangle(
        (668, 87, 785, 132), 7, fill=(22, 91, 75), outline=(23, 170, 134)
    )
    draw.text((686, 103), "Éditeur proposé", font=regular, fill=(183, 221, 207))
    draw.line((8, 151, 1176, 151), fill=(55, 72, 73), width=1)

    # Keep the real shared-panel tab names/state; replace its project/browser body.
    draw.rectangle((1186, 79, 1919, 151), fill=(15, 22, 23))
    draw.rounded_rectangle(
        (1188, 81, 1317, 115), 6, fill=(229, 233, 228), outline=(190, 199, 192)
    )
    draw.text((1201, 91), "Navigateur", font=regular, fill=(40, 48, 43))
    draw.rounded_rectangle(
        (1326, 81, 1444, 115), 6, fill=(226, 236, 210), outline=(190, 199, 192)
    )
    draw.text((1341, 91), "Terminal", font=regular, fill=(40, 48, 43))
    draw.rounded_rectangle(
        (1781, 81, 1809, 109), 5, fill=(248, 250, 248), outline=(174, 184, 176)
    )
    draw.text((1789, 79), "+", font=ImageFont.truetype("C:/Windows/Fonts/segoeuib.ttf", 21), fill=(35, 118, 91))

    draw.rounded_rectangle(
        (8, 163, 1177, 214), 9, fill=(21, 31, 32), outline=(54, 74, 75)
    )
    draw.text((45, 181), "Frame sélectionnée", font=regular, fill=(145, 160, 154))
    draw.rounded_rectangle(
        (350, 169, 534, 208), 7, fill=(22, 91, 75), outline=(23, 170, 134)
    )
    draw.text((390, 181), "Timeline", font=regular, fill=(183, 221, 207))
    draw.text((238, 181), "Lecteur vidéo", font=regular, fill=(145, 160, 154))

    draw.rounded_rectangle(
        (8, 230, 1177, 1018), 9, fill=(16, 24, 25), outline=(50, 69, 70)
    )
    draw.rounded_rectangle(
        (24, 251, 1160, 990), 7, fill=(14, 21, 22), outline=(52, 70, 71)
    )
    draw.text((460, 589), "Contenu du projet masqué", font=regular, fill=(113, 128, 124))
    draw.line((1185, 79, 1185, 1028), fill=(55, 72, 73), width=1)
    draw.text((1212, 137), "Studio de montage · panneau partagé", font=small, fill=(107, 145, 130))
    draw.rounded_rectangle(
        (1200, 178, 1905, 1008), 9, fill=(14, 21, 22), outline=(52, 70, 71)
    )
    draw.text((1450, 570), "Contenu du panneau masqué", font=regular, fill=(113, 128, 124))

    # Proposed global menu mirrors the currently verified shared-panel actions.
    x0, y0, width = 1615, 72, 218
    row_height = 36
    menu_height = 350
    draw.rounded_rectangle(
        (x0 + 3, y0 + 4, x0 + width + 3, y0 + menu_height + 4),
        7,
        fill=(42, 49, 47),
    )
    draw.rounded_rectangle(
        (x0, y0, x0 + width, y0 + menu_height),
        7,
        fill=(249, 250, 249),
        outline=(157, 168, 160),
    )
    draw.text((x0 + 13, y0 + 10), "OUTILS LOCAUX", font=menu_heading, fill=(99, 116, 106))
    draw.line((x0 + 8, y0 + 32, x0 + width - 8, y0 + 32), fill=(220, 225, 221), width=1)
    labels = [
        "Agents",
        "Navigateur intégré",
        "Terminal",
        "Journal",
        "Ports",
        "Sortie",
    ]
    first_row_y = y0 + 39
    for index, label in enumerate(labels):
        top = first_row_y + index * row_height
        if label in {"Navigateur intégré", "Terminal"}:
            draw.rounded_rectangle(
                (x0 + 7, top + 1, x0 + width - 7, top + row_height - 1),
                5,
                fill=(226, 236, 210),
            )
        draw.text((x0 + 13, top + 9), label, font=menu_label, fill=(40, 48, 43))
    divider_y = first_row_y + len(labels) * row_height + 1
    draw.line((x0 + 8, divider_y, x0 + width - 8, divider_y), fill=(220, 225, 221), width=1)
    draw.text(
        (x0 + 13, divider_y + 13),
        "Nouveau terminal",
        font=menu_label,
        fill=(40, 48, 43),
    )
    draw.text(
        (x0 + 13, divider_y + 48),
        "Ouvrir une image ou une vidéo…",
        font=menu_label,
        fill=(40, 48, 43),
    )

    image.save(output_path, format="PNG", optimize=True)


if __name__ == "__main__":
    main()
