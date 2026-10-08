from pathlib import Path
import json
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent
OUT = ROOT / "native"
OUT.mkdir(parents=True, exist_ok=True)
CATALOG = json.loads((ROOT.parents[3] / "native" / "track-content-desktop" / "resources" / "motion-catalog.v1.json").read_text(encoding="utf-8"))
W, H = 1600, 1000
FONT = Path("C:/Windows/Fonts")
REG = ImageFont.truetype(str(FONT / "segoeui.ttf"), 13)
SMALL = ImageFont.truetype(str(FONT / "segoeui.ttf"), 11)
TINY = ImageFont.truetype(str(FONT / "segoeui.ttf"), 10)
MICRO = ImageFont.truetype(str(FONT / "segoeui.ttf"), 9)
MED = ImageFont.truetype(str(FONT / "seguisb.ttf"), 14)
HEAD = ImageFont.truetype(str(FONT / "seguisb.ttf"), 18)
TITLE = ImageFont.truetype(str(FONT / "seguisb.ttf"), 26)
EMOJI = ImageFont.truetype(str(FONT / "seguiemj.ttf"), 16)

BG = "#0b101b"
TOP = "#111a29"
RAIL = "#121b29"
PANEL = "#151f2e"
CARD = "#1a2636"
CARD_2 = "#202f42"
LINE = "#35465a"
TEXT = "#edf3f8"
MUTED = "#b6c1cd"
SUBTLE = "#8695a5"
TEAL = "#67d7c6"
TEAL_DARK = "#173b3a"
BLUE = "#8db9ff"
BLUE_DARK = "#213a5b"
AMBER = "#f0c078"
AMBER_DARK = "#443722"
RED = "#ff9389"
BLACK = "#080d14"

HOUSE = {
    "eyebrow": "PROJET MAISON · 5 S",
    "headline": "UNE MAISON / QUI BOUGE.",
    "support": "De l'idée à la visite, en un mouvement.",
    "label": "TRAJECTOIRE 01",
    "character": "👩",
    "duration": "5,0 s",
    "style": "1 / 6",
    "palette": "Spectrum",
    "font": "Space Grotesk",
    "background_mode": "gradient",
    "background": "#080a12",
    "accent": "#ff385c",
    "secondary": "#00d4ff",
    "animation": "smooth",
    "intensity": "72 %",
    "format": "9:16",
}


class Canvas:
    def __init__(self):
        self.im = Image.new("RGB", (W, H), BG)
        self.d = ImageDraw.Draw(self.im)

    def rect(self, box, fill, outline=None, radius=0, width=1):
        self.d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)

    def line(self, coords, fill=LINE, width=1):
        self.d.line(coords, fill=fill, width=width)

    def text(self, x, y, value, font=REG, fill=TEXT, anchor=None):
        self.d.text((x, y), value, font=font, fill=fill, anchor=anchor)

    def label(self, x, y, value, fill=SUBTLE):
        self.text(x, y, value.upper(), MICRO, fill)

    def wrap(self, x, y, value, max_width, font=REG, fill=TEXT, spacing=4):
        words = value.split()
        lines, current = [], ""
        for word in words:
            candidate = f"{current} {word}".strip()
            if self.d.textbbox((0, 0), candidate, font=font)[2] <= max_width or not current:
                current = candidate
            else:
                lines.append(current)
                current = word
        if current:
            lines.append(current)
        for index, line in enumerate(lines):
            self.text(x, y + index * (font.size + spacing), line, font, fill)
        return y + len(lines) * (font.size + spacing)

    def card(self, x, y, w, h, fill=CARD, radius=10, outline=LINE):
        self.rect((x, y, x + w, y + h), fill, outline, radius)

    def badge(self, x, y, w, value, fg=TEAL, fill=TEAL_DARK, h=22):
        self.rect((x, y, x + w, y + h), fill, None, h // 2)
        self.text(x + w / 2, y + h / 2, value, MICRO, fg, "mm")

    def button(self, x, y, w, value, h=32, primary=False, disabled=False, font=SMALL):
        if disabled:
            fill, stroke, fg = BLACK, LINE, SUBTLE
        elif primary:
            fill, stroke, fg = TEAL, TEAL, BLACK
        else:
            fill, stroke, fg = CARD_2, LINE, TEXT
        self.rect((x, y, x + w, y + h), fill, stroke, 5)
        self.text(x + w / 2, y + h / 2, value, font, fg, "mm")

    def field(self, x, y, w, label, value, placeholder=False, h=40):
        self.label(x, y, label)
        self.rect((x, y + 15, x + w, y + h), BLACK, LINE, 5)
        self.text(x + 10, y + 15 + (h - 15) / 2, value, SMALL, SUBTLE if placeholder else TEXT, "lm")


def icon(c, x, y, name, color=MUTED):
    d = c.d
    if name == "home":
        d.line((x - 8, y, x, y - 7, x + 8, y), fill=color, width=2)
        d.rectangle((x - 5, y, x + 5, y + 7), outline=color, width=2)
    elif name == "folder":
        d.line((x - 8, y - 4, x - 1, y - 4, x + 2, y - 1, x + 8, y - 1), fill=color, width=2)
        d.rectangle((x - 8, y - 1, x + 8, y + 6), outline=color, width=2)
    elif name == "download":
        d.line((x, y - 7, x, y + 3, x - 4, y - 1), fill=color, width=2)
        d.line((x, y + 3, x + 4, y - 1), fill=color, width=2)
        d.line((x - 7, y + 7, x + 7, y + 7), fill=color, width=2)
    elif name == "film":
        d.rounded_rectangle((x - 8, y - 6, x + 8, y + 6), radius=2, outline=color, width=2)
        d.line((x - 4, y - 6, x - 4, y + 6), fill=color, width=1)
        d.line((x + 4, y - 6, x + 4, y + 6), fill=color, width=1)
    elif name == "history":
        d.ellipse((x - 7, y - 7, x + 7, y + 7), outline=color, width=2)
        d.line((x, y - 4, x, y, x + 4, y + 2), fill=color, width=2)
    elif name == "grid":
        for ox in (-5, 2):
            for oy in (-5, 2):
                d.rectangle((x + ox, y + oy, x + ox + 3, y + oy + 3), outline=color, width=1)
    elif name == "gear":
        d.ellipse((x - 7, y - 7, x + 7, y + 7), outline=color, width=2)
        d.ellipse((x - 2, y - 2, x + 2, y + 2), fill=color)
    elif name == "browser":
        d.ellipse((x - 7, y - 7, x + 7, y + 7), outline=color, width=2)
        d.line((x - 6, y, x + 6, y), fill=color, width=1)
        d.arc((x - 4, y - 7, x + 4, y + 7), 270, 90, fill=color, width=1)
        d.arc((x - 4, y - 7, x + 4, y + 7), 90, 270, fill=color, width=1)


def shell(c, active=True):
    # Proposed native shell: primary destinations are readable in one rail;
    # the duplicate fixed module sidebar is replaced by the editor's own library.
    c.rect((0, 0, W, 27), "#d7dee7")
    c.rect((11, 6, 26, 21), TEAL, None, 3)
    c.text(36, 6, "Track Content Desktop", SMALL, "#172338")
    c.text(W - 90, 6, "—   □   ×", SMALL, "#172338")
    c.rect((0, 27, W, 77), TOP)
    c.line((0, 76, W, 76), LINE)
    for i, name in enumerate(("Fichier", "Modifier", "Affichage", "Aide")):
        c.text(16 + i * 73, 52, name, SMALL, TEXT, "lm")
    c.line((315, 37, 315, 66), LINE)
    c.badge(326, 39, 113, "Atelier natif", TEAL, TEAL_DARK, 25)
    c.button(449, 36, 104, "Outils web", h=31, font=TINY)
    c.button(970, 36, 116, "Infos projet", h=31, font=TINY)
    c.button(1094, 36, 96, "Navigateur", h=31, font=TINY)
    c.button(1204, 36, 142, "Panneau bas", h=31, font=TINY)
    c.button(1372, 36, 205, ">_  Terminal", h=31, font=TINY)
    c.rect((0, 77, 78, H), RAIL)
    c.line((77, 77, 77, H), LINE)
    nav = [("home", "Accueil", 122), ("folder", "Projets", 180), ("download", "Import", 238),
           ("film", "Production", 296), ("history", "Opérations", 354), ("browser", "Sites", 412),
           ("grid", "Modules", 470)]
    for name, label, y in nav:
        selected = name == "grid"
        if selected:
            c.rect((8, y - 24, 70, y + 24), CARD_2, TEAL, 9, 1)
        icon(c, 39, y - 6, name, TEAL if selected else MUTED)
        c.text(39, y + 14, label, MICRO, TEAL if selected else MUTED, "mm")
    c.line((17, 519, 61, 519), LINE)
    icon(c, 39, 551, "gear", MUTED)
    c.text(39, 571, "Réglages", MICRO, MUTED, "mm")


def page_header(c, state, active=True):
    c.label(101, 93, "Atelier natif   /   Animation   /   Motion", TEAL)
    c.text(101, 111, "Motion Studio", TITLE)
    c.text(102, 146, "Bibliothèque de séquences, aperçu de composition et réglages du brouillon.", SMALL, MUTED)
    if active:
        c.text(765, 118, "Diagnostic natif — fixture synthétique", TINY, TEXT)
        c.text(765, 139, "projectId gui-fixture  ·  draftId GUI-FIXTURE-DRAFT  ·  révision 1", MICRO, MUTED)
    c.button(1272, 92, 306, "Ouvrir les 123 templates vidéo HyperFrames  ›", h=34, font=TINY)
    if not active:
        return
    # Compact action ribbon: controls already present in Motion's owner.
    c.rect((98, 169, 1578, 212), PANEL, LINE, 8)
    c.text(114, 190, "ÉDITEUR DE SÉQUENCE", MICRO, TEAL, "lm")
    c.line((275, 177, 275, 204), LINE)
    c.text(293, 190, "Format", TINY, MUTED, "lm")
    c.rect((337, 176, 420, 204), BLACK, LINE, 5)
    c.text(378, 190, HOUSE["format"] if state != "empty" else "9:16", SMALL, TEXT, "mm")
    c.line((434, 188, 438, 192, 442, 188), MUTED, 1)
    c.button(471, 176, 192, "Importer une configuration", h=28, font=TINY)
    c.button(671, 176, 192, "Exporter la configuration", h=28, font=TINY)
    can_export = state == "house"
    c.button(1340, 175, 222, "Préparer un rendu WebM…", h=30, primary=can_export, disabled=not can_export, font=TINY)
    c.text(879, 190, "53 séquences  ·  brouillon isolé par projectId  ·  médias stockés dans Desktop", TINY, SUBTLE, "lm")


def sequence_library(c, selected=None):
    x, y, w, h = 99, 224, 280, 592
    c.card(x, y, w, h, PANEL, 12)
    c.label(x + 18, y + 17, "Bibliothèque", TEAL)
    c.text(x + 18, y + 37, "Séquences", HEAD)
    c.badge(x + w - 65, y + 39, 45, "53", MUTED, CARD_2)
    c.rect((x + 16, y + 69, x + w - 16, y + 104), BLACK, LINE, 6)
    c.text(x + 29, y + 87, "Rechercher une animation", SMALL, SUBTLE, "lm")
    c.button(x + 16, y + 115, w - 32, "Preset pro · Maison 5 s", h=32, primary=selected in ("house", "house-5s-pro"), font=TINY)
    groups = []
    for item in CATALOG["sequences"]:
        if item["family"] not in [name for name, _ in groups]:
            groups.append((item["family"], []))
        next(group[1] for group in groups if group[0] == item["family"]).append(item)
    groups.sort(key=lambda entry: entry[0].casefold())
    yy = y + 160
    for family, items in groups:
        if yy > y + h - 62:
            break
        c.label(x + 18, yy, family)
        yy += 21
        for item in items[:2]:
            if yy > y + h - 45:
                break
            active = item["key"] == selected or (selected == "house" and item["key"] == "house-5s-pro")
            if active:
                c.rect((x + 12, yy - 3, x + w - 12, yy + 35), CARD_2, TEAL, 6)
            c.text(x + 24, yy + 5, item["title"], SMALL, TEXT if active else MUTED, "lm")
            c.text(x + w - 24, yy + 5, f"{item['duration']:.1f}s", MICRO, SUBTLE, "rm")
            yy += 39
        yy += 3
    c.line((x + 16, y + h - 42, x + w - 16, y + h - 42), LINE)
    c.text(x + 18, y + h - 22, "Familles triées · liste défilante", MICRO, SUBTLE, "lm")


def canvas_stage(c, selected=False):
    x, y, w, h = 393, 224, 694, 592
    c.card(x, y, w, h, PANEL, 12)
    c.label(x + 20, y + 17, "Scène active", TEAL)
    if selected:
        c.text(x + 20, y + 37, "Maison · 5 s pro", HEAD)
        c.badge(x + w - 148, y + 35, 128, "PRÉVISUALISATION", BLUE, BLUE_DARK)
        c.text(x + 20, y + 67, "Format 9:16  ·  style 1/6  ·  mouvement smooth  ·  intensité 72 %", TINY, MUTED)
    else:
        c.text(x + 20, y + 37, "Aucune séquence sélectionnée", HEAD)
        c.text(x + 20, y + 67, "Choisis une animation dans la bibliothèque pour afficher son aperçu.", TINY, MUTED)
    # Proposed preview follows the user's selected canvas ratio. Current egui painter is fixed to 16:9.
    cw, ch = 238, 422
    cx = x + (w - cw) // 2
    cy = y + 104
    if selected:
        c.rect((cx, cy, cx + cw, cy + ch), "#080a12", "#394858", 10, 1)
        c.d.ellipse((cx + 9, cy + 300, cx + 103, cy + 394), fill="#34101b")
        c.d.ellipse((cx + 132, cy + 22, cx + 226, cy + 116), fill="#082a35")
        c.text(cx + cw / 2, cy + ch * .39, HOUSE["eyebrow"], MICRO, HOUSE["accent"], "mm")
        c.text(cx + cw / 2, cy + ch * .48, "UNE MAISON /", MED, TEXT, "mm")
        c.text(cx + cw / 2, cy + ch * .54, "QUI BOUGE.", MED, TEXT, "mm")
        c.wrap(cx + 26, cy + ch * .61, HOUSE["support"], cw - 52, SMALL, "#b6bbc9", 3)
        c.text(cx + cw - 10, cy + ch - 10, "house-5s-pro  ·  style 1/6", MICRO, "#8b94a5", "rd")
    else:
        c.rect((cx, cy, cx + cw, cy + ch), BLACK, LINE, 10)
        c.rect((cx + 16, cy + 16, cx + cw - 16, cy + ch - 16), BG, "#253449", 7)
        c.text(cx + cw / 2, cy + ch / 2 - 20, "✦", TITLE, TEAL, "mm")
        c.text(cx + cw / 2, cy + ch / 2 + 20, "Zone d’aperçu", MED, MUTED, "mm")
        c.text(cx + cw / 2, cy + ch / 2 + 44, "Aucune séquence · aucun média", MICRO, SUBTLE, "mm")
    controls_y = y + h - 53
    c.line((x + 20, controls_y - 14, x + w - 20, controls_y - 14), LINE)
    if selected:
        c.button(x + 22, controls_y, 147, "Lire / rejouer", h=30, font=TINY)
        c.rect((x + 183, controls_y + 5, x + w - 155, controls_y + 25), BLACK, LINE, 9)
        c.text(x + 194, controls_y + 15, "0.0 s", MICRO, SUBTLE, "lm")
        c.text(x + w - 22, controls_y + 15, "5.0 s", MICRO, MUTED, "rm")
    else:
        c.text(x + 22, controls_y + 15, "La lecture devient disponible après sélection d’une séquence.", MICRO, SUBTLE, "lm")


def inspector_empty(c):
    x, y, w, h = 1102, 224, 476, 592
    c.card(x, y, w, h, PANEL, 12)
    c.label(x + 20, y + 17, "Inspecteur", TEAL)
    c.text(x + 20, y + 37, "Réglages de scène", HEAD)
    for i, (label, chosen) in enumerate((("Contenu", True), ("Style", False), ("Médias", False))):
        xx = x + 20 + i * 118
        c.rect((xx, y + 72, xx + 108, y + 101), CARD_2 if chosen else PANEL, TEAL if chosen else LINE, 6)
        c.text(xx + 54, y + 86, label, TINY, TEAL if chosen else MUTED, "mm")
    c.rect((x + 24, y + 151, x + w - 24, y + 316), BLACK, LINE, 10)
    c.text(x + w / 2, y + 210, "Aucun réglage à éditer", MED, MUTED, "mm")
    c.wrap(x + 68, y + 238, "Sélectionne une séquence pour afficher ses champs de texte, son style et ses médias.", w - 136, TINY, SUBTLE, 4)
    c.line((x + 22, y + 342, x + w - 22, y + 342), LINE)
    c.label(x + 24, y + 363, "Format de sortie", SUBTLE)
    for i, label in enumerate(("16:9", "1:1", "9:16")):
        xx = x + 24 + i * 134
        active = label == "9:16"
        c.rect((xx, y + 389, xx + 120, y + 427), CARD_2 if active else BLACK, TEAL if active else LINE, 7)
        c.text(xx + 60, y + 408, label, SMALL, TEAL if active else MUTED, "mm")
    c.label(x + 24, y + 463, "Données du projet", SUBTLE)
    c.text(x + 24, y + 487, "projectId  gui-fixture", SMALL, TEXT)
    c.text(x + 24, y + 509, "draftId  GUI-FIXTURE-DRAFT", SMALL, TEXT)
    c.text(x + 24, y + 545, "Révision 1  ·  aucun média Motion", MICRO, MUTED)


def inspector_content(c):
    x, y, w, h = 1102, 224, 476, 592
    c.card(x, y, w, h, PANEL, 12)
    c.label(x + 20, y + 17, "Inspecteur", TEAL)
    c.text(x + 20, y + 37, "Maison · contenu", HEAD)
    for i, (label, chosen) in enumerate((("Contenu", True), ("Style", False), ("Médias", False))):
        xx = x + 20 + i * 118
        c.rect((xx, y + 72, xx + 108, y + 101), CARD_2 if chosen else PANEL, TEAL if chosen else LINE, 6)
        c.text(xx + 54, y + 86, label, TINY, TEAL if chosen else MUTED, "mm")
    c.field(x + 24, y + 125, w - 48, "Surtitre", HOUSE["eyebrow"])
    c.field(x + 24, y + 175, w - 48, "Titre principal", HOUSE["headline"])
    c.label(x + 24, y + 225, "Sous-titre")
    c.rect((x + 24, y + 240, x + w - 24, y + 304), BLACK, LINE, 5)
    c.wrap(x + 34, y + 250, HOUSE["support"], w - 68, SMALL, TEXT, 3)
    c.field(x + 24, y + 320, w - 48, "Badge de scène", HOUSE["label"])
    c.label(x + 24, y + 370, "Personnage · emoji ou nom")
    c.rect((x + 24, y + 385, x + w - 24, y + 410), BLACK, LINE, 5)
    c.d.text((x + 34, y + 389), HOUSE["character"], font=EMOJI, fill=TEXT)
    c.line((x + 24, y + 425, x + w - 24, y + 425), LINE)
    c.label(x + 24, y + 446, "Médias · aucun fichier associé", SUBTLE)
    c.button(x + 24, y + 472, 205, "Choisir vidéo réelle (5 s)", h=31, font=TINY)
    c.button(x + 238, y + 472, 206, "Ajouter une image", h=31, font=TINY)
    c.button(x + 24, y + 515, 205, "Ajouter une piste audio", h=31, font=TINY)
    c.text(x + 238, y + 531, "Médias importés dans Desktop · SHA-256", MICRO, SUBTLE, "lm")


def inspector_style(c):
    x, y, w, h = 1102, 224, 476, 592
    c.card(x, y, w, h, PANEL, 12)
    c.label(x + 20, y + 17, "Inspecteur", TEAL)
    c.text(x + 20, y + 37, "Maison · style & timing", HEAD)
    for i, (label, chosen) in enumerate((("Contenu", False), ("Style", True), ("Médias", False))):
        xx = x + 20 + i * 118
        c.rect((xx, y + 72, xx + 108, y + 101), CARD_2 if chosen else PANEL, TEAL if chosen else LINE, 6)
        c.text(xx + 54, y + 86, label, TINY, TEAL if chosen else MUTED, "mm")
    c.label(x + 24, y + 123, "Variante")
    for i in range(6):
        xx = x + 24 + i * 67
        active = i == 0
        c.rect((xx, y + 144, xx + 54, y + 177), CARD_2 if active else BLACK, TEAL if active else LINE, 6)
        c.text(xx + 27, y + 160, str(i + 1), SMALL, TEAL if active else MUTED, "mm")
    c.field(x + 24, y + 192, 202, "Palette", HOUSE["palette"])
    c.field(x + 242, y + 192, 202, "Police", HOUSE["font"])
    c.field(x + 24, y + 242, 202, "Fond", HOUSE["background_mode"])
    c.field(x + 242, y + 242, 202, "Animation", HOUSE["animation"])
    c.label(x + 24, y + 300, "Couleurs personnalisées")
    for i, (title, color) in enumerate((("Fond", HOUSE["background"]), ("Accent", HOUSE["accent"]), ("Secondaire", HOUSE["secondary"]))):
        yy = y + 324 + i * 42
        c.rect((x + 24, yy, x + 68, yy + 27), color, LINE, 5)
        c.text(x + 80, yy + 14, title, SMALL, MUTED, "lm")
        c.text(x + w - 24, yy + 14, color.upper(), TINY, TEXT, "rm")
    c.label(x + 24, y + 462, "Timing")
    c.text(x + 24, y + 485, "Durée", SMALL, MUTED)
    c.rect((x + 142, y + 484, x + w - 24, y + 494), BLACK, LINE, 5)
    c.rect((x + 142, y + 484, x + 142 + (w - 190) * .57, y + 494), TEAL, None, 5)
    c.text(x + w - 24, y + 487, HOUSE["duration"], SMALL, TEXT, "rm")
    c.text(x + 24, y + 519, "Intensité", SMALL, MUTED)
    c.rect((x + 142, y + 518, x + w - 24, y + 528), BLACK, LINE, 5)
    c.rect((x + 142, y + 518, x + 142 + (w - 190) * .72, y + 528), TEAL, None, 5)
    c.text(x + w - 24, y + 521, HOUSE["intensity"], SMALL, TEXT, "rm")
    c.rect((x + 24, y + 548, x + 40, y + 564), BLACK, LINE, 3)
    c.text(x + 50, y + 556, "Exporter avec fond transparent", TINY, MUTED, "lm")


def montage_strip(c, count=0):
    x, y, w, h = 99, 830, 1479, 147
    c.card(x, y, w, h, PANEL, 12)
    c.label(x + 18, y + 15, "Montage", TEAL)
    c.text(x + 18, y + 34, f"Séquences · {count}", MED)
    c.badge(x + 168, y + 33, 91, "5,0 s" if count else "0,0 s", MUTED, CARD_2)
    c.line((x + 18, y + 64, x + w - 18, y + 64), LINE)
    if count:
        c.rect((x + 20, y + 77, x + 326, y + 126), CARD_2, TEAL, 7)
        c.text(x + 34, y + 91, "01   Maison · 5 s pro", SMALL, TEXT)
        c.text(x + 34, y + 110, "5,0 s  ·  sélectionner pour éditer", MICRO, MUTED)
        c.button(x + w - 339, y + 87, 86, "↑", h=28, disabled=True, font=SMALL)
        c.button(x + w - 244, y + 87, 86, "↓", h=28, disabled=True, font=SMALL)
        c.button(x + w - 149, y + 87, 126, "Retirer", h=28, disabled=True, font=TINY)
    else:
        c.text(x + 22, y + 98, "Aucune séquence dans le montage.", SMALL, MUTED, "lm")
        c.text(x + 22, y + 119, "Ajoute la séquence sélectionnée pour composer plusieurs scènes.", MICRO, SUBTLE, "lm")
    c.button(x + w - 312, y + 29, 294, "Ajouter la séquence sélectionnée au montage", h=31, primary=count == 1, disabled=count == 0, font=TINY)


def draw_empty_active():
    c = Canvas()
    shell(c, True)
    page_header(c, "empty")
    sequence_library(c, None)
    canvas_stage(c, False)
    inspector_empty(c)
    montage_strip(c, 0)
    c.im.save(OUT / "motion-library-empty-active.png")


def draw_house_content():
    c = Canvas()
    shell(c, True)
    page_header(c, "house")
    sequence_library(c, "house-5s-pro")
    canvas_stage(c, True)
    inspector_content(c)
    montage_strip(c, 1)
    c.im.save(OUT / "motion-house-preset-content.png")


def draw_house_style():
    c = Canvas()
    shell(c, True)
    page_header(c, "house")
    sequence_library(c, "house-5s-pro")
    canvas_stage(c, True)
    inspector_style(c)
    montage_strip(c, 1)
    c.im.save(OUT / "motion-house-preset-style.png")


def draw_projectless():
    c = Canvas()
    shell(c, False)
    page_header(c, "empty", False)
    c.card(104, 231, 930, 570, PANEL, 16)
    c.label(144, 271, "Contexte requis", AMBER)
    c.text(144, 299, "Motion travaille par projet", TITLE)
    c.wrap(144, 342, "Les séquences et le brouillon Motion sont enregistrés séparément pour chaque projet. Aucun projet n’est sélectionné.", 650, REG, MUTED, 5)
    c.button(144, 424, 238, "Choisir un projet natif…", h=40, primary=True)
    c.line((144, 492, 981, 492), LINE)
    c.label(144, 522, "Espace isolé", TEAL)
    c.text(144, 550, "projectId", SMALL, MUTED)
    c.text(260, 550, "aucun", SMALL, TEXT)
    c.text(144, 579, "draftId CapCut", SMALL, MUTED)
    c.text(260, 579, "aucune liaison", SMALL, TEXT)
    c.text(144, 608, "Séquences Motion", SMALL, MUTED)
    c.text(260, 608, "53 · brouillon non chargé", SMALL, TEXT)
    c.rect((1070, 231, 1578, 801), BLACK, LINE, 16)
    c.text(1324, 411, "MOTION", MICRO, TEAL, "mm")
    c.text(1324, 455, "Aucun projet", HEAD, MUTED, "mm")
    c.wrap(1170, 489, "Sélectionne un projet natif pour charger ou créer son brouillon Motion.", 308, SMALL, SUBTLE, 5)
    c.im.save(OUT / "motion-needs-project.png")


if __name__ == "__main__":
    draw_empty_active()
    draw_house_content()
    draw_house_style()
    draw_projectless()
    print(f"Generated 4 Motion mockups in {OUT}")
