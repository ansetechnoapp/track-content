from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
BASELINE = ROOT / "baseline-synthetic-1280x820.png"
BASELINE_COMPACT = ROOT / "baseline-synthetic-980x680.png"
OUT = ROOT
FONT = Path(r"C:\Windows\Fonts\segoeui.ttf")
BOLD = Path(r"C:\Windows\Fonts\segoeuib.ttf")

C = {
    "app": "#141414",
    "strip": "#303030",
    "panel": "#262626",
    "raised": "#3B3B3B",
    "canvas": "#292929",
    "separator": "#404040",
    "input": "#1C1C1C",
    "accent": "#00C1CD",
    "text": "#E0E5E5",
    "muted": "#9C9C9C",
    "disabled": "#6E6E6E",
    "green": "#70D5B3",
    "purple": "#AF52DE",
    "purple_dark": "#302040",
    "amber": "#D0A964",
}


def font(size=10, bold=False):
    return ImageFont.truetype(str(BOLD if bold else FONT), size=size)


def text(draw, xy, value, size=10, color=None, bold=False, anchor="la"):
    draw.text(xy, value, font=font(size, bold), fill=color or C["text"], anchor=anchor)


def box(draw, coords, fill, outline=None, radius=4, width=1):
    draw.rounded_rectangle(coords, radius=radius, fill=fill, outline=outline, width=width)


def button(draw, coords, label, active=False, disabled=False, primary=False, size=9):
    fill = C["green"] if primary else ("#28383A" if active else C["raised"])
    outline = C["accent"] if active else C["separator"]
    color = "#102021" if primary else (C["disabled"] if disabled else C["text"])
    if disabled:
        fill, outline = "#292929", "#393939"
    box(draw, coords, fill, outline, 4, 1)
    x0, y0, x1, y1 = coords
    text(draw, ((x0 + x1) / 2, (y0 + y1) / 2), label, size, color, primary, "mm")


def section(draw, y, title, note=""):
    text(draw, (10, y), title.upper(), 9, C["muted"], True)
    if note:
        text(draw, (431, y), note, 9, C["muted"], False, "ra")


def panel(state):
    im = Image.open(BASELINE).convert("RGB")
    draw = ImageDraw.Draw(im)
    draw.rectangle((0, 40, 443, 377), fill=C["panel"])
    draw.line((443, 40, 443, 377), fill=C["separator"], width=1)
    draw.rectangle((0, 40, 442, 78), fill=C["strip"])
    draw.line((0, 78, 442, 78), fill=C["separator"], width=1)

    tabs = [
        ("Habillage B-roll", "broll"),
        ("Teaser / Récap.", "recap"),
        ("Séquenceur d'images", "sequencer"),
    ]
    widths = [140, 140, 156]
    x = 4
    for label, key in tabs:
        selected = key == state
        box(draw, (x, 46, x + widths[tabs.index((label, key))] - 3, 72),
            "#28383A" if selected else C["strip"],
            C["accent"] if selected else C["separator"], 4, 1)
        text(draw, (x + (widths[tabs.index((label, key))] - 3) / 2, 59),
             label, 8, C["accent"] if selected else C["text"], selected, "mm")
        if selected:
            draw.line((x + 5, 76, x + widths[tabs.index((label, key))] - 8, 76),
                      fill=C["accent"], width=2)
        x += widths[tabs.index((label, key))]
    return im, draw


def draw_broll():
    im, d = panel("broll")
    text(d, (10, 89), "HABILLAGE B-ROLL", 12, C["text"], True)
    section(d, 106, "Sources vidéo", "3 disponibles")
    button(d, (10, 119, 98, 141), "✓ Lac.mp4", active=True, size=8)
    button(d, (104, 119, 190, 141), "✓ Route.mp4", active=True, size=8)
    button(d, (196, 119, 431, 141), "+ Ajouter des fichiers vidéo…", size=8)

    section(d, 150, "Stratégie de découpe")
    button(d, (10, 163, 145, 185), "Voix off", active=False)
    button(d, (151, 163, 286, 185), "Cadence fixe", active=True)
    button(d, (292, 163, 431, 185), "Remplir In/Out", active=False, size=8)
    text(d, (10, 192), "Cadence", 9, C["muted"])
    text(d, (431, 192), "1,5 s", 9, C["text"], True, "ra")
    d.line((12, 205, 428, 205), fill="#555555", width=3)
    d.line((12, 205, 141, 205), fill=C["accent"], width=3)
    d.ellipse((136, 199, 146, 211), fill=C["accent"], outline=C["text"], width=1)

    section(d, 218, "Cadrage")
    button(d, (10, 230, 213, 252), "Remplir · Center Crop", active=True, size=8)
    button(d, (219, 230, 431, 252), "Adapter · fond flou", active=False, size=8)
    section(d, 258, "Si les rushs manquent")
    button(d, (10, 270, 213, 292), "Boucler les rushs", active=True, size=8)
    button(d, (219, 270, 431, 292), "Couverture partielle", active=False, size=8)
    section(d, 299, "Piste cible")
    box(d, (10, 310, 431, 332), C["input"], C["separator"], 3, 1)
    text(d, (18, 321), "V1 · Plans", 9, C["text"], False, "lm")
    text(d, (420, 321), "▾", 10, C["muted"], False, "rm")
    text(d, (10, 340), "Aperçu prêt · 4 clips fantômes cyan", 8, C["muted"])
    button(d, (10, 350, 431, 373), "✓ Appliquer l'habillage B-roll (Entrée)",
           primary=True, size=9)
    return im


def draw_recap():
    im, d = panel("recap")
    text(d, (10, 89), "TEASER / RÉCAPITULATIF", 12, C["text"], True)
    text(d, (10, 104), "4 rushs visuels visibles disponibles · seuil : 3", 9, C["muted"])
    section(d, 119, "Périmètre des sources")
    button(d, (10, 132, 142, 155), "Timeline visible", active=True, size=8)
    button(d, (148, 132, 282, 155), "Sélection", size=8)
    button(d, (288, 132, 431, 155), "Une piste", size=8)
    section(d, 165, "Style graphique")
    styles = [
        ("Flash Zapping", "Coupes rapides · jusqu'à 12"),
        ("Pellicule", "Bande masquée · jusqu'à 8"),
        ("Mosaïque", "Grille en rythme · jusqu'à 9"),
        ("Cartes d'enquête", "Tirage incliné · jusqu'à 6"),
    ]
    positions = [(10, 178), (222, 178), (10, 224), (222, 224)]
    for index, ((title, description), (x, y)) in enumerate(zip(styles, positions)):
        selected = index == 0
        box(d, (x, y, x + 209, y + 39),
            "#28383A" if selected else "#2D2D2D",
            C["accent"] if selected else C["separator"], 4, 1)
        text(d, (x + 9, y + 7), title, 9, C["accent"] if selected else C["text"], True)
        text(d, (x + 9, y + 25), description, 8, C["muted"])
    section(d, 271, "Rythme et son")
    button(d, (10, 284, 94, 306), "2 s")
    button(d, (100, 284, 184, 306), "3 s", active=True)
    button(d, (190, 284, 274, 306), "5 s")
    box(d, (292, 287, 303, 298), C["accent"], C["accent"], 2, 1)
    text(d, (309, 293), "Bruitages intégrés", 9, C["text"], False, "lm")
    section(d, 312, "Placement")
    button(d, (10, 325, 213, 347), "À la tête de lecture", active=True, size=8)
    button(d, (219, 325, 431, 347), "Au début du montage", size=8)
    button(d, (10, 350, 431, 373), "GÉNÉRER ET INSÉRER SUR LA TIMELINE",
           primary=True, size=9)
    return im


def draw_recap_progress():
    im = draw_recap()
    d = ImageDraw.Draw(im)
    d.rectangle((0, 309, 442, 377), fill=C["panel"])
    d.line((10, 309, 431, 309), fill=C["separator"], width=1)
    text(d, (10, 321), "RENDU DU TEASER EN COURS", 9, C["accent"], True)
    text(d, (10, 338), "Extraction des images les plus nettes…", 9, C["text"])
    d.line((10, 349, 431, 349), fill="#555555", width=3)
    d.line((10, 349, 150, 349), fill=C["accent"], width=3)
    button(d, (10, 357, 431, 375), "Arrêter le rendu", size=9)
    return im


LAYOUTS = [
    ("Plein écran", True),
    ("Hero + Détails", True),
    ("Mosaïque 3", True),
    ("Split A/B", True),
    ("Pellicule", True),
    ("Carte annotée", True),
    ("Chronologie", True),
    ("Preuve chiffrée", False),
    ("Révélation CTA", False),
]


def layout_grid(draw, top, selected=0):
    x0, gap, w, h = 10, 5, 135, 24
    for index, (label, available) in enumerate(LAYOUTS):
        col, row = index % 3, index // 3
        x, y = x0 + col * (w + gap), top + row * (h + 4)
        is_selected = index == selected
        box(draw, (x, y, x + w, y + h),
            "#302744" if is_selected else "#2D2D2D",
            C["purple"] if is_selected else C["separator"], 3, 1)
        text(draw, (x + w / 2, y + h / 2), label, 8,
             C["purple"] if is_selected else (C["text"] if available else C["disabled"]),
             is_selected, "mm")


def draw_sequencer_create():
    im, d = panel("sequencer")
    text(d, (10, 89), "SÉQUENCEUR D'IMAGES", 12, C["text"], True)
    section(d, 106, "Images du projet", "3 sélectionnées")
    for y, name in [(118, "Lac.png"), (144, "Carte.png"), (170, "Détail.jpg")]:
        box(d, (10, y, 431, y + 22), "#2D2D2D", C["separator"], 3, 1)
        box(d, (14, y + 3, 43, y + 19), "#393345", "#5A5268", 2, 1)
        d.polygon([(18, y + 16), (25, y + 7), (31, y + 14), (36, y + 10), (40, y + 16)],
                  fill="#81799A")
        text(d, (50, y + 11), name, 9, C["text"], False, "lm")
        text(d, (421, y + 11), "✓", 10, C["purple"], True, "rm")
    section(d, 199, "Disposition initiale")
    layout_grid(d, 211, selected=0)
    text(d, (10, 302), "Cadence par défaut", 9, C["muted"])
    text(d, (431, 302), "0,50 s / image", 9, C["text"], True, "ra")
    d.line((12, 315, 428, 315), fill="#555555", width=3)
    d.line((12, 315, 93, 315), fill=C["purple"], width=3)
    d.ellipse((88, 309, 98, 321), fill=C["purple"], outline=C["text"], width=1)
    text(d, (10, 328), "0,25 s", 8, C["muted"])
    text(d, (431, 328), "3,00 s", 8, C["muted"], False, "ra")
    button(d, (10, 344, 431, 372), "Créer le séquenceur d'images à la tête de lecture",
           primary=True, size=8)
    return im


def draw_sequencer_selected():
    im, d = panel("sequencer")
    text(d, (10, 89), "SÉQUENCEUR D'IMAGES", 12, C["text"], True)
    text(d, (10, 105), "6,00 s · 3 images · cadence 0,50 s", 9, C["muted"])
    section(d, 121, "Mise en page", "Mosaïque 3")
    layout_grid(d, 132, selected=2)
    section(d, 218, "Rythme et calage")
    button(d, (10, 230, 205, 249), "Cadence fixe", active=True, size=8)
    button(d, (211, 230, 431, 249), "Durée égale", size=8)
    button(d, (10, 253, 205, 272), "Calé sur la voix", size=8)
    button(d, (211, 253, 431, 272), "Calé sur les marqueurs", size=8)
    section(d, 280, "Images · Cover / Contain", "3 slots")
    for y, idx, name in [(291, "01", "Lac.png"), (313, "02", "Carte.png")]:
        box(d, (10, y, 431, y + 19), "#2D2D2D", C["separator"], 3, 1)
        text(d, (18, y + 10), idx, 8, C["muted"], False, "lm")
        text(d, (47, y + 10), name, 8, C["text"], False, "lm")
        text(d, (330, y + 10), "Cover", 8, C["muted"], False, "mm")
        text(d, (402, y + 10), "↑   ↓", 9, C["text"], False, "mm")
    text(d, (10, 339), "Transition : Aucune · Mouvement : Statique · Accent #EF476F", 8, C["muted"])
    button(d, (10, 351, 431, 373), "Décomposer en clips d'images libres",
           primary=False, size=9)

    # The timeline and right inspector remain the shared Composition surfaces.
    d.rectangle((153, 440, 712, 519), fill=C["purple_dark"])
    d.rectangle((153, 440, 712, 461), fill="#402858")
    d.rectangle((153, 440, 712, 519), outline=C["purple"], width=2)
    text(d, (163, 451), "SÉQUENCEUR · 3 images", 9, C["text"], True, "lm")
    for x, color in [(163, "#56416E"), (344, "#504365"), (525, "#604A72")]:
        box(d, (x, 467, x + 170, 511), color, "#866CA0", 2, 1)
        d.polygon([(x + 7, 504), (x + 50, 477), (x + 83, 500),
                   (x + 121, 474), (x + 162, 505)], fill="#77648B")

    d.rectangle((889, 38, 1279, 378), fill=C["panel"])
    d.rectangle((889, 38, 1279, 76), fill=C["strip"])
    d.line((889, 76, 1279, 76), fill=C["separator"], width=1)
    text(d, (906, 57), "Détails", 11, C["text"], False, "lm")
    text(d, (906, 91), "SÉQUENCEUR", 9, C["muted"], True)
    text(d, (906, 114), "Position", 10, C["muted"])
    text(d, (1117, 114), "00:00.000", 10, C["text"], False, "ra")
    text(d, (906, 142), "Durée", 10, C["muted"])
    text(d, (1117, 142), "6,00 s", 10, C["text"], False, "ra")
    text(d, (906, 170), "Opacité", 10, C["muted"])
    text(d, (1117, 170), "100 %", 10, C["text"], False, "ra")
    text(d, (906, 210), "La mise en page et les slots", 9, C["muted"])
    text(d, (906, 225), "se règlent dans le panneau", 9, C["muted"])
    text(d, (906, 240), "Séquenceur à gauche.", 9, C["muted"])
    return im


def draw_broll_compact():
    if not BASELINE_COMPACT.is_file():
        raise FileNotFoundError(f"Capture compacte absente : {BASELINE_COMPACT}")
    im = Image.open(BASELINE_COMPACT).convert("RGB")
    d = ImageDraw.Draw(im)
    d.rectangle((0, 40, 979, 460), fill=C["panel"])

    # Compact view follows the existing Studio pattern: one upper pane at a time,
    # with the unified timeline kept visible below.
    d.rectangle((0, 40, 979, 73), fill=C["strip"])
    d.line((0, 73, 979, 73), fill=C["separator"], width=1)
    for index, (label, selected) in enumerate([
        ("Générateurs", True), ("Aperçu", False), ("Inspecteur", False)
    ]):
        x0, x1 = index * 326, 325 + index * 327
        button(d, (x0 + 3, 44, x1 - 2, 69), label, active=selected, size=10)

    d.rectangle((0, 75, 979, 110), fill=C["strip"])
    d.line((0, 110, 979, 110), fill=C["separator"], width=1)
    labels = ["Habillage B-roll", "Teaser / Récapitulatif", "Séquenceur d'images"]
    widths = [326, 326, 326]
    x = 4
    for index, label in enumerate(labels):
        button(d, (x, 79, x + widths[index] - 6, 105), label,
               active=index == 0, size=10)
        x += widths[index]

    text(d, (12, 126), "HABILLAGE B-ROLL", 14, C["text"], True)
    text(d, (12, 145), "3 sources disponibles · exemple synthétique", 10, C["muted"])
    text(d, (12, 168), "SOURCES VIDÉO", 9, C["muted"], True)
    text(d, (969, 168), "3 disponibles", 9, C["muted"], False, "ra")
    button(d, (10, 181, 191, 207), "✓ Lac.mp4", active=True, size=10)
    button(d, (198, 181, 379, 207), "✓ Route.mp4", active=True, size=10)
    button(d, (386, 181, 969, 207), "+ Ajouter des fichiers vidéo…", size=10)

    section(d, 220, "Stratégie de découpe")
    button(d, (10, 233, 322, 259), "Voix off", size=10)
    button(d, (333, 233, 645, 259), "Cadence fixe", active=True, size=10)
    button(d, (656, 233, 969, 259), "Remplir In/Out", size=10)
    text(d, (10, 275), "Cadence", 10, C["muted"])
    text(d, (969, 275), "1,5 s", 10, C["text"], True, "ra")
    d.line((12, 291, 967, 291), fill="#555555", width=3)
    d.line((12, 291, 320, 291), fill=C["accent"], width=3)
    d.ellipse((315, 285, 327, 297), fill=C["accent"], outline=C["text"], width=1)

    section(d, 313, "Cadrage")
    button(d, (10, 326, 481, 352), "Remplir · Center Crop", active=True, size=10)
    button(d, (490, 326, 969, 352), "Adapter · fond flou", size=10)
    section(d, 365, "Si les rushs manquent")
    button(d, (10, 378, 481, 404), "Boucler les rushs", active=True, size=10)
    button(d, (490, 378, 969, 404), "Couverture partielle", size=10)
    section(d, 416, "Piste cible")
    box(d, (10, 429, 416, 454), C["input"], C["separator"], 3, 1)
    text(d, (18, 441), "V1 · Plans", 10, C["text"], False, "lm")
    text(d, (405, 441), "▾", 11, C["muted"], False, "rm")
    button(d, (426, 429, 969, 454), "✓ Appliquer l'habillage B-roll (Entrée)",
           primary=True, size=10)
    return im


def main():
    if not BASELINE.is_file():
        raise FileNotFoundError(f"Capture diagnostique absente : {BASELINE}")
    images = {
        "proposal-broll.png": draw_broll(),
        "proposal-recap.png": draw_recap(),
        "proposal-recap-progress.png": draw_recap_progress(),
        "proposal-sequencer-create.png": draw_sequencer_create(),
        "proposal-sequencer-selected.png": draw_sequencer_selected(),
        "proposal-broll-compact-980x680.png": draw_broll_compact(),
    }
    for name, image in images.items():
        image.save(OUT / name)


if __name__ == "__main__":
    main()
