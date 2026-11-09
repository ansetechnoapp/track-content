from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
SOURCE = Path(
    r"C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\342a0d32f1eb09682b136c1ecaf233bcd06741b004f8123afebaf79faa7eaf32.png"
)
OUTPUT = ROOT / "effects-partitions-wide-1920x1028.png"

image = Image.open(SOURCE).convert("RGB")
draw = ImageDraw.Draw(image)

FONT_PATH = Path(r"C:\Windows\Fonts\segoeui.ttf")
FONT_BOLD_PATH = Path(r"C:\Windows\Fonts\segoeuib.ttf")


def font(size: int, bold: bool = False):
    path = FONT_BOLD_PATH if bold and FONT_BOLD_PATH.exists() else FONT_PATH
    try:
        return ImageFont.truetype(str(path), size)
    except OSError:
        return ImageFont.load_default()


BG = "#1c1d21"
RAISED = "#24262c"
SELECTED = "#15373a"
TEXT = "#d9dadd"
MUTED = "#898b93"
ACCENT = "#00c6d2"
LINE = "#34363d"


def text(x, y, value, size=11, color=TEXT, bold=False):
    draw.text((x, y), value, font=font(size, bold), fill=color)


def rounded(box, fill, outline=None, radius=6, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


# Rebuild the left panel from the real screenshot, retaining the application shell.
rounded((18, 126, 426, 654), BG, LINE, 4)
text(24, 137, "SCRIPT SOURCE", 10, MUTED)
text(143, 137, "Effects", 11, ACCENT, True)
text(211, 137, "Skills", 10, TEXT)
text(265, 137, "Bibliothèque", 10, TEXT)
draw.line((20, 160, 423, 160), fill=LINE, width=1)
draw.line((137, 158, 195, 158), fill=ACCENT, width=2)

text(20, 174, "EFFETS DE TEXTE ANIMÉ · 3", 10, ACCENT, True)
text(20, 191, "Choisis une cible, prévisualise, puis applique l’effet.", 10, TEXT)

effect_rows = [
    ("Mot cinétique 2D", "Révèle une phrase et accentue un mot clé."),
    ("Carte encadrée", "Isole une phrase dans un cadre animé."),
    ("Liste séquencée", "Révèle une liste, ligne après ligne."),
]
for index, (title, summary) in enumerate(effect_rows):
    y = 214 + index * 48
    selected = index == 0
    rounded((20, y, 422, y + 42), SELECTED if selected else BG, ACCENT if selected else LINE, 5)
    text(29, y + 6, title, 11, TEXT, True)
    text(29, y + 22, summary, 10, MUTED)

text(25, 366, "⌄  Détails de l’effet · Mot cinétique 2D", 10, TEXT)
draw.line((20, 386, 422, 386), fill=LINE, width=1)
rounded((20, 394, 422, 420), RAISED, LINE, 4)
text(29, 401, "Cible · Passage · UN MOT · 3.00–11.00 s", 10, TEXT)
text(20, 429, "Texte source du passage", 10, TEXT)
text(20, 448, "UN MOT", 11, MUTED)
rounded((20, 468, 422, 494), RAISED, LINE, 4)
text(29, 475, "Accent défini dans le passage, sinon phrase entière", 10, TEXT)
rounded((20, 503, 108, 522), "#292b31", None, 9)
rounded((50, 502, 67, 523), "#151619", "#d7d8dc", 6)
rounded((113, 500, 155, 525), RAISED, LINE, 5)
text(122, 506, "3.00", 11, TEXT)
text(166, 505, "Durée · s", 10, TEXT)
rounded((20, 533, 250, 559), ACCENT, None, 5)
text(30, 539, "Prévisualiser dans le lecteur partagé", 10, "#07191b", True)
text(20, 572, "Aperçu temporaire · appliquer ou arrêter sans modifier avant choix.", 9, MUTED)

# The proposal row presents complete alternative partitions above the real timeline.
# The current three examples are illustrative; the card list scrolls for any requested count.
draw.rectangle((8, 590, 1912, 768), fill=BG)
draw.line((8, 590, 1912, 590), fill=LINE, width=1)
text(19, 598, "PARTITIONS · 3 DISPONIBLES", 10, ACCENT, True)
text(244, 598, "Même passage · UN MOT · aperçu dans le lecteur partagé", 10, MUTED)
rounded((1819, 594, 1898, 616), RAISED, LINE, 4)
text(1838, 600, "Comparer", 9, TEXT, True)

cards = [
    (18, 626, 635, "Partition 1 · Sobre", "Une entrée discrète et un maintien long.", False),
    (644, 626, 1261, "Partition 2 · Cinétique", "Le mot clé prend le rythme du passage.", True),
    (1270, 626, 1898, "Partition 3 · Contrepoint", "Le texte se révèle par deux temps.", False),
]
for left, top, right, title, summary, selected in cards:
    rounded((left, top, right, 756), RAISED if selected else BG, ACCENT if selected else LINE, 6)
    text(left + 10, top + 9, title, 11, TEXT, True)
    text(left + 10, top + 31, summary, 10, MUTED)
    text(left + 10, top + 55, "Aperçu vérifié · passage 3.0–11.0 s", 9, ACCENT if selected else MUTED)
    rounded((left + 10, top + 78, left + 122, top + 104), "#292b31", LINE, 4)
    text(left + 21, top + 85, "Lire l’aperçu", 9, TEXT)
    if selected:
        rounded((left + 130, top + 78, left + 330, top + 104), "#27363a", ACCENT, 4)
        text(left + 141, top + 85, "Garder cette partition", 9, ACCENT, True)
        rounded((left + 338, top + 78, left + 416, top + 104), ACCENT, None, 4)
        text(left + 354, top + 85, "Appliquer", 9, "#07191b", True)
    else:
        rounded((left + 130, top + 78, left + 208, top + 104), ACCENT, None, 4)
        text(left + 146, top + 85, "Appliquer", 9, "#07191b", True)

# The panel below remains the composition timeline; partitions are alternatives to it.
draw.rectangle((8, 768, 1912, 1028), fill=BG)
draw.line((8, 768, 1912, 768), fill=LINE, width=1)
text(19, 779, "TIMELINE", 10, ACCENT, True)
text(111, 779, "Passage · UN MOT", 10, MUTED)
text(1803, 779, "Curseur · 6.065 s", 9, MUTED)
timeline = Image.open(SOURCE).convert("RGB").crop((12, 727, 1910, 987))
image.paste(timeline, (12, 796))
draw = ImageDraw.Draw(image)

OUTPUT.parent.mkdir(parents=True, exist_ok=True)
image.save(OUTPUT)
print(OUTPUT)
