from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


HERE = Path(__file__).resolve().parent
OUT = HERE / "native"
OUT.mkdir(parents=True, exist_ok=True)
W, H = 1600, 1000
FONT_DIR = Path("C:/Windows/Fonts")
REG = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 13)
SMALL = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 11)
MICRO = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 9)
MED = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 14)
HEAD = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 19)
TITLE = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 27)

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
BLUE = "#73a8ff"
BLUE_DARK = "#213a5b"
AMBER = "#f0c078"
AMBER_DARK = "#443722"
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

    def wrap(self, x, y, value, max_width, font=REG, fill=TEXT, spacing=5):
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
        for index, line in enumerate(lines):
            self.text(x, y + index * (font.size + spacing), line, font, fill)
        return y + len(lines) * (font.size + spacing)

    def card(self, x, y, w, h, fill=CARD, outline=LINE, radius=10):
        self.rect((x, y, x + w, y + h), fill, outline, radius)

    def button(self, x, y, w, label, primary=False, disabled=False, h=36):
        if disabled:
            fill, stroke, fg = BLACK, LINE, SUBTLE
        elif primary:
            fill, stroke, fg = BLUE, BLUE, BLACK
        else:
            fill, stroke, fg = CARD2, LINE, TEXT
        self.rect((x, y, x + w, y + h), fill, stroke, 5)
        self.text(x + w / 2, y + h / 2, label, SMALL, fg, "mm")

    def badge(self, x, y, label, fg=BLUE, fill=BLUE_DARK, w=None):
        w = w or int(self.d.textbbox((0, 0), label, font=MICRO)[2] + 22)
        self.rect((x, y, x + w, y + 23), fill, None, 11)
        self.text(x + w / 2, y + 11, label, MICRO, fg, "mm")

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
    elif name == "modules":
        for ox in (-5, 2):
            for oy in (-5, 2):
                d.rectangle((x + ox, y + oy, x + ox + 3, y + oy + 3), outline=color, width=1)
    elif name == "gear":
        d.ellipse((x - 7, y - 7, x + 7, y + 7), outline=color, width=2)
        d.ellipse((x - 2, y - 2, x + 2, y + 2), fill=color)
    elif name == "context":
        d.rounded_rectangle((x - 7, y - 8, x + 7, y + 8), radius=2, outline=color, width=2)
        d.line((x - 4, y - 3, x + 4, y - 3), fill=color, width=1)
        d.line((x - 4, y + 1, x + 4, y + 1), fill=color, width=1)


def shell(
    c,
    selected_tab="Compilation rapide",
    context_active=False,
    module_category="Montage préparatoire",
    module_description="Assembler des plans selon un template et préparer un manifeste CapCut.",
    native_status="Adaptateur natif partiel : inspection et précontrôle exacts; modèle éditable, sélection et ordre des médias; durées 15/30/45/60; ajout transactionnel au draft exact.",
    active_project_title="Diagnostic natif — fixture synthétique",
    project_association="Un projet CapCut est associé.",
):
    c.rect((0, 0, W, 27), "#d7dee7")
    c.rect((11, 6, 26, 21), BLUE, None, 3)
    c.text(36, 6, "Track Content Desktop", SMALL, "#172338")
    c.text(W - 90, 6, "—   □   ×", SMALL, "#172338")
    c.rect((0, 27, W, 59), TOP)
    c.line((0, 58, W, 58), LINE)
    for i, name in enumerate(("Fichier", "Modifier", "Affichage", "Aide")):
        c.text(16 + i * 73, 43, name, SMALL, TEXT, "lm")
    c.line((315, 32, 315, 54), LINE)
    c.badge(331, 33, "Atelier natif", BLUE, BLUE_DARK, 100)
    c.text(449, 43, "Outils web", SMALL, MUTED, "lm")
    for x, name in ((1171, "Panneau bas"), (1323, ">_ Terminal")):
        c.rect((x, 32, x + (108 if name == "Panneau bas" else 112), 55), CARD2, LINE, 4)
        c.text(x + (54 if name == "Panneau bas" else 56), 43, name, MICRO, TEXT, "mm")
    for x, name in ((1057, "context"), (1095, "modules"), (1133, "film")):
        c.rect((x, 32, x + 30, 55), CARD2, LINE, 4)
        icon(c, x + 15, 43, name, BLUE)
    c.rect((0, 59, W, 98), "#0e1726")
    c.line((0, 97, W, 97), LINE)
    tabs = [("Accueil agents", 74, 152), ("Projets", 236, 106), ("Nouvelle production", 354, 188), (selected_tab, 554, 210)]
    for label, x, width in tabs:
        active = label == selected_tab
        c.rect((x, 65, x + width, 93), CARD if active else "#0e1726", BLUE if active else LINE, 5)
        c.text(x + 12, 79, label, SMALL, TEXT if active else MUTED, "lm")
    c.rect((0, 98, 74, H), RAIL)
    c.line((73, 98, 73, H), LINE)
    for index, (name, label) in enumerate((("home", "Accueil"), ("folder", "Projets"), ("download", "Import"), ("film", "Production"), ("history", "Opérations"), ("modules", "Modules"))):
        y = 137 + index * 55
        active = label == "Modules"
        if active:
            c.rect((8, y - 18, 66, y + 19), CARD2, BLUE, 8)
        icon(c, 37, y - 5, name, BLUE if active else MUTED)
        c.text(37, y + 9, label, MICRO, BLUE if active else MUTED, "mm")
    c.line((16, 490, 58, 490), LINE)
    icon(c, 37, 522, "gear", MUTED)
    c.text(37, 541, "Réglages", MICRO, MUTED, "mm")
    # Native project/context dock remains accessible in the shell.
    c.rect((W - 325, 98, W, H), PANEL)
    c.line((W - 326, 98, W - 326, H), LINE)
    c.rect((W - 325, 98, W, 137), TOP)
    c.line((W - 325, 136, W, 136), LINE)
    c.badge(W - 313, 105, "Infos projet", BLUE if context_active else TEXT, BLUE_DARK if context_active else CARD2, 95)
    c.text(W - 205, 120, "Terminal", SMALL, MUTED, "lm")
    c.rect((W - 79, 105, W - 48, 129), CARD2, LINE, 4)
    c.text(W - 63, 117, "+", SMALL, MUTED, "mm")
    icon(c, W - 24, 117, "context", MUTED)
    c.text(W - 307, 157, "CONTEXTE ACTIF", MICRO, BLUE)
    c.text(W - 307, 181, "Module de production", HEAD)
    c.text(W - 307, 207, module_category, MED, MUTED)
    c.wrap(W - 307, 234, module_description, 276, SMALL, MUTED, 4)
    c.line((W - 307, 292, W - 20, 292), LINE)
    c.text(W - 307, 307, "ÉTAT NATIF", MICRO, BLUE)
    status_end = c.wrap(W - 307, 329, native_status, 276, MICRO, SUBTLE, 3)
    project_rule_y = max(431, status_end + 12)
    c.line((W - 307, project_rule_y, W - 20, project_rule_y), LINE)
    c.text(W - 307, project_rule_y + 17, "PROJET ACTIF", MICRO, BLUE)
    if context_active:
        title_end = c.wrap(W - 307, project_rule_y + 40, active_project_title, 276, SMALL, MUTED, 4)
        c.text(W - 307, title_end + 12, project_association, MICRO, SUBTLE)
    else:
        c.text(W - 307, project_rule_y + 40, "Aucun projet actif.", SMALL, MUTED)


def header(c):
    c.text(96, 117, "MODULES   /   COMPILATION RAPIDE", MICRO, BLUE)
    c.text(96, 140, "Compilation rapide", TITLE)
    c.text(98, 178, "Sélection explicite des plans, modèle réglable et ajout contrôlé d’une piste au brouillon CapCut lié.", SMALL, MUTED)


def active():
    c = Canvas()
    shell(c, context_active=True)
    header(c)
    c.card(96, 222, 1152, 143, fill="#142338", outline="#46648a", radius=11)
    c.badge(118, 240, "FIXTURE SYNTHÉTIQUE", AMBER, AMBER_DARK, 148)
    c.text(118, 275, "Diagnostic natif — fixture synthétique", HEAD)
    c.text(118, 309, "projectId  ·  gui-fixture", SMALL, MUTED)
    c.text(394, 309, "draftId lié  ·  GUI-FIXTURE-DRAFT", SMALL, MUTED)
    c.text(118, 337, "Titre Studio et titre CapCut identiques : Diagnostic natif — fixture synthétique", SMALL, SUBTLE)

    c.card(96, 389, 740, 267, fill=CARD, outline=LINE, radius=11)
    c.text(122, 414, "01  ·  INSPECTION CAPCUT", MICRO, BLUE)
    c.text(122, 441, "Brouillon lié", HEAD)
    c.wrap(122, 476, "L’inspection est en lecture seule. Elle charge l’inventaire du brouillon CapCut associé.", 650, SMALL, MUTED, 5)
    c.button(122, 534, 268, "Inspecter le draft et ses médias", primary=True, h=40)
    c.button(406, 534, 226, "Actualiser l’inspection", disabled=True, h=40)
    c.text(122, 606, "Actualiser l’inspection devient disponible après le premier rapport.", MICRO, SUBTLE)

    c.card(858, 389, 390, 267, fill=PANEL, outline=LINE, radius=11)
    c.text(884, 414, "02  ·  INVENTAIRE", MICRO, BLUE)
    c.text(884, 441, "CapCut · lecture seule", HEAD)
    c.line((884, 480, 1222, 480), LINE)
    c.rect((884, 508, 930, 554), CARD2, LINE, 8)
    c.line((895, 520, 919, 520), BLUE, 2)
    c.line((895, 528, 919, 528), LINE, 2)
    c.line((895, 536, 912, 536), LINE, 2)
    c.text(946, 511, "Aucun rapport chargé", MED, TEXT)
    c.wrap(946, 536, "L’inventaire apparaîtra après une inspection réelle.", 264, MICRO, MUTED, 4)
    c.text(884, 598, "État actuel de la fixture : 0 média · 0 opération lancée", MICRO, SUBTLE)
    c.text(96, 690, "Les commandes d’édition et de précontrôle restent conditionnées au rapport et aux médias du draft.", SMALL, SUBTLE)
    c.save("compilation-active-linked-empty-report.png")


def needs_project():
    c = Canvas()
    shell(c, context_active=False)
    header(c)
    c.card(96, 229, 1152, 324, fill=CARD, outline=LINE, radius=12)
    c.rect((96, 229, 102, 553), AMBER, None, 3)
    c.badge(127, 255, "CONTEXTE REQUIS", AMBER, AMBER_DARK, 128)
    c.text(127, 296, "Projet et brouillon requis", TITLE)
    c.wrap(129, 346, "Inspecte un brouillon CapCut lié à un projet natif avant de choisir les plans ou de lancer la compilation.", 715, REG, MUTED, 7)
    c.button(129, 430, 240, "Choisir un projet natif…", primary=True, h=42)
    c.line((842, 262, 842, 518), LINE)
    c.text(881, 270, "LIAISON NÉCESSAIRE", MICRO, BLUE)
    c.text(881, 302, "Projet natif", MED, MUTED)
    c.text(881, 329, "Brouillon CapCut lié", MED, MUTED)
    c.text(881, 356, "Titres Studio / CapCut identiques", MED, MUTED)
    c.text(881, 408, "Les actions ci-dessous restent désactivées tant que ce contexte manque.", SMALL, SUBTLE)

    c.card(96, 581, 1152, 132, fill=PANEL, outline=LINE, radius=10)
    c.text(122, 600, "INSPECTION", MICRO, SUBTLE)
    c.button(122, 632, 268, "Inspecter le draft et ses médias", disabled=True, h=38)
    c.button(405, 632, 226, "Actualiser l’inspection", disabled=True, h=38)
    c.text(662, 640, "Liaison CapCut exacte requise pour activer l’inspection.", SMALL, SUBTLE, "lm")
    c.save("compilation-needs-project.png")


if __name__ == "__main__":
    active()
    needs_project()
