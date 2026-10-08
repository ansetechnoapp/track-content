from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
OUT = ROOT / "native" / "dynamic-text-editorial-studio.png"
OUT.parent.mkdir(parents=True, exist_ok=True)
W, H = 1920, 1030
FONT_DIR = Path("C:/Windows/Fonts")
REG = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 14)
SMALL = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 12)
TINY = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 10)
MED = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 15)
HEAD = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 18)
TITLE = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 28)
PREVIEW_TITLE = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 19)
PREVIEW_TEXT = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 24)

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
PREVIEW_BG = "#111827"

im = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(im)


def rect(box, fill, outline=None, radius=0, width=1):
    d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def text(x, y, value, font=REG, fill=TEXT, anchor=None):
    d.text((x, y), value, font=font, fill=fill, anchor=anchor)


def line(x1, y1, x2, y2, fill=LINE, width=1):
    d.line((x1, y1, x2, y2), fill=fill, width=width)


def card(x, y, w, h, fill=SURFACE):
    rect((x, y, x + w, y + h), fill, LINE, 12)


def label(x, y, value):
    text(x, y, value.upper(), TINY, SUBTLE)


def field(x, y, w, value, h=38, dropdown=False, muted=False):
    rect((x, y, x + w, y + h), BG, LINE, 7)
    text(x + 12, y + h / 2, value, SMALL, MUTED if muted else TEXT, "lm")
    if dropdown:
        d.polygon([(x + w - 20, y + h / 2 - 2), (x + w - 12, y + h / 2 - 2), (x + w - 16, y + h / 2 + 3)], fill=MUTED)


def button(x, y, w, value, enabled=True, primary=False, h=38):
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
    elif kind == "context":
        d.ellipse((cx - 8, cy - 8, cx + 8, cy + 8), outline=color, width=2)
        d.line((cx, cy - 2, cx, cy + 5), fill=color, width=2)
        d.ellipse((cx - 1, cy - 5, cx + 1, cy - 3), fill=color)


# Native desktop chrome, with the v5 rail-based workspace navigation.
rect((0, 0, W, 28), "#d6d8d8")
rect((13, 6, 27, 20), ACCENT, None, 4)
text(36, 6, "Track Content Desktop", REG, "#172023")
text(W - 94, 6, "—   □   ×", REG, "#172023")
rect((0, 28, W, 81), "#151d20")
for i, name in enumerate(("Fichier", "Modifier", "Affichage", "Aide")):
    text(20 + i * 88, 47, name, REG, TEXT, "lm")
line(354, 28, 354, 81)
tabs = [(374, 196, "Texte dynamique", True), (580, 135, "Projets", False), (725, 220, "Nouvelle production", False)]
for x, w, name, active in tabs:
    rect((x, 37, x + w, 72), SURFACE_2 if active else SURFACE, ACCENT if active else LINE, 7)
    text(x + 15, 54, name, REG, TEXT if active else MUTED, "lm")
    text(x + w - 17, 54, "×", SMALL, MUTED, "mm")
line(979, 28, 979, 81)
text(1000, 45, "PROJET", TINY, SUBTLE)
text(1000, 62, "Aucun projet actif", SMALL, TEXT)
line(1204, 28, 1204, 81)
rect((1224, 36, 1358, 73), ACCENT_DARK, None, 18)
text(1291, 54, "Atelier natif", SMALL, ACCENT, "mm")
text(1370, 54, "Outils web", SMALL, MUTED, "lm")
for x, kind in ((1456, "context"), (1498, "board"), (1540, "history"), (1582, "library")):
    rect((x, 36, x + 34, 74), SURFACE, LINE, 6)
    icon(x + 17, 55, kind)
line(1630, 28, 1630, 81)
text(1646, 54, "Panneau bas", SMALL, MUTED, "lm")
rect((1779, 36, 1910, 74), SURFACE, LINE, 7)
text(1844, 55, ">_ Terminal", SMALL, MUTED, "mm")

# Destination rail remains separate from the focused work area.
rect((0, 81, 76, H), RAIL)
line(75, 81, 75, H)
for kind, cy in (("home", 124), ("folder", 190), ("download", 256), ("board", 322), ("history", 388), ("library", 454)):
    icon(38, cy, kind, ACCENT if kind == "library" else MUTED)
if True:
    rect((12, 432, 64, 476), SURFACE_2, ACCENT, 9)
    icon(38, 454, "library", ACCENT)
line(16, 946, 60, 946)
icon(38, 976, "settings", MUTED)

# Editorial header and honest project state.
text(104, 104, "Texte dynamique", TITLE)
text(104, 142, "Cues synchronisés, vérification de la zone sûre, sous-titres SRT et manifeste JSON.", REG, MUTED)
rect((1316, 99, 1884, 159), SURFACE, LINE, 10)
text(1334, 113, "CONTEXTE DU PROJET", TINY, SUBTLE)
text(1334, 139, "projectId : aucun", SMALL, TEXT, "lm")
text(1508, 139, "draftId CapCut : aucune liaison", SMALL, TEXT, "lm")
button(1724, 110, 142, "Changer le projet actif…", enabled=True, h=38)

# Distinct three-pane compositor: author, stage, inspect and deliver.
left_x, left_w = 104, 430
stage_x, stage_w = 550, 648
right_x, right_w = 1214, 670
top = 182

# Text authoring: controls grouped by editing intent, not in a generic two-column form.
card(left_x, top, left_w, 466)
label(left_x + 22, top + 18, "Édition")
text(left_x + 22, top + 42, "Texte et rendu", HEAD)
line(left_x + 22, top + 74, left_x + left_w - 22, top + 74)

label(left_x + 22, top + 92, "Qualité du MP4")
field(left_x + 22, top + 112, left_w - 44, "Aperçu · 540 × 960", dropdown=True)
text(left_x + 22, top + 158, "30 fps  ·  9:16", TINY, MUTED)

label(left_x + 22, top + 189, "Template")
field(left_x + 22, top + 209, left_w - 44, "Sous-titre propre", dropdown=True)
text(left_x + 22, top + 254, "Lecture stable, contraste élevé et mouvement discret.", SMALL, MUTED)

label(left_x + 22, top + 286, "Titre du résultat")
field(left_x + 22, top + 306, left_w - 44, "Sous-titre propre")

label(left_x + 22, top + 354, "Texte à animer")
rect((left_x + 22, top + 374, left_x + left_w - 22, top + 458), BG, LINE, 7)
text(left_x + 34, top + 391, "Voici une idée claire à retenir", SMALL, TEXT)
text(left_x + 34, top + 414, "Maximum 5 000 caractères; jusqu’à 400 cues", TINY, SUBTLE)
text(left_x + left_w - 22, top + 440, "31 / 5 000 caractères", TINY, MUTED, "rm")

card(left_x, 660, left_w, 290)
label(left_x + 22, 678, "Rythme et apparence")
text(left_x + 22, 700, "Réglages de lecture", HEAD)
line(left_x + 22, 732, left_x + left_w - 22, 732)

text(left_x + 22, 750, "Durée (secondes)", SMALL, MUTED)
text(left_x + left_w - 22, 750, "30 s", MED, TEXT, "rm")
line(left_x + 26, 790, left_x + left_w - 26, 790, SURFACE_3, 6)
line(left_x + 26, 790, left_x + 26 + (left_w - 52) * ((30 - 3) / (180 - 3)), 790, ACCENT, 6)
rect((left_x + 26 + (left_w - 52) * ((30 - 3) / (180 - 3)) - 8, 782, left_x + 26 + (left_w - 52) * ((30 - 3) / (180 - 3)) + 8, 798), ACCENT, BG, 8)
text(left_x + 22, 808, "3", TINY, SUBTLE)
text(left_x + left_w - 22, 808, "180", TINY, SUBTLE, "ra")

rect((left_x + 22, 833, left_x + 40, 851), ACCENT, None, 4)
d.line((left_x + 26, 841, left_x + 30, 845, left_x + 37, 837), fill=BLACK, width=2)
text(left_x + 52, 842, "Afficher la barre de progression", SMALL, TEXT, "lm")

line(left_x + 22, 872, left_x + left_w - 22, 872)
text(left_x + 22, 892, "Couleur accent", SMALL, MUTED)
rect((left_x + 22, 911, left_x + 46, 935), ACCENT, LINE, 5)
text(left_x + 58, 923, "#c9f467", SMALL, TEXT, "lm")
text(left_x + left_w - 22, 892, "Zone sûre : lower", SMALL, MUTED, "ra")
text(left_x + left_w - 22, 924, "Maximum 2 ligne(s)", TINY, SUBTLE, "ra")

# Prominent stage for the vertical composition, visually distinct from settings.
card(stage_x, top, stage_w, 768, "#141c1f")
label(stage_x + 24, top + 20, "Scène")
text(stage_x + 24, top + 44, "Aperçu natif · 9:16", HEAD)
rect((stage_x + stage_w - 170, top + 20, stage_x + stage_w - 24, top + 51), SURFACE_2, LINE, 15)
text(stage_x + stage_w - 97, top + 35, "STATIQUE", TINY, MUTED, "mm")
line(stage_x + 24, top + 70, stage_x + stage_w - 24, top + 70)

preview_x = stage_x + (stage_w - 260) // 2
preview_y = top + 105
preview_w, preview_h = 260, 462
rect((preview_x - 7, preview_y - 7, preview_x + preview_w + 7, preview_y + preview_h + 7), "#0d1113", LINE, 25)
rect((preview_x, preview_y, preview_x + preview_w, preview_y + preview_h), PREVIEW_BG, "#3b454d", 21, 2)
text(preview_x + preview_w / 2, preview_y + 342, "Sous-titre propre", PREVIEW_TITLE, ACCENT, "mm")
text(preview_x + preview_w / 2, preview_y + 382, "Voici", PREVIEW_TEXT, "#ffffff", "mm")
rect((preview_x + 39, preview_y + 407, preview_x + preview_w - 39, preview_y + 412), "#3d474c", None, 3)
rect((preview_x + 39, preview_y + 407, preview_x + 39 + (preview_w - 78) * 0.35, preview_y + 412), ACCENT, None, 3)
text(preview_x + preview_w / 2, preview_y + 434, "Aperçu de progression", TINY, MUTED, "mm")

text(stage_x + stage_w / 2, top + 600, "Aperçu statique des réglages", MED, TEXT, "mm")
text(stage_x + stage_w / 2, top + 626, "Le MP4 apparaît après le rendu confirmé.", SMALL, MUTED, "mm")
line(stage_x + 24, top + 658, stage_x + stage_w - 24, top + 658)
text(stage_x + 24, top + 682, "Sous-titre propre", SMALL, TEXT)
text(stage_x + stage_w - 24, top + 682, "30 fps  ·  CapCut éditable", SMALL, MUTED, "rm")

# Inspector column surfaces preflight, synchronised cues and export guards.
card(right_x, top, right_w, 172)
label(right_x + 22, top + 18, "Contrôle")
text(right_x + 22, top + 42, "Précontrôle prêt", HEAD)
rect((right_x + right_w - 142, top + 22, right_x + right_w - 22, top + 51), ACCENT_DARK, None, 15)
text(right_x + right_w - 82, top + 37, "PRÊT", TINY, ACCENT, "mm")
line(right_x + 22, top + 72, right_x + right_w - 22, top + 72)
text(right_x + 22, top + 96, "6 mot(s)", MED, TEXT)
text(right_x + 151, top + 96, "environ 1 ligne", MED, TEXT)
text(right_x + right_w - 22, top + 96, "30 seconde(s)", MED, TEXT, "ra")
text(right_x + 22, top + 133, "Le domaine garde la limite de durée et la distribution des mots du module web.", TINY, MUTED)

card(right_x, 370, right_w, 68)
text(right_x + 22, 404, "Cues synchronisés · 6 mot(s)", MED, TEXT, "lm")
text(right_x + right_w - 22, 404, "›", MED, MUTED, "rm")

card(right_x, 450, right_w, 244)
label(right_x + 22, 468, "Exports")
text(right_x + 22, 492, "Sous-titres et manifeste", HEAD)
line(right_x + 22, 524, right_x + right_w - 22, 524)
button(right_x + 22, 540, 190, "Copier le SRT", True, h=36)
button(right_x + 222, 540, right_w - 244, "Copier le manifeste JSON", True, h=36)
button(right_x + 22, 590, right_w - 44, "Enregistrer SRT + manifeste dans les résultats", False, h=38)
button(right_x + 22, 640, right_w - 44, "Créer la demande et préparer le précontrôle du MP4", False, primary=True, h=38)

card(right_x, 706, right_w, 244)
label(right_x + 22, 724, "Rendu")
text(right_x + 22, 748, "Rendu MP4", HEAD)
line(right_x + 22, 780, right_x + right_w - 22, 780)
text(right_x + 22, 800, "La demande de rendu sera créée depuis le draft courant", SMALL, TEXT)
text(right_x + 22, 821, "et son projectId natif.", SMALL, TEXT)
text(right_x + 22, 855, "Le rendu final demande une confirmation Desktop et le bail partagé", TINY, MUTED)
text(right_x + 22, 874, "heavy-render. Les seuils de disque et de ressources sont des", TINY, MUTED)
text(right_x + 22, 893, "estimations; aucun pic matériel n’est encore mesuré.", TINY, MUTED)
text(right_x + 22, 926, "Aucun projet actif · les actions de rendu restent désactivées", TINY, SUBTLE)

im.save(OUT, optimize=True)
print(OUT)
