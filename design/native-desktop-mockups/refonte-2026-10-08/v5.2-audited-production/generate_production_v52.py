from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


OUT = Path(__file__).resolve().parent / "native" / "production-data-explainer.png"
W, H = 1920, 1030
FONT_DIR = Path("C:/Windows/Fonts")
REG = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 14)
SMALL = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 12)
TINY = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 10)
MED = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 16)
TITLE = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 27)
HEAD = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 19)

BG = "#101719"
SURFACE = "#171F22"
SURFACE_2 = "#202B2F"
SURFACE_3 = "#263438"
LINE = "#344448"
TEXT = "#ECF1EC"
MUTED = "#A5B3B4"
SUBTLE = "#758689"
ACCENT = "#C6ED72"
ACCENT_DARK = "#28371A"
BLACK = "#0A0E10"

im = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(im)


def rect(box, fill, outline=None, radius=0, width=1):
    d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def text(x, y, value, font=REG, fill=TEXT, anchor=None):
    d.text((x, y), value, font=font, fill=fill, anchor=anchor)


def line(x1, y1, x2, y2, fill=LINE, width=1):
    d.line((x1, y1, x2, y2), fill=fill, width=width)


def button(x, y, w, label, primary=False, h=42):
    fill = ACCENT if primary else SURFACE_3
    stroke = ACCENT if primary else LINE
    fg = BLACK if primary else TEXT
    rect((x, y, x + w, y + h), fill, stroke, 8)
    text(x + w / 2, y + h / 2, label, MED, fg, "mm")


def card(x, y, w, h, fill=SURFACE):
    rect((x, y, x + w, y + h), fill, LINE, 14)


def icon(cx, cy, kind, color=MUTED, scale=1):
    """Draw small shell icons with vectors so the labels do not depend on font glyph coverage."""
    s = scale
    if kind == "home":
        d.line((cx - 9*s, cy - 1*s, cx, cy - 9*s, cx + 9*s, cy - 1*s), fill=color, width=2)
        d.rectangle((cx - 7*s, cy - 2*s, cx + 7*s, cy + 8*s), outline=color, width=2)
        d.rectangle((cx - 1*s, cy + 3*s, cx + 2*s, cy + 8*s), fill=color)
    elif kind == "folder":
        d.line((cx - 9*s, cy - 4*s, cx - 2*s, cy - 4*s, cx + 1*s, cy - 1*s, cx + 9*s, cy - 1*s), fill=color, width=2)
        d.rectangle((cx - 9*s, cy - 3*s, cx + 9*s, cy + 8*s), outline=color, width=2)
    elif kind == "download":
        d.line((cx, cy - 9*s, cx, cy + 4*s), fill=color, width=2)
        d.line((cx - 5*s, cy, cx, cy + 5*s, cx + 5*s, cy), fill=color, width=2)
        d.line((cx - 8*s, cy + 8*s, cx + 8*s, cy + 8*s), fill=color, width=2)
    elif kind == "production":
        d.rectangle((cx - 9*s, cy - 7*s, cx + 9*s, cy + 8*s), outline=color, width=2)
        d.line((cx - 5*s, cy - 4*s, cx - 1*s, cy - 7*s, cx + 3*s, cy - 4*s, cx + 7*s, cy - 7*s), fill=color, width=2)
        d.line((cx - 9*s, cy - 1*s, cx + 9*s, cy - 1*s), fill=color, width=2)
    elif kind == "history":
        d.ellipse((cx - 8*s, cy - 8*s, cx + 8*s, cy + 8*s), outline=color, width=2)
        d.line((cx, cy - 4*s, cx, cy, cx + 4*s, cy + 2*s), fill=color, width=2)
        d.line((cx - 8*s, cy - 8*s, cx - 8*s, cy - 3*s, cx - 3*s, cy - 3*s), fill=color, width=2)
    elif kind == "grid":
        for ox in (-5, 3):
            for oy in (-5, 3):
                d.rectangle((cx + ox*s, cy + oy*s, cx + (ox+4)*s, cy + (oy+4)*s), outline=color, width=2)
    elif kind == "settings":
        d.ellipse((cx - 6*s, cy - 6*s, cx + 6*s, cy + 6*s), outline=color, width=2)
        d.ellipse((cx - 2*s, cy - 2*s, cx + 2*s, cy + 2*s), fill=color)
        for dx, dy in ((0,-10),(0,10),(-10,0),(10,0),(-7,-7),(7,-7),(-7,7),(7,7)):
            d.line((cx + dx*.7*s, cy + dy*.7*s, cx + dx*s, cy + dy*s), fill=color, width=2)
    elif kind == "panes":
        d.rectangle((cx - 8*s, cy - 7*s, cx + 8*s, cy + 7*s), outline=color, width=2)
        d.line((cx, cy - 7*s, cx, cy + 7*s), fill=color, width=2)
    elif kind == "bottom":
        d.rectangle((cx - 8*s, cy - 7*s, cx + 8*s, cy + 7*s), outline=color, width=2)
        d.line((cx - 8*s, cy + 2*s, cx + 8*s, cy + 2*s), fill=color, width=2)
    elif kind == "layout":
        d.rectangle((cx - 8*s, cy - 7*s, cx + 8*s, cy + 7*s), outline=color, width=2)
        d.line((cx - 2*s, cy - 7*s, cx - 2*s, cy + 7*s), fill=color, width=2)
    elif kind == "rightpanel":
        d.rectangle((cx - 8*s, cy - 7*s, cx + 8*s, cy + 7*s), outline=color, width=2)
        d.line((cx + 2*s, cy - 7*s, cx + 2*s, cy + 7*s), fill=color, width=2)
    elif kind == "context":
        d.ellipse((cx - 8*s, cy - 8*s, cx + 8*s, cy + 8*s), outline=color, width=2)
        d.ellipse((cx - 1*s, cy - 4*s, cx + 1*s, cy - 2*s), fill=color)
        d.line((cx, cy, cx, cy + 5*s), fill=color, width=2)
    elif kind == "terminal":
        d.rectangle((cx - 8*s, cy - 7*s, cx + 8*s, cy + 7*s), outline=color, width=2)
        d.line((cx - 5*s, cy - 2*s, cx - 2*s, cy, cx - 5*s, cy + 2*s), fill=color, width=2)
        d.line((cx, cy + 3*s, cx + 5*s, cy + 3*s), fill=color, width=2)
    elif kind == "navigation":
        d.rectangle((cx - 8*s, cy - 7*s, cx + 8*s, cy + 7*s), outline=color, width=2)
        d.line((cx - 3*s, cy - 7*s, cx - 3*s, cy + 7*s), fill=color, width=2)
        for oy in (-3, 2):
            d.line((cx, cy + oy*s, cx + 5*s, cy + oy*s), fill=color, width=1)


# Window chrome and unified command/tab bar.
rect((0, 0, W, 29), "#D6D8D8")
rect((13, 6, 27, 20), ACCENT, None, 4)
text(36, 6, "Track Content Desktop", REG, "#172023")
text(W - 94, 6, "—   □   ×", REG, "#172023")
rect((0, 29, W, 82), "#151D20")
for i, label in enumerate(("Fichier", "Modifier", "Affichage", "Aide")):
    text(20 + i * 88, 47, label, REG, TEXT, "lm")
line(354, 29, 354, 82)
rect((374, 38, 584, 73), SURFACE_2, ACCENT, 8)
text(394, 55, "Nouvelle production", REG, TEXT, "lm")
text(565, 55, "×", SMALL, MUTED, "mm")
rect((594, 38, 733, 73), SURFACE, LINE, 8)
text(614, 55, "Projets", REG, MUTED, "lm")
text(714, 55, "×", SMALL, SUBTLE, "mm")
rect((743, 38, 966, 73), SURFACE, LINE, 8)
text(763, 55, "Nouvelle production (2)", REG, MUTED, "lm")
text(947, 55, "×", SMALL, SUBTLE, "mm")
line(982, 29, 982, 82)
text(1002, 47, "PROJET", TINY, SUBTLE)
text(1002, 62, "Aucun projet actif", SMALL, TEXT)
line(1206, 29, 1206, 82)
rect((1226, 37, 1360, 73), ACCENT_DARK, None, 18)
text(1293, 55, "Atelier natif", SMALL, ACCENT, "mm")
text(1374, 55, "Outils web", SMALL, MUTED, "lm")
for x, kind in ((1456, "rightpanel"), (1498, "context"), (1540, "terminal"), (1582, "navigation")):
    rect((x, 36, x + 34, 74), SURFACE, LINE, 6)
    icon(x + 17, 55, kind, MUTED, .62)
line(1630, 29, 1630, 82)
text(1646, 55, "Panneau bas", SMALL, MUTED, "lm")
rect((1779, 36, 1910, 74), SURFACE, LINE, 7)
text(1844, 55, ">_ Terminal", SMALL, MUTED, "mm")

# Native destination rail, with Nouvelle production selected.
rect((0, 82, 76, H), "#131C1F")
line(75, 82, 75, H)
rail_items = [("home", 125), ("folder", 192), ("download", 258), ("production", 324), ("history", 390), ("grid", 456)]
for kind, cy in rail_items:
    if cy == 324:
        rect((9, cy - 24, 67, cy + 24), ACCENT_DARK, None, 12)
        rect((9, cy - 18, 13, cy + 18), ACCENT, None, 2)
        fg = ACCENT
    else:
        fg = MUTED
    icon(38, cy, kind, fg, .95)
line(16, 495, 60, 495)
rect((9, 512, 67, 565), SURFACE, LINE, 10)
icon(38, 531, "grid", MUTED, .8)
text(38, 551, "MODULES", TINY, SUBTLE, "mm")
line(16, 946, 60, 946)
icon(38, 976, "settings", MUTED, .9)

# Page heading.
left, right = 112, 1884
text(left, 105, "Préparer une production", TITLE)
text(left, 145, "Choisis un profil éditorial et ses règles de ressources avant de construire le plan.", REG, MUTED)
line(left, 178, right, 178)

# Profile chooser: exact catalog options in the actual sorted order.
px, py, pw, ph = left, 199, 398, 712
card(px, py, pw, ph)
text(px + 24, py + 24, "Profil de production", HEAD)
text(px + 24, py + 53, "9 choix du catalogue", SMALL, SUBTLE)
line(px + 20, py + 82, px + pw - 20, py + 82)
profiles = [
    "Explication de données",
    "Présentation d’un produit ou d’un lieu réel",
    "Production hybride",
    "Réaction documentée",
    "Récit documentaire",
    "Récit fictif ou conceptuel",
    "Test comparatif",
    "Transformation avant / après",
    "Tutoriel logiciel",
]
row_y = py + 98
for idx, label in enumerate(profiles):
    y = row_y + idx * 64
    selected = idx == 0
    if selected:
        rect((px + 14, y, px + pw - 14, y + 54), ACCENT_DARK, None, 9)
        rect((px + 14, y + 10, px + 18, y + 44), ACCENT, None, 2)
    text(px + 30, y + 27, f"{idx + 1:02}", SMALL, ACCENT if selected else SUBTLE, "lm")
    wrapped_lines = [label]
    if label == "Présentation d’un produit ou d’un lieu réel":
        wrapped_lines = ["Présentation d’un produit", "ou d’un lieu réel"]
    if label == "Transformation avant / après":
        wrapped_lines = ["Transformation avant / après"]
    if len(wrapped_lines) == 1:
        text(px + 70, y + 27, label, SMALL, TEXT if selected else MUTED, "lm")
    else:
        text(px + 70, y + 12, wrapped_lines[0], SMALL, MUTED, "lm")
        text(px + 70, y + 34, wrapped_lines[1], SMALL, MUTED, "lm")

# Selected recipe summary, matching data-explainer.json.
cx, cy, cw, ch = 534, 199, 1350, 201
card(cx, cy, cw, ch)
text(cx + 26, cy + 22, "PROFIL SÉLECTIONNÉ", TINY, ACCENT)
text(cx + 26, cy + 44, "Explication de données", HEAD)
text(cx + 26, cy + 75, "Explication / décryptage / classement", SMALL, MUTED)
line(cx + 26, cy + 105, cx + cw - 26, cy + 105)
text(cx + 26, cy + 121, "Approche", TINY, SUBTLE)
text(cx + 26, cy + 141, "Données fournies + graphiques calculés par script", SMALL, TEXT)
text(cx + 610, cy + 121, "Règle des ressources", TINY, SUBTLE)
text(cx + 610, cy + 141, "Source(s) de départ à fournir par l’utilisateur", SMALL, TEXT)
text(cx + 26, cy + 173, "Explique une idée ou un phénomène avec des données fournies et des graphiques calculés par script.", SMALL, MUTED)

# Brief fields and required data file.
fy, fh = 422, 223
card(cx, fy, cw, fh)
text(cx + 26, fy + 22, "Brief de production", HEAD)
gap = 24
left_w = 495
right_x = cx + 26 + left_w + gap
right_w = cw - 52 - left_w - gap
text(cx + 26, fy + 63, "Projet", SMALL, MUTED)
rect((cx + 26, fy + 87, cx + 26 + left_w, fy + 132), BG, LINE, 7)
text(cx + 42, fy + 109, "Titre du projet", SMALL, SUBTLE, "lm")
text(right_x, fy + 63, "Résultat attendu", SMALL, MUTED)
rect((right_x, fy + 87, right_x + right_w, fy + 195), BG, LINE, 7)
text(right_x + 16, fy + 109, "Décris ce que le public doit apprendre,", SMALL, SUBTLE)
text(right_x + 16, fy + 132, "comprendre ou voir.", SMALL, SUBTLE)

sy, sh = 667, 148
card(cx, sy, cw, sh)
text(cx + 26, sy + 22, "Sources nécessaires", HEAD)
rect((cx + 26, sy + 61, cx + 116, sy + 90), SURFACE_3, None, 14)
text(cx + 71, sy + 75, "À fournir", TINY, MUTED, "mm")
text(cx + 134, sy + 59, "Fichier de données", SMALL, TEXT)
text(cx + 134, sy + 81, "Fichier local contenant les valeurs à expliquer.", TINY, MUTED)
rect((cx + 134, sy + 100, cx + cw - 26, sy + 136), BG, LINE, 7)
text(cx + 150, sy + 118, "Chemin complet du fichier ou du dossier", SMALL, SUBTLE, "lm")

# In source code this button is a normal enabled egui button; project/input validation occurs on click.
button(cx + 26, 840, 330, "Construire et enregistrer le plan", primary=True)

im.save(OUT, optimize=True)
print(OUT)
