from pathlib import Path
import json
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
OUT = HERE / "native"
OUT.mkdir(parents=True, exist_ok=True)
ROOT = HERE.parents[3]
CATALOG = json.loads((ROOT / "native/track-content-desktop/resources/motion-template-catalog.v1.json").read_text(encoding="utf-8"))
W, H = 1600, 1000
FONTS = Path("C:/Windows/Fonts")
REG = ImageFont.truetype(str(FONTS / "segoeui.ttf"), 13)
SMALL = ImageFont.truetype(str(FONTS / "segoeui.ttf"), 11)
TINY = ImageFont.truetype(str(FONTS / "segoeui.ttf"), 10)
MICRO = ImageFont.truetype(str(FONTS / "segoeui.ttf"), 9)
MED = ImageFont.truetype(str(FONTS / "seguisb.ttf"), 14)
HEAD = ImageFont.truetype(str(FONTS / "seguisb.ttf"), 18)
TITLE = ImageFont.truetype(str(FONTS / "seguisb.ttf"), 25)

BG = "#0b101b"
TOP = "#111a29"
RAIL = "#121b29"
PANEL = "#151f2e"
CARD = "#1a2636"
CARD2 = "#202f42"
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


class Canvas:
    def __init__(self):
        self.im = Image.new("RGB", (W, H), BG)
        self.d = ImageDraw.Draw(self.im)

    def rect(self, box, fill, outline=None, radius=0, width=1):
        self.d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)

    def line(self, points, fill=LINE, width=1):
        self.d.line(points, fill=fill, width=width)

    def text(self, x, y, value, font=REG, fill=TEXT, anchor=None):
        self.d.text((x, y), str(value), font=font, fill=fill, anchor=anchor)

    def wrap(self, x, y, value, max_width, font=REG, fill=TEXT, spacing=4, limit=None):
        lines, current = [], ""
        for word in str(value).split():
            candidate = f"{current} {word}".strip()
            if self.d.textbbox((0, 0), candidate, font=font)[2] <= max_width or not current:
                current = candidate
            else:
                lines.append(current)
                current = word
        if current:
            lines.append(current)
        if limit and len(lines) > limit:
            lines = lines[:limit]
            lines[-1] = lines[-1].rstrip(".,…") + "…"
        for idx, line in enumerate(lines):
            self.text(x, y + idx * (font.size + spacing), line, font, fill)
        return y + len(lines) * (font.size + spacing)

    def card(self, x, y, w, h, fill=CARD, radius=10, outline=LINE):
        self.rect((x, y, x + w, y + h), fill, outline, radius)

    def label(self, x, y, value, fill=SUBTLE):
        self.text(x, y, value.upper(), MICRO, fill)

    def badge(self, x, y, w, value, fg=TEAL, fill=TEAL_DARK, h=22):
        self.rect((x, y, x + w, y + h), fill, None, h // 2)
        self.text(x + w / 2, y + h / 2, value, MICRO, fg, "mm")

    def button(self, x, y, w, value, h=32, primary=False, disabled=False, font=SMALL):
        if disabled:
            fill, stroke, fg = BLACK, LINE, SUBTLE
        elif primary:
            fill, stroke, fg = TEAL, TEAL, BLACK
        else:
            fill, stroke, fg = CARD2, LINE, TEXT
        self.rect((x, y, x + w, y + h), fill, stroke, 5)
        self.text(x + w / 2, y + h / 2, value, font, fg, "mm")

    def icon_button(self, x, y, name, disabled=False):
        fill, stroke = (BLACK, LINE) if disabled else (CARD2, LINE)
        self.rect((x, y, x + 36, y + 28), fill, stroke, 5)
        color = SUBTLE if disabled else MUTED
        if name == "up":
            self.line((x + 10, y + 17, x + 18, y + 10, x + 26, y + 17), color, 2)
        else:
            self.line((x + 10, y + 11, x + 18, y + 18, x + 26, y + 11), color, 2)

    def field(self, x, y, w, label, value, placeholder=False, h=35):
        self.text(x, y, label, TINY, MUTED)
        self.rect((x, y + 14, x + w, y + h), BLACK, LINE, 5)
        self.text(x + 9, y + 14 + (h - 14) / 2, value, TINY, SUBTLE if placeholder else TEXT, "lm")

    def save(self, name):
        self.im.save(OUT / name)


def icon(c, x, y, name, color=MUTED):
    d = c.d
    if name == "home":
        d.line((x - 8, y, x, y - 7, x + 8, y), fill=color, width=2)
        d.rectangle((x - 5, y, x + 5, y + 7), outline=color, width=2)
    elif name == "folder":
        d.line((x - 8, y - 4, x - 1, y - 4, x + 2, y - 1, x + 8, y - 1), fill=color, width=2)
        d.rectangle((x - 8, y - 1, x + 8, y + 6), outline=color, width=2)
    elif name == "download":
        d.line((x, y - 7, x, y + 3), fill=color, width=2)
        d.line((x - 4, y - 1, x, y + 3, x + 4, y - 1), fill=color, width=2)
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


def shell(c):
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
        active = name == "grid"
        if active:
            c.rect((8, y - 24, 70, y + 24), CARD2, TEAL, 9, 1)
        icon(c, 39, y - 6, name, TEAL if active else MUTED)
        c.text(39, y + 14, label, MICRO, TEAL if active else MUTED, "mm")
    c.line((17, 519, 61, 519), LINE)
    icon(c, 39, 551, "gear", MUTED)
    c.text(39, 571, "Réglages", MICRO, MUTED, "mm")


def header(c, tab="Modèle", active=True):
    c.label(101, 91, "Atelier natif   /   Modules   /   Motion   /   HyperFrames", TEAL)
    c.text(101, 109, "Templates vidéo HyperFrames", TITLE)
    c.text(103, 144, "Catalogue, storyboard et préparation du rendu dans un espace dédié.", SMALL, MUTED)
    if active:
        c.badge(1103, 98, 214, "Diagnostic · fixture synthétique", BLUE, BLUE_DARK, 23)
        c.text(1110, 128, "projectId gui-fixture  ·  draftId GUI-FIXTURE-DRAFT", MICRO, MUTED)
    else:
        c.badge(1103, 99, 194, "CONTEXTE PROJET REQUIS", AMBER, AMBER_DARK, 23)
    c.line((98, 169, 1578, 169), LINE)
    if active:
        tabs = [("Catalogue", 112, 110), ("Modèle", 228, 100), ("Storyboard · 60", 334, 156), ("Contrôle & résultats", 496, 210)]
        for label, x, width in tabs:
            selected = label == tab
            if selected:
                c.rect((x, 174, x + width, 208), CARD2, TEAL, 7, 1)
            c.text(x + 12, 191, label, SMALL, TEAL if selected else MUTED, "lm")
    c.button(1328, 177, 250, "Retour à Motion · 53 séquences", h=29, font=TINY)


def template_library(c, selected=0, compact=False, pipeline=False):
    x, y, w, h = 98, 219, 286, 721
    c.card(x, y, w, h, PANEL, 12)
    c.label(x + 16, y + 15, "Bibliothèque · locale", TEAL)
    c.text(x + 16, y + 35, "Catalogue", HEAD)
    c.badge(x + w - 73, y + 38, 57, "123", MUTED, CARD2)
    c.rect((x + 14, y + 68, x + w - 14, y + 101), BLACK, LINE, 5)
    c.text(x + 25, y + 85, "nom, catégorie, usage, tags…", TINY, SUBTLE, "lm")
    c.button(x + 14, y + 109, w - 28, "Toutes les catégories", h=29, font=TINY)
    c.button(x + 14, y + 146, 91, "Classiques · 121", h=28, primary=not pipeline, font=MICRO)
    c.button(x + 111, y + 146, 92, "Chaînes · 2", h=28, primary=pipeline, font=MICRO)
    c.button(x + 209, y + 146, 63, "Tout · 123", h=28, font=MICRO)
    c.line((x + 14, y + 184, x + w - 14, y + 184), LINE)
    if pipeline:
        items = [item for item in CATALOG["templates"] if item.get("pipeline")]
    else:
        items = [item for item in CATALOG["templates"] if not item.get("pipeline")]
    yy = y + 197
    max_items = 2 if compact else 6
    for idx, item in enumerate(items[:max_items]):
        chosen = (pipeline and idx == selected) or (not pipeline and idx == selected)
        if chosen:
            c.rect((x + 10, yy - 4, x + w - 10, yy + 67), CARD2, TEAL, 7, 1)
        c.text(x + 19, yy + 2, item["name"], SMALL, TEXT if chosen else MUTED)
        c.text(x + 19, yy + 24, item.get("categoryName", item.get("categoryId", "")), MICRO, TEAL if chosen else SUBTLE)
        c.wrap(x + 19, yy + 40, item["description"], w - 40, MICRO, SUBTLE, spacing=2, limit=2)
        yy += 74
    if not compact and len(items) > max_items:
        c.text(x + 18, yy + 1, f"{len(items) - max_items} autres templates dans le catalogue", MICRO, SUBTLE)
    c.line((x + 14, y + h - 49, x + w - 14, y + h - 49), LINE)
    c.text(x + 16, y + h - 30, "La sélection charge les réglages du brouillon.", MICRO, SUBTLE)


def model_overview(c):
    item = CATALOG["templates"][0]
    x, y, w = 400, 219, 740
    c.card(x, y, w, 338, PANEL, 12)
    c.label(x + 20, y + 17, "Fiche du modèle", TEAL)
    c.text(x + 20, y + 39, item["name"], HEAD)
    c.badge(x + w - 126, y + 35, 106, item["categoryName"], BLUE, BLUE_DARK)
    c.wrap(x + 20, y + 73, item["description"], w - 44, SMALL, MUTED, spacing=4, limit=2)
    c.line((x + 20, y + 125, x + w - 20, y + 125), LINE)
    for idx, (label, value, width) in enumerate([
        ("DISPOSITION", item["layout"], 190),
        ("MOUVEMENT", item["motion"], 175),
        ("TRANSITION", item["transition"], 155),
        ("EFFET", item["effect"], 138),
    ]):
        xx = x + 20 + sum([190, 175, 155, 138][:idx]) + idx * 8
        c.label(xx, y + 143, label)
        c.wrap(xx, y + 163, value, width - 14, TINY, TEXT, spacing=2, limit=2)
    c.label(x + 20, y + 213, "Rôles d’image · 9", SUBTLE)
    roles = item["imageRoles"]
    xx, yy = x + 20, y + 235
    for idx, role in enumerate(roles):
        pill_w = max(70, c.d.textbbox((0, 0), role, font=MICRO)[2] + 20)
        if xx + pill_w > x + w - 18:
            xx = x + 20
            yy += 29
        c.badge(xx, yy, pill_w, role, MUTED, CARD2, 22)
        xx += pill_w + 8
    c.line((x + 20, y + 300, x + w - 20, y + 300), LINE)
    c.text(x + 20, y + 317, "Cadence de storyboard calculée depuis la durée; aucune image n’est encore chargée.", MICRO, SUBTLE)

    automation = item["automation"]
    ay = 573
    c.card(x, ay, w, 222, PANEL, 12)
    c.label(x + 20, ay + 17, "Automatisation", TEAL)
    c.text(x + 20, ay + 37, f"{automation['label']}  ·  {automation['level']}", HEAD)
    c.text(x + 20, ay + 66, automation["shortDescription"], SMALL, MUTED)
    c.text(x + 20, ay + 91, f"Déclencheur : {automation['trigger']}  ·  série prête  ·  {automation['estimatedManualActions']} actions manuelles estimées", MICRO, SUBTLE)
    col_x = [x + 20, x + 264, x + 506]
    for xx, title, key in zip(col_x, ("Entrées", "Sorties automatiques", "Paramètres"), ("inputs", "outputs", "parameters")):
        c.text(xx, ay + 123, title, TINY, BLUE)
        for n, value in enumerate(automation[key]):
            c.text(xx, ay + 148 + n * 20, f"·  {value}", TINY, TEXT if key == "outputs" else MUTED)

    # Existing empty draft summary; no preview frame or synthetic media.
    sy = 811
    c.card(x, sy, w, 119, CARD, 10)
    c.label(x + 18, sy + 14, "Storyboard actuel", AMBER)
    c.text(x + 18, sy + 36, "60 emplacements  ·  0 image reçue  ·  30 s", MED)
    c.text(x + 18, sy + 63, "Départ  >  étape 1  >  étape 2  >  étape 3  >  obstacle  >  avancée  >  résultat…", TINY, MUTED)
    c.button(x + w - 236, sy + 77, 217, "Ouvrir les 60 emplacements  >", h=29, font=TINY)


def settings_panel(c):
    x, y, w, h = 1156, 219, 422, 721
    c.card(x, y, w, h, PANEL, 12)
    c.label(x + 18, y + 15, "Inspecteur du brouillon", TEAL)
    c.text(x + 18, y + 36, "Réglages de production", HEAD)
    c.text(x + 18, y + 69, "Qualité de rendu", TINY, MUTED)
    c.button(x + 18, y + 85, 177, "Aperçu · 540p", h=30, font=TINY)
    c.field(x + 18, y + 128, w - 36, "TITRE", "Récit chronologique · images manuelles", h=47)
    c.text(x + 18, y + 186, "Durée · secondes", TINY, MUTED)
    c.rect((x + 18, y + 204, x + w - 18, y + 211), CARD2, None, 3)
    c.rect((x + 18, y + 204, x + 102, y + 211), TEAL, None, 3)
    c.badge(x + w - 76, y + 193, 58, "30 s", BLUE, BLUE_DARK)
    c.text(x + 18, y + 228, "Format", TINY, MUTED)
    c.button(x + 18, y + 245, 110, "9:16", h=29, font=TINY)
    c.button(x + 139, y + 245, 252, "Storyboard · 2 images/s", h=29, font=TINY)
    c.text(x + 18, y + 289, "Fond", TINY, MUTED)
    c.button(x + 18, y + 306, 188, "Série d’images", h=29, font=TINY)
    c.rect((x + 18, y + 352, x + 35, y + 369), TEAL_DARK, TEAL, 3)
    c.text(x + 27, y + 360, "✓", MICRO, TEAL, "mm")
    c.text(x + 44, y + 353, "Afficher le sous-titre", TINY, TEXT)
    c.field(x + 18, y + 382, w - 36, "SOUS-TITRE", "", placeholder=True, h=48)
    c.text(x + 18, y + 442, "Accent", TINY, MUTED)
    c.rect((x + 18, y + 460, x + 54, y + 486), "#ff426d", None, 4)
    c.text(x + 64, y + 473, "#ff426d", TINY, TEXT, "lm")
    c.text(x + 219, y + 442, "Fond", TINY, MUTED)
    c.rect((x + 219, y + 460, x + 255, y + 486), "#101828", LINE, 4)
    c.text(x + 265, y + 473, "#101828", TINY, TEXT, "lm")
    c.field(x + 18, y + 505, w - 36, "TEXTE D’AUTOMATISATION", "", placeholder=True, h=48)
    c.field(x + 18, y + 564, 244, "REPÈRE", "", placeholder=True, h=48)
    c.text(x + 279, y + 564, "VARIANTE", MICRO, SUBTLE)
    c.button(x + 279, y + 581, 112, "1", h=31, font=TINY)
    c.line((x + 18, y + 643, x + w - 18, y + 643), LINE)
    c.text(x + 18, y + 662, "Brouillon isolé par projectId.", TINY, MUTED)
    c.text(x + 18, y + 683, "Aucun média n’a été importé.", TINY, AMBER)


def active_model():
    c = Canvas()
    shell(c)
    header(c, "Modèle", True)
    template_library(c, selected=0)
    model_overview(c)
    settings_panel(c)
    c.save("templates-workspace-active.png")


def catalog_browser():
    c = Canvas()
    shell(c)
    header(c, "Catalogue", True)
    x, y, w, h = 98, 219, 1480, 721
    c.card(x, y, w, h, PANEL, 12)
    c.label(x + 20, y + 15, "Découverte", TEAL)
    c.text(x + 20, y + 36, "Catalogue Motion HyperFrames", HEAD)
    c.badge(x + 1280, y + 37, 178, "123 TEMPLATES LOCAUX", BLUE, BLUE_DARK)
    c.rect((x + 20, y + 72, x + 477, y + 108), BLACK, LINE, 5)
    c.text(x + 32, y + 90, "Rechercher par nom, catégorie, usage, tags…", TINY, SUBTLE, "lm")
    c.button(x + 489, y + 72, 263, "Toutes les catégories", h=36, font=TINY)
    c.button(x + 766, y + 72, 217, "Importer plusieurs images…", h=36, font=TINY)
    c.button(x + 993, y + 72, 186, "Vidéo de fond…", h=36, font=TINY)
    c.button(x + 1189, y + 72, 184, "Audio / narration…", h=36, font=TINY)
    c.button(x + 20, y + 122, 262, "Templates Motion classiques · 121", h=34, primary=True, font=TINY)
    c.button(x + 291, y + 122, 221, "Chaînes multi-outils · 2", h=34, font=TINY)
    c.button(x + 521, y + 122, 131, "Tout · 123", h=34, font=TINY)
    c.text(x + 1324, y + 139, "Toutes les catégories", MICRO, SUBTLE)
    c.line((x + 20, y + 170, x + w - 20, y + 170), LINE)
    items = [it for it in CATALOG["templates"] if not it.get("pipeline")][:8]
    card_w, card_h = 348, 210
    starts = [(x + 20 + i * (card_w + 14), y + 188 + row * 224) for row in range(2) for i in range(4)]
    for i, (item, (xx, yy)) in enumerate(zip(items, starts)):
        selected = i == 0
        c.card(xx, yy, card_w, card_h, CARD2 if selected else CARD, 9, TEAL if selected else LINE)
        c.label(xx + 16, yy + 14, item.get("categoryName", "Template"), TEAL if selected else SUBTLE)
        c.wrap(xx + 16, yy + 37, item["name"], card_w - 32, MED, TEXT, spacing=3, limit=2)
        c.wrap(xx + 16, yy + 86, item["description"], card_w - 32, TINY, MUTED, spacing=3, limit=3)
        c.line((xx + 16, yy + 154, xx + card_w - 16, yy + 154), LINE)
        c.text(xx + 16, yy + 174, f"{item['layout']}  ·  {item['motion']}  ·  {item['transition']}", MICRO, SUBTLE)
        if selected:
            c.badge(xx + card_w - 87, yy + 13, 70, "SÉLECTIONNÉ", TEAL, TEAL_DARK, 20)
    c.text(x + 20, y + 655, "8 templates visibles dans la liste défilante · 121 classiques", TINY, MUTED)
    c.button(x + w - 180, y + 647, 160, "Choisir le template  →", h=35, primary=True, font=TINY)
    c.save("templates-catalog-browser.png")


def storyboard_workspace():
    c = Canvas()
    shell(c)
    header(c, "Storyboard · 60", True)
    x, y, w = 98, 219, 1480
    c.card(x, y, w, 100, PANEL, 12)
    c.label(x + 20, y + 14, "Storyboard · modèle actif", TEAL)
    c.text(x + 20, y + 34, "Récit chronologique · images manuelles", HEAD)
    c.text(x + 20, y + 65, "30 s  ·  60 emplacements requis  ·  0 image reçue", SMALL, MUTED)
    c.button(x + 795, y + 31, 217, "Importer plusieurs images…", h=35, font=TINY)
    c.button(x + 1022, y + 31, 170, "Vidéo de fond…", h=35, font=TINY)
    c.button(x + 1202, y + 31, 196, "Audio / narration…", h=35, font=TINY)
    c.badge(x + 1405, y + 38, 55, "0 / 60", AMBER, AMBER_DARK, 25)

    c.label(x + 4, y + 119, "Emplacements 01–08 / 60 · liste défilante", SUBTLE)
    roles = ["départ", "étape 1", "étape 2", "étape 3", "obstacle", "avancée", "résultat", "leçon"]
    card_w, card_h = 476, 166
    for idx, role in enumerate(roles):
        row, col = divmod(idx, 3)
        xx = x + col * (card_w + 16)
        yy = y + 143 + row * 181
        c.card(xx, yy, card_w, card_h, PANEL, 10)
        c.badge(xx + 14, yy + 13, 48, f"{idx + 1:03d}", BLUE, BLUE_DARK, 21)
        c.text(xx + 74, yy + 14, role, MED)
        c.text(xx + card_w - 16, yy + 21, "image manquante", MICRO, AMBER, "rm")
        c.button(xx + 14, yy + 45, 121, "Choisir image", h=28, font=MICRO)
        c.icon_button(xx + 143, yy + 45, "up", disabled=(idx == 0))
        c.icon_button(xx + 185, yy + 45, "down")
        c.button(xx + 235, yy + 45, 225, "cover · remplir", h=28, font=MICRO)
        c.rect((xx + 14, yy + 84, xx + card_w - 14, yy + 147), BLACK, LINE, 6)
        c.text(xx + 26, yy + 95, "Légende de cette image", TINY, SUBTLE)
        c.text(xx + 26, yy + 126, "Aucun média associé", MICRO, SUBTLE)
    c.card(x + 1008, y + 514, 472, 151, CARD, 10, LINE)
    c.label(x + 1026, y + 530, "État observé", AMBER)
    c.text(x + 1026, y + 553, "60 emplacements · 0 média", MED)
    c.text(x + 1026, y + 581, "Les cartes suivantes restent accessibles en défilant.", TINY, MUTED)
    c.text(x + 1026, y + 603, "Aucun aperçu vidéo n’est disponible sans média vérifié.", TINY, SUBTLE)
    c.line((x + 20, y + 678, x + w - 20, y + 678), LINE)
    c.text(x + 20, y + 693, "Précontrôle local · à compléter  ·  0 image(s) reçue(s) · cible 60 · 30 fps", TINY, AMBER)
    c.button(x + w - 303, y + 679, 282, "Créer la demande v1 et précontrôler HyperFrames", h=31, disabled=True, font=MICRO)
    c.save("templates-storyboard-empty.png")


def control_and_results():
    c = Canvas()
    shell(c)
    header(c, "Contrôle & résultats", True)
    x, y = 98, 219
    c.card(x, y, 922, 404, PANEL, 12)
    c.label(x + 22, y + 18, "Précontrôle local", AMBER)
    c.text(x + 22, y + 40, "À compléter avant le rendu", HEAD)
    c.text(x + 22, y + 78, "0 image(s) reçue(s)  ·  cible 60  ·  30 fps", MED)
    c.line((x + 22, y + 117, x + 900, y + 117), LINE)
    c.badge(x + 22, y + 136, 103, "BLOQUANTS · 2", RED, "#432726", 23)
    c.wrap(x + 22, y + 178, "Fournissez au moins une image pour le rendu.", 818, SMALL, RED, spacing=4)
    c.wrap(x + 22, y + 220, "60 image(s) manquante(s) pour le storyboard de 30 secondes.", 818, SMALL, RED, spacing=4)
    c.badge(x + 22, y + 264, 97, "AVERTISSEMENT", AMBER, AMBER_DARK, 22)
    c.wrap(x + 22, y + 300, "Le sous-titre est activé mais aucun texte n’est renseigné.", 818, SMALL, AMBER, spacing=4)
    c.button(x + 22, y + 350, 414, "Créer la demande v1 et précontrôler HyperFrames", h=35, disabled=True, font=MICRO)
    c.text(x + 451, y + 359, "La demande reste indisponible tant que le précontrôle bloque.", MICRO, SUBTLE)

    bx, by = 1040, 219
    c.card(bx, by, 538, 404, PANEL, 12)
    c.label(bx + 20, by + 18, "Sorties préparées", BLUE)
    c.text(bx + 20, by + 40, "Manifestes & recette", HEAD)
    c.text(bx + 20, by + 77, "Ces actions utilisent les valeurs du brouillon courant.", TINY, MUTED)
    for idx, label in enumerate(("Copier le manifeste", "Enregistrer le manifeste dans les résultats", "Copier la recette d’automatisation", "Enregistrer la recette dans les résultats", "Historique Motion  ›")):
        yy = by + 111 + idx * 49
        c.button(bx + 20, yy, 498, label, h=35, font=TINY)

    c.card(x, 641, 1480, 270, CARD, 12)
    c.label(x + 22, 659, "Résultats Motion consultables", SUBTLE)
    c.text(x + 22, 681, "Aucun résultat Motion enregistré pour ce projet.", HEAD)
    c.text(x + 22, 719, "Les artefacts apparaîtront ici après enregistrement ou rendu confirmé.", SMALL, MUTED)
    c.rect((x + 22, 764, x + 1458, 889), BLACK, LINE, 8)
    c.text(x + 740, 825, "État vide proposé · aucun rendu disponible dans cette fixture", SMALL, SUBTLE, "mm")
    c.save("templates-control-empty.png")


def pipeline_detail():
    c = Canvas()
    shell(c)
    header(c, "Catalogue", True)
    template_library(c, selected=0, compact=True, pipeline=True)
    item = next(item for item in CATALOG["templates"] if item.get("pipeline"))
    pipe = item["pipeline"]
    x, y, w = 400, 219, 1178
    c.card(x, y, w, 206, PANEL, 12)
    c.label(x + 20, y + 17, "Fiche catalogue · chaîne multi-outils", TEAL)
    c.text(x + 20, y + 39, item["name"], HEAD)
    c.badge(x + w - 185, y + 36, 165, "CATALOGUE · 2 CHAÎNES", BLUE, BLUE_DARK)
    c.wrap(x + 20, y + 73, item["description"], w - 44, SMALL, MUTED, spacing=4, limit=2)
    c.text(x + 20, y + 124, f"Disposition {item['layout']}  ·  mouvement {item['motion']}  ·  transition {item['transition']}  ·  effet {item['effect']}", TINY, SUBTLE)
    c.line((x + 20, y + 151, x + w - 20, y + 151), LINE)
    c.text(x + 20, y + 168, pipe["label"], MED, TEAL)
    c.text(x + 470, y + 172, "Les moteurs restent précontrôlés séparément avant exécution.", TINY, AMBER)
    c.text(x, 442, f"Chaîne de production · {len(pipe['stages'])} étapes", HEAD)
    c.text(x + w, 446, "Ordre catalogue · aucune étape lancée", MICRO, SUBTLE, "ra")
    col_w, gap = 570, 22
    for idx, stage in enumerate(pipe["stages"]):
        col = idx // 7
        row = idx % 7
        xx = x + col * (col_w + gap)
        yy = 476 + row * 60
        c.card(xx, yy, col_w, 50, CARD, 7)
        c.badge(xx + 10, yy + 13, 31, f"{idx + 1:02d}", BLUE, BLUE_DARK, 23)
        c.text(xx + 52, yy + 9, stage["label"], MED)
        c.text(xx + 52, yy + 29, stage["role"], MICRO, MUTED)
        c.text(xx + col_w - 12, yy + 17, stage["output"], MICRO, TEAL, "ra")
        active = "toujours actif" if stage["activation"] == "toujours" else "selon module"
        c.text(xx + col_w - 12, yy + 34, active, MICRO, AMBER if active == "selon module" else SUBTLE, "ra")
    c.card(x, 913, w, 36, AMBER_DARK, 7, AMBER_DARK)
    c.text(x + 16, 931, "La chaîne décrit les outils et sorties attendus; chaque moteur spécialisé doit être précontrôlé séparément avant exécution.", MICRO, AMBER, "lm")
    c.save("templates-pipeline-detail.png")


def needs_project():
    c = Canvas()
    shell(c)
    header(c, "Modèle", False)
    x, y, w, h = 222, 287, 1110, 420
    c.card(x, y, w, h, PANEL, 16)
    c.badge(x + 36, y + 35, 194, "PROJET NATIF REQUIS", AMBER, AMBER_DARK, 24)
    c.text(x + 36, y + 79, "Choisissez un projet pour créer\nun storyboard HyperFrames.", TITLE)
    c.wrap(x + 36, y + 158, "Sélectionnez un projet natif pour créer un storyboard HyperFrames. Le brouillon et les médias sont isolés par projet Desktop.", 694, SMALL, MUTED, spacing=5, limit=3)
    c.text(x + 36, y + 250, "123 templates  ·  projectId aucun  ·  draftId CapCut aucune liaison", TINY, SUBTLE)
    c.button(x + 36, y + 298, 226, "Choisir un projet…", h=40, primary=True, font=SMALL)
    c.line((x + 776, y + 35, x + 776, y + h - 35), LINE)
    c.label(x + 810, y + 45, "État projet", SUBTLE)
    c.text(x + 810, y + 72, "Aucun projet actif", HEAD)
    c.text(x + 810, y + 112, "Le storyboard ne sera créé qu’après sélection.", TINY, MUTED)
    c.save("templates-needs-project.png")


if __name__ == "__main__":
    active_model()
    catalog_browser()
    storyboard_workspace()
    control_and_results()
    pipeline_detail()
    needs_project()
