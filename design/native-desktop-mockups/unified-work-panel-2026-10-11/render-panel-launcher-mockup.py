from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
SOURCE = ROOT / "panel-launcher-baseline-user.png"
OUTPUT = ROOT / "panel-launcher-home-proposal.png"

COLORS = {
    "panel": "#11191a",
    "surface": "#172122",
    "surface_alt": "#1b2729",
    "stroke": "#344748",
    "text": "#e5edef",
    "muted": "#839092",
    "accent": "#c7ef68",
    "accent_ink": "#172016",
    "error": "#ff747c",
}


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    name = "segoeuib.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(Path("C:/Windows/Fonts") / name, size)


def label(draw: ImageDraw.ImageDraw, xy, value: str, size: int = 14, color=None, bold=False):
    draw.text(xy, value, font=font(size, bold), fill=color or COLORS["text"])


def card(draw: ImageDraw.ImageDraw, bounds, fill=None, radius=9):
    draw.rounded_rectangle(
        bounds,
        radius=radius,
        fill=fill or COLORS["surface"],
        outline=COLORS["stroke"],
        width=1,
    )


def view_card(draw, bounds, title, detail, icon):
    x0, y0, x1, y1 = bounds
    card(draw, bounds)
    icon = (x0 + 14, y0 + 15, x0 + 42, y0 + 43)
    draw.rounded_rectangle(icon, radius=6, fill="#233033")
    ix, iy = icon[0] + 7, icon[1] + 8
    if title == "Journal":
        for line in range(3):
            draw.line((ix, iy + line * 5, ix + 13, iy + line * 5), fill=COLORS["accent"], width=2)
    elif title == "Sortie":
        draw.rounded_rectangle((ix + 1, iy - 2, ix + 15, iy + 15), radius=2, outline=COLORS["accent"], width=1)
        draw.line((ix + 4, iy + 3, ix + 12, iy + 3), fill=COLORS["accent"], width=1)
        draw.line((ix + 4, iy + 7, ix + 10, iy + 7), fill=COLORS["accent"], width=1)
    elif title == "Ports":
        for dot in range(3):
            x = ix + dot * 6
            draw.ellipse((x, iy + 3, x + 4, iy + 7), fill=COLORS["accent"])
        draw.line((ix + 2, iy + 11, ix + 14, iy + 11), fill=COLORS["accent"], width=1)
    else:
        label(draw, (ix, iy - 3), ">_", 13, COLORS["accent"], True)
    label(draw, (x0 + 54, y0 + 10), title, 15, COLORS["text"], True)
    label(draw, (x0 + 54, y0 + 34), detail, 11, COLORS["muted"])
    label(draw, (x1 - 22, y0 + 21), "›", 23, COLORS["muted"], True)


def main():
    image = Image.open(SOURCE).convert("RGB")
    if image.size != (1919, 1025):
        raise ValueError(f"Reference screenshot changed size: {image.size}")

    draw = ImageDraw.Draw(image)
    panel_left = 1080
    panel_right = image.width - 1

    # Replace the annotated, open-terminal content with the proposed shared-panel home.
    draw.rectangle((panel_left, 62, panel_right, image.height - 1), fill=COLORS["panel"])
    draw.line((panel_left, 62, panel_left, image.height - 1), fill=COLORS["stroke"], width=1)

    # Header: active-view selector immediately before the preserved plus menu.
    draw.rectangle((panel_left, 63, panel_right, 102), fill="#121a1b")
    draw.line((panel_left, 102, panel_right, 102), fill=COLORS["stroke"], width=1)
    draw.rounded_rectangle(
        (1594, 68, 1728, 96),
        radius=7,
        fill="#202c24",
        outline=COLORS["accent"],
        width=1,
    )
    label(draw, (1606, 74), "Accueil", 12, COLORS["accent"], True)
    draw.line((1693, 79, 1697, 83), fill=COLORS["accent"], width=1)
    draw.line((1697, 83, 1701, 79), fill=COLORS["accent"], width=1)
    draw.rounded_rectangle((1735, 67, 1770, 96), radius=5, fill="#202729", outline=COLORS["stroke"])
    label(draw, (1745, 70), "+", 19, COLORS["text"], False)
    draw.rounded_rectangle((1779, 67, 1841, 96), radius=5, fill="#202729", outline=COLORS["stroke"])
    label(draw, (1787, 75), "Position", 11, COLORS["text"])
    draw.rounded_rectangle((1850, 67, 1880, 96), radius=5, fill="#202729", outline=COLORS["stroke"])
    draw.line((1859, 77, 1865, 77), fill=COLORS["text"], width=1)
    draw.line((1859, 77, 1859, 83), fill=COLORS["text"], width=1)
    draw.line((1871, 77, 1877, 77), fill=COLORS["text"], width=1)
    draw.line((1877, 77, 1877, 83), fill=COLORS["text"], width=1)
    draw.line((1859, 87, 1859, 93), fill=COLORS["text"], width=1)
    draw.line((1859, 93, 1865, 93), fill=COLORS["text"], width=1)
    draw.line((1877, 87, 1877, 93), fill=COLORS["text"], width=1)
    draw.line((1871, 93, 1877, 93), fill=COLORS["text"], width=1)
    draw.rounded_rectangle((1888, 67, 1917, 96), radius=5, fill="#202729", outline=COLORS["stroke"])
    label(draw, (1897, 73), "×", 16, COLORS["muted"])

    left = 1104
    label(draw, (left, 124), "Votre espace de travail", 24, COLORS["text"], True)
    label(draw, (left, 158), "Accédez aux vues utiles et reprenez l’activité importante.", 13, COLORS["muted"])
    label(draw, (left, 190), "OUVRIR UNE VUE", 10, COLORS["accent"], True)

    gap = 12
    card_w = 386
    x_right = left + card_w + gap
    view_card(draw, (left, 211, left + card_w, 270), "Journal", "Suivre le journal de la tâche /tools", "journal")
    view_card(draw, (x_right, 211, x_right + card_w, 270), "Sortie", "Consulter les sorties d’une exécution", "output")
    view_card(draw, (left, 281, left + card_w, 340), "Ports", "Repérer les ports locaux actifs", "ports")
    view_card(draw, (x_right, 281, x_right + card_w, 340), "Terminal", "Accéder aux sessions PowerShell", "terminal")

    label(draw, (left, 366), "ACTIVITÉ RÉCENTE", 10, COLORS["accent"], True)
    label(draw, (left, 385), "Échecs et validations à reprendre", 16, COLORS["text"], True)
    draw.rounded_rectangle((1773, 379, 1897, 408), radius=6, fill=COLORS["surface"], outline=COLORS["stroke"])
    label(draw, (1785, 387), "Tout voir  ›", 11, COLORS["text"])

    activity_top = 421
    for offset in (0, 42):
        y = activity_top + offset
        draw.rounded_rectangle((left, y + 5, left + 7, y + 12), radius=2, fill=COLORS["error"])
        label(draw, (left + 17, y), "hyperframes · failed", 12, COLORS["text"])
        label(draw, (left + 196, y), "Rendre la composition HyperFrames a échoué…", 11, COLORS["muted"])
        draw.line((left, y + 32, 1897, y + 32), fill=COLORS["stroke"], width=1)

    # Compact factual summary mirrors the project and status values already in the reference.
    summary_bounds = (left, 522, 1897, 638)
    card(draw, summary_bounds, COLORS["surface_alt"], radius=10)
    label(draw, (left + 16, 536), "EN BREF", 10, COLORS["accent"], True)
    label(draw, (left + 16, 556), "La discipline bat la motivation", 16, COLORS["text"], True)
    draw.line((left + 16, 585, 1881, 585), fill=COLORS["stroke"], width=1)

    metrics = [
        (left + 16, "EXÉCUTIONS", "0", "historique de scripts"),
        (left + 274, "ACTIVES", "0", "en cours"),
        (left + 532, "À REPRENDRE", "2", "erreurs non résolues"),
    ]
    for x, heading, value, detail in metrics:
        label(draw, (x, 596), heading, 9, COLORS["muted"], True)
        label(draw, (x, 610), value, 17, COLORS["text"], True)
        label(draw, (x + 26, 615), detail, 10, COLORS["muted"])

    image.save(OUTPUT)
    print(OUTPUT)


if __name__ == "__main__":
    main()
