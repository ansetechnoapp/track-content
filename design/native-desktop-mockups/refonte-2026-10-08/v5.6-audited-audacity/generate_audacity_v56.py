from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
OUT = ROOT / "native" / "audacity-signal-workbench.png"
OUT.parent.mkdir(parents=True, exist_ok=True)
W, H = 1920, 1030
FONT_DIR = Path("C:/Windows/Fonts")
REG = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 14)
SMALL = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 12)
TINY = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 10)
MED = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 15)
HEAD = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 18)
TITLE = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 28)

BG = "#101719"
RAIL = "#131c1f"
SURFACE = "#171f22"
SURFACE_2 = "#202b2f"
SURFACE_3 = "#263438"
LINE = "#344448"
TEXT = "#ecf1ec"
MUTED = "#a5b3b4"
SUBTLE = "#758689"
ACCENT = "#c9f467"
ACCENT_DARK = "#28371a"
BLACK = "#0a0e10"
DISABLED = "#667477"
WARNING = "#e8bd66"

im = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(im)


def rect(box, fill, outline=None, radius=0, width=1):
    d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def text(x, y, value, font=REG, fill=TEXT, anchor=None):
    d.text((x, y), value, font=font, fill=fill, anchor=anchor)


def line(x1, y1, x2, y2, fill=LINE, width=1):
    d.line((x1, y1, x2, y2), fill=fill, width=width)


def card(x, y, w, h, fill=SURFACE):
    rect((x, y, x + w, y + h), fill, LINE, 11)


def label(x, y, value):
    text(x, y, value.upper(), TINY, SUBTLE)


def button(x, y, w, value, enabled=True, primary=False, h=36):
    if not enabled:
        fill, stroke, fg = SURFACE_2, LINE, DISABLED
    elif primary:
        fill, stroke, fg = ACCENT, ACCENT, BLACK
    else:
        fill, stroke, fg = SURFACE_3, LINE, TEXT
    rect((x, y, x + w, y + h), fill, stroke, 7)
    text(x + w / 2, y + h / 2, value, SMALL, fg, "mm")


def icon(cx, cy, kind, color=MUTED):
    if kind == "home":
        d.line((cx - 9, cy - 1, cx, cy - 9, cx + 9, cy - 1), fill=color, width=2)
        d.rectangle((cx - 7, cy - 2, cx + 7, cy + 8), outline=color, width=2)
    elif kind == "folder":
        d.line((cx - 9, cy - 4, cx - 2, cy - 4, cx + 1, cy - 1, cx + 9, cy - 1), fill=color, width=2)
        d.rectangle((cx - 9, cy - 3, cx + 9, cy + 8), outline=color, width=2)
    elif kind == "download":
        d.line((cx, cy - 9, cx, cy + 4), fill=color, width=2)
        d.line((cx - 5, cy, cx, cy + 5, cx + 5, cy), fill=color, width=2)
        d.line((cx - 8, cy + 8, cx + 8, cy + 8), fill=color, width=2)
    elif kind == "board":
        d.rectangle((cx - 9, cy - 7, cx + 9, cy + 8), outline=color, width=2)
        d.line((cx - 9, cy - 1, cx + 9, cy - 1), fill=color, width=2)
    elif kind == "history":
        d.ellipse((cx - 8, cy - 8, cx + 8, cy + 8), outline=color, width=2)
        d.line((cx, cy - 4, cx, cy, cx + 4, cy + 2), fill=color, width=2)
    elif kind == "library":
        for ox in (-5, 3):
            for oy in (-5, 3):
                d.rectangle((cx + ox, cy + oy, cx + ox + 4, cy + oy + 4), outline=color, width=2)
    elif kind == "settings":
        d.ellipse((cx - 6, cy - 6, cx + 6, cy + 6), outline=color, width=2)
        d.ellipse((cx - 2, cy - 2, cx + 2, cy + 2), fill=color)
    elif kind == "rightpanel":
        d.rectangle((cx - 8, cy - 7, cx + 8, cy + 7), outline=color, width=2)
        d.line((cx + 2, cy - 7, cx + 2, cy + 7), fill=color, width=2)
    elif kind == "context":
        d.ellipse((cx - 8, cy - 8, cx + 8, cy + 8), outline=color, width=2)
        d.line((cx, cy - 2, cx, cy + 5), fill=color, width=2)
        d.ellipse((cx - 1, cy - 5, cx + 1, cy - 3), fill=color)
    elif kind == "terminal":
        d.rectangle((cx - 8, cy - 7, cx + 8, cy + 7), outline=color, width=2)
        d.line((cx - 5, cy - 2, cx - 2, cy, cx - 5, cy + 2), fill=color, width=2)
        d.line((cx, cy + 3, cx + 5, cy + 3), fill=color, width=2)
    elif kind == "navigation":
        d.rectangle((cx - 8, cy - 7, cx + 8, cy + 7), outline=color, width=2)
        d.line((cx - 3, cy - 7, cx - 3, cy + 7), fill=color, width=2)
        d.line((cx, cy - 3, cx + 5, cy - 3), fill=color, width=1)
        d.line((cx, cy + 2, cx + 5, cy + 2), fill=color, width=1)


def field(x, y, w, value, h=36, dropdown=False):
    rect((x, y, x + w, y + h), BG, LINE, 7)
    text(x + 12, y + h / 2, value, SMALL, TEXT, "lm")
    if dropdown:
        d.polygon([(x + w - 20, y + h / 2 - 2), (x + w - 12, y + h / 2 - 2), (x + w - 16, y + h / 2 + 3)], fill=MUTED)


def wrap(value, font, max_width):
    rows, row = [], ""
    for word in value.split():
        candidate = word if not row else row + " " + word
        if d.textbbox((0, 0), candidate, font=font)[2] <= max_width:
            row = candidate
        else:
            if row:
                rows.append(row)
            row = word
    if row:
        rows.append(row)
    return rows


def wrapped_text(x, y, value, max_width, font=SMALL, fill=MUTED, leading=16):
    rows = wrap(value, font, max_width)
    for idx, row in enumerate(rows):
        text(x, y + idx * leading, row, font, fill)
    return y + len(rows) * leading


# Native desktop chrome and focused rail-based shell.
rect((0, 0, W, 28), "#d6d8d8")
rect((13, 6, 27, 20), ACCENT, None, 4)
text(36, 6, "Track Content Desktop", REG, "#172023")
text(W - 94, 6, "—   □   ×", REG, "#172023")
rect((0, 28, W, 81), "#151d20")
for i, name in enumerate(("Fichier", "Modifier", "Affichage", "Aide")):
    text(20 + i * 88, 47, name, REG, TEXT, "lm")
line(354, 28, 354, 81)
tabs = [(374, 205, "Pipeline audio Audacity", True), (589, 135, "Projets", False), (734, 220, "Nouvelle production", False)]
for x, w, name, active in tabs:
    rect((x, 37, x + w, 72), SURFACE_2 if active else SURFACE, ACCENT if active else LINE, 7)
    text(x + 15, 54, name, REG, TEXT if active else MUTED, "lm")
    text(x + w - 17, 54, "×", SMALL, MUTED, "mm")
line(976, 28, 976, 81)
text(996, 45, "PROJET", TINY, SUBTLE)
text(996, 62, "Aucun projet actif", SMALL, TEXT)
line(1200, 28, 1200, 81)
rect((1220, 36, 1354, 73), ACCENT_DARK, None, 18)
text(1287, 54, "Atelier natif", SMALL, ACCENT, "mm")
text(1366, 54, "Outils web", SMALL, MUTED, "lm")
for x, kind in ((1452, "rightpanel"), (1494, "context"), (1536, "terminal"), (1578, "navigation")):
    rect((x, 36, x + 34, 74), SURFACE, LINE, 6)
    icon(x + 17, 55, kind)
line(1626, 28, 1626, 81)
text(1642, 54, "Panneau bas", SMALL, MUTED, "lm")
rect((1775, 36, 1906, 74), SURFACE, LINE, 7)
text(1840, 55, ">_ Terminal", SMALL, MUTED, "mm")

# Destination rail with the module library selected.
rect((0, 81, 76, H), RAIL)
line(75, 81, 75, H)
for kind, cy in (("home", 124), ("folder", 190), ("download", 256), ("board", 322), ("history", 388), ("library", 454)):
    icon(38, cy, kind, ACCENT if kind == "library" else MUTED)
rect((12, 432, 64, 476), SURFACE_2, ACCENT, 9)
icon(38, 454, "library", ACCENT)
line(16, 946, 60, 946)
icon(38, 976, "settings", MUTED)

# Header and Desktop project choice.
text(104, 104, "Audio · Audacity", TITLE)
text(104, 142, "Parcours guidé de la prise Audacity vers une nouvelle piste CapCut, avec états et identifiants repris automatiquement.", SMALL, MUTED)
text(104, 163, "Toutes les commandes restent allowlistées; chaque écriture conserve son précontrôle et son approbation Desktop.", TINY, SUBTLE)
card(104, 182, 1780, 86)
label(124, 198, "Projet Desktop actif")
text(124, 226, "Sélectionne un projet Desktop avant de lier Audacity.", MED, WARNING, "lm")
button(1640, 204, 220, "Choisir le projet Desktop…", True, h=38)

# Source, monitoring and approval lanes replace the previous uneven step grid.
left, lw = 104, 568
mid, mw = 688, 568
right, rw = 1272, 612
row_y = 284

card(left, row_y, lw, 350)
label(left + 20, row_y + 18, "Étape 1 · Liaison")
text(left + 20, row_y + 42, "Projet Audacity et piste", HEAD)
line(left + 20, row_y + 74, left + lw - 20, row_y + 74)
button(left + 20, row_y + 92, 208, "Choisir un fichier .aup3…", True, h=36)
button(left + 238, row_y + 92, 130, "Contrôler Audacity", True, h=36)
button(left + 378, row_y + 92, 170, "Relire la liaison", True, h=36)
text(left + 20, row_y + 150, "Version de l’adaptateur", SMALL, MUTED)
field(left + 200, row_y + 134, 140, "3.7.x", dropdown=True)
text(left + 20, row_y + 187, "Choisis le .aup3 exact à surveiller. Le fichier ne sera ni déplacé ni renommé.", TINY, MUTED)
line(left + 20, row_y + 220, left + lw - 20, row_y + 220)
button(left + 20, row_y + 240, 256, "Lire les pistes et l’empreinte", False, h=38)
button(left + 288, row_y + 240, 260, "Précontrôler le lien", False, h=38)

card(mid, row_y, mw, 350)
label(mid + 20, row_y + 18, "Étape 2 · Prises")
text(mid + 20, row_y + 42, "Surveillance et prises", HEAD)
line(mid + 20, row_y + 74, mid + mw - 20, row_y + 74)
button(mid + 20, row_y + 92, mw - 40, "Actualiser l’état et les prises", True, h=38)
button(mid + 20, row_y + 142, 254, "Démarrer la surveillance…", False, h=38)
button(mid + 282, row_y + 142, 266, "Arrêter la surveillance…", True, h=38)

card(right, row_y, rw, 350)
label(right + 20, row_y + 18, "Étape 3 · Écoute")
text(right + 20, row_y + 42, "Écoute et décisions", HEAD)
line(right + 20, row_y + 74, right + rw - 20, row_y + 74)
text(right + 20, row_y + 96, "Variante à écouter puis choisir", SMALL, MUTED)
field(right + 20, row_y + 118, rw - 40, "Choisir une variante prête…", dropdown=True)
text(right + 20, row_y + 164, "Aucune variante n’est encore prête pour cette prise.", SMALL, WARNING)
rect((right + 20, row_y + 194, right + 38, row_y + 212), SURFACE_2, LINE, 4)
wrapped_text(right + 50, row_y + 195, "J’ai écouté et j’approuve l’audio de cette variante", rw - 70, SMALL, TEXT, 15)
rect((right + 20, row_y + 227, right + 38, row_y + 245), SURFACE_2, LINE, 4)
text(right + 50, row_y + 236, "Transcription incomplète : pas d’approbation de texte possible", TINY, DISABLED, "lm")
wrapped_text(right + 20, row_y + 258, "L’approbation transcription n’est transmise que si elle est cochée; l’action conserve en plus la confirmation Desktop avant écriture.", rw - 40, TINY, MUTED, 14)
button(right + 20, row_y + 308, rw - 40, "Enregistrer ces décisions…", False, h=34)

# CapCut is the final guarded write stage, not a peer of the source controls.
card(104, 650, 1780, 202)
label(124, 668, "Étape 4 · Écriture CapCut")
text(124, 692, "Ajouter à CapCut", HEAD)
text(124, 726, "Préflight bloqué tant que le projet actif n’a pas de draftId CapCut lié et un titre strictement identique.", SMALL, WARNING)
button(124, 764, 330, "Précontrôler l’ajout CapCut", False, h=40)
button(466, 764, 360, "Ajouter à la fin de la timeline…", False, primary=True, h=40)

card(104, 868, 1780, 58)
text(126, 897, "Toutes les actions allowlistées · 13", MED, TEXT, "lm")
d.line((110, 897, 116, 893, 122, 897, 116, 901, 110, 897), fill=MUTED, width=1)

im.save(OUT, optimize=True)
print(OUT)
