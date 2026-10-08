from __future__ import annotations

from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
from functools import lru_cache
import json
import textwrap


ROOT = Path(__file__).resolve().parent
OUT = ROOT / "native"
OUT.mkdir(parents=True, exist_ok=True)
W, H = 1920, 1030

COLORS = {
    "bg": "#111719",
    "surface": "#171F22",
    "surface2": "#1D292C",
    "surface3": "#243236",
    "line": "#344448",
    "text": "#ECF1EC",
    "muted": "#A5B3B4",
    "subtle": "#758689",
    "accent": "#C6ED72",
    "accent_dark": "#28371A",
    "blue": "#8EC9FF",
    "blue_dark": "#19334A",
    "warning": "#F2C66D",
    "warning_dark": "#3C301C",
    "error": "#FF8580",
    "error_dark": "#432526",
    "success": "#8BD7A0",
    "success_dark": "#1E3B2B",
    "white": "#FFFFFF",
    "black": "#0A0E10",
}

FONT_DIR = Path("C:/Windows/Fonts")
FONT_REG = FONT_DIR / "segoeui.ttf"
FONT_BOLD = FONT_DIR / "segoeuib.ttf"
FONT_SEMIBOLD = FONT_DIR / "seguisb.ttf"
if not FONT_SEMIBOLD.exists():
    FONT_SEMIBOLD = FONT_BOLD

@lru_cache(maxsize=32)
def font(size: int, bold: bool = False, semibold: bool = False):
    path = FONT_BOLD if bold else (FONT_SEMIBOLD if semibold else FONT_REG)
    return ImageFont.truetype(str(path), size)


class Canvas:
    def __init__(self):
        self.image = Image.new("RGB", (W, H), COLORS["bg"])
        self.d = ImageDraw.Draw(self.image)

    def rect(self, box, fill, outline=None, radius=0, width=1):
        if radius:
            self.d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)
        else:
            self.d.rectangle(box, fill=fill, outline=outline, width=width)

    def line(self, xy, fill=None, width=1):
        self.d.line(xy, fill=fill or COLORS["line"], width=width)

    def text(self, x, y, value, size=18, color=None, bold=False, semibold=False, anchor=None):
        self.d.text((x, y), str(value), font=font(size, bold, semibold), fill=color or COLORS["text"], anchor=anchor)

    def wrapped(self, x, y, value, width, size=17, color=None, bold=False, leading=1.32, max_lines=None):
        f = font(size, bold)
        words = str(value).split()
        rows, row = [], ""
        for word in words:
            test = word if not row else row + " " + word
            if self.d.textbbox((0, 0), test, font=f)[2] <= width:
                row = test
            else:
                if row:
                    rows.append(row)
                row = word
        if row:
            rows.append(row)
        if max_lines and len(rows) > max_lines:
            rows = rows[:max_lines]
            if rows:
                rows[-1] = rows[-1].rstrip("…") + "…"
        for i, row in enumerate(rows):
            self.d.text((x, y + round(i * size * leading)), row, font=f, fill=color or COLORS["text"])
        return y + round(len(rows) * size * leading)

    def button(self, x, y, w, label, primary=False, disabled=False, small=False, outline=False):
        h = 34 if small else 44
        if disabled:
            fill, stroke, fg = COLORS["surface2"], COLORS["line"], COLORS["subtle"]
        elif primary:
            fill, stroke, fg = COLORS["accent"], COLORS["accent"], COLORS["black"]
        elif outline:
            fill, stroke, fg = COLORS["surface"], COLORS["line"], COLORS["text"]
        else:
            fill, stroke, fg = COLORS["surface3"], COLORS["surface3"], COLORS["text"]
        self.rect((x, y, x + w, y + h), fill, stroke, 8)
        self.text(x + w / 2, y + h / 2, label, 14 if small else 16, fg, semibold=True, anchor="mm")
        return h

    def pill(self, x, y, label, tone="neutral", w=None, h=28, size=13):
        bg = {"neutral": COLORS["surface3"], "accent": COLORS["accent_dark"], "blue": COLORS["blue_dark"], "warning": COLORS["warning_dark"], "error": COLORS["error_dark"], "success": COLORS["success_dark"]}[tone]
        fg = {"neutral": COLORS["muted"], "accent": COLORS["accent"], "blue": COLORS["blue"], "warning": COLORS["warning"], "error": COLORS["error"], "success": COLORS["success"]}[tone]
        if w is None:
            w = self.d.textbbox((0, 0), label, font=font(size, True))[2] + 22
        self.rect((x, y, x + w, y + h), bg, None, h // 2)
        self.text(x + w / 2, y + h / 2, label, size, fg, semibold=True, anchor="mm")
        return w

    def card(self, x, y, w, h, title=None, eyebrow=None, stroke=None):
        self.rect((x, y, x + w, y + h), COLORS["surface"], stroke or COLORS["line"], 14, 1)
        ty = y + 20
        if eyebrow:
            self.text(x + 22, ty, eyebrow.upper(), 12, COLORS["accent"], semibold=True)
            ty += 25
        if title:
            self.text(x + 22, ty, title, 21, COLORS["text"], semibold=True)
            ty += 35
        return x + 22, ty

    def save(self, name):
        path = OUT / name
        self.image.save(path, optimize=True)
        return path

    def dim(self, opacity=150):
        overlay = Image.new("RGBA", self.image.size, (0, 0, 0, opacity))
        self.image = Image.alpha_composite(self.image.convert("RGBA"), overlay).convert("RGB")
        self.d = ImageDraw.Draw(self.image)


def draw_nav_icon(c, x, y, key, color):
    """Small vector icons stay legible in the bundled Segoe UI font on every host."""
    d = c.d
    if key == "home":
        d.line([(x, y + 8), (x + 9, y), (x + 18, y + 8)], fill=color, width=2)
        c.rect((x + 3, y + 7, x + 15, y + 18), None, color, 1)
        c.rect((x + 8, y + 12, x + 11, y + 18), color, None)
    elif key == "projects":
        c.rect((x + 1, y + 5, x + 18, y + 17), None, color, 2)
        d.line([(x + 2, y + 5), (x + 7, y + 5), (x + 9, y + 8), (x + 18, y + 8)], fill=color, width=2)
    elif key == "import":
        d.line([(x + 9, y), (x + 9, y + 12)], fill=color, width=2)
        d.line([(x + 4, y + 8), (x + 9, y + 13), (x + 14, y + 8)], fill=color, width=2)
        d.line([(x + 2, y + 17), (x + 16, y + 17)], fill=color, width=2)
    elif key == "production":
        c.rect((x + 1, y + 3, x + 18, y + 17), None, color, 2)
        d.line([(x + 2, y + 6), (x + 17, y + 6)], fill=color, width=2)
        d.line([(x + 5, y + 3), (x + 2, y + 6)], fill=color, width=1)
        d.line([(x + 11, y + 3), (x + 8, y + 6)], fill=color, width=1)
        d.line([(x + 17, y + 3), (x + 14, y + 6)], fill=color, width=1)
    elif key == "history":
        d.ellipse((x + 1, y + 1, x + 17, y + 17), outline=color, width=2)
        d.line([(x + 9, y + 4), (x + 9, y + 9), (x + 13, y + 11)], fill=color, width=2)
    elif key == "sites":
        d.ellipse((x + 1, y + 1, x + 17, y + 17), outline=color, width=2)
        d.line([(x + 2, y + 9), (x + 17, y + 9)], fill=color, width=1)
        d.ellipse((x + 6, y + 1, x + 13, y + 17), outline=color, width=1)
    elif key == "tools":
        for ox, oy in [(2, 2), (11, 2), (2, 11), (11, 11)]:
            c.rect((x + ox, y + oy, x + ox + 6, y + oy + 6), None, color, 1)
    else:
        d.ellipse((x + 4, y + 4, x + 14, y + 14), outline=color, width=2)
        d.ellipse((x + 7, y + 7, x + 11, y + 11), outline=color, width=1)
        for ax, ay, bx, by in [(9, 0, 9, 4), (9, 14, 9, 18), (0, 9, 4, 9), (14, 9, 18, 9)]:
            d.line([(x + ax, y + ay), (x + bx, y + by)], fill=color, width=2)


def draw_layout_icon(c, cx, cy, kind, color):
    """Pane arrangement glyphs drawn from primitives instead of font-dependent symbols."""
    d = c.d
    x, y = cx - 9, cy - 7
    c.rect((x, y, x + 18, y + 14), None, color, 2)
    if kind == 0:
        d.line([(x + 5, y + 1), (x + 5, y + 13)], fill=color, width=2)
    elif kind == 1:
        d.line([(x + 1, y + 9), (x + 17, y + 9)], fill=color, width=2)
    elif kind == 2:
        d.line([(x + 13, y + 1), (x + 13, y + 13)], fill=color, width=2)
    else:
        d.line([(x + 9, y + 1), (x + 9, y + 13)], fill=color, width=2)


def draw_icon_button(c, x, y, w, kind, color=None):
    color = color or COLORS["text"]
    c.rect((x, y, x + w, y + 36), COLORS["surface3"], COLORS["line"], 6)
    d = c.d
    cx, cy = x + w / 2, y + 18
    if kind == "star":
        import math
        points = []
        for i in range(10):
            angle = -math.pi / 2 + i * math.pi / 5
            radius = 8 if i % 2 == 0 else 3.6
            points.append((cx + math.cos(angle) * radius, cy + math.sin(angle) * radius))
        d.line(points + [points[0]], fill=color, width=1)
    elif kind == "copy":
        c.rect((cx - 6, cy - 7, cx + 3, cy + 5), None, color, 1)
        c.rect((cx - 2, cy - 4, cx + 7, cy + 8), None, color, 1)
    elif kind == "stop":
        c.rect((cx - 5, cy - 5, cx + 5, cy + 5), color, None, 1)
    elif kind == "visibility":
        d.ellipse((cx - 9, cy - 5, cx + 9, cy + 5), outline=color, width=1)
        d.ellipse((cx - 2, cy - 2, cx + 2, cy + 2), fill=color)
    elif kind == "refresh":
        d.arc((cx - 7, cy - 7, cx + 7, cy + 7), 35, 315, fill=color, width=2)
        d.polygon([(cx + 6, cy - 8), (cx + 8, cy - 2), (cx + 2, cy - 4)], fill=color)
    elif kind == "play":
        d.polygon([(cx - 4, cy - 6), (cx + 6, cy), (cx - 4, cy + 6)], outline=color)
    elif kind == "external":
        c.rect((cx - 8, cy - 5, cx + 4, cy + 7), None, color, 1)
        d.line([(cx - 1, cy + 1), (cx + 8, cy - 8), (cx + 3, cy - 8)], fill=color, width=1)
        d.line([(cx + 8, cy - 8), (cx + 8, cy - 3)], fill=color, width=1)
    elif kind == "pane":
        c.rect((cx - 8, cy - 6, cx + 8, cy + 6), None, color, 1)
        d.line([(cx + 2, cy - 5), (cx + 2, cy + 5)], fill=color, width=1)
    else:
        c.rect((cx - 7, cy - 6, cx + 7, cy + 6), None, color, 1)


NAV = [
    ("⌂", "Accueil agents", "home"),
    ("▣", "Projets", "projects"),
    ("⇩", "Importer les projets", "import"),
    ("▤", "Nouvelle production", "production"),
    ("◷", "Opérations et résultats", "history"),
    ("⊞", "Outils web", "tools"),
    ("⚙", "Paramètres", "settings"),
]

MODULES = [
    ("Analyse", [("speech", "Paroles et transcription"), ("captures", "Capture vidéo source"), ("media", "Classification des médias")]),
    ("Audio", [("voice", "Nettoyage voix off"), ("audio", "Pipeline audio Audacity")]),
    ("CapCut", [("capcut", "Transitions CapCut"), ("reuse", "Convertir les légendes CapCut"), ("frame-animation", "Animation des captures CapCut")]),
    ("Montage", [("comparison", "Assembler Vidéo A + Vidéo B"), ("compilation", "Compilation rapide")]),
    ("Animation", [("motion", "Motion"), ("dynamic-text", "Texte dynamique"), ("quiz-video", "Quiz vidéo"), ("visual-variation", "Variations visuelles"), ("hyperframes", "HyperFrames")]),
    ("Production", [("vectorize", "Vectoriser une illustration"), ("scripts", "Scripts agents"), ("dossiers", "Dossiers et prompts")]),
]

MODULE_META = {
    "speech": ("Paroles et transcription", "Analyse", "Relire les segments avant toute séparation sur une copie vérifiée.", "review"),
    "captures": ("Capture vidéo source", "Analyse", "Produire des planches de repères et un brief éditorial.", "capture"),
    "voice": ("Nettoyage voix off", "Audio", "Écouter, nettoyer et comparer les variantes d’une narration.", "voice"),
    "audio": ("Pipeline audio Audacity", "Audio", "Lier le projet Audacity et valider ses sorties.", "audio"),
    "capcut": ("Transitions CapCut", "CapCut", "Auditer les raccords et préparer un template de transitions.", "transitions"),
    "reuse": ("Convertir les légendes CapCut", "CapCut", "Contrôler les marqueurs Pro puis préparer une conversion idempotente.", "conversion"),
    "comparison": ("Assembler Vidéo A + Vidéo B", "Montage préparatoire", "Comparer les médias puis préparer un manifeste de montage.", "comparison"),
    "motion": ("Motion", "Animation", "Rechercher une séquence, régler le canevas et précontrôler le rendu.", "motion"),
    "dynamic-text": ("Texte dynamique", "Animation", "Préparer les cues de texte et vérifier leur synchronisation.", "dynamic"),
    "quiz-video": ("Quiz vidéo", "Animation", "Assembler la structure du quiz avant son rendu.", "quiz"),
    "frame-animation": ("Animation des captures CapCut", "CapCut", "Préparer une animation à insérer sur une nouvelle piste.", "frames"),
    "visual-variation": ("Variations visuelles", "Rendu", "Comparer les variantes et suivre le watcher miroir.", "variations"),
    "compilation": ("Compilation rapide", "Montage préparatoire", "Ordonner les plans, vérifier les dépendances et préparer le rendu.", "compilation"),
    "hyperframes": ("HyperFrames", "Animation", "Contrôler un manifeste avant un rendu local.", "hyperframes"),
    "vectorize": ("Vectoriser une illustration", "Illustration", "Préparer le profil de vectorisation et contrôler les exports.", "vectorize"),
    "scripts": ("Scripts agents", "Agents", "Choisir une entrée du registre et suivre son exécution.", "scripts"),
    "dossiers": ("Dossiers et prompts", "Projets", "Parcourir les documents du projet et leurs règles d’écriture.", "dossiers"),
    "media": ("Classification des médias", "Analyse", "Filtrer l’inventaire CapCut et consulter ses traitements.", "media"),
}


def draw_shell(c: Canvas, active="home", active_module=None, tabs=True, dock=None, native_mode=True, project_active=False, dock_y=None, bottom_panel_active=False, library_open=False):
    """A focused workspace: one command header, one destination rail, one canvas.

    The module catalog is opened on demand from the rail instead of consuming a
    permanent third column. This keeps every module reachable while giving the
    page itself the width it needs for real production work.
    """
    c.rect((0, 0, W, H), COLORS["bg"])
    # Native Windows title bar.
    c.rect((0, 0, W, 24), "#DCE0E1")
    c.rect((10, 4, 24, 20), COLORS["accent"], None, 4)
    c.text(32, 3, "Track Content Desktop", 14, "#111719")
    c.text(W - 95, 3, "—    □    ×", 14, "#273033")

    # One integrated command row replaces the separate menu and tab bands.
    header_h = 58
    c.rect((0, 24, W, 24 + header_h), COLORS["surface"], COLORS["line"])
    for i, label in enumerate(["Fichier", "Modifier", "Affichage", "Aide"]):
        x = 16 + i * 76
        c.text(x, 43, label, 13, COLORS["text"], semibold=(label == "Affichage"), anchor="lm")
    c.line((318, 33, 318, 72), COLORS["line"], 1)

    if active_module:
        active_label = MODULE_META[active_module][0]
        tab_specs = [(340, active_label, True), (540, "Projets", False), (690, "Nouvelle production", False)]
    elif active not in ("home", "projects", "production"):
        labels = {"import":"Importer les projets", "history":"Opérations et résultats", "sites":"Sites et médias", "settings":"Paramètres", "tools":"Outils web", "reference-motion":"Stickman · test mouvement", "reference-template":"Stickman · modèle de scène"}
        active_label = labels.get(active, "Accueil agents")
        tab_specs = [(340, active_label, True), (540, "Projets", False), (690, "Nouvelle production", False)]
    else:
        tab_specs = [(340, "Accueil agents", active == "home"), (490, "Projets", active == "projects"), (620, "Nouvelle production", active == "production")]
    for x, label, selected in tab_specs:
        width = max(126, min(208, len(label) * 8 + 42))
        fill = COLORS["surface3"] if selected else COLORS["surface"]
        c.rect((x, 32, x + width, 72), fill, COLORS["accent"] if selected else COLORS["line"], 8)
        c.text(x + 12, 52, label, 13, COLORS["text"] if selected else COLORS["muted"], semibold=selected, anchor="lm")
        c.text(x + width - 14, 52, "×", 12, COLORS["subtle"], anchor="mm")
    # Project context and utility actions share the same header instead of a
    # separate row of blue layout buttons.
    c.line((1012, 33, 1012, 72), COLORS["line"], 1)
    c.text(1030, 40, "PROJET ACTIF" if project_active else "PROJET", 9, COLORS["subtle"], semibold=True)
    c.text(1030, 55, "La discipline bat la motivation" if project_active else "Aucun projet actif", 12, COLORS["text"], semibold=True)
    c.line((1338, 33, 1338, 72), COLORS["line"], 1)
    c.pill(1354, 40, "Atelier natif", "accent", w=112, h=28, size=12)
    c.text(1477, 48, "Outils web", 12, COLORS["muted"])
    for i in range(4):
        x = 1574 + i * 39
        c.rect((x, 38, x + 32, 70), COLORS["surface2"], COLORS["line"], 6)
        draw_layout_icon(c, x + 16, 54, i, COLORS["muted"])
    c.rect((1736, 38, 1820, 70), COLORS["surface2"] if bottom_panel_active else COLORS["surface"], COLORS["line"], 6)
    c.text(1778, 54, "Panneau bas", 11, COLORS["text"] if bottom_panel_active else COLORS["muted"], anchor="mm")
    c.rect((1828, 38, 1906, 70), COLORS["accent_dark"], COLORS["accent"], 6)
    c.text(1867, 54, ">_ Terminal", 11, COLORS["accent"], semibold=True, anchor="mm")

    top = 82
    rail_w = 76
    c.rect((0, top, rail_w, H), COLORS["surface"])
    c.line((rail_w, top, rail_w, H), COLORS["line"])
    c.d.ellipse((22, top + 13, 54, top + 45), fill=COLORS["accent"])
    c.text(38, top + 29, "TC", 10, COLORS["black"], semibold=True, anchor="mm")
    destinations = [
        ("home", "Accueil agents"),
        ("projects", "Projets"),
        ("import", "Importer les projets"),
        ("production", "Nouvelle production"),
        ("history", "Opérations et résultats"),
        ("tools", "Outils web"),
    ]
    for i, (key, label) in enumerate(destinations):
        yy = top + 65 + i * 52
        selected = active == key or (key == "home" and active_module is not None)
        if selected:
            c.rect((9, yy - 4, 67, yy + 42), COLORS["accent_dark"], None, 10)
            c.rect((9, yy + 5, 12, yy + 33), COLORS["accent"], None, 2)
        draw_nav_icon(c, 28, yy + 7, key, COLORS["accent"] if selected else COLORS["muted"])
    c.line((15, top + 65 + len(destinations) * 52, 61, top + 65 + len(destinations) * 52), COLORS["line"])
    # The library trigger keeps all 18 modules and Stickman resources one click away.
    library_y = top + 65 + len(destinations) * 52 + 14
    c.rect((9, library_y - 4, 67, library_y + 42), COLORS["surface3"] if active_module else COLORS["surface"], COLORS["line"] if not active_module else COLORS["accent"], 10)
    draw_nav_icon(c, 28, library_y + 7, "tools", COLORS["accent"] if active_module else COLORS["muted"])
    c.text(38, library_y + 34, "MODULES", 7, COLORS["subtle"], semibold=True, anchor="mm")
    settings_y = H - 67
    c.line((15, settings_y - 17, 61, settings_y - 17), COLORS["line"])
    draw_nav_icon(c, 28, settings_y + 7, "settings", COLORS["accent"] if active == "settings" else COLORS["muted"])

    # Main canvas starts immediately after the rail. The module catalog is a
    # revealable library drawer, not a permanent second navigation column.
    c.rect((rail_w + 1, top, W, H), COLORS["bg"])
    main_x = rail_w + 18
    main_right = W - 24
    actual_dock_y = dock_y if dock_y is not None else top + 715
    if dock:
        draw_bottom_dock(c, main_x, actual_dock_y, main_right, dock)
    return main_x, top + 16, main_right, (actual_dock_y - 18 if dock else H - 22), top


def draw_library_drawer(c: Canvas, active_module=None):
    rail_w, top = 76, 82
    drawer_left, drawer_right = rail_w + 8, rail_w + 326
    c.rect((drawer_left, top + 10, drawer_right, H - 18), COLORS["surface"], COLORS["line"], 12, 2)
    c.text(drawer_left + 18, top + 26, "Bibliothèque", 20, COLORS["text"], semibold=True)
    c.text(drawer_left + 18, top + 55, "18 modules · 2 ressources", 11, COLORS["muted"])
    c.text(drawer_right - 25, top + 28, "×", 18, COLORS["muted"], anchor="mm")
    c.rect((drawer_left + 14, top + 78, drawer_right - 14, top + 116), COLORS["bg"], COLORS["line"], 7)
    c.text(drawer_left + 26, top + 91, "Rechercher un module ou une ressource…", 10, COLORS["subtle"])
    yy = top + 132
    for group, items in MODULES:
        c.text(drawer_left + 18, yy, group.upper(), 9, COLORS["subtle"], semibold=True)
        yy += 17
        for module_id, label in items:
            if active_module == module_id:
                c.rect((drawer_left + 10, yy - 3, drawer_right - 10, yy + 22), COLORS["accent_dark"], None, 6)
            c.text(drawer_left + 21, yy, label, 11, COLORS["text"] if active_module == module_id else COLORS["muted"], semibold=active_module == module_id)
            c.text(drawer_right - 22, yy + 1, "↗", 11, COLORS["subtle"], anchor="mm")
            yy += 24
        yy += 5
    c.line((drawer_left + 15, yy, drawer_right - 15, yy), COLORS["line"])
    c.text(drawer_left + 18, yy + 10, "RESSOURCES STICKMAN", 9, COLORS["subtle"], semibold=True)
    c.text(drawer_left + 20, yy + 27, "Stickman · test mouvement", 10, COLORS["muted"])
    c.text(drawer_left + 20, yy + 44, "Stickman · modèle de scène", 10, COLORS["muted"])


def draw_bottom_dock(c: Canvas, x, y, right, state):
    d = c.d
    c.rect((x, y, right, H), COLORS["surface"], COLORS["line"], 10)
    tabs = ["Terminal", "Journal", "Ports", "Sortie"]
    tx = x + 22
    for tab in tabs:
        selected = tab == state.get("tab", "Terminal")
        c.text(tx, y + 14, tab, 15, COLORS["text"] if selected else COLORS["muted"], semibold=selected)
        if selected:
            c.rect((tx, y + 39, tx + max(52, len(tab) * 8), y + 42), COLORS["accent"], None, 1)
        tx += len(tab) * 9 + 40
    c.text(right - 24, y + 12, "×", 18, COLORS["muted"], anchor="mm")
    c.line((x + 18, y + 48, right - 18, y + 48), COLORS["line"])
    selected_tab = state.get("tab", "Terminal")
    if selected_tab == "Ports":
        c.text(x + 22, y + 68, "Ports locaux actifs", 17, COLORS["text"], semibold=True)
        c.button(x + 250, y + 59, 125, "Actualiser", small=True)
        c.button(x + 388, y + 59, 152, "Copier la liste", small=True)
        c.text(x + 562, y + 70, "128 port(s)", 13, COLORS["muted"])
        headers = ["Protocole", "Adresse locale", "Port", "PID"]
        cols = [x + 22, x + 190, x + 740, x + 830]
        for hx, label in zip(cols, headers):
            c.text(hx, y + 111, label, 13, COLORS["muted"], semibold=True)
        rows = [("TCP", "0.0.0.0", "135", "1532"), ("TCP", "::", "135", "1532"), ("TCP", "172.31.224.1", "139", "4"), ("TCP", "192.168.1.68", "139", "4"), ("TCP", "192.168.30.1", "139", "4"), ("TCP", "192.168.9.1", "139", "4"), ("TCP", "0.0.0.0", "445", "4")]
        for i, row in enumerate(rows):
            ry = y + 138 + i * 37
            if i % 2 == 0:
                c.rect((x + 14, ry - 5, x + 890, ry + 28), COLORS["surface2"], None, 4)
            for cx, value in zip(cols, row):
                c.text(cx, ry, value, 13, COLORS["text"])
    elif selected_tab == "Journal":
        c.text(x + 22, y + 68, "Journal de la tâche locale", 17, COLORS["text"], semibold=True)
        c.button(x + 285, y + 59, 125, "Actualiser", small=True)
        c.button(x + 423, y + 59, 164, "Copier le journal", small=True)
        c.text(x + 22, y + 108, "Fixture de diagnostic · aucune opération métier lancée", 13, COLORS["muted"])
        c.rect((x + 18, y + 139, right - 18, H - 18), COLORS["black"], COLORS["line"], 7)
        c.text(x + 34, y + 155, "[diagnostic] Profil local isolé", 13, COLORS["muted"])
        c.text(x + 34, y + 180, "[diagnostic] Service /tools à vérifier dans la fenêtre", 13, COLORS["muted"])
    else:
        active = bool(state.get("active"))
        c.pill(x + 22, y + 65, "Terminal 1", "blue", w=122)
        c.pill(x + 157, y + 65, "Actif" if active else "Arrêté", "success" if active else "neutral", w=82)
        c.button(x + 250, y + 59, 44, "+", small=True)
        c.text(x + 22, y + 115, "TERMINAL", 14, COLORS["text"], semibold=True)
        c.text(x + 128, y + 117, "PowerShell · ConPTY actif" if active else "PowerShell · session arrêtée", 12, COLORS["muted"])
        draw_icon_button(c, right - 376, y + 59, 46, "copy")
        draw_icon_button(c, right - 320, y + 59, 46, "play")
        c.text(right - 236, y + 78, "SESSIONS", 11, COLORS["subtle"], semibold=True)
        c.rect((x + 18, y + 148, right - 245, H - 18), COLORS["black"], COLORS["line"], 8)
        c.text(x + 32, y + 162, "PS C:\\Users\\kevin\\Allproject\\track_content>" if active else "", 15, "#DDE4E5")
        c.rect((right - 225, y + 102, right - 22, y + 148), COLORS["blue_dark"], COLORS["blue"], 6)
        c.text(right - 207, y + 112, "Terminal 1", 13, COLORS["text"], semibold=True)
        c.text(right - 207, y + 130, "Actif" if active else "Arrêté", 11, COLORS["success"] if active else COLORS["muted"])


def draw_right_panel(c: Canvas, x, top, kind="Terminal", menu_open=False, include_browser_tab=False):
    c.rect((x, top, W, H), COLORS["surface"], COLORS["line"])
    # The dock shares the workspace-tab band instead of adding another row.
    c.rect((x, 100, W, 140), COLORS["bg"], COLORS["line"])
    if kind == "Navigateur" or include_browser_tab:
        tabs = [("Infos projet", 14, 102), ("Terminal", 122, 88), ("Navigateur", 216, 94)]
        for label, offset, width in tabs:
            c.pill(x + offset, 105, label, "accent" if label == kind else "neutral", w=width, h=29, size=12)
        compact_tabs = include_browser_tab and kind != "Navigateur"
        c.button(x + (312 if compact_tabs else 316), 103, 32, "×", small=True)
        plus_x, expand_x = (x + 350, x + 388) if compact_tabs else (x + 354, x + 394)
    else:
        tabs = [("Infos projet", 14, 102), ("Terminal", 122, 88)]
        for label, offset, width in tabs:
            c.pill(x + offset, 105, label, "accent" if label == kind else "neutral", w=width, h=29, size=12)
        plus_x, expand_x = x + 218, x + 258
    c.button(plus_x, 103, 32, "+", small=True)
    c.button(expand_x, 103, 32, "□", small=True)
    body = top + 40
    c.line((x + 12, body, W - 12, body))
    if kind == "Terminal":
        c.pill(x + 18, body + 13, "Terminal 1", "blue", w=124, h=29, size=12)
        c.button(x + 150, body + 11, 38, "×", small=True)
        c.button(x + 197, body + 11, 42, "+", small=True)
        c.text(x + 18, body + 68, "TERMINAL", 13, COLORS["text"], semibold=True)
        c.text(x + 111, body + 69, "PowerShell · ConPTY actif", 11, COLORS["muted"])
        draw_icon_button(c, W - 157, body + 56, 42, "copy")
        draw_icon_button(c, W - 107, body + 56, 42, "stop")
        draw_icon_button(c, W - 57, body + 56, 42, "visibility")
        c.rect((x + 12, body + 100, W - 12, H - 18), COLORS["black"], COLORS["line"], 8)
        c.text(x + 20, body + 119, "PS C:\\Users\\kevin\\Allproject\\track_content>", 14, "#E0E7E7")
        if menu_open:
            mx, my = plus_x - 4, 139
            c.rect((mx, my, mx + 270, my + 118), COLORS["surface2"], COLORS["line"], 10, 2)
            for i, label in enumerate(["Nouveau terminal", "Navigateur intégré", "Ouvrir une image ou une vidéo…"]):
                c.text(mx + 18, my + 9 + i * 34, label, 13, COLORS["text"])
                if i < 2:
                    c.line((mx + 12, my + 31 + i * 34, mx + 258, my + 31 + i * 34), COLORS["line"])
    elif kind == "Navigateur":
        c.text(x + 18, body + 17, "Navigateur intégré", 18, COLORS["text"], semibold=True)
        c.text(x + 18, body + 47, "Navigation sur tous les domaines en HTTP/HTTPS.", 11, COLORS["muted"])
        c.text(x + 18, body + 86, "Favoris", 12, COLORS["muted"], semibold=True)
        c.button(x + 82, body + 78, 140, "Meta AI", small=True)
        draw_icon_button(c, x + 230, body + 78, 38, "star")
        c.button(x + 276, body + 78, 75, "Gérer", small=True)
        c.button(x + 358, body + 78, 75, "Ouvrir", small=True)
        draw_icon_button(c, x + 440, body + 78, 38, "pane")
        c.button(x + 484, body + 78, 38, "▭", small=True)
        draw_icon_button(c, x + 528, body + 78, 38, "refresh")
        c.rect((x + 12, body + 126, W - 94, body + 164), COLORS["bg"], COLORS["line"], 5)
        c.text(x + 24, body + 136, "https://exemple.com", 12, COLORS["subtle"])
        c.button(W - 75, body + 124, 62, "Aller", small=True)
        c.text(x + 16, body + 174, "Navigation sur tous les domaines en HTTP ou HTTPS.", 10, COLORS["muted"])
        c.rect((x + 1, body + 202, W - 1, H - 16), COLORS["surface3"], COLORS["line"])
        c.text((x + W) / 2, body + 430, "Choisis un favori ou saisis une adresse Web.", 13, COLORS["muted"], anchor="mm")
    else:
        c.text(x + 20, top + 77, "Contexte du projet", 18, COLORS["text"], semibold=True)
        c.text(x + 20, top + 132, "Projet actif", 12, COLORS["muted"])
        c.text(x + 20, top + 157, "La discipline bat la motivation", 16, COLORS["text"], semibold=True)
        c.text(x + 20, top + 196, "projectId · projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952", 11, COLORS["muted"])
        c.text(x + 20, top + 220, "draftId CapCut · DED06DD1-9616-4ac0-AB0B-E3DDF4A78D84", 11, COLORS["muted"])


def page_header(c, x, y, right, eyebrow, title, subtitle, context="Aucun projet actif", status="Aucun projet actif"):
    c.text(x, y, eyebrow.upper(), 12, COLORS["accent"], semibold=True)
    c.text(x, y + 26, title, 32, COLORS["text"], semibold=True)
    if right - x < 960:
        c.wrapped(x, y + 72, subtitle, right - x - 12, 15, COLORS["muted"], leading=1.2, max_lines=2)
    else:
        c.text(x, y + 72, subtitle, 16, COLORS["muted"])
        c.pill(right - 290, y + 8, context, "blue" if context != "Aucun projet actif" else "neutral", w=268, h=32, size=13)
        c.text(right - 290, y + 49, status, 12, COLORS["muted"])
    c.line((x, y + 108, right, y + 108), COLORS["line"])
    return y + 126


def section(c, x, y, title, note=None):
    c.text(x, y, title, 19, COLORS["text"], semibold=True)
    if note:
        c.text(x, y + 28, note, 13, COLORS["muted"])
    return y + (54 if note else 34)


def home(c, x, y, right, dock_state=None, open_add_menu=False):
    fullw = right - x
    c.text(x, y, "Espace de production des agents", 30, COLORS["text"], semibold=True)
    c.text(x, y + 42, "Prépare les plans, garde le contexte projet visible et retrouve chaque module de production.", 14, COLORS["muted"])
    c.button(right - 230, y - 4, 208, "Créer un plan agent", primary=True)
    y += 70

    # A flat project ribbon keeps identity visible without another hero card.
    project_h = 82 if fullw < 820 else 66
    c.rect((x, y, right, y + project_h), COLORS["surface2"], None, 7)
    c.rect((x, y, x + 4, y + project_h), COLORS["accent"], None, 2)
    c.text(x + 18, y + 8, "PROJET ACTIF", 9, COLORS["accent"], semibold=True)
    c.text(x + 18, y + 25, "La discipline bat la motivation", 17, COLORS["text"], semibold=True)
    if fullw < 820:
        c.text(x + 18, y + 48, "projectId · projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952", 9, COLORS["muted"])
        c.text(x + 18, y + 65, "draftId CapCut · DED06DD1-9616-4ac0-AB0B-E3DDF4A78D84", 9, COLORS["muted"])
    else:
        c.text(x + 18, y + 48, "projectId · projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952    ·    draftId CapCut · DED06DD1-9616-4ac0-AB0B-E3DDF4A78D84", 10, COLORS["muted"])
    y += project_h + 12

    actions = [("Projets", 92), ("Voir les exécutions", 156), ("Consulter les ressources stickman", 246), ("Actualiser le suivi", 142)]
    ax = x
    for label, width in actions:
        if ax + width > right:
            continue
        c.button(ax, y, width, label, small=True, outline=True)
        ax += width + 8
    y += 47

    # One compact status ledger replaces the four-card KPI grid.
    metrics = [("0", "PLANS", "Aucun plan enregistré"), ("5", "EXÉCUTIONS", "au total"), ("0", "ACTIVES", "en cours"), ("4", "À REPRENDRE", "erreurs HyperFrames")]
    c.line((x, y, right, y), COLORS["line"])
    metric_w = fullw / len(metrics)
    for index, (value, label, note) in enumerate(metrics):
        mx = x + index * metric_w
        if index:
            c.line((mx, y + 10, mx, y + 62), COLORS["line"])
        c.text(mx + 14, y + 10, value, 24, COLORS["text"], semibold=True)
        c.text(mx + 51, y + 12, label, 9, COLORS["accent"] if label == "À REPRENDRE" else COLORS["muted"], semibold=True)
        c.text(mx + 51, y + 31, note, 9, COLORS["subtle"])
    c.line((x, y + 72, right, y + 72), COLORS["line"])
    y += 86

    entries = [("hyperframes.render", "completed", "success"), ("hyperframes.render", "completed", "success"), ("hyperframes.render", "failed", "error")]
    error_rows = [
        "hyperframes · failed · Rendre la composition HyperFrames a échoué avec le code 1.",
        "hyperframes · failed · Rendre la composition HyperFrames a échoué avec le code 1.",
        "hyperframes.render · Rendre la composition HyperFrames a échoué avec le code 1.",
        "hyperframes.render · Rendre la composition HyperFrames a échoué avec le code 1.",
    ]
    narrow = fullw < 820
    gap = 22 if not narrow else 0
    left_w = fullw if narrow else int((fullw - gap) * .57)
    right_x = x + left_w + gap if not narrow else x
    right_w = right - right_x
    c.text(x, y, "PLAN ET TÂCHES", 10, COLORS["accent"], semibold=True)
    c.line((x, y + 21, x + left_w, y + 21), COLORS["line"])
    c.text(x + 2, y + 38, "Aucun plan enregistré pour ce projet.", 15, COLORS["text"], semibold=True)
    c.text(x + 2, y + 65, "Les tâches apparaîtront ici après la création d’un plan.", 11, COLORS["muted"])

    if not narrow:
        c.rect((right_x, y, right, y + 430), COLORS["surface"], COLORS["line"], 10)
        c.rect((right_x, y, right_x + 4, y + 430), COLORS["error"], None, 2)
        c.text(right_x + 18, y + 15, "À REPRENDRE · 4", 10, COLORS["error"], semibold=True)
        c.text(right_x + 18, y + 39, "Échecs et validations à reprendre", 17, COLORS["text"], semibold=True)
        c.line((right_x + 18, y + 70, right - 18, y + 70), COLORS["line"])
        for i, value in enumerate(error_rows):
            ey = y + 84 + i * 67
            c.wrapped(right_x + 18, ey, value, right_w - 38, 10, COLORS["error"], leading=1.08, max_lines=3)
            if i < len(error_rows) - 1:
                c.line((right_x + 18, ey + 51, right - 18, ey + 51), COLORS["line"])
        c.button(right_x + 18, y + 374, right_w - 36, "Consulter tous les résultats  ›", small=True, outline=True)
        activity_y = y + 228
    else:
        errors_y = y + 176
        c.rect((x, errors_y, right, errors_y + 300), COLORS["surface"], COLORS["line"], 10)
        c.rect((x, errors_y, x + 4, errors_y + 300), COLORS["error"], None, 2)
        c.text(x + 18, errors_y + 14, "À REPRENDRE · 4", 10, COLORS["error"], semibold=True)
        c.text(x + 18, errors_y + 38, "Échecs et validations à reprendre", 15, COLORS["text"], semibold=True)
        for i, value in enumerate(error_rows):
            c.wrapped(x + 18, errors_y + 72 + i * 42, value, fullw - 40, 9, COLORS["error"], leading=1.0, max_lines=2)
        c.button(x + 18, errors_y + 253, fullw - 36, "Consulter tous les résultats  ›", small=True, outline=True)
        activity_y = errors_y + 322

    c.text(x, activity_y, "EXÉCUTIONS RÉCENTES", 10, COLORS["accent"], semibold=True)
    c.text(x + left_w - 220, activity_y, "5 exécutions · 0 active", 10, COLORS["muted"])
    c.line((x, activity_y + 21, x + left_w, activity_y + 21), COLORS["line"])
    for i, (name, state, tone) in enumerate(entries):
        ey = activity_y + 34 + i * 45
        c.text(x + 2, ey, name, 11, COLORS["text"], semibold=True)
        c.pill(x + 205, ey - 4, state, tone, w=88, h=22, size=10)
        c.button(x + left_w - 78, ey - 7, 72, "Détails", small=True)
        if i < len(entries) - 1:
            c.line((x, ey + 31, x + left_w, ey + 31), COLORS["line"])
    c.text(x + 2, activity_y + 169, "Aucun plan récent lié à ce projectId.", 10, COLORS["subtle"])

    if open_add_menu:
        mx = right - 350
        my = 139
        c.rect((mx, my, mx + 272, my + 174), COLORS["surface2"], COLORS["line"], 10, 2)
        for i, label in enumerate(["Nouveau terminal", "Navigateur intégré", "Ouvrir une image ou une vidéo…"]):
            c.text(mx + 18, my + 16 + i * 50, label, 15, COLORS["text"])
            if i < 2:
                c.line((mx + 12, my + 43 + i * 50, mx + 260, my + 43 + i * 50), COLORS["line"])


def module_body(c, x, y, right, module_id):
    if not module_body_faithful(c, x, y, right, module_id):
        c.text(x, y, "Cette page n’est pas recensée dans le catalogue natif.", 14, COLORS["warning"])


MODULE_PAGE_COPY = {
    "speech": ("Paroles et transcription", "Choisis une vidéo du brouillon lié, précontrôle le moteur local, analyse les paroles puis révise chaque plage avant d’enregistrer les résultats."),
    "captures": ("Captures vidéo", "Crée des planches JPEG, une timeline et un brief éditorial depuis une vidéo du brouillon CapCut lié."),
    "voice": ("Voix · Nettoyage et narration", "Nettoie une prise locale sans TTS, ou prépare une narration Edge TTS après son audition confirmée."),
    "audio": ("Audio · Audacity", "Parcours guidé de la prise Audacity vers une nouvelle piste CapCut, avec états et identifiants repris automatiquement."),
    "capcut": ("Transitions CapCut", "Audite les raccords et transitions du brouillon CapCut lié avant de choisir une action de montage."),
    "reuse": ("Convertir les légendes CapCut", "Convertir les légendes Pro en textes standards sur une nouvelle piste idempotente."),
    "comparison": ("Comparaison vidéo A + vidéo B", "Prépare la timeline comparative. Le précontrôle et l’ajout CapCut sont des actions séparées; seules les sources déjà présentes dans le brouillon lié peuvent être réutilisées."),
    "motion": ("Motion Studio", "Éditeur natif · brouillon isolé par projectId · 53 séquences · médias conservés dans Desktop."),
    "dynamic-text": ("Texte dynamique", "Cues synchronisés, vérification de la zone sûre, sous-titres SRT et manifeste JSON."),
    "quiz-video": ("Quiz vidéo", "Sélectionne un projet natif avant de créer un quiz et d’enregistrer ses résultats."),
    "frame-animation": ("Animation des captures CapCut", "Inspecter la timeline, extraire les captures, choisir un template, rendre le MP4 et l’ajouter sur une nouvelle piste du brouillon lié."),
    "visual-variation": ("Variations visuelles", "Inspection, précontrôle, rendu MP4 image-only et ajout transactionnel d’une piste miroir au brouillon CapCut lié."),
    "compilation": ("Compilation rapide", "Sélection explicite des plans, modèle réglable et ajout contrôlé d’une piste au brouillon CapCut lié."),
    "hyperframes": ("HyperFrames", "Rend la composition du dossier canonique du projet actif · piste audio conservée quand elle existe · aucun téléchargement au lancement."),
    "vectorize": ("Vectoriser une illustration", "Choisis une image déjà présente dans le brouillon CapCut lié. L’inspection ne modifie pas le brouillon."),
    "scripts": ("Scripts agents", "Choisis une action à gauche, vérifie ses paramètres à droite, puis précontrôle-la avant tout démarrage."),
    "dossiers": ("Dossiers et prompts", "Consulte les documents importés; la création prépare un dossier local pour un projet Desktop déjà lié."),
    "media": ("Classification des médias", "Classe l’origine de chaque média et ordonne les traitements. Le résumé et les étapes du workflow sont calculés depuis les fiches individuelles."),
}


def module_header(c, x, y, right, module_id):
    title, subtitle = MODULE_PAGE_COPY[module_id]
    group = MODULE_META[module_id][1]
    c.text(x, y, f"MODULE · {group.upper()}", 11, COLORS["accent"], semibold=True)
    c.text(x, y + 24, title, 29, COLORS["text"], semibold=True)
    c.wrapped(x, y + 64, subtitle, right - x - 8, 14, COLORS["muted"], leading=1.15, max_lines=2)
    c.line((x, y + 106, right, y + 106), COLORS["line"])
    return y + 124


def module_context(c, x, y, w, heading, lines, warning=None, change_label=None, change_disabled=False):
    h = 54 + len(lines) * 19 + (28 if warning else 0)
    c.rect((x, y, x + w, y + h), COLORS["surface2"], COLORS["line"], 9)
    c.text(x + 16, y + 10, heading.upper(), 9, COLORS["accent"], semibold=True)
    for i, line in enumerate(lines):
        c.text(x + 16, y + 28 + i * 18, line, 12, COLORS["text"] if i == 0 else COLORS["muted"])
    if warning:
        c.wrapped(x + 16, y + 28 + len(lines) * 18, warning, w - 32, 11, COLORS["warning"], leading=1.1, max_lines=2)
    if change_label:
        c.button(x + w - 230, y + 9, 214, change_label, disabled=change_disabled, small=True, outline=not change_disabled)
    return y + h + 12


def module_checkbox(c, x, y, label, checked=False, disabled=False, size=13):
    stroke = COLORS["line"] if disabled else COLORS["muted"]
    fill = COLORS["surface2"] if not checked else COLORS["accent_dark"]
    c.rect((x, y, x + size, y + size), fill, stroke, 3)
    if checked:
        c.d.line([(x + 3, y + 7), (x + 6, y + 10), (x + 11, y + 3)], fill=COLORS["accent"], width=2)
    c.text(x + size + 8, y - 1, label, 12, COLORS["subtle"] if disabled else COLORS["muted"])


def module_action_grid(c, x, y, w, items, title="Actions natives déjà raccordées", cols=3):
    gap = 10
    cell_w = (w - 32 - gap * (cols - 1)) / cols
    rows = (len(items) + cols - 1) // cols
    h = 58 + rows * 52
    c.rect((x, y, x + w, y + h), COLORS["surface"], COLORS["line"], 10)
    c.text(x + 18, y + 12, title, 15, COLORS["text"], semibold=True)
    c.text(x + 18, y + 34, "Les écritures et rendus demandent un précontrôle puis une confirmation Desktop.", 10, COLORS["subtle"])
    for i, label in enumerate(items):
        row, col = divmod(i, cols)
        xx = x + 16 + col * (cell_w + gap)
        yy = y + 58 + row * 52
        c.rect((xx, yy, xx + cell_w, yy + 42), COLORS["surface2"], COLORS["line"], 6)
        c.wrapped(xx + 10, yy + 8, label, cell_w - 20, 11, COLORS["text"], leading=1.0, max_lines=2)
    return y + h


def module_empty_gate(c, x, y, right, heading, message, button_label=None, button_disabled=False, subline=None):
    w = right - x
    c.rect((x, y, right, y + 250), COLORS["surface"], COLORS["line"], 12)
    c.rect((x + 26, y + 26, x + 31, y + 224), COLORS["accent"], None, 2)
    c.text(x + 54, y + 42, "CONTEXTE REQUIS", 10, COLORS["accent"], semibold=True)
    c.text(x + 54, y + 73, heading, 22, COLORS["text"], semibold=True)
    c.wrapped(x + 54, y + 116, message, min(w - 108, 940), 14, COLORS["muted"], leading=1.25, max_lines=3)
    if subline:
        c.wrapped(x + 54, y + 176, subline, min(w - 108, 940), 12, COLORS["subtle"], leading=1.15, max_lines=2)
    if button_label:
        c.button(right - 286, y + 181, 258, button_label, disabled=button_disabled, small=True, outline=not button_disabled)


def module_body_faithful(c, x, y, right, module_id):
    if module_id not in MODULE_PAGE_COPY:
        return False
    y = module_header(c, x, y, right, module_id)
    w = right - x
    if module_id == "speech":
        y = module_context(c, x, y, w, "Contexte explicite", ["projectId : aucun", "draftId : aucune liaison"], change_label="Changer le projet actif…")
        row = [("Actualiser les vidéos CapCut liées", False), ("Précontrôler l’analyse", True), ("Préparer le lancement de l’analyse", True), ("Importer une analyse JSON…", False)]
        bx = x
        widths = [260, 210, 285, 235]
        for (label, disabled), bw in zip(row, widths):
            c.button(bx, y, bw, label, disabled=disabled, small=True)
            bx += bw + 10
        y += 46
        c.rect((x, y, right, y + 64), COLORS["surface"], COLORS["line"], 8)
        c.text(x + 18, y + 11, "VIDÉOS DU PROJET CAPCUT LIÉES · 0", 10, COLORS["accent"], semibold=True)
        c.text(x + 18, y + 34, "Aucune vidéo chargée. La source est résolue depuis le brouillon lié; aucune vidéo externe n’est acceptée.", 12, COLORS["muted"])
        y += 76
        c.text(x, y, "Copie locale de la vidéo pour la revue   ·   pas encore créée", 12, COLORS["muted"])
        y += 30
        c.text(x, y, "Sensibilité", 12, COLORS["muted"], semibold=True)
        for i, label in enumerate(["Prudent", "Normal", "Agressif"]):
            c.pill(x + 110 + i * 108, y - 7, label, "accent" if label == "Normal" else "neutral", w=96, h=30, size=11)
        module_checkbox(c, x + 455, y, "Conserver les segments ambigus", True)
        module_checkbox(c, x + 720, y, "Fusionner les silences courts", True)
        c.text(x, y + 34, "Les réglages s’appliquent au prochain précontrôle et à l’analyse. Le rapport importé reste distinct de l’analyse locale.", 10, COLORS["subtle"])
        y += 60
        gap = 16
        left_w = int((w - gap) * .58)
        right_x = x + left_w + gap
        c.card(x, y, left_w, 258, "Précontrôle bloquant", "LECTURE SEULE · 0 SEGMENT")
        c.text(x + 18, y + 69, "0.000 s · 0 segment(s) à retirer · 0 à conserver · 0.000 s préparées", 11, COLORS["muted"])
        blockers = [
            "Le projet actif, le brouillon lié ou sa révision ne correspond pas au contexte importé.",
            "Un projectId natif explicite de 150 caractères maximum est obligatoire.",
            "Un draftId CapCut lié au projet, limité à 200 caractères, est obligatoire.",
            "La révision attendue doit être positive. La durée source doit être comprise entre 0 et 86 400 secondes.",
            "Le fichier vidéo source doit exister, rester accessible et son chemin ne pas dépasser 32 768 caractères.",
        ]
        by = y + 96
        for text in blockers:
            c.wrapped(x + 18, by, text, left_w - 36, 10, COLORS["error"], leading=1.05, max_lines=2)
            by += 31
        c.card(right_x, y, right - right_x, 258, "Empreinte et action", "SOURCE · SHA-256 ABSENTE")
        c.text(right_x + 18, y + 86, "La revue n’écrit jamais dans le brouillon CapCut.", 12, COLORS["muted"])
        c.text(right_x + 18, y + 115, "Séparation sur copie · plan en lecture seule", 12, COLORS["text"], semibold=True)
        c.wrapped(right_x + 18, y + 143, "La séparation est bloquée par les raisons du précontrôle. Une empreinte source est recalculée avant l’enregistrement.", right - right_x - 36, 11, COLORS["warning"], max_lines=4)
        c.text(x, y + 274, "Le rapport ne fournit pas d’empreinte source; le fichier sélectionné ne peut pas être comparé à la source analysée.", 10, COLORS["warning"])
        y += 306
        c.text(x, y, "Rechercher dans les segments", 12, COLORS["muted"])
        c.rect((x + 180, y - 4, x + 540, y + 27), COLORS["surface2"], COLORS["line"], 5)
        c.button(x + 558, y - 5, 210, "Copier la demande CLI JSON", small=True, outline=True)
        c.button(x + 780, y - 5, 240, "Enregistrer la demande CLI…", small=True, outline=True)
        y += 46
        c.rect((x, y, right, y + 70), COLORS["surface"], COLORS["line"], 8)
        c.text(x + 18, y + 14, "CONTEXTE VISUEL DU SEGMENT", 10, COLORS["accent"], semibold=True)
        c.text(x + 18, y + 39, "Dans le tableau, choisis « Voir » sur un segment pour afficher l’image de la vidéo liée.", 11, COLORS["muted"])
        return True

    if module_id == "captures":
        c.text(x, y, "projectId : aucun projet · draftId CapCut lié : aucune liaison", 12, COLORS["muted"])
        c.button(right - 286, y - 8, 268, "Actualiser les vidéos CapCut", disabled=True, small=True)
        c.text(x, y + 29, "La source reste toujours résolue depuis le brouillon lié; aucun chemin de fichier n’est accepté.", 11, COLORS["subtle"])
        y += 58
        c.rect((x, y, right, y + 80), COLORS["surface"], COLORS["line"], 8)
        c.text(x + 16, y + 11, "SÉLECTION", 10, COLORS["accent"], semibold=True)
        c.text(x + 16, y + 45, "Mode", 12, COLORS["muted"])
        c.button(x + 78, y + 34, 200, "Intervalle régulier", small=True, outline=True)
        c.text(x + 310, y + 45, "Secondes entre les captures", 12, COLORS["muted"])
        c.button(x + 500, y + 34, 80, "2.0", small=True, outline=True)
        c.text(x + 618, y + 45, "Captures par planche", 12, COLORS["muted"])
        c.button(x + 784, y + 34, 96, "6 captures", small=True, outline=True)
        c.text(x + 16, y + 68, "Le précontrôle vérifie la vidéo liée, les paramètres, la commande allowlistée et FFmpeg avant extraction.", 10, COLORS["subtle"])
        y += 94
        c.button(x, y, 190, "Valider les paramètres", disabled=True, small=True)
        module_checkbox(c, x + 204, y + 10, "Confirmer le rendu local", True)
        c.button(x + 440, y, 192, "Démarrer les captures", disabled=True, small=True)
        c.button(x + 646, y, 190, "Actualiser l’historique", small=True, outline=True)
        y += 52
        cols = 2
        gap = 14
        half = (w - gap) / 2
        c.card(x, y, half, 160, "Contrôles vidéo disponibles", "OUTILS LOCAUX")
        c.button(x + 18, y + 80, 218, "Vérifier les outils vidéo", small=True, outline=True)
        c.button(x + 248, y + 80, 228, "Ouvrir le préflight vidéo", small=True, outline=True)
        c.card(x + half + gap, y, half, 160, "Actions natives déjà raccordées", "COMMANDE ALLOWLISTÉE")
        c.text(x + half + gap + 18, y + 84, "Contrôler les outils vidéo locaux", 12, COLORS["text"])
        c.text(x + half + gap + 18, y + 116, "Préflight montage vidéo", 12, COLORS["text"])
        c.text(x, y + 177, "Les commandes allowlistées apparaissent ici après sélection. Les modules sans commande enregistrée restent signalés comme non raccordés.", 10, COLORS["subtle"])
        return True

    if module_id == "voice":
        y = module_context(c, x, y, w, "Desktop · contexte du projet", ["projectId : aucun projet", "draftId : aucune liaison"], change_label="Changer le projet actif…")
        c.card(x, y, w, 78, "À écouter et valider", "REGISTRE PARTAGÉ DES DÉCISIONS")
        c.button(right - 222, y + 17, 198, "Actualiser", small=True, outline=True)
        c.wrapped(x + 18, y + 52, "Choisis un projet pour consulter les demandes de validation.", w - 260, 11, COLORS["warning"], max_lines=1)
        y += 94
        gap, half = 16, (w - 16) / 2
        c.card(x, y, half, 222, "Nettoyer un enregistrement importé", "SOURCE ORIGINALE INTACTE")
        c.text(x + 18, y + 72, "Le nettoyage produit un nouveau WAV et un rapport local.", 11, COLORS["muted"])
        c.button(x + 18, y + 96, 220, "Choisir un fichier audio…", small=True, outline=True)
        c.button(x + 248, y + 96, 224, "Choisir le dossier de sortie…", disabled=True, small=True)
        c.text(x + 18, y + 145, "Aucun enregistrement sélectionné.", 12, COLORS["subtle"])
        c.button(x + 18, y + 170, 226, "Préparer le nettoyage local", disabled=True, small=True)
        rx = x + half + gap
        c.card(rx, y, half, 222, "Narration Edge TTS", "AUDITION AVANT NARRATION")
        c.pill(rx + 18, y + 63, "Audition courte", "accent", w=142, h=28, size=11)
        c.pill(rx + 166, y + 63, "Narration complète", "neutral", w=164, h=28, size=11)
        module_checkbox(c, rx + 18, y + 101, "Comparer les quatre profils en une seule audition batch", False)
        c.text(rx + 18, y + 130, "Texte d’audition représentatif", 11, COLORS["muted"], semibold=True)
        c.rect((rx + 18, y + 151, rx + half - 18, y + 198), COLORS["surface2"], COLORS["line"], 6)
        c.text(rx + 30, y + 161, "Ouverture courte + chiffre représentatif…", 11, COLORS["subtle"])
        c.text(rx + half - 24, y + 202, "0 / 1 500 caractères", 9, COLORS["subtle"], anchor="ra")
        return True

    if module_id == "audio":
        y = module_context(c, x, y, w, "Projet Desktop actif", ["projectId : aucun projet", "draftId : aucune liaison"], warning="Choisis un projet Desktop avant de lier un projet Audacity.", change_label="Choisir le projet Desktop…")
        gap, half, card_h = 16, (w - 16) / 2, 190
        c.card(x, y, half, card_h, "1 · Projet Audacity et piste", "LIEN ET EMPREINTE")
        c.button(x + 18, y + 72, 216, "Choisir un fichier .aup3…", small=True, outline=True)
        c.button(x + 244, y + 72, 166, "Contrôler Audacity", small=True, outline=True)
        c.button(x + 420, y + 72, 156, "Relire la liaison", small=True, outline=True)
        c.text(x + 18, y + 119, "Version adaptateur", 11, COLORS["muted"])
        c.button(x + 165, y + 108, 104, "3.7.x", small=True, outline=True)
        c.text(x + 18, y + 152, "Choisis .aup3 pour surveiller le projet.", 10, COLORS["subtle"])
        c.button(x + 330, y + 108, 246, "Lire pistes et empreinte", disabled=True, small=True)
        c.button(x + 330, y + 148, 246, "Précontrôler le lien", disabled=True, small=True)
        rx = x + half + gap
        c.card(rx, y, half, card_h, "2 · Surveillance et prises", "ÉTAT DU WATCHER")
        c.button(rx + 18, y + 72, 258, "Actualiser l’état et les prises", small=True, outline=True)
        c.button(rx + 18, y + 116, 232, "Démarrer la surveillance…", disabled=True, small=True)
        c.button(rx + 262, y + 116, 232, "Arrêter la surveillance…", small=True)
        y += card_h + 16
        c.card(x, y, half, 207, "3 · Écoute et décisions", "VALIDATIONS SÉPARÉES")
        c.button(x + 18, y + 67, 250, "Choisir une variante", small=True, outline=True)
        c.wrapped(x + 18, y + 109, "Aucune variante prête à écouter.", half - 36, 11, COLORS["warning"], max_lines=1)
        module_checkbox(c, x + 18, y + 139, "J’approuve l’audio", False)
        module_checkbox(c, x + 216, y + 139, "Transcription complète", False, disabled=True)
        c.button(x + 18, y + 166, 258, "Enregistrer ces décisions…", disabled=True, small=True)
        rx = x + half + gap
        c.card(rx, y, half, 207, "4 · Ajouter à CapCut", "ÉCRITURE EN FIN DE TIMELINE")
        c.wrapped(rx + 18, y + 70, "Aucun draftId CapCut ni titre exact n’est lié au projet.", half - 36, 11, COLORS["warning"], max_lines=2)
        c.button(rx + 18, y + 123, 250, "Précontrôler l’ajout CapCut", disabled=True, small=True)
        c.button(rx + 278, y + 123, 286, "Ajouter à la fin de la timeline…", disabled=True, small=True)
        c.text(x, y + 221, "Toutes les actions allowlistées · 13", 11, COLORS["muted"])
        return True

    if module_id == "capcut":
        y = module_context(c, x, y, w, "Projet et brouillon liés", ["projectId : aucun projet", "draftId CapCut : aucune liaison"], warning="Un brouillon lié avec son titre exact est nécessaire pour auditer ou modifier les raccords.", change_label="Changer le projet actif…")
        c.button(x, y - 2, 240, "Auditer le brouillon lié", disabled=True, small=True)
        y += 44
        gap, leftw = 18, int(w * .47)
        c.card(x, y, leftw, 262, "Templates de transition personnalisés", "1–24 ÉTAPES PAR TEMPLATE")
        c.button(x + leftw - 260, y + 14, 112, "Nouveau template", small=True)
        c.button(x + leftw - 140, y + 14, 116, "Importer JSON…", small=True, outline=True)
        c.button(x + leftw - 140, y + 54, 116, "Exporter JSON…", small=True, outline=True)
        c.text(x + 18, y + 88, "Aucun template personnalisé enregistré.", 12, COLORS["muted"])
        c.text(x + 18, y + 126, "Créer un template", 14, COLORS["text"], semibold=True)
        c.text(x + 18, y + 158, "Nom", 11, COLORS["muted"])
        c.rect((x + 70, y + 151, x + leftw - 24, y + 181), COLORS["surface2"], COLORS["line"], 5)
        c.text(x + 82, y + 158, "Ex. Rythme doux", 11, COLORS["subtle"])
        c.text(x + 18, y + 199, "1 / 24 transitions · Étape 1 · fondu-panneau", 11, COLORS["muted"])
        c.button(x + 18, y + 217, 124, "Retirer", disabled=True, small=True)
        c.button(x + 152, y + 217, 154, "Ajouter une étape", small=True, outline=True)
        c.button(x + 316, y + 217, 172, "Enregistrer le template", small=True)
        rx = x + leftw + gap
        rw = right - rx
        c.card(rx, y, rw, 262, "Historique CapCut du projet", "0 OPÉRATION")
        c.rect((rx + 18, y + 66, rx + rw - 178, y + 98), COLORS["surface2"], COLORS["line"], 5)
        c.text(rx + 28, y + 75, "action, identifiant, statut ou erreur…", 10, COLORS["subtle"])
        c.button(rx + rw - 152, y + 65, 132, "Actualiser", small=True)
        c.text(rx + 18, y + 119, "Opérations et résultats  ›", 11, COLORS["blue"])
        c.line((rx + 18, y + 144, right - 18, y + 144))
        c.text(rx + 18, y + 179, "Aucune opération pour ce projet.", 12, COLORS["muted"])
        c.text(x, y + 282, "Actions natives déjà raccordées", 12, COLORS["muted"], semibold=True)
        action_labels = ["Lister les adaptateurs CapCut", "Inspecter un projet CapCut", "Préparer une découpe sans écrire", "Préparer un retrait de plages", "Précontrôler une action de transitions", "Appliquer des transitions aux raccords", "Retirer toutes les transitions", "Restaurer une sauvegarde CapCut"]
        module_action_grid(c, x, y + 304, w, action_labels, cols=4)
        return True

    if module_id == "reuse":
        y = module_context(c, x, y, w, "Contexte explicite", ["projectId : aucun projet", "draftId CapCut : aucune liaison"], warning="Ce module demande un projectId. Aucun projet n’est sélectionné dans le prototype natif. La conversion exige aussi un draftId explicite.", change_label="Changer le projet actif…")
        c.rect((x, y, right, y + 48), COLORS["surface2"], COLORS["line"], 8)
        c.text(x + 16, y + 15, "Réglages, actions et limites recensés", 13, COLORS["text"], semibold=True)
        y += 64
        c.card(x, y, w, 140, "Conversion des sous-titres", "AUCUNE EXÉCUTION")
        c.text(x + 18, y + 73, "Le dernier rapport restera visible ici après sélection d’un projet et précontrôle.", 12, COLORS["muted"])
        c.text(x + 18, y + 102, "Résultat : aucune exécution enregistrée · identifiant de module copiable", 11, COLORS["subtle"])
        c.button(right - 262, y + 90, 238, "Copier l’identifiant du module", small=True, outline=True)
        module_action_grid(c, x, y + 158, w, ["Précontrôler la conversion des légendes Pro", "Convertir les légendes Pro en textes standards"], cols=2)
        return True

    if module_id == "comparison":
        y = module_context(c, x, y, w, "Projet de comparaison", ["projectId : aucun projet", "Révision de comparaison : 0"], change_label="Changer le projet actif…")
        module_empty_gate(c, x, y, right, "Aucune comparaison à afficher", "Le projet natif ne contient pas encore de contexte de comparaison. Sélectionne un projet pour consulter ou reprendre son état.")
        return True

    if module_id == "motion":
        y = module_context(c, x, y, w, "Projet Motion", ["projectId actif : aucun", "draftId CapCut : aucune liaison"], change_label="Changer le projet actif…")
        c.card(x, y, w, 222, "Brouillon Motion", "ÉDITEUR DISPONIBLE APRÈS SÉLECTION DU PROJET")
        c.text(x + 24, y + 84, "Sélectionnez un projet natif pour créer ou reprendre un brouillon Motion.", 16, COLORS["muted"])
        c.text(x + 24, y + 121, "Le brouillon est isolé par projectId; ses médias restent dans Desktop.", 12, COLORS["subtle"])
        c.button(x + 24, y + 158, 342, "Ouvrir les 123 templates vidéo HyperFrames  ›", small=True, outline=True)
        return True

    if module_id == "dynamic-text":
        y = module_context(c, x, y, w, "Projet lié", ["projectId : aucun projet", "draftId : aucune liaison"], change_label="Changer le projet actif…")
        gap, leftw = 16, int(w * .53)
        c.card(x, y, leftw, 386, "Réglages du titre et du texte", "APERÇU · 540 × 960 · 30 FPS · 9:16")
        c.text(x + 18, y + 80, "Template", 11, COLORS["muted"])
        c.button(x + 92, y + 68, 230, "Sous-titre propre", small=True, outline=True)
        c.text(x + 18, y + 108, "Lecture stable, contraste élevé et mouvement discret.", 10, COLORS["subtle"])
        c.text(x + 18, y + 145, "Titre de sortie", 11, COLORS["muted"])
        c.rect((x + 18, y + 165, x + leftw - 18, y + 197), COLORS["surface2"], COLORS["line"], 5)
        c.text(x + 30, y + 174, "Sous-titre propre", 11, COLORS["text"])
        c.text(x + 18, y + 215, "Texte · jusqu’à 5 000 caractères · 400 cues", 11, COLORS["muted"])
        c.rect((x + 18, y + 237, x + leftw - 18, y + 294), COLORS["surface2"], COLORS["line"], 6)
        c.text(x + 30, y + 247, "Voici une idée claire à retenir", 12, COLORS["text"])
        c.text(x + leftw - 28, y + 299, "31 / 5 000", 9, COLORS["subtle"], anchor="ra")
        c.text(x + 18, y + 325, "Durée 30 s · zone sûre lower · maximum 2 lignes", 11, COLORS["muted"])
        module_checkbox(c, x + 18, y + 354, "Afficher la barre de progression", True)
        c.text(x + 310, y + 354, "Accent  #c9f467", 11, COLORS["muted"])
        rx = x + leftw + gap
        c.card(rx, y, right - rx, 386, "Aperçu natif", "1080 × 1920 · 30 FPS · CAPCUT ÉDITABLE")
        preview_x, preview_y, pw, ph = rx + 115, y + 68, 190, 262
        c.rect((preview_x, preview_y, preview_x + pw, preview_y + ph), COLORS["black"], COLORS["line"], 10)
        c.text(preview_x + pw / 2, preview_y + 28, "Sous-titre propre", 9, COLORS["muted"], anchor="mm")
        c.text(preview_x + pw / 2, preview_y + ph - 76, "Voici", 18, COLORS["white"], bold=True, anchor="mm")
        c.rect((preview_x + 20, preview_y + ph - 32, preview_x + pw - 20, preview_y + ph - 27), COLORS["surface3"], None, 2)
        c.rect((preview_x + 20, preview_y + ph - 32, preview_x + pw * .55, preview_y + ph - 27), COLORS["accent"], None, 2)
        c.text(rx + 18, y + 345, "Précontrôle prêt · 6 mots · environ 1 ligne · 30 s", 10, COLORS["success"])
        y += 402
        c.card(x, y, w, 134, "Cues synchronisés · 6 mots", "EXPORTS SÉPARÉS DU BROUILLON")
        c.button(x + 18, y + 70, 130, "Copier le SRT", small=True, outline=True)
        c.button(x + 158, y + 70, 190, "Copier le manifeste JSON", small=True, outline=True)
        c.button(x + 358, y + 70, 308, "Enregistrer SRT + manifeste", disabled=True, small=True)
        c.button(x + 676, y + 70, 364, "Créer la demande et précontrôler le MP4", disabled=True, small=True)
        c.text(x + 18, y + 112, "Le rendu final exige une confirmation Desktop et le verrou partagé de rendu lourd.", 10, COLORS["subtle"])
        return True

    if module_id == "quiz-video":
        module_empty_gate(c, x, y, right, "Choisis un projet natif", "Sélectionne un projet avant de créer un quiz vidéo ou d’enregistrer ses résultats.", "Choisir un projet…")
        return True

    if module_id == "frame-animation":
        y = module_context(c, x, y, w, "Projet et brouillon liés", ["projectId : aucun projet", "draftId CapCut : aucune liaison"], warning="Choisis un projet lié au brouillon CapCut avec un titre exact correspondant.", change_label="Changer le projet actif…")
        c.card(x, y, w, 78, "Captures du brouillon", "ÉTAT DU CONTEXTE")
        c.text(x + 18, y + 51, "Aucune timeline inspectée dans le contexte courant.", 12, COLORS["muted"])
        actions = ["Inspecter les vidéos visibles d’un brouillon CapCut", "Précontrôler une session de captures", "Capturer les portions vidéo visibles", "Rendre l’animation MP4 des captures", "Insérer l’animation sur une nouvelle piste CapCut"]
        module_action_grid(c, x, y + 94, w, actions, cols=2)
        return True

    if module_id == "visual-variation":
        y = module_context(c, x, y, w, "Projet et brouillon liés", ["projectId : aucun projet", "draftId CapCut : aucune liaison"], warning="Choisis un projet lié au brouillon CapCut avec un titre exact correspondant.", change_label="Changer le projet actif…")
        c.card(x, y, w, 112, "Médias vidéo du brouillon", "AUCUN RAPPORT CHARGÉ")
        c.text(x + 18, y + 70, "Inspecte d’abord les médias puis coche explicitement ceux à traiter.", 12, COLORS["muted"])
        actions = ["Inspecter les médias CapCut pour variations", "Précontrôler une variation visuelle", "Ajouter ou corriger une piste miroir", "Créer les variantes vidéo image-only", "Consulter l’état de la surveillance", "Démarrer la surveillance miroir automatique", "Arrêter la surveillance miroir automatique"]
        module_action_grid(c, x, y + 128, w, actions, cols=3)
        watcher_y = y + 128 + 58 + ((len(actions) + 2) // 3) * 52 + 14
        c.card(x, watcher_y, w, 104, "Surveillance miroir persistante", "ÉTAT NON CHARGÉ")
        c.text(x + 18, watcher_y + 69, "Le watcher ne traite que les médias sélectionnés; état SQLite et worker restaurés au démarrage.", 11, COLORS["muted"])
        c.text(right - 18, watcher_y + 69, "Choisis « Consulter l’état » pour charger le statut.", 10, COLORS["subtle"], anchor="ra")
        return True

    if module_id == "compilation":
        y = module_context(c, x, y, w, "Projet et brouillon liés", ["projectId : aucun projet", "draftId CapCut : aucune liaison"], warning="Un brouillon CapCut lié est nécessaire pour inspecter les médias et préparer la compilation.", change_label="Changer le projet actif…")
        c.card(x, y, w, 112, "Inspection du brouillon", "AUCUN PROJET LIÉ")
        c.button(x + 18, y + 66, 270, "Inspecter le draft et ses médias", small=True, outline=True)
        c.button(x + 304, y + 66, 214, "Actualiser l’inspection", disabled=True, small=True)
        return True

    if module_id == "hyperframes":
        c.card(x, y, w, 138, "Démo de référence", "RESSOURCES FOURNIES AVEC LE MODULE")
        c.text(x + 18, y + 70, "10 s · 1080 × 1920 · 30 fps", 11, COLORS["muted"])
        c.button(x + 18, y + 90, 176, "Lire la démo", small=True, outline=True)
        c.button(x + 204, y + 90, 210, "Enregistrer le MP4 original…", small=True, outline=True)
        c.button(x + 424, y + 90, 220, "Enregistrer le WebM original…", small=True, outline=True)
        c.button(x + 654, y + 90, 220, "Enregistrer les sous-titres VTT…", small=True, outline=True)
        y += 154
        y = module_context(c, x, y, w, "Projet Desktop actif", ["projectId : aucun projet"], warning="Choisis un projet Desktop avant le précontrôle HyperFrames.", change_label="Changer de projet…")
        gap, half = 16, (w - 16) / 2
        c.card(x, y, half, 206, "Composition HyperFrames", "APERÇU RAPIDE")
        c.button(x + 18, y + 70, 188, "Aperçu rapide", small=True, outline=True)
        c.text(x + 220, y + 77, "production/hyperframes · 1080×1920 · 30 fps", 10, COLORS["muted"])
        c.button(x + 18, y + 119, 220, "Précontrôler HyperFrames", small=True)
        c.button(x + 250, y + 119, 258, "Rendre la composition", small=True, outline=True)
        c.text(x + 18, y + 165, "Le choix ouvre Scripts agents; rien ne démarre directement.", 10, COLORS["subtle"])
        rx = x + half + gap
        c.card(rx, y, half, 206, "Résultats récupérables", "AUCUN RENDU POUR CE PROJET")
        c.button(rx + 18, y + 68, 210, "Copier la requête agent v1", disabled=True, small=True)
        c.wrapped(rx + 18, y + 115, "Le rendu demande une approbation Desktop; la requête CLI ne peut pas l’autoriser.", half - 36, 11, COLORS["muted"], max_lines=2)
        return True

    if module_id == "vectorize":
        y = module_context(c, x, y, w, "Projet et brouillon liés", ["projectId : aucun projet", "draftId CapCut : aucune liaison"], warning="Choisis un projet lié au brouillon CapCut avec les titres Studio et CapCut exactement correspondants.", change_label="Changer le projet actif…")
        c.button(x, y - 2, 242, "Actualiser les images CapCut", disabled=True, small=True)
        c.card(x, y + 42, w, 170, "Profil de vectorisation", "ILLUSTRATION COULEUR")
        c.button(x + 18, y + 98, 240, "Illustration couleur", small=True, outline=True)
        c.text(x + 284, y + 108, "Prompt facultatif", 11, COLORS["muted"])
        c.rect((x + 425, y + 91, right - 110, y + 128), COLORS["surface2"], COLORS["line"], 5)
        c.text(x + 438, y + 101, "Décris le rendu souhaité…", 10, COLORS["subtle"])
        c.text(right - 98, y + 102, "0 / 600", 9, COLORS["subtle"])
        c.button(right - 86, y + 91, 68, "Copier", small=True, outline=True)
        c.text(x + 18, y + 151, "Choisis une photo du brouillon avant le précontrôle Vectorize.", 10, COLORS["warning"])
        actions = ["Précontrôler Vectorize", "Vectoriser et animer l’illustration", "Ajouter le rendu dans une nouvelle piste CapCut"]
        module_action_grid(c, x, y + 228, w, actions, cols=3)
        return True

    if module_id == "scripts":
        c.rect((x, y, right, y + 44), COLORS["surface2"], COLORS["line"], 8)
        c.text(x + 16, y + 14, "projectId actif : desktop-global · aucun shell libre", 11, COLORS["muted"])
        c.button(right - 202, y + 5, 184, "Actualiser le registre", small=True, outline=True)
        y += 58
        gap, leftw = 16, 570
        c.card(x, y, leftw, 510, "Registre des scripts", "93 RÉSULTATS")
        c.rect((x + 18, y + 62, x + leftw - 18, y + 96), COLORS["surface2"], COLORS["line"], 5)
        c.text(x + 30, y + 71, "nom, famille, commande…", 11, COLORS["subtle"])
        scripts = ["Vérifier Node.js", "Vérifier Python", "Vérifier FFmpeg", "Contrôler les outils vidéo locaux", "Créer des planches de captures vidéo", "Précontrôler un rendu Quiz vidéo", "Rendre le quiz vidéo", "Précontrôler HyperFrames"]
        sy = y + 112
        for i, label in enumerate(scripts):
            selected = i == 0
            if selected:
                c.rect((x + 12, sy - 4, x + leftw - 12, sy + 37), COLORS["accent_dark"], None, 5)
            c.text(x + 24, sy + 4, label, 12, COLORS["text"] if selected else COLORS["muted"], semibold=selected)
            c.text(x + leftw - 31, sy + 4, "›", 15, COLORS["accent"] if selected else COLORS["subtle"])
            sy += 44
        rx = x + leftw + gap
        rw = right - rx
        c.card(rx, y, rw, 332, "Vérifier Node.js", "ACTION SÉLECTIONNÉE")
        c.wrapped(rx + 18, y + 68, "Confirme que le runtime Node attendu est disponible.", rw - 36, 12, COLORS["muted"], max_lines=2)
        c.text(rx + 18, y + 122, "node · risque read · durée estimée 2 s · réversible true", 10, COLORS["subtle"])
        c.text(rx + 18, y + 158, 'cpuThreads: 1 · locks: [] · memoryMiB: 256 · profile: "light"', 10, COLORS["muted"])
        c.text(rx + 18, y + 205, "Paramètres", 11, COLORS["muted"], semibold=True)
        c.text(rx + 18, y + 235, "Aucun paramètre demandé", 11, COLORS["subtle"])
        c.text(rx + 18, y + 270, "Résultat attendu · version Node.js dans le journal", 10, COLORS["muted"])
        c.button(rx + 18, y + 287, 266, "1 · Précontrôler et afficher le plan", small=True)
        c.button(rx + 296, y + 287, 226, "2 · Confirmer et démarrer", disabled=True, small=True)
        return True

    if module_id == "dossiers":
        gap, half = 16, (w - 16) / 2
        c.card(x, y, half, 182, "Dossier du projet actif", "AUCUN PROJET ACTIF")
        c.text(x + 18, y + 67, "Choisis un projet dans Projets.", 12, COLORS["muted"])
        c.text(x + 18, y + 93, "Le titre doit correspondre exactement au dossier lié.", 10, COLORS["subtle"])
        c.button(x + 18, y + 125, 260, "Prévisualiser le prochain dossier", disabled=True, small=True)
        rx = x + half + gap
        c.card(rx, y, half, 182, "Importer un dossier de projets", "SOURCE EN LECTURE SEULE")
        c.wrapped(rx + 18, y + 65, "Les artefacts sont copiés en flux puis ajoutés après vérification des identifiants et titres.", half - 36, 10, COLORS["muted"], max_lines=2)
        c.text(rx + 18, y + 111, "project/", 11, COLORS["text"], semibold=True)
        c.button(rx + 18, y + 132, 204, "Prévisualiser l’import", small=True, outline=True)
        y += 198
        c.card(x, y, w, 116, "Références du workspace", "ACCÈS AUX CONSIGNES")
        for i, label in enumerate(["Index des projets", "Règles de project/", "Mémoire opérationnelle"]):
            c.button(x + 18 + i * 232, y + 58, 216, label, small=True, outline=True)
        y += 132
        c.card(x, y, w, 214, "Dossiers locaux", "0 RÉSULTAT")
        c.rect((x + 18, y + 58, x + 500, y + 90), COLORS["surface2"], COLORS["line"], 5)
        c.text(x + 29, y + 66, "Identifiant, titre, type…", 10, COLORS["subtle"])
        module_checkbox(c, x + 520, y + 67, "Trier par type", False)
        c.button(right - 160, y + 57, 142, "Actualiser", small=True, outline=True)
        c.text(x + 18, y + 124, "Aucun dossier numérique disponible dans ce contexte.", 12, COLORS["muted"])
        c.text(x + 18, y + 160, "Action raccordée · Auditer la parité des projets entre dossiers, web et Desktop", 10, COLORS["subtle"])
        return True

    if module_id == "media":
        y = module_context(c, x, y, w, "Projet natif", ["projectId : aucun projet"], warning="Ce module exige un projet natif actif.", change_label="Changer de projet actif…")
        module_empty_gate(c, x, y, right, "Inventaire non chargé", "Les médias, filtres et traitements proviennent du projet CapCut actif. Sélectionne un projet pour les afficher.")
        return True

def destination_page(c, x, y, right, screen):
    key = screen["type"]
    if key == "home":
        home(c, x, y, right, screen.get("dock"), screen.get("add_menu", False))
    elif key == "module":
        module_body(c, x, y, right, screen["module"])
    elif key == "projects":
        page_header(c, x, y, right, "REGISTRE CANONIQUE", "Projets et import", "Actualise le registre partagé puis active explicitement un projet.", "Aucun projet actif", "Première synchronisation en attente")
        y += 150
        c.card(x, y, right - x, 192, "Synchronisation du registre", "D1 · PROJECTION DES PROJETS")
        c.text(x + 22, y + 93, "Aucun projet importé ou sélectionné.", 17, COLORS["muted"])
        c.button(x + 22, y + 127, 142, "Actualiser", small=True)
        c.pill(x + 182, y + 134, "En attente", "warning", w=135)
        y += 214
        c.card(x, y, right - x, 387, "Bibliothèque locale", "0 PROJET")
        c.text(x + 22, y + 91, "Aucune entrée locale à afficher.", 16, COLORS["muted"])
        c.text(x + 22, y + 124, "Le registre reste l’autorité de l’identité; une projection locale n’est qu’un cache.", 13, COLORS["subtle"])
        for i, h in enumerate(["Projet", "Statut", "projectId", "Révision", "Source", "draftId CapCut"]):
            c.text(x + 22 + [0, 360, 510, 850, 1015, 1210][i], y + 194, h, 12, COLORS["subtle"], semibold=True)
        c.line((x + 18, y + 222, right - 18, y + 222))
        c.button(right - 184, y + 318, 150, "Activer", disabled=True, small=True)
    elif key == "history":
        page_header(c, x, y, right, "SUIVI", "Opérations et résultats", "Retrouve les plans, scripts et artefacts par leur projet et leur état.", "Aucun projet actif", "Aucune opération visible")
        y += 148
        c.rect((x, y, right, y + 72), COLORS["surface2"], COLORS["line"], 10)
        c.text(x + 18, y + 12, "Projet · recette · script · identifiant", 12, COLORS["muted"])
        c.rect((x + 18, y + 35, x + 570, y + 62), COLORS["bg"], COLORS["line"], 5)
        c.text(x + 30, y + 40, "Rechercher…", 12, COLORS["subtle"])
        c.text(x + 598, y + 40, "Statut", 13, COLORS["muted"])
        c.button(x + 660, y + 29, 186, "Tous les statuts", small=True, outline=True)
        c.button(right - 152, y + 29, 132, "Actualiser", small=True)
        y += 94
        c.card(x, y, right - x, 478, "Opérations et artefacts", "PLANS NATIFS · SCRIPTS AGENTS")
        for i, label in enumerate(["Type", "Projet", "État", "Début", "Résultats"]):
            c.text(x + 22 + [0, 320, 680, 860, 1080][i], y + 88, label, 12, COLORS["muted"], semibold=True)
        c.line((x + 18, y + 116, right - 18, y + 116))
        c.text((x + right) / 2, y + 250, "Aucune opération dans le profil isolé", 18, COLORS["muted"], semibold=True, anchor="mm")
        c.text((x + right) / 2, y + 287, "Les sorties apparaîtront avec leur projectId et leur statut.", 13, COLORS["subtle"], anchor="mm")
    elif key == "production":
        page_header(c, x, y, right, "PRÉPARATION", "Nouvelle production", "Décris le résultat attendu; le profil détermine les sources requises et les contrôles.", "Aucun projet actif", "Aucun plan construit")
        y += 148
        c.card(x, y, 494, 598, "Profil de production", "9 PROFILS DISPONIBLES")
        profs = ["Tutoriel logiciel", "Présentation d’un produit ou d’un lieu réel", "Explication de données", "Récit fictif ou conceptuel", "Production hybride", "Test comparatif", "Transformation avant / après", "Récit documentaire", "Réaction documentée"]
        for i, p in enumerate(profs):
            yy = y + 78 + i * 48
            c.pill(x + 22, yy, f"{i + 1:02d}", "accent" if i == 0 else "neutral", w=46, h=29)
            c.text(x + 82, yy + 4, p, 13, COLORS["text"] if i == 0 else COLORS["muted"])
        rx = x + 514
        c.card(rx, y, right - rx, 598, "Brief et sources", "TUTORIEL LOGICIEL")
        c.text(rx + 22, y + 88, "Titre", 13, COLORS["muted"])
        c.rect((rx + 22, y + 112, right - 22, y + 150), COLORS["bg"], COLORS["line"], 6)
        c.text(rx + 38, y + 122, "Donner un titre à la production…", 13, COLORS["subtle"])
        c.text(rx + 22, y + 177, "Résultat attendu", 13, COLORS["muted"])
        c.rect((rx + 22, y + 201, right - 22, y + 283), COLORS["bg"], COLORS["line"], 6)
        c.text(rx + 38, y + 214, "Décrire le résultat…", 13, COLORS["subtle"])
        c.text(rx + 22, y + 315, "Sources requises par le profil", 14, COLORS["text"], semibold=True)
        c.rect((rx + 22, y + 350, right - 22, y + 418), COLORS["surface2"], COLORS["line"], 7)
        c.text(rx + 40, y + 366, "Aucune source ajoutée", 13, COLORS["muted"])
        c.button(rx + 22, y + 464, right - rx - 44, "Construire et enregistrer le plan", disabled=True)
    elif key == "import":
        page_header(c, x, y, right, "MIGRATION CONTRÔLÉE", "Importer les projets", "Prévisualise le fichier et les différences avant toute copie.", "Aucun projet actif", "Aucun aperçu chargé")
        y += 150
        c.card(x, y, right - x, 243, "Base D1", "SOURCE SQLITE")
        c.text(x + 22, y + 94, "Fichier SQLite D1", 14, COLORS["muted"])
        c.rect((x + 22, y + 120, right - 260, y + 161), COLORS["bg"], COLORS["line"], 6)
        c.text(x + 36, y + 131, "Choisir un fichier…", 13, COLORS["subtle"])
        c.button(right - 214, y + 118, 182, "Prévisualiser", disabled=True, small=True)
        c.text(x + 22, y + 190, "Nouveaux · identiques · checkpoints · conflits · liaisons sûres ou bloquées", 12, COLORS["muted"])
        y += 265
        c.card(x, y, right - x, 324, "Export localStorage / IndexedDB", "IMPORT JSON · LIMITE 512 MIO")
        c.text(x + 22, y + 94, "Les données sont inspectées avant confirmation; la source reste intacte en cas d’annulation.", 14, COLORS["muted"])
        c.rect((x + 22, y + 133, right - 260, y + 174), COLORS["bg"], COLORS["line"], 6)
        c.text(x + 36, y + 144, "Choisir un export…", 13, COLORS["subtle"])
        c.button(right - 214, y + 131, 182, "Prévisualiser", disabled=True, small=True)
        c.button(x + 22, y + 226, 212, "Effacer l’aperçu", disabled=True, small=True, outline=True)
        c.button(right - 264, y + 226, 232, "Confirmer l’import", disabled=True, small=True)
    elif key == "settings":
        page_header(c, x, y, right, "APPLICATION", "Préférences et informations", "Régle les choix d’affichage et consulte le profil local.", "Profil Desktop", "Valeurs par défaut du profil de diagnostic")
        y += 146
        c.card(x, y, 830, 565, "Apparence", "THÈME ET DENSITÉ")
        c.text(x + 22, y + 92, "Thème de l’application", 14, COLORS["muted"])
        for i, label in enumerate(["Clair", "Sombre", "Automatique"]):
            c.pill(x + 22 + i * 123, y + 124, label, "accent" if label == "Automatique" else "neutral", w=112, h=34)
        c.text(x + 22, y + 203, "Densité de l’interface", 14, COLORS["muted"])
        c.pill(x + 22, y + 235, "Standard", "accent", w=132, h=34)
        c.pill(x + 166, y + 235, "Compact", "neutral", w=132, h=34)
        c.text(x + 22, y + 320, "Disposition des panneaux", 14, COLORS["muted"])
        for i, label in enumerate(["Terminal à gauche", "À droite", "En bas"]):
            c.pill(x + 22 + i * 164, y + 352, label, "accent" if label == "À droite" else "neutral", w=150, h=34)
        c.card(x + 850, y, right - x - 850, 565, "Profil local", "STOCKAGE ET VERSION")
        c.text(x + 872, y + 93, "Dossier de données local", 13, COLORS["muted"])
        c.rect((x + 872, y + 119, right - 22, y + 174), COLORS["bg"], COLORS["line"], 6)
        c.text(x + 889, y + 134, "Chemin du profil Desktop", 13, COLORS["subtle"])
        c.button(x + 872, y + 193, 160, "Copier le chemin", small=True)
        c.button(x + 1042, y + 193, 160, "Ouvrir le dossier", small=True, outline=True)
        c.line((x + 872, y + 245, right - 22, y + 245))
        c.text(x + 872, y + 272, "À propos", 14, COLORS["text"], semibold=True)
        c.text(x + 872, y + 310, "Track Content Desktop · version 0.1.0", 13, COLORS["muted"])
    elif key == "sites":
        page_header(c, x, y, right, "NAVIGATEUR ET MÉDIAS", "Sites et médias", "Parcours WebView2 et recherche média dans le panneau Agent.", "Aucun projet actif", "Sélectionner un projet pour rechercher des médias")
        y += 145
        # Browser chrome remains the work surface; agent remains a separate inspector.
        c.card(x, y, right - x, 78, "Favoris", "NAVIGATION HTTP / HTTPS")
        c.text(x + 22, y + 47, "Favoris", 12, COLORS["muted"], semibold=True)
        c.button(x + 88, y + 35, 142, "Meta AI", small=True)
        draw_icon_button(c, x + 238, y + 35, 42, "star")
        c.button(x + 288, y + 35, 84, "Gérer", small=True)
        c.button(x + 380, y + 35, 88, "Ouvrir", small=True)
        draw_icon_button(c, x + 476, y + 35, 42, "pane")
        c.button(x + 526, y + 35, 42, "▭", small=True)
        draw_icon_button(c, x + 576, y + 35, 42, "refresh")
        y += 96
        c.rect((x, y, right, y + 54), COLORS["surface2"], COLORS["line"], 8)
        c.text(x + 18, y + 17, "https://exemple.com", 15, COLORS["subtle"])
        c.button(right - 110, y + 6, 96, "Aller", small=True)
        y += 70
        browser_w = int((right - x) * .72)
        c.rect((x, y, x + browser_w, y + 469), COLORS["surface3"], COLORS["line"], 10)
        c.text(x + browser_w / 2, y + 223, "Choisis un favori ou saisis une adresse Web.", 17, COLORS["muted"], anchor="mm")
        rx = x + browser_w + 18
        c.card(rx, y, right - rx, 469, "Agent et résultats", "FOURNISSEUR · PEXELS")
        c.text(rx + 22, y + 92, "Sélectionne un projet actif pour rechercher ou télécharger des médias.", 13, COLORS["muted"])
        c.text(rx + 22, y + 168, "Type de média", 13, COLORS["muted"])
        c.pill(rx + 22, y + 196, "Images", "neutral", w=98)
        c.pill(rx + 130, y + 196, "Vidéos", "neutral", w=98)
        c.button(rx + 22, y + 260, right - rx - 44, "Rechercher", disabled=True, small=True)
        c.text(rx + 22, y + 326, "Aucune tâche récente.", 13, COLORS["subtle"])
    elif key == "sites-error":
        destination_page(c, x, y, right, {"type":"sites"})
        # A persisted error is visible above the still-usable browser without disabling navigation.
        c.rect((x + 20, y + 108, right - 20, y + 170), COLORS["error_dark"], COLORS["error"], 9)
        c.text(x + 38, y + 123, "Impossible de charger les favoris", 15, COLORS["error"], semibold=True)
        c.button(right - 180, y + 119, 136, "Réessayer", small=True)
    elif key == "sites-manager":
        destination_page(c, x, y, right, {"type":"sites"})
        c.dim(155)
        mw, mh = 1180, 690
        mx, my = (W - mw) // 2, 190
        c.rect((mx, my, mx + mw, my + mh), COLORS["surface"], COLORS["line"], 14, 2)
        c.text(mx + 28, my + 22, "Gérer les favoris", 23, COLORS["text"], semibold=True)
        c.text(mx + mw - 35, my + 24, "×", 19, COLORS["muted"], anchor="mm")
        c.text(mx + 28, my + 61, "Recherche, création, déplacement et suppression des raccourcis persistés.", 13, COLORS["muted"])
        c.line((mx + 20, my + 92, mx + mw - 20, my + 92))
        lx, ly, lw = mx + 22, my + 112, 610
        c.rect((lx, ly, lx + lw, ly + 44), COLORS["bg"], COLORS["line"], 6)
        c.text(lx + 14, ly + 12, "Rechercher un favori…", 13, COLORS["subtle"])
        c.button(lx + 420, ly + 2, 180, "Ajouter depuis l’adresse", small=True)
        for i, fav in enumerate(["Meta AI", "Google Flow", "Google Vids", "Pexels", "Pixabay"]):
            yy = ly + 60 + i * 66
            if i == 0:
                c.rect((lx, yy, lx + lw, yy + 57), COLORS["surface3"], COLORS["accent"], 7)
            elif i % 2 == 0:
                c.rect((lx, yy, lx + lw, yy + 57), COLORS["surface2"], None, 7)
            c.text(lx + 14, yy + 8, fav, 14, COLORS["text"], semibold=True)
            c.text(lx + 14, yy + 31, "Favori enregistré", 11, COLORS["muted"])
            c.text(lx + 440, yy + 16, "Monter  ·  Descendre", 10, COLORS["accent"] if i == 0 else COLORS["muted"])
        c.button(lx, my + 524, 106, "Ouvrir", small=True)
        c.button(lx + 118, my + 524, 110, "Renommer", small=True)
        c.button(lx + 240, my + 524, 112, "Supprimer", small=True)
        c.button(lx + 364, my + 524, 172, "Importer JSON…", small=True, outline=True)
        rx, rw = mx + 656, 500
        c.text(rx, ly + 4, "Nouveau favori", 16, COLORS["text"], semibold=True)
        c.text(rx, ly + 52, "Nom", 12, COLORS["muted"])
        c.rect((rx, ly + 74, rx + rw, ly + 111), COLORS["bg"], COLORS["line"], 6)
        c.text(rx + 12, ly + 84, "Nom du favori", 13, COLORS["subtle"])
        c.text(rx, ly + 132, "Adresse HTTP / HTTPS", 12, COLORS["muted"])
        c.rect((rx, ly + 154, rx + rw, ly + 191), COLORS["bg"], COLORS["line"], 6)
        c.text(rx + 12, ly + 164, "https://", 13, COLORS["subtle"])
        c.button(rx, ly + 212, 162, "Créer le favori", small=True)
        c.button(rx + 174, ly + 212, 174, "Enregistrer", primary=True, small=True)
        c.text(rx, ly + 288, "Les modifications sont enregistrées dans le profil local.", 12, COLORS["muted"])
    elif key == "tools":
        c.text(x, y - 3, "CDP access : toujours activé. Récupère l’endpoint avec `browser cdp`.", 11, COLORS["muted"])
        vx, vy, vr, vb = x, y + 23, right, y + 538
        c.rect((vx, vy, vr, vb), "#F4F7FA", COLORS["line"], 10)
        mw, mh = 720, 286
        mx, my = (vx + vr - mw) // 2, (vy + vb - mh) // 2
        c.rect((mx, my, mx + mw, my + mh), COLORS["white"], "#D8E1EA", 16)
        c.pill(mx + 325, my + 31, "↗", "blue", w=46, h=46)
        c.text(mx + mw / 2, my + 116, "Votre espace de production web", 23, "#14223B", semibold=True, anchor="mm")
        c.text(mx + mw / 2, my + 161, "Vérifiez le service local pour ouvrir /tools dans cette fenêtre.", 14, "#40516B", anchor="mm")
    elif key == "tools-recovery":
        destination_page(c, x, y, right, {"type":"tools"})
        c.dim(115)
        c.rect((x + 500, y + 165, x + 1020, y + 348), COLORS["surface2"], COLORS["line"], 12)
        c.text(x + 527, y + 188, "Réessayer le chargement de /tools ?", 17, COLORS["text"], semibold=True)
        c.wrapped(x + 527, y + 227, "Les sessions, les projets et les données locales restent conservés.", 460, 13, COLORS["muted"])
        c.button(x + 527, y + 285, 120, "Annuler", small=True, outline=True)
        c.button(x + 659, y + 285, 160, "Réessayer", primary=True, small=True)
    elif key == "stickman-motion" or key == "stickman-template":
        title = "Stickman · test mouvement" if key == "stickman-motion" else "Stickman · modèle de scène"
        page_header(c, x, y, right, "RESSOURCES COMPLÉMENTAIRES", title, "Préparer un prompt et un aperçu sans image de référence chargée.", "Aucun projet actif", "Aucune image de référence")
        y += 145
        c.card(x, y, 470, 590, "Paramètres de génération", "IMAGE DE RÉFÉRENCE")
        c.button(x + 22, y + 86, 426, "Choisir une image…", small=True, outline=True)
        c.text(x + 22, y + 154, "Prompt maître", 14, COLORS["muted"])
        c.rect((x + 22, y + 182, x + 448, y + 322), COLORS["bg"], COLORS["line"], 8)
        c.text(x + 38, y + 200, "Consigne de cohérence…", 13, COLORS["subtle"])
        if key == "stickman-motion":
            c.text(x + 22, y + 352, "9 poses repères", 13, COLORS["muted"])
            c.button(x + 22, y + 394, 204, "Copier la consigne", small=True)
            c.button(x + 238, y + 394, 210, "Exporter le manifeste", small=True, outline=True)
        else:
            c.text(x + 22, y + 352, "Preset de scène", 13, COLORS["muted"])
            c.button(x + 22, y + 382, 426, "Sélectionner un preset…", small=True, outline=True)
            c.button(x + 22, y + 438, 204, "Copier le modèle", small=True)
            c.button(x + 238, y + 438, 210, "Exporter le manifeste", small=True, outline=True)
        rx = x + 490
        c.card(rx, y, right - rx, 590, "Aperçu vidéo intégré", "LECTEUR DE RÉFÉRENCE")
        c.rect((rx + 22, y + 88, right - 22, y + 430), COLORS["bg"], COLORS["line"], 10)
        c.text((rx + right) / 2, y + 244, "Aucune image chargée", 17, COLORS["muted"], anchor="mm")
        c.text(rx + 22, y + 465, "0:00 / 0:00", 12, COLORS["muted"])
        c.button(right - 230, y + 496, 208, "Préparer le média", disabled=True, small=True)


SCREENS = []
SCREENS += [
    {"file":"home-active-terminal-menu.png", "title":"Accueil agents · projet actif · Terminal et menu +", "type":"home-right", "active":"home", "project_active":True, "state":"Capture utilisateur · 5 exécutions, 0 active, 4 validations HyperFrames."},
    {"file":"projects-empty.png", "title":"Projets et import · aucun projet dans la fixture", "type":"projects", "active":"projects", "state":"Fixture de diagnostic isolée · synchronisation en attente."},
    {"file":"history-empty.png", "title":"Opérations et résultats · état initial", "type":"history", "active":"history", "state":"Fixture de diagnostic isolée · aucune opération."},
    {"file":"production-empty.png", "title":"Nouvelle production · profil par défaut", "type":"production", "active":"production", "state":"Fixture de diagnostic isolée · aucun projet."},
    {"file":"import-empty.png", "title":"Importer les projets · aucun fichier choisi", "type":"import", "active":"import", "state":"Fixture de diagnostic isolée · aucun aperçu chargé."},
    {"file":"sites-empty.png", "title":"Sites et médias · WebView vide", "type":"sites", "active":"sites", "state":"Fixture de diagnostic isolée · navigateur vide."},
    {"file":"sites-favorites-error.png", "title":"Sites et médias · erreur de chargement des favoris", "type":"sites-error", "active":"sites", "state":"Erreur visible · navigation conservée."},
    {"file":"sites-favorites-manager.png", "title":"Sites et médias · gestionnaire des favoris", "type":"sites-manager", "active":"sites", "state":"Cinq favoris persistés dans le profil temporaire."},
    {"file":"settings-default.png", "title":"Paramètres · valeurs par défaut du profil", "type":"settings", "active":"settings", "tabs":True, "state":"Fixture de diagnostic isolée · thème Automatique, densité Standard."},
    {"file":"tools-webview-empty.png", "title":"Outils web · service local à vérifier", "type":"tools", "active":"tools", "tabs":True, "dock":{"tab":"Journal"}, "dock_y":700, "state":"Capture de diagnostic native · WebView locale vide."},
    {"file":"tools-recovery-dialog.png", "title":"Outils web · reprise du chargement", "type":"tools-recovery", "active":"tools", "tabs":True, "dock":{"tab":"Journal"}, "dock_y":700, "state":"Dialogue de reprise de la WebView."},
    {"file":"stickman-motion-empty.png", "title":"Stickman · test mouvement sans référence", "type":"stickman-motion", "active":"reference-motion", "tabs":True, "state":"Fixture de diagnostic isolée · aucune image de référence."},
    {"file":"stickman-template-empty.png", "title":"Stickman · modèle de scène sans référence", "type":"stickman-template", "active":"reference-template", "tabs":True, "state":"Fixture de diagnostic isolée · aucune image de référence."},
]
for module_id, (title, group, summary, layout) in MODULE_META.items():
    SCREENS.append({"file":f"module-{module_id}.png", "title":f"{title} · aucun projet actif", "type":"module", "module":module_id, "active":"home", "tabs":True, "state":"Capture de diagnostic · aucun projet, média ou brouillon sélectionné."})

# Additional states shown in the user screenshots; shell position changes are deliberate.
SCREENS += [
    {"file":"browser-right-docked.png", "title":"Navigateur intégré · dock à droite", "type":"browser-right", "active":"home", "project_active":True, "state":"Capture utilisateur · favoris et champ HTTP/HTTPS."},
    {"file":"browser-expanded.png", "title":"Navigateur intégré · zone de travail agrandie", "type":"browser-expanded", "active":"home", "project_active":True, "state":"Capture utilisateur · contrôle de restauration visible."},
    {"file":"terminal-bottom-stopped.png", "title":"Panneau bas · Terminal 1 arrêté", "type":"dock-only", "active":"home", "project_active":True, "dock":{"tab":"Terminal"}, "dock_y":632, "state":"Capture utilisateur · onglets Terminal, Journal, Ports, Sortie et panneau Terminal droit actif."},
    {"file":"ports-bottom-live.png", "title":"Panneau bas · liste des ports locaux", "type":"dock-only", "active":"home", "project_active":True, "dock":{"tab":"Ports"}, "dock_y":648, "state":"Capture utilisateur · 128 ports, premières lignes visibles et panneau Terminal droit actif."},
    {"file":"tools-mode.png", "title":"Espace Outils web · Terminal à droite et Ports en bas", "type":"tools-mode", "active":"home", "state":"Capture utilisateur · WebView locale, Terminal à droite et Ports en bas; rail masqué comme dans le code natif."},
    {"file":"module-library-open.png", "title":"Bibliothèque · tiroir accessible depuis le rail", "type":"library-drawer", "active":"home", "library_open":True, "state":"Proposition de navigation · catalogue complet déployé sur demande."},
]


def render_screen(screen):
    c = Canvas()
    key = screen["type"]
    if key == "home-right":
        x, y, right, bottom, top = draw_shell(c, active="home", tabs=True, project_active=True)
        dock_x = W - 660
        home(c, x, y, dock_x - 20)
        draw_right_panel(c, dock_x, top, "Terminal", menu_open=True)
    elif key == "browser-right":
        x, y, right, bottom, top = draw_shell(c, active="home", tabs=True, project_active=True)
        dock_x = W - 840
        home(c, x, y, dock_x - 20)
        draw_right_panel(c, dock_x, top, "Navigateur")
    elif key == "browser-expanded":
        x, y, right, bottom, top = draw_shell(c, active="home", tabs=True, project_active=True)
        c.rect((x, top, W - 20, H - 20), COLORS["bg"], COLORS["line"], 8)
        c.rect((x, top, W - 20, top + 48), COLORS["surface"], COLORS["line"])
        for label, offset in [("Infos projet", 18), ("Terminal", 145), ("Navigateur", 252)]:
            active = label == "Navigateur"
            c.pill(x + offset, top + 8, label, "accent" if active else "neutral", w=108, h=31, size=12)
        c.button(W - 166, top + 6, 38, "+", small=True)
        c.button(W - 118, top + 6, 38, "×", small=True)
        c.button(W - 70, top + 6, 36, "□", small=True)
        c.text(x + 22, top + 73, "Navigateur intégré", 21, COLORS["text"], semibold=True)
        c.text(x + 22, top + 106, "Navigation sur tous les domaines en HTTP/HTTPS.", 13, COLORS["muted"])
        c.text(x + 22, top + 148, "Favoris", 13, COLORS["muted"], semibold=True)
        c.button(x + 96, top + 137, 140, "Meta AI", small=True)
        draw_icon_button(c, x + 244, top + 137, 42, "star")
        c.button(x + 294, top + 137, 82, "Gérer", small=True)
        c.button(x + 384, top + 137, 82, "Ouvrir", small=True)
        draw_icon_button(c, x + 476, top + 137, 42, "pane")
        c.button(x + 526, top + 137, 42, "▭", small=True)
        draw_icon_button(c, x + 576, top + 137, 42, "refresh")
        c.rect((x + 22, top + 187, W - 136, top + 229), COLORS["bg"], COLORS["line"], 5)
        c.text(x + 34, top + 198, "https://exemple.com", 14, COLORS["subtle"])
        c.button(W - 104, top + 187, 80, "Aller", small=True)
        c.text(x + 22, top + 240, "Navigation sur tous les domaines en HTTP ou HTTPS.", 11, COLORS["muted"])
        c.rect((x + 1, top + 262, W - 21, H - 21), COLORS["surface3"], COLORS["line"], 6)
        c.text(W / 2, 650, "Choisis un favori ou saisis une adresse Web.", 17, COLORS["muted"], anchor="mm")
    elif key == "dock-only":
        x, y, right, bottom, top = draw_shell(c, active="home", tabs=True, project_active=True, bottom_panel_active=True)
        dock_x = W - 378
        main_right = dock_x - 10
        home(c, x, y, main_right)
        draw_bottom_dock(c, x, screen.get("dock_y", 636), main_right, screen["dock"])
        draw_right_panel(c, dock_x, top, "Terminal")
    elif key in ("tools", "tools-recovery", "tools-mode"):
        # Outils web has its own compact shell: unlike native destinations,
        # its existing implementation hides the navigation rail. Keep the
        # Terminal docked at the right and let the bottom dock fill only the
        # remaining workspace, matching the current native layout behavior.
        c.rect((0, 0, W, H), COLORS["bg"])
        c.rect((0, 0, W, 24), "#DCE0E1")
        c.text(18, 3, "Track Content Desktop", 14, "#111719")
        c.rect((0, 24, W, 82), COLORS["surface"], COLORS["line"])
        c.pill(16, 36, "TC", "accent", w=42, h=32)
        c.text(68, 32, "TRACK CONTENT", 12, COLORS["text"], semibold=True)
        c.text(68, 51, "OUTILS WEB", 9, COLORS["muted"], semibold=True)
        for tx, tw, label, selected in [
            (216, 150, "Accueil agents", False),
            (372, 120, "Projets", False),
            (500, 184, "Nouvelle production", False),
            (690, 132, "Outils web", True),
        ]:
            c.rect((tx, 32, tx + tw, 73), COLORS["surface3"] if selected else COLORS["surface"], COLORS["accent"] if selected else COLORS["line"], 8)
            c.text(tx + 12, 52, label, 12, COLORS["text"] if selected else COLORS["muted"], semibold=selected, anchor="lm")
            c.text(tx + tw - 15, 52, "×", 11, COLORS["subtle"], anchor="mm")
        for icon_x, icon in [(878, "back"), (918, "forward"), (958, "refresh")]:
            c.rect((icon_x, 37, icon_x + 32, 69), COLORS["surface2"], COLORS["line"], 6)
            glyph = {"back": "‹", "forward": "›", "refresh": "↻"}[icon]
            c.text(icon_x + 16, 44, glyph, 21, COLORS["muted"], semibold=True, anchor="mm")
        c.button(1002, 36, 132, "Atelier natif", small=True, outline=True)
        c.button(1142, 36, 238, "Démarrer ou vérifier /tools", primary=True, small=True)
        c.button(1388, 36, 162, "Téléchargements", small=True)
        c.pill(1558, 39, "Terminal", "accent", w=124, h=28, size=11)
        c.pill(1686, 39, "Panneau bas", "accent", w=112, h=28, size=11)
        c.button(1806, 36, 98, "Panneaux", small=True)

        workspace_top = 82
        panel_left = W - 420
        content_left, content_right = 16, panel_left - 16
        c.rect((0, workspace_top, W, H), COLORS["bg"])
        c.text(content_left, 91, "CDP access : toujours activé. Récupère l’endpoint avec `browser cdp`.", 10, COLORS["muted"])

        stage_top, stage_bottom = 116, 648
        c.rect((content_left, stage_top, content_right, stage_bottom), "#F4F7FA", COLORS["line"], 10)
        card_x, card_y = (content_left + content_right - 560) / 2, (stage_top + stage_bottom - 228) / 2
        c.rect((card_x, card_y, card_x + 560, card_y + 228), COLORS["white"], "#D8E1EA", 16)
        c.d.ellipse((card_x + 263, card_y + 25, card_x + 297, card_y + 59), fill=COLORS["blue_dark"])
        c.d.line([(card_x + 272, card_y + 50), (card_x + 289, card_y + 33)], fill=COLORS["blue"], width=3)
        c.d.polygon([(card_x + 289, card_y + 33), (card_x + 282, card_y + 34), (card_x + 288, card_y + 41)], fill=COLORS["blue"])
        c.text(card_x + 280, card_y + 82, "Votre espace de production web", 23, "#14223B", semibold=True, anchor="mm")
        c.text(card_x + 280, card_y + 118, "Vérifiez le service local pour ouvrir /tools dans cette fenêtre.", 14, "#40516B", anchor="mm")
        c.rect((panel_left + 7, workspace_top + 7, W - 7, H - 7), "#0B1012", None, 10)
        draw_right_panel(c, panel_left, workspace_top, "Terminal", include_browser_tab=True)
        dock_y = 648
        c.rect((0, dock_y, panel_left, H), COLORS["surface"], COLORS["line"])
        draw_bottom_dock(c, 8, dock_y + 2, panel_left - 8, screen.get("dock", {"tab":"Ports"}))
        if key == "tools-recovery":
            c.dim(115)
            c.rect((422, 395, 1018, 507), COLORS["white"], "#D8E1EA", 10)
            c.text(438, 405, "Réessayer le chargement de /tools ?", 17, "#14223B", semibold=True)
            c.wrapped(438, 432, "Le document /tools n’a pas confirmé la fin de son chargement. Recréer la vue conserve le profil Tools et les données déjà persistées, mais peut perdre des changements restés uniquement en mémoire.", 562, 12, "#40516B", leading=1.1, max_lines=3)
            c.button(438, 471, 76, "Annuler", small=True, outline=True)
            c.button(522, 471, 118, "Recréer la vue", small=True)
    elif key == "library-drawer":
        x, y, right, bottom, top = draw_shell(c, active="home", tabs=True, project_active=True)
        dock_x = W - 660
        home(c, x, y, dock_x - 20)
        draw_right_panel(c, dock_x, top, "Terminal")
        draw_library_drawer(c)
    else:
        top = screen.get("tabs", True)
        x, y, right, bottom, shell_top = draw_shell(c, active=screen.get("active", "home"), active_module=screen.get("module"), tabs=top, dock=screen.get("dock"), project_active=screen.get("project_active", False), dock_y=screen.get("dock_y"), library_open=screen.get("library_open", False))
        destination_page(c, x, y, right, screen)
    return c


def build_contact_sheet(files, outpath, cols=4, thumb_w=480):
    thumbs = []
    for file in files:
        img = Image.open(OUT / file).convert("RGB")
        h = int(img.height * thumb_w / img.width)
        img = img.resize((thumb_w, h), Image.Resampling.LANCZOS)
        thumbs.append((file, img))
    label_h, gap = 30, 14
    cell_h = thumbs[0][1].height + label_h + gap
    rows = (len(thumbs) + cols - 1) // cols
    sheet = Image.new("RGB", (cols * thumb_w + (cols + 1) * gap, rows * cell_h + (rows + 1) * gap), "#0D1113")
    d = ImageDraw.Draw(sheet)
    for i, (name, img) in enumerate(thumbs):
        xx = gap + (i % cols) * (thumb_w + gap)
        yy = gap + (i // cols) * cell_h
        sheet.paste(img, (xx, yy))
        d.text((xx + 8, yy + img.height + 6), name, font=font(13, True), fill="#EAF1EC")
    sheet.save(outpath, optimize=True)


def main():
    for screen in SCREENS:
        render_screen(screen).save(screen["file"])
    module_files = [s["file"] for s in SCREENS if s["type"] == "module"]
    base_files = [s["file"] for s in SCREENS if s["type"] not in ("module", "browser-right", "browser-expanded", "dock-only", "tools-mode")]
    build_contact_sheet(module_files, OUT / "modules-v5-contact-sheet.png", cols=3, thumb_w=576)
    build_contact_sheet(base_files, OUT / "destinations-v5-contact-sheet.png", cols=3, thumb_w=576)
    build_contact_sheet([s["file"] for s in SCREENS if s["type"] in ("browser-right", "browser-expanded", "dock-only", "tools-mode")], OUT / "docks-v5-contact-sheet.png", cols=2, thumb_w=720)
    spec = {
        "date": "2026-10-08",
        "viewport": {"width": W, "height": H},
        "direction": "Focused Workspace · en-tête de commandes et d’onglets fusionné · rail de destinations · bibliothèque repliable · espace de travail pleine largeur · files de production asymétriques",
        "evidence": "Le code actuel et les captures de diagnostic sont listés dans observations/build-current/README.md. La capture home-active provient de la capture utilisateur; les autres pages natives utilisent les fixtures isolées sans projet.",
        "tokens": COLORS,
        "controls": {
            "shell": ["Fichier", "Modifier", "Affichage", "Aide", "Atelier natif", "Outils web", "Panneaux", "Panneau bas", ">_ Terminal", "Accueil agents", "Projets", "Nouvelle production", "Bibliothèque", "Rechercher un module ou une ressource…"],
            "primary_destinations": [label for _, label, _ in NAV],
            "module_catalog": [name for _, items in MODULES for _, name in items] + ["Stickman · test mouvement", "Stickman · modèle de scène"],
            "home": ["Créer un plan agent", "Projets", "Voir les exécutions", "Consulter les ressources stickman", "Actualiser le suivi", "Plan et tâches", "Exécutions récentes", "Échecs et validations à reprendre", "Nouveau terminal", "Navigateur intégré", "Ouvrir une image ou une vidéo…"],
            "dock": ["Terminal", "Journal", "Ports", "Sortie", "Terminal 1", "Actualiser", "Copier la liste", "Protocole", "Adresse locale", "Port", "PID"],
            "browser": ["Favoris", "Meta AI", "Google Flow", "Google Vids", "Pexels", "Pixabay", "Gérer", "Ouvrir", "https://exemple.com", "Aller", "Navigateur intégré", "Restaurer"],
            "tools_web": ["Atelier natif", "Démarrer ou vérifier /tools", "Téléchargements", "Infos projet", "Terminal", "Navigateur", "Panneaux", "Panneau bas", "CDP access : toujours activé. Récupère l’endpoint avec `browser cdp`.", "Votre espace de production web", "Vérifiez le service local pour ouvrir /tools dans cette fenêtre."],
            "sites": ["Images", "Vidéos", "Rechercher", "Agent et résultats", "Aucune tâche récente."],
            "sites_manager": ["Rechercher un favori…", "Ajouter depuis l’adresse", "Nouveau favori", "Ouvrir", "Monter", "Descendre", "Supprimer", "Enregistrer"],
            "production": ["Tutoriel logiciel", "Présentation d’un produit ou d’un lieu réel", "Explication de données", "Récit fictif ou conceptuel", "Production hybride", "Test comparatif", "Transformation avant / après", "Récit documentaire", "Réaction documentée", "Titre", "Résultat attendu", "Sources requises par le profil", "Construire et enregistrer le plan"],
            "projects": ["Actualiser", "Activer", "projectId", "draftId CapCut", "Révision", "Source"],
            "import": ["Fichier SQLite D1", "Prévisualiser", "Export localStorage / IndexedDB", "Effacer l’aperçu", "Confirmer l’import", "512 Mio"],
            "history": ["Rechercher…", "Tous les statuts", "Actualiser", "Plans natifs", "Scripts agents", "Détails"],
            "settings": ["Clair", "Sombre", "Automatique", "Standard", "Compact", "Copier le chemin", "Ouvrir le dossier"],
            "stickman": ["Choisir une image…", "Prompt maître", "9 poses repères", "Preset de scène", "Copier la consigne", "Exporter le manifeste", "Préparer le média"]
        },
        "screens": SCREENS,
        "module_workflows": {mid: {"title": meta[0], "group": meta[1], "purpose": meta[2], "layout": meta[3], "source_route": f"/tools?tool={mid}", "captured_state_file": f"native/module-{mid}.png", "captured_state": "fixture de diagnostic isolée sans projet actif; disponibilité des commandes conforme à la capture", "source_component": "native/track-content-desktop/src/app/" + {"speech":"speech_ui.rs", "captures":"capture_ui.rs", "voice":"voice_ui.rs", "audio":"audacity_ui.rs", "capcut":"capcut_ui.rs", "reuse":"module_router.rs", "comparison":"comparison_ui.rs", "motion":"motion_ui.rs", "dynamic-text":"dynamic_text_ui.rs", "quiz-video":"quiz_video_ui.rs", "frame-animation":"frame_animation_ui.rs", "visual-variation":"visual_variation_ui.rs", "compilation":"compilation_ui.rs", "hyperframes":"hyperframes_ui.rs", "vectorize":"vectorize_ui.rs", "scripts":"script_ui.rs", "dossiers":"dossier_ui.rs", "media":"media_ui.rs"}[mid], "source_capabilities_when_preconditions_pass": {"speech":["Choisir une vidéo liée", "Sensibilité prudent/normal/agressif", "Conserver les segments ambigus", "Fusionner les silences courts", "Importer une analyse JSON", "Rechercher et relire les segments", "Précontrôler l’analyse"], "captures":["Choisir vidéo", "Intervalle régulier ou changements de scène", "Intervalle de 0,1 à 300 s", "4/6/9 captures par planche", "Vérifier les outils vidéo", "Créer et prévisualiser les planches", "Brief éditorial"], "voice":["Audition jusqu’à 1 500 caractères", "Narration jusqu’à 20 000 caractères", "Langue", "Voix", "Cadence", "Profil TTS", "Hum et déclipping", "Importer un enregistrement"], "audio":["Actualiser projets et pistes", "Préflight chemin/empreinte/version/piste", "Lier et surveiller le projet", "Écouter une variante", "Valider audio séparément de la transcription"], "capcut":["Auditer le brouillon", "Inspecter les raccords avant/après", "Template de 1 à 24 étapes", "Importer/exporter JSON", "Précontrôler, appliquer, retirer ou restaurer sous confirmation"], "reuse":["Inspecter les marqueurs Pro", "Précontrôler l’idempotence", "Créer une piste de texte distincte", "Consulter rapport enregistré"], "comparison":["Sélectionner sources A/B, audio et intro", "Comparer métadonnées, prix et hypothèses", "Rôle haut/bas et modèles", "Éditer segments, bornes, offsets, légendes, CTA, sons et fondus", "Prévisualiser la timeline", "Copier/exporter manifeste"], "motion":["Rechercher 53 séquences Motion", "Régler montage et canevas", "Importer/exporter configuration", "Précontrôler", "Rendre un MP4 approuvé"], "dynamic-text":["Qualité aperçu/MP4", "Canevas vertical 9:16/30 fps", "Template et titre", "Texte ≤5 000 caractères/400 cues", "Durée, progression, accent et zone sûre", "Aperçu, cues, SRT/manifeste, précontrôle et rendu"], "quiz-video":["Pays cible", "Template", "Titre, accroche, question, trois réponses", "Réponse correcte, explication, durée", "Aperçu structurel de neuf étapes", "Prompts, manifeste et rendu"], "frame-animation":["Choisir captures du projet lié", "Choisir une animation", "Précontrôler et prévisualiser", "Préparer insertion sur une nouvelle piste après approbation"], "visual-variation":["Sélectionner vidéos", "Inspecter et choisir les médias", "Préparer/rendre image-only", "Suivre watcher miroir", "Consulter état/sorties", "Ajouter uniquement les pistes miroir admises"], "compilation":["Choisir template et plans", "Ordonner les séquences et réglages", "Vérifier médias/dépendances/destination/ressources", "Prévisualiser et valider le manifeste", "Rendre sous approbation"], "hyperframes":["Choisir composition documentée", "Renseigner manifeste", "Précontrôler dépendances/format/ressources/destination", "Lancer/annuler le rendu", "Lire/exporter MP4/WebM/VTT/rapport disponibles"], "vectorize":["Choisir illustration", "Profil/prompt/paramètres", "Aperçu SVG contrôlé", "Précontrôle", "Exporter animation/artefacts et préparer ajout CapCut append-only"], "scripts":["Rechercher le registre", "Paramètres déclarés et sorties", "Valider/précontrôler le plan", "Confirmer écriture/rendu", "Lancer/annuler", "Progression, journaux, erreurs, historique, résultat"], "dossiers":["Projet actif et liaison", "Prévisualiser/créer/importer dossiers", "Rechercher/trier par type", "Consulter index/règles/mémoire", "Copier/exporter documents", "Éditer users.md, sauvegarder, détecter conflits ou garder local"], "media":["Recherche par nom/ID/chemin/segment/note/traitement", "Filtres type/origine/classement/détail/surface/traitement", "Résumé et workflow", "Inventaire CapCut en lecture seule", "Enregistrer une révision/recharger", "Historique des opérations"]}[mid]} for mid, meta in MODULE_META.items()},
        "review": "La v3 et la v4 ont été jugées trop proches de la géométrie native par l’utilisateur. La v5 fusionne menus et onglets dans un seul bandeau, conserve les destinations dans le rail natif, replie le catalogue de modules derrière une commande dédiée et libère le canvas. Les maquettes n’activent aucune commande; les états désactivés restent désactivés. La page d’accueil utilise le ruban projet, le ledger de statut et des zones asymétriques de plan, d’attention et d’activité. Outils web reste distinct du navigateur intégré et garde son mode sans rail, avec la WebView locale, la commande CDP, les téléchargements et la vérification du service. Le Terminal reste docké à droite; le dock Ports occupe le bas du workspace et s’arrête au bord du Terminal. Les routes métier /tools liées à un projet restent hors capture car la garde exige un projet actif. La proposition n’est pas une approbation d’implémentation."
    }
    (ROOT / "implementation-spec.json").write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")
    (ROOT / "implementation-spec.md").write_text("""# Spécification v5 · Focused Workspace

Les 37 maquettes sont générées par `generate_v5_mockups.py`; leurs propriétaires, états et actions sont indexés dans `implementation-spec.json`. Elles reprennent les six captures natives fournies et les 18 états projetless observés dans `../observations/build-current/README.md`.

## Direction

- Un bandeau fusionne commandes globales, onglets et contexte de projet. Le rail de destinations reste à l’extrême gauche. La bibliothèque conserve la recherche, les 18 modules, les deux ressources et l’ouverture dans l’onglet courant ou un nouvel onglet, mais elle se déploie depuis le rail au lieu d’occuper en permanence une deuxième colonne. `module-library-open.png` expose cet état.
- Canvas central reconstruit autour du flux de production. L’identité projet devient un ruban, les quatre indicateurs forment un ledger horizontal, le plan a sa propre zone de travail, et les échecs deviennent une file d’attention distincte de l’activité récente.
- Chaque module adopte une composition adaptée à son travail : revue de segments, réglages de capture, chaîne audio, templates CapCut, cues et aperçu vertical, registre de scripts ou état bloqué par un projet absent.
- Graphite, surfaces sobres et accent lime pour la variante sombre. Clair/Sombre/Automatique et densité Standard/Compact restent des réglages de l’application.
- Les panneaux Terminal/Journal/Ports/Sortie, le navigateur et leurs commandes restent accessibles. Outils web garde son shell sans rail, avec `Panneaux` et `Panneau bas`; le Terminal reste docké à droite et Ports occupe le bas du workspace jusqu’au bord du Terminal.

## Comparaison au code natif

La première galerie avait un projet vide et des cartes de tâches inventées. La v2 corrigeait les données, mais reproduisait presque le découpage et l’ordre de l’accueil natif. La v3 et la v4 ont été comparées aux captures utilisateur : elles conservent les mêmes bandes de menus et d’onglets, le catalogue à gauche, le canvas central et le panneau droit; les variations de l’accueil ne suffisent pas au critère « refait de zéro ». La v5 propose une autre architecture visuelle : un seul bandeau de commandes, un rail natif, une bibliothèque repliable et un canvas plus large. La première maquette Outils web a été corrigée après comparaison : elle ajoutait à tort le rail et faisait passer Terminal/Ports devant la même surface. La nouvelle image conserve le shell Outils web sans rail, docke Terminal à droite et limite le panneau Ports au workspace inférieur. Les structures des 18 modules restent dessinées depuis les commandes et états capturés, avec les actions inactives clairement rendues. Le [rapport](../COMPARISON-AUDIT.md) distingue les différences de structure des éléments conservés.

Les six images de la comparaison couvrent : Accueil avec Terminal et menu `+`, Navigateur docké, Navigateur agrandi, Terminal inférieur, Ports et mode Outils web. Le viewport de référence est 1920 × 1030. L’accueil garde les valeurs exactes de la capture jointe. Outils web masque le rail comme dans le code courant; le Terminal reste une colonne droite et le panneau Ports s’arrête à son bord. Les états des modules sont les fixtures isolées, sans projet. Aucune route métier `/tools` liée à un projet n’a été ouverte ni fabriquée.

## Correspondance et limites

- `screens` indique le nom de chaque fichier, le type d’état et sa source dans `implementation-spec.json`.
- `module_workflows` identifie les propriétaires egui et les capacités documentées par le catalogue natif; cela ne signifie pas que toutes sont activées dans l’état vide montré.
- `captured_state_file` et `captured_state` distinguent les commandes visibles dans les captures des capacités disponibles seulement après préconditions.
- Les maquettes ne prouvent pas les tailles minimales, les thèmes clairs, les DPI Windows ou la navigation clavier. À vérifier sur l’interface exécutée pendant l’implémentation.
- Les écrans `/tools` dépendant d’un projet demeurent hors de cette galerie parce que la garde applicative les empêche de s’ouvrir sans projet; le registre réel n’a pas été modifié pour les déverrouiller.

## Statut

V5 est une proposition à revoir sur les six états joints et les propriétaires de contrôle. Elle n’est pas une capture de l’application ni une approbation de l’implémentation. Chaque page générée doit être inspectée avant toute modification Rust fondée sur cette version.
""", encoding="utf-8")
    print(f"Generated {len(SCREENS)} native mockups in {OUT}")


if __name__ == "__main__":
    main()
