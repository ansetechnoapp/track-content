from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
OUT = ROOT / "native" / "capcut-audit-console.png"
OUT.parent.mkdir(parents=True, exist_ok=True)
W, H = 1600, 1000
FONT_DIR = Path("C:/Windows/Fonts")
REG = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 14)
SMALL = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 12)
TINY = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 10)
MED = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 14)
HEAD = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 17)
TITLE = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 25)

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
    rect((x, y, x + w, y + h), fill, LINE, 10)


def label(x, y, value, fill=SUBTLE):
    text(x, y, value.upper(), TINY, fill)


def button(x, y, w, value, enabled=True, primary=False, h=34, font=SMALL):
    if not enabled:
        fill, stroke, fg = SURFACE_2, LINE, DISABLED
    elif primary:
        fill, stroke, fg = ACCENT, ACCENT, BLACK
    else:
        fill, stroke, fg = SURFACE_3, LINE, TEXT
    rect((x, y, x + w, y + h), fill, stroke, 6)
    text(x + w / 2, y + h / 2, value, font, fg, "mm")


def icon(cx, cy, kind, color=MUTED):
    if kind == "home":
        d.line((cx - 8, cy, cx, cy - 8, cx + 8, cy), fill=color, width=2)
        d.rectangle((cx - 6, cy - 1, cx + 6, cy + 7), outline=color, width=2)
    elif kind == "folder":
        d.line((cx - 8, cy - 4, cx - 2, cy - 4, cx + 1, cy - 1, cx + 8, cy - 1), fill=color, width=2)
        d.rectangle((cx - 8, cy - 3, cx + 8, cy + 7), outline=color, width=2)
    elif kind == "download":
        d.line((cx, cy - 8, cx, cy + 3), fill=color, width=2)
        d.line((cx - 4, cy, cx, cy + 4, cx + 4, cy), fill=color, width=2)
        d.line((cx - 7, cy + 8, cx + 7, cy + 8), fill=color, width=2)
    elif kind == "film":
        d.rectangle((cx - 8, cy - 6, cx + 8, cy + 6), outline=color, width=2)
        d.line((cx - 8, cy - 2, cx + 8, cy - 2), fill=color, width=2)
        d.line((cx - 3, cy - 6, cx - 3, cy - 2), fill=color, width=2)
        d.line((cx + 3, cy + 2, cx + 3, cy + 6), fill=color, width=2)
    elif kind == "history":
        d.ellipse((cx - 7, cy - 7, cx + 7, cy + 7), outline=color, width=2)
        d.line((cx, cy - 4, cx, cy, cx + 4, cy + 2), fill=color, width=2)
    elif kind == "grid":
        for ox in (-5, 3):
            for oy in (-5, 3):
                d.rectangle((cx + ox, cy + oy, cx + ox + 4, cy + oy + 4), outline=color, width=2)
    elif kind == "settings":
        d.ellipse((cx - 6, cy - 6, cx + 6, cy + 6), outline=color, width=2)
        d.ellipse((cx - 2, cy - 2, cx + 2, cy + 2), fill=color)
    elif kind == "dock":
        d.rectangle((cx - 8, cy - 7, cx + 8, cy + 7), outline=color, width=2)
        d.line((cx + 2, cy - 7, cx + 2, cy + 7), fill=color, width=2)


def field(x, y, w, value, h=34, dropdown=False, disabled=False):
    rect((x, y, x + w, y + h), SURFACE_2 if disabled else BG, LINE, 6)
    text(x + 10, y + h / 2, value, SMALL, DISABLED if disabled else TEXT, "lm")
    if dropdown:
        d.polygon([(x + w - 19, y + h / 2 - 2), (x + w - 11, y + h / 2 - 2), (x + w - 15, y + h / 2 + 3)], fill=MUTED)


def wrap(value, font, width):
    rows, row = [], ""
    for word in value.split():
        candidate = word if not row else row + " " + word
        if d.textbbox((0, 0), candidate, font=font)[2] <= width:
            row = candidate
        else:
            if row:
                rows.append(row)
            row = word
    if row:
        rows.append(row)
    return rows


def wrapped(x, y, value, width, font=SMALL, fill=MUTED, leading=16):
    rows = wrap(value, font, width)
    for idx, row in enumerate(rows):
        text(x, y + idx * leading, row, font, fill)
    return y + len(rows) * leading


# Compact native shell frame, with the module's workspaces taking priority.
rect((0, 0, W, 27), "#d6d8d8")
rect((12, 6, 26, 20), ACCENT, None, 4)
text(35, 6, "Track Content Desktop", REG, "#172023")
text(W - 85, 6, "—   □   ×", REG, "#172023")
rect((0, 27, W, 82), "#151d20")
for i, name in enumerate(("Fichier", "Modifier", "Affichage", "Aide")):
    text(16 + i * 76, 46, name, SMALL, TEXT, "lm")
line(314, 27, 314, 82)
tabs = [(332, 144, "Accueil agents", False), (486, 184, "Transitions CapCut", True), (680, 118, "Projets", False), (808, 190, "Nouvelle production", False)]
for x, w, name, active in tabs:
    rect((x, 35, x + w, 73), SURFACE_2 if active else SURFACE, ACCENT if active else LINE, 7)
    text(x + 12, 54, name, REG if active else SMALL, TEXT if active else MUTED, "lm")
    text(x + w - 13, 54, "×", SMALL, MUTED, "mm")
line(1018, 27, 1018, 82)
rect((1035, 35, 1152, 73), ACCENT_DARK, None, 17)
text(1094, 54, "Atelier natif", SMALL, ACCENT, "mm")
text(1170, 54, "Outils web", SMALL, MUTED, "lm")
for x in (1272, 1314, 1356, 1398):
    rect((x, 35, x + 34, 73), SURFACE, LINE, 6)
    icon(x + 17, 54, "dock")
line(1444, 27, 1444, 82)
text(1460, 54, "Terminal", SMALL, MUTED, "lm")

# Destination rail.
rect((0, 82, 76, H), RAIL)
line(75, 82, 75, H)
for kind, cy in (("home", 123), ("folder", 184), ("download", 245), ("film", 306), ("history", 367), ("grid", 428)):
    icon(38, cy, kind, ACCENT if kind == "film" else MUTED)
rect((12, 284, 64, 328), SURFACE_2, ACCENT, 8)
icon(38, 306, "film", ACCENT)
line(16, 940, 60, 940)
icon(38, 970, "settings")

# Page header.
text(98, 101, "Transitions CapCut", TITLE)
text(99, 137, "Audite les raccords du brouillon lié, puis prépare une écriture avec précontrôle et confirmation Desktop.", SMALL, MUTED)
rect((1357, 98, 1570, 132), SURFACE_2, LINE, 16)
d.ellipse((1372, 110, 1382, 120), fill=WARNING)
text(1391, 115, "Brouillon non lié", SMALL, WARNING, "lm")

# Project and draft binding, no fabricated project values.
card(96, 165, 306, 295)
label(116, 184, "Cible de l’audit", ACCENT)
text(116, 208, "Projet et brouillon", HEAD)
line(116, 238, 382, 238)
label(116, 252, "PROJECT ID")
text(116, 271, "aucun", SMALL, TEXT)
label(116, 300, "DRAFT ID CAPCUT")
text(116, 319, "aucune liaison", SMALL, TEXT)
line(116, 346, 382, 346)
wrapped(116, 360, "L’audit exige un draftId lié et des titres Studio/CapCut strictement identiques.", 264, SMALL, WARNING, 16)
button(116, 414, 266, "Changer de projet actif…", True, False, 34)

# Audit canvas becomes the focal area; the real empty state has no report or metrics.
card(418, 165, 730, 295)
label(440, 184, "Lecture seule · aucune écriture", ACCENT)
text(440, 208, "Audit du brouillon", HEAD)
rect((440, 242, 1126, 438), BG, LINE, 8)
d.ellipse((738, 267, 790, 319), fill=ACCENT_DARK)
d.ellipse((754, 280, 774, 300), outline=ACCENT, width=2)
line(764, 284, 764, 293, ACCENT, 2)
d.ellipse((763, 296, 765, 298), fill=ACCENT)
text(783, 339, "Aucun audit disponible", HEAD, TEXT, "mm")
text(783, 365, "Sélectionne un projet avec un draftId lié et un titre CapCut exact.", SMALL, MUTED, "mm")
button(663, 390, 240, "Auditer le brouillon lié", False, True, 32)

# Transition templates form becomes a dedicated right-hand authoring workspace.
card(1164, 165, 406, 530)
label(1184, 184, "Séquences locales · 1 à 24 transitions", ACCENT)
text(1184, 208, "Templates de transition", HEAD)
button(1184, 230, 112, "Nouveau template", True, True, 32, TINY)
button(1304, 230, 112, "Importer JSON…", True, False, 32, TINY)
button(1424, 230, 126, "Exporter JSON…", True, False, 32, TINY)
text(1184, 277, "Aucun template personnalisé enregistré sur cet ordinateur.", TINY, MUTED)
line(1184, 302, 1550, 302)
text(1184, 321, "Créer un template", MED)
text(1184, 348, "Nom", TINY, MUTED)
field(1222, 333, 328, "Ex. Rythme doux", 32)
text(1184, 388, "1 / 24 transitions", TINY, SUBTLE)
label(1184, 417, "ÉTAPE 1")
field(1242, 402, 190, "fondu-panneau", 32, True)
button(1442, 402, 108, "Retirer", False, False, 32, TINY)
button(1184, 452, 176, "Ajouter une étape", True, False, 34)
button(1372, 452, 178, "Enregistrer le template", True, True, 34, TINY)
line(1184, 505, 1550, 505)
label(1184, 524, "GARDE D’ÉCRITURE")
wrapped(1184, 545, "Un template prépare le précontrôle; l’application du plan demande ensuite une confirmation Desktop distincte.", 360, TINY, MUTED, 14)
text(1184, 630, "Le brouillon CapCut n’est pas modifié ici.", TINY, SUBTLE)

# Native allowlisted commands remain directly accessible, grouped as an action shelf.
card(96, 478, 1052, 217)
label(116, 497, "Registre natif · sélectionner ouvre le formulaire", ACCENT)
text(116, 520, "Actions CapCut disponibles", HEAD)
text(1130, 522, "Aucune action ne démarre depuis ces raccourcis.", TINY, MUTED, "rm")
actions = [
    "Lister les adaptateurs CapCut",
    "Inspecter un projet CapCut",
    "Préparer une découpe sans écrire",
    "Préparer un retrait de plages",
    "Précontrôler une action de transitions",
    "Appliquer des transitions aux raccords",
    "Retirer toutes les transitions",
    "Restaurer une sauvegarde CapCut",
]
for idx, action in enumerate(actions):
    col, row = idx % 4, idx // 4
    x, y = 116 + col * 251, 543 + row * 57
    rect((x, y, x + 236, y + 45), SURFACE_2, LINE, 6)
    text(x + 12, y + 22, action, SMALL, TEXT, "lm")
text(116, 665, "Les écritures et restaurations nécessitent un précontrôle courant et une confirmation Desktop.", TINY, SUBTLE)

# Project history becomes a bottom operations ledger, preserving its filters and route.
card(96, 712, 1474, 252)
label(116, 731, "Piste d’audit · projet actif", ACCENT)
text(116, 754, "Historique CapCut", HEAD)
field(324, 737, 492, "action, identifiant, statut ou erreur…", 34)
button(828, 737, 100, "Actualiser", True, False, 34)
button(940, 737, 190, "Opérations et résultats ›", True, False, 34)
rect((1160, 737, 1548, 771), SURFACE_2, LINE, 16)
text(1354, 754, "0 opération(s) pour le projet actif", TINY, MUTED, "mm")
line(116, 790, 1550, 790)
rect((116, 813, 1550, 940), BG, LINE, 8)
d.ellipse((760, 837, 793, 870), outline=SUBTLE, width=2)
line(777, 844, 777, 855, SUBTLE, 2)
line(777, 855, 784, 859, SUBTLE, 2)
text(833, 870, "Aucune opération CapCut ne correspond à ce filtre.", MED, TEXT, "mm")
text(833, 896, "Les échecs d’audit restent visibles ici lorsqu’ils sont enregistrés.", TINY, MUTED, "mm")

im.save(OUT)
print(OUT)
