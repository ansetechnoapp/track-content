from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
OUT = ROOT / "native" / "speech-review-desk.png"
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
ERROR = "#ff8178"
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


# Shared native chrome; React pages are not part of this proposal.
rect((0, 0, W, 28), "#d6d8d8")
rect((13, 6, 27, 20), ACCENT, None, 4)
text(36, 6, "Track Content Desktop", REG, "#172023")
text(W - 94, 6, "—   □   ×", REG, "#172023")
rect((0, 28, W, 81), "#151d20")
for i, name in enumerate(("Fichier", "Modifier", "Affichage", "Aide")):
    text(20 + i * 88, 47, name, REG, TEXT, "lm")
line(354, 28, 354, 81)
tabs = [(374, 212, "Paroles et transcription", True), (596, 135, "Projets", False), (741, 220, "Nouvelle production", False)]
for x, w, name, active in tabs:
    rect((x, 37, x + w, 72), SURFACE_2 if active else SURFACE, ACCENT if active else LINE, 7)
    text(x + 15, 54, name, REG, TEXT if active else MUTED, "lm")
    text(x + w - 17, 54, "×", SMALL, MUTED, "mm")
line(980, 28, 980, 81)
text(1000, 45, "PROJET", TINY, SUBTLE)
text(1000, 62, "Aucun projet actif", SMALL, TEXT)
line(1204, 28, 1204, 81)
rect((1224, 36, 1358, 73), ACCENT_DARK, None, 18)
text(1291, 54, "Atelier natif", SMALL, ACCENT, "mm")
text(1370, 54, "Outils web", SMALL, MUTED, "lm")
for x, kind in ((1456, "rightpanel"), (1498, "context"), (1540, "terminal"), (1582, "navigation")):
    rect((x, 36, x + 34, 74), SURFACE, LINE, 6)
    icon(x + 17, 55, kind)
line(1630, 28, 1630, 81)
text(1646, 54, "Panneau bas", SMALL, MUTED, "lm")
rect((1779, 36, 1910, 74), SURFACE, LINE, 7)
text(1844, 55, ">_ Terminal", SMALL, MUTED, "mm")

# Icon-only destination rail from the native shell direction.
rect((0, 81, 76, H), RAIL)
line(75, 81, 75, H)
for kind, cy in (("home", 124), ("folder", 190), ("download", 256), ("board", 322), ("history", 388), ("library", 454)):
    icon(38, cy, kind, ACCENT if kind == "library" else MUTED)
rect((12, 432, 64, 476), SURFACE_2, ACCENT, 9)
icon(38, 454, "library", ACCENT)
line(16, 946, 60, 946)
icon(38, 976, "settings", MUTED)

# Header and three distinct work lanes.
text(104, 104, "Paroles et transcription", TITLE)
text(104, 142, "Choisis une vidéo du brouillon lié, précontrôle le moteur local, analyse les paroles puis révise chaque plage avant d’enregistrer les résultats.", SMALL, MUTED)
left, lw = 104, 342
center, cw = 464, 768
right, rw = 1248, 636
top = 182

# Source lane: the relationship and video inventory are adjacent.
card(left, top, lw, 148)
label(left + 20, top + 17, "Contexte explicite")
text(left + 20, top + 48, "projectId : aucun", SMALL, TEXT)
text(left + 20, top + 72, "draftId : aucune liaison", SMALL, TEXT)
button(left + 20, top + 98, lw - 40, "Changer le projet actif…", True, h=34)

card(left, 346, lw, 244)
label(left + 20, 364, "Source CapCut")
text(left + 20, 388, "Vidéos du projet CapCut lié · 0", MED, TEXT)
button(left + 20, 414, lw - 40, "Actualiser les vidéos CapCut liées", True, h=34)
line(left + 20, 463, left + lw - 20, 463)
wrapped_text(left + 20, 480, "Actualise les vidéos pour charger les sources du brouillon lié. Aucune vidéo externe n’est acceptée par cette analyse.", lw - 40, TINY, MUTED, 15)

card(left, 604, lw, 98)
label(left + 20, 622, "Copie locale de la vidéo pour la revue")
text(left + 20, 658, "pas encore créée", MED, MUTED)

# Analysis controls and review queue occupy the main canvas.
card(center, top, cw, 82)
button(center + 16, top + 20, 157, "Précontrôler l’analyse", False, h=40)
button(center + 181, top + 20, 228, "Préparer le lancement de l’analyse", False, h=40)
button(center + 417, top + 20, 226, "Importer une analyse JSON…", True, h=40)

card(center, 278, cw, 140)
label(center + 18, 296, "Paramètres de revue")
text(center + 18, 320, "Sensibilité", MED, TEXT)
for idx, (name, width) in enumerate((("prudent", 102), ("normal", 102), ("agressif", 102))):
    x = center + 132 + idx * 110
    selected = name == "normal"
    rect((x, 307, x + width, 341), ACCENT_DARK if selected else SURFACE_2, ACCENT if selected else LINE, 16)
    text(x + width / 2, 324, name, SMALL, ACCENT if selected else MUTED, "mm")
rect((center + 18, 357, center + 36, 375), ACCENT, None, 4)
d.line((center + 22, 365, center + 26, 369, center + 33, 361), fill=BLACK, width=2)
text(center + 48, 366, "Conserver les segments ambigus", SMALL, TEXT, "lm")
rect((center + 368, 357, center + 386, 375), ACCENT, None, 4)
d.line((center + 372, 365, center + 376, 369, center + 383, 361), fill=BLACK, width=2)
text(center + 398, 366, "Fusionner les silences courts", SMALL, TEXT, "lm")
text(center + 18, 401, "Les réglages s’appliquent au prochain précontrôle et à l’analyse. Le rapport importé reste distinct de l’analyse locale.", TINY, MUTED)

card(center, 434, cw, 333)
label(center + 18, 452, "Revue des segments")
text(center + 18, 476, "Réviser chaque plage", HEAD)
text(center + cw - 18, 478, "0 segment", TINY, SUBTLE, "ra")
line(center + 18, 508, center + cw - 18, 508)
text(center + 18, 528, "Rechercher dans les segments", SMALL, MUTED)
rect((center + 225, 514, center + cw - 18, 548), BG, LINE, 6)
line(center + 18, 568, center + cw - 18, 568)
columns = [("Début s", 18), ("Fin s", 104), ("Décision", 190), ("Contexte visuel", 286), ("Image", 424), ("Confiance", 493), ("Texte / motif", 584)]
for value, dx in columns:
    text(center + dx, 588, value, TINY, MUTED)
line(center + 18, 613, center + cw - 18, 613)
# No rows are fabricated: the current review contains an empty segment vector.

card(center, 783, cw, 139)
label(center + 18, 801, "Contexte visuel du segment")
wrapped_text(center + 18, 832, "Dans le tableau, choisis « Voir » sur un segment pour afficher l’image correspondante de la vidéo liée.", cw - 36, SMALL, MUTED, 17)

# Right inspector: exact blocker list first, then provenance and output actions.
card(right, top, rw, 270)
label(right + 20, top + 17, "Précontrôle local")
text(right + 20, top + 42, "Précontrôle bloquant", HEAD, ERROR)
line(right + 20, top + 72, right + rw - 20, top + 72)
text(right + 20, top + 92, "0.000 s · 0 segment(s) à retirer · 0 à conserver · 0.000 s préparées", TINY, MUTED)
blockers = [
    "Le projet actif, le brouillon lié ou sa révision ne correspond pas au contexte importé.",
    "Un projectId natif explicite de 150 caractères maximum est obligatoire.",
    "Un draftId CapCut lié au projet, limité à 200 caractères, est obligatoire.",
    "La révision attendue doit être positive.",
    "La durée de la source doit être comprise entre 0 et 86 400 secondes.",
    "Le fichier vidéo source doit exister, rester accessible et son chemin ne pas dépasser 32 768 caractères.",
]
yy = top + 119
for message in blockers:
    rows = wrap(message, TINY, rw - 52)
    for idx, row in enumerate(rows):
        text(right + 20, yy + idx * 13, row, TINY, ERROR)
    yy += max(20, len(rows) * 13 + 4)

card(right, 466, rw, 130)
label(right + 20, 484, "Empreinte et action")
text(right + 20, 508, "SHA-256 source : absente", SMALL, TEXT)
text(right + 20, 532, "Une empreinte fournie est recalculée sur la vidéo avant l’enregistrement.", TINY, MUTED)
text(right + 20, 550, "Cette revue n’écrit jamais dans le brouillon CapCut.", TINY, MUTED)
text(right + 20, 575, "Le rapport ne fournit pas d’empreinte source; le fichier sélectionné ne peut pas être comparé à la source analysée.", TINY, WARNING)

card(right, 612, rw, 184)
label(right + 20, 629, "Exports et demande CLI")
button(right + 20, 652, 286, "Copier le rapport JSON", True, h=32)
button(right + 316, 652, 300, "Copier le plan Markdown", True, h=32)
button(right + 20, 692, 286, "Télécharger le rapport de revue…", True, h=32)
button(right + 316, 692, 300, "Enregistrer la revue dans Opérations et résultats", False, h=32)
button(right + 20, 732, 286, "Copier la demande CLI JSON", True, h=32)
button(right + 316, 732, 300, "Enregistrer la demande CLI…", True, h=32)
text(right + 20, 778, "La revue sauvegardée exige un projet valide et un précontrôle prêt.", TINY, SUBTLE)

card(right, 812, rw, 190)
label(right + 20, 829, "Copie CapCut")
text(right + 20, 853, "Séparer sur une copie CapCut", MED, TEXT)
text(right + 20, 878, "Desktop précontrôlera le titre exact et appliquera trois pistes sur une copie.", TINY, MUTED)
text(right + 20, 894, "Le brouillon source reste intact; la liaison change après validation du rapport.", TINY, MUTED)
button(right + 20, 918, rw - 40, "Préparer la copie et le précontrôle CapCut", False, primary=True, h=32)
text(right + 20, 960, "Une liaison exacte, une revue valide, une analyse récente, un mediaId et son SHA-256 sont requis.", TINY, MUTED)

im.save(OUT, optimize=True)
print(OUT)
