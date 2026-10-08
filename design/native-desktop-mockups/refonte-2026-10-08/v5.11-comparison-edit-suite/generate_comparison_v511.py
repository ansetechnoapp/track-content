from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent
OUT = ROOT / "native"
OUT.mkdir(parents=True, exist_ok=True)
W, H = 1600, 1000
FONT = Path("C:/Windows/Fonts")
REG = ImageFont.truetype(str(FONT / "segoeui.ttf"), 13)
SMALL = ImageFont.truetype(str(FONT / "segoeui.ttf"), 11)
TINY = ImageFont.truetype(str(FONT / "segoeui.ttf"), 10)
MICRO = ImageFont.truetype(str(FONT / "segoeui.ttf"), 9)
MED = ImageFont.truetype(str(FONT / "seguisb.ttf"), 14)
HEAD = ImageFont.truetype(str(FONT / "seguisb.ttf"), 19)
TITLE = ImageFont.truetype(str(FONT / "seguisb.ttf"), 27)

BG = "#0d1420"
RAIL = "#141d2a"
SURFACE = "#172332"
SURFACE_2 = "#202e3f"
SURFACE_3 = "#2a3a4d"
LINE = "#35475a"
TEXT = "#eef3f7"
MUTED = "#b1bdc9"
SUBTLE = "#8392a2"
BLUE = "#82b8ff"
BLUE_DARK = "#203956"
TEAL = "#66d1c2"
TEAL_DARK = "#193d3b"
AMBER = "#f0bd73"
AMBER_DARK = "#453620"
GREEN = "#88d5a9"
GREEN_DARK = "#1d3b2e"
RED = "#ff9489"
RED_DARK = "#482b31"
BLACK = "#0a1018"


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

    def wrap(self, x, y, value, max_width, font=REG, fill=TEXT, spacing=4, max_lines=None):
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
        if max_lines:
            lines = lines[:max_lines]
        for index, line in enumerate(lines):
            self.text(x, y + index * (font.size + spacing), line, font, fill)
        return y + len(lines) * (font.size + spacing)

    def label(self, x, y, value, color=SUBTLE):
        self.text(x, y, value.upper(), MICRO, color)

    def card(self, x, y, w, h, fill=SURFACE, radius=11):
        self.rect((x, y, x + w, y + h), fill, LINE, radius)

    def button(self, x, y, w, value, h=34, primary=False, accent=BLUE, disabled=False, font=SMALL):
        if disabled:
            fill, stroke, fg = BLACK, LINE, SUBTLE
        elif primary:
            fill, stroke, fg = accent, accent, BLACK
        else:
            fill, stroke, fg = SURFACE_3, LINE, TEXT
        self.rect((x, y, x + w, y + h), fill, stroke, 5)
        self.text(x + w / 2, y + h / 2, value, font, fg, "mm")

    def badge(self, x, y, w, value, color=BLUE, fill=BLUE_DARK, h=23):
        self.rect((x, y, x + w, y + h), fill, None, h // 2)
        self.text(x + w / 2, y + h / 2, value, MICRO, color, "mm")

    def field(self, x, y, w, label, value, placeholder=False, h=36):
        self.label(x, y, label, SUBTLE)
        self.rect((x, y + 15, x + w, y + h), BLACK, LINE, 5)
        self.text(x + 10, y + 15 + (h - 15) / 2, value, SMALL,
                  SUBTLE if placeholder else TEXT, "lm")

    def check(self, x, y, label, checked, color=TEAL, small=False):
        side = 14 if small else 16
        self.rect((x, y, x + side, y + side), color if checked else BLACK,
                  color if checked else LINE, 3)
        if checked:
            self.line((x + 3, y + 7, x + 6, y + 10, x + 11, y + 4), BLACK, 2)
        self.text(x + side + 8, y + side / 2, label, SMALL, TEXT, "lm")


def icon(c, x, y, name, color=MUTED):
    d = c.d
    if name == "home":
        d.line((x - 9, y, x, y - 8, x + 9, y), fill=color, width=2)
        d.rectangle((x - 6, y, x + 6, y + 8), outline=color, width=2)
    elif name == "folder":
        d.line((x - 9, y - 4, x - 1, y - 4, x + 2, y - 1, x + 9, y - 1), fill=color, width=2)
        d.rectangle((x - 9, y - 1, x + 9, y + 7), outline=color, width=2)
    elif name == "download":
        d.line((x, y - 8, x, y + 4, x - 5, y - 1), fill=color, width=2)
        d.line((x, y + 4, x + 5, y - 1), fill=color, width=2)
        d.line((x - 8, y + 8, x + 8, y + 8), fill=color, width=2)
    elif name == "compare":
        d.rounded_rectangle((x - 9, y - 7, x - 1, y + 7), radius=2, outline=color, width=2)
        d.rounded_rectangle((x + 1, y - 7, x + 9, y + 7), radius=2, outline=color, width=2)
        d.line((x, y - 6, x, y + 6), fill=color, width=1)
    elif name == "history":
        d.ellipse((x - 8, y - 8, x + 8, y + 8), outline=color, width=2)
        d.line((x, y - 5, x, y, x + 5, y + 2), fill=color, width=2)
    elif name == "grid":
        for ox in (-6, 2):
            for oy in (-6, 2):
                d.rectangle((x + ox, y + oy, x + ox + 4, y + oy + 4), outline=color, width=1)
    elif name == "settings":
        d.ellipse((x - 7, y - 7, x + 7, y + 7), outline=color, width=2)
        d.ellipse((x - 2, y - 2, x + 2, y + 2), fill=color)
    elif name == "film":
        d.rounded_rectangle((x - 9, y - 6, x + 9, y + 6), radius=2, outline=color, width=2)
        d.line((x - 5, y - 6, x - 5, y + 6), fill=color, width=1)
        d.line((x + 5, y - 6, x + 5, y + 6), fill=color, width=1)


def shell(c, selected_view="Sources", active=True):
    c.rect((0, 0, W, 27), "#d7dee7")
    c.rect((12, 6, 27, 21), BLUE, None, 3)
    c.text(37, 6, "Track Content Desktop", SMALL, "#172338")
    c.text(W - 88, 6, "—   □   ×", SMALL, "#172338")
    c.rect((0, 27, W, 72), RAIL)
    c.line((0, 71, W, 71), LINE)
    for i, name in enumerate(("Fichier", "Modifier", "Affichage", "Aide")):
        c.text(16 + i * 78, 50, name, SMALL, TEXT, "lm")
    c.line((315, 35, 315, 64), LINE)
    c.text(338, 50, "Atelier natif", SMALL, BLUE, "lm")
    c.text(448, 50, "Outils web", SMALL, MUTED, "lm")
    for x, symbol in ((1028, "▣"), (1074, "⌘"), (1120, "▤"), (1166, "◫")):
        c.rect((x, 34, x + 34, 66), SURFACE_2, LINE, 5)
        c.text(x + 17, 50, symbol, MED, BLUE, "mm")
    c.line((1213, 35, 1213, 64), LINE)
    c.text(1236, 50, "Panneau bas", SMALL, MUTED, "lm")
    c.rect((1390, 34, 1578, 66), SURFACE_2, LINE, 6)
    c.text(1484, 50, ">_ Terminal", SMALL, BLUE, "mm")
    c.rect((0, 72, W, 116), "#111a27")
    c.line((0, 115, W, 115), LINE)
    for x, w, label, selected in (
        (94, 218, "Accueil agents", False),
        (320, 300, "Assembler Vidéo A + Vidéo B", True),
        (628, 116, "Projets", False),
        (754, 190, "Nouvelle production", False),
    ):
        c.rect((x, 78, x + w, 109), SURFACE_2 if selected else RAIL,
               BLUE if selected else RAIL, 6)
        c.text(x + 12, 94, label, SMALL if w > 200 else TINY,
               TEXT if selected else MUTED, "lm")
        c.text(x + w - 12, 94, "×", TINY, SUBTLE, "mm")
    project = "Diagnostic natif · fixture synthétique" if active else "Aucun projet actif"
    c.rect((1218, 78, 1584, 109), BLUE_DARK if active else SURFACE_2, LINE, 15)
    c.text(1234, 94, project, TINY, AMBER if active else MUTED, "lm")
    c.rect((0, 116, 76, H), RAIL)
    c.line((75, 116, 75, H), LINE)
    for name, y in (("home", 158), ("folder", 214), ("download", 270),
                    ("film", 326), ("history", 382), ("grid", 438)):
        if name == "film":
            c.rect((10, y - 22, 66, y + 22), SURFACE_3, TEAL, 9)
        icon(c, 38, y, name, TEAL if name == "film" else MUTED)
    c.line((15, 504, 61, 504), LINE)
    icon(c, 38, 550, "settings", MUTED)


def header(c, active=True, selected_view="Sources"):
    c.label(98, 130, "Montage préparatoire · fiche Comparaison", TEAL)
    c.text(98, 149, "Assembler Vidéo A + Vidéo B", TITLE)
    c.text(99, 183,
           "Prépare la timeline comparative. L’ajout CapCut réutilise uniquement les sources déjà présentes dans le brouillon lié.",
           SMALL, MUTED)
    c.rect((96, 207, 1516, 253), SURFACE, LINE, 8)
    if active:
        c.text(112, 230, "projectId  gui-fixture", SMALL, TEXT, "lm")
        c.text(315, 230, "draftId  GUI-FIXTURE-DRAFT", SMALL, TEXT, "lm")
        c.text(594, 230, "Diagnostic natif — fixture synthétique · révision 1", TINY, MUTED, "lm")
        c.badge(938, 218, 108, "FICHE ENREGISTRÉE", GREEN, GREEN_DARK, 24)
        c.button(1058, 213, 146, "Enregistrer le brouillon", h=34, disabled=True, font=TINY)
        c.button(1212, 213, 148, "Exporter manifeste et plan", h=34, primary=True, font=TINY)
        c.button(1368, 213, 134, "Recharger explicitement", h=34, font=TINY)
    else:
        c.text(112, 230, "projectId  aucun", SMALL, MUTED, "lm")
        c.text(318, 230, "Révision comparaison  0", SMALL, MUTED, "lm")
        c.badge(1365, 218, 134, "PROJET REQUIS", AMBER, AMBER_DARK, 24)

    items = [("Sources", 96, 178), ("Séquence", 280, 190),
             ("Données & récit", 476, 218), ("CapCut & résultats", 700, 230)]
    for label, x, w in items:
        selected = label == selected_view
        c.rect((x, 266, x + w, 305), SURFACE_2 if selected else RAIL,
               TEAL if selected else LINE, 6, 1 if not selected else 2)
        c.text(x + 16, 285, label, SMALL, TEAL if selected else MUTED, "lm")
    c.text(1497, 285, "VUE 1 / 4" if selected_view == "Sources" else
           ("VUE 2 / 4" if selected_view == "Séquence" else
            ("VUE 3 / 4" if selected_view == "Données & récit" else "VUE 4 / 4")),
           MICRO, SUBTLE, "rm")


def source_card(c, x, role, y, accent, fill, placement):
    w, h = 690, 541
    c.card(x, y, w, h, SURFACE, 12)
    c.rect((x + 1, y + 1, x + w - 1, y + 5), accent, None, 2)
    c.text(x + 20, y + 18, f"Source {role}", HEAD)
    c.badge(x + w - 225, y + 18, 86, f"{placement.upper()}", accent, fill)
    c.badge(x + w - 130, y + 18, 108, "À ÉTUDIER", MUTED, SURFACE_3)
    c.line((x + 20, y + 52, x + w - 20, y + 52), LINE)
    gap = 16
    col = (w - 40 - gap) / 2
    c.field(x + 20, y + 67, col, "Libellé", f"Vidéo {role}")
    c.field(x + 20 + col + gap, y + 67, col, "Plateforme", "Autre")
    c.field(x + 20, y + 117, w - 40, "Chemin local", "Sélectionne une vidéo…", True)
    c.field(x + 20, y + 167, col, "Nom de fichier", "Aucun fichier", True)
    c.field(x + 20 + col + gap, y + 167, col, "URL canonique", "Non renseignée", True)
    c.field(x + 20, y + 217, col, "Identifiant vidéo", "Non renseigné", True)
    c.field(x + 20 + col + gap, y + 217, col, "Créateur", "Non renseigné", True)
    c.field(x + 20, y + 267, col, "Titre source", "Non renseigné", True)
    c.field(x + 20 + col + gap, y + 267, col, "SHA-256", "Pas encore calculé", True)
    c.field(x + 20, y + 317, 176, "Durée source (s)", "—", True)
    c.field(x + 20 + 192, y + 317, 152, "Largeur", "—", True)
    c.field(x + 20 + 360, y + 317, 152, "Hauteur", "—", True)
    c.field(x + 20 + 528, y + 317, 122, "Position", placement)
    c.field(x + 20, y + 367, w - 40, "Notes de la source", "Aucune note", True)
    c.line((x + 20, y + 417, x + w - 20, y + 417), LINE)
    bw = 205
    c.button(x + 20, y + 431, bw, f"Choisir la vidéo {role}…", 32, accent=accent, font=TINY)
    c.button(x + 20 + bw + 10, y + 431, bw, f"Importer {role} dans Desktop…", 32, accent=accent, font=TINY)
    c.button(x + 20, y + 474, bw, f"Mesurer {role} avec FFprobe", 32, accent=accent, font=TINY)
    c.button(x + 20 + bw + 10, y + 474, bw, f"Prévisualiser {role} dans Desktop", 32, disabled=True, font=TINY)


def draw_sources():
    c = Canvas()
    shell(c, "Sources", True)
    header(c, True, "Sources")
    c.card(96, 317, 1420, 58, SURFACE, 8)
    c.label(112, 326, "Registre média du projet actif", TEAL)
    c.rect((112, 344, 530, 366), BLACK, LINE, 4)
    c.text(123, 355, "Rechercher une vidéo par nom, identifiant ou chemin", TINY, SUBTLE, "lm")
    c.button(546, 341, 260, "Choisir la source A du registre…", 28, font=TINY)
    c.button(817, 341, 260, "Choisir la source B du registre…", 28, font=TINY)
    c.text(1094, 355, "Aucune vidéo correspondante dans le registre.", MICRO, MUTED, "lm")
    source_card(c, 96, "A", 388, TEAL, TEAL_DARK, "Haut")
    source_card(c, 826, "B", 388, AMBER, AMBER_DARK, "Bas")
    c.text(98, 951,
           "L’import crée une copie dans Desktop et ne l’ajoute pas à CapCut. Le précontrôle exige le même fichier, déjà présent dans le brouillon lié.",
           TINY, MUTED)
    c.im.save(OUT / "comparison-sources-active.png")


def timeline_strip(c, x, y, width):
    c.text(x, y - 25, "TIMELINE GÉNÉRÉE · 18 SEGMENTS · 61,000 S", MICRO, MUTED)
    gap = 3
    usable = width - 17 * gap
    widths = [round(usable * (5 / 61))] + [round(usable * (3 / 61))] * 16 + [usable - round(usable * (5 / 61)) - 16 * round(usable * (3 / 61))]
    layouts = ["T"] + ["A", "B", "AB"] * 5 + ["A"] + ["T"]
    colors = {"T": (SURFACE_3, MUTED), "A": (BLUE_DARK, BLUE), "B": (AMBER_DARK, AMBER), "AB": (TEAL_DARK, TEAL)}
    cursor = x
    for index, (segment_width, layout) in enumerate(zip(widths, layouts), start=1):
        fill, accent = colors[layout]
        c.rect((cursor, y, cursor + segment_width, y + 40), fill, accent, 5)
        if segment_width > 30:
            c.text(cursor + segment_width / 2, y + 20, f"{index:02}", MICRO, accent, "mm")
        cursor += segment_width + gap
    c.text(x, y + 48, "00:00", MICRO, SUBTLE)
    c.text(x + width / 2, y + 48, "00:30", MICRO, SUBTLE, "mm")
    c.text(x + width, y + 48, "01:01", MICRO, SUBTLE, "rm")


def draw_sequence():
    c = Canvas()
    shell(c, "Séquence", True)
    header(c, True, "Séquence")
    c.card(96, 318, 934, 613, SURFACE, 12)
    c.label(118, 339, "Modèle de montage", TEAL)
    c.text(118, 361, "Plein écran puis comparaison", HEAD)
    c.text(118, 390, "A plein écran → B plein écran → vue partagée", SMALL, MUTED)
    c.badge(795, 344, 205, "PLEIN ÉCRAN PUIS COMPARAISON", TEAL, TEAL_DARK)
    c.line((118, 420, 1008, 420), LINE)
    c.text(118, 439, "Disposition A/B : curseurs indépendants, segments contigus, sources couvertes sans saut.", TINY, MUTED)
    c.button(742, 430, 266, "+ Ajouter le prochain plan source", 32, disabled=True, font=TINY)
    timeline_strip(c, 120, 488, 884)
    c.badge(120, 557, 118, "01 · 00–05 S", MUTED, SURFACE_3)
    c.text(254, 559, "Accroche · choisir avant la révélation", SMALL, TEXT)
    c.badge(120, 600, 118, "02 · 05–08 S", BLUE, BLUE_DARK)
    c.text(254, 602, "A plein écran · séquence 01", SMALL, TEXT)
    c.badge(120, 643, 118, "03 · 08–11 S", AMBER, AMBER_DARK)
    c.text(254, 645, "B plein écran · séquence 02", SMALL, TEXT)
    c.badge(120, 686, 118, "04 · 11–14 S", TEAL, TEAL_DARK)
    c.text(254, 688, "Vue partagée · séquence 03", SMALL, TEXT)
    c.rect((118, 732, 1008, 788), BLACK, LINE, 6)
    c.text(136, 750, "Défiler les 14 autres segments · chacun garde bornes, layout, départs A/B, texte et note CapCut.", TINY, MUTED)
    c.text(136, 773, "Dernier segment : révélation et appel à l’action · 53–61 s", TINY, TEXT)
    c.label(118, 811, "Règle du modèle", SUBTLE)
    c.wrap(118, 830,
           "Les 16 plans centraux durent 3 secondes. L’accroche reste sans vidéo pendant 5 secondes; la révélation et l’appel à l’action terminent les 8 dernières secondes.",
           860, TINY, MUTED, 3, 3)

    c.card(1050, 318, 466, 613, SURFACE, 12)
    c.label(1074, 339, "Format descriptif", BLUE)
    c.text(1074, 361, "Format indicatif du plan", HEAD)
    c.rect((1074, 395, 1492, 435), BLACK, LINE, 5)
    c.text(1090, 415, "L 1080", SMALL, MUTED, "lm")
    c.text(1220, 415, "H 1920", SMALL, MUTED, "lm")
    c.text(1354, 415, "i/s 30", SMALL, MUTED, "lm")
    c.text(1074, 450, "Valeurs descriptives; CapCut garde son canevas et sa cadence.", MICRO, SUBTLE)
    c.line((1074, 478, 1492, 478), LINE)
    c.check(1074, 498, "Comparateur actif dans la fiche", True, TEAL)
    c.label(1074, 542, "Options des nouvelles pistes CapCut", SUBTLE)
    c.check(1074, 567, "Couper l’audio des sources", True, TEAL)
    c.check(1074, 599, "Ajouter les textes", True, TEAL)
    c.check(1074, 631, "Ouvrir le brouillon lié après l’ajout", False, TEAL)
    c.line((1074, 672, 1492, 672), LINE)
    c.badge(1074, 693, 152, "MESURES MANQUANTES", AMBER, AMBER_DARK)
    c.wrap(1074, 729,
           "Le prochain plan ne peut être calculé avant de connaître les durées des sources A et B.",
           390, SMALL, TEXT, 4, 4)
    c.text(1074, 827, "La vue partagée native est A en haut et B en bas.", TINY, MUTED)
    c.text(1074, 855, "Les options s’appliquent aux nouvelles pistes uniquement.", TINY, MUTED)
    c.text(98, 953, "Édition manuelle : bornes de sortie, layout, offsets A/B, légende et note CapCut par segment.", TINY, MUTED)
    c.im.save(OUT / "comparison-sequence-active.png")


def draw_story():
    c = Canvas()
    shell(c, "Données & récit", True)
    header(c, True, "Données & récit")
    # Comparative facts stay separated by source so assumptions are not lost.
    for x, role, accent, fill in ((96, "A", BLUE, BLUE_DARK), (460, "B", AMBER, AMBER_DARK)):
        c.card(x, 318, 348, 337, SURFACE, 11)
        c.text(x + 20, 339, f"Donnée comparative {role}", HEAD)
        c.field(x + 20, 380, 140, "Minimum", "—", True)
        c.check(x + 102, 381, "défini", False, accent, small=True)
        c.field(x + 176, 380, 152, "Maximum", "—", True)
        c.check(x + 258, 381, "défini", False, accent, small=True)
        c.field(x + 20, 430, 140, "Devise", "EUR")
        c.field(x + 176, 430, 152, "Région", "À préciser")
        c.field(x + 20, 480, 308, "Confiance", "inconnue")
        c.field(x + 20, 530, 308, "Hypothèses", "Aucune hypothèse", True)
        c.field(x + 20, 580, 145, "Inclus", "Non précisé", True)
        c.field(x + 183, 580, 145, "Exclus", "Non précisé", True)
        c.badge(x + 20, 625, 104, "SOURCE " + role, accent, fill)

    c.card(830, 318, 686, 337, SURFACE, 11)
    c.label(852, 339, "Textes et son", TEAL)
    c.text(852, 361, "Structure narrative", HEAD)
    c.field(852, 397, 310, "Accroche", "Texte à renseigner", True)
    c.field(1176, 397, 318, "Révélation", "Texte à renseigner", True)
    c.field(852, 447, 310, "Appel à l’action", "Texte à renseigner", True)
    c.field(1176, 447, 318, "Note de voix off", "Aucune note", True)
    c.field(852, 497, 642, "Note musique", "Aucune note", True)
    c.badge(852, 558, 171, "TEXTES CAPCUT ACTIFS", TEAL, TEAL_DARK)
    c.wrap(852, 594, "Les textes d’accroche, de révélation et d’appel à l’action sont requis tant que les incrustations restent activées.",
           625, TINY, MUTED, 3, 3)

    c.card(96, 677, 690, 255, SURFACE, 11)
    c.text(118, 697, "Audio optionnel", HEAD)
    c.check(657, 704, "Actif", False, BLUE, True)
    c.field(118, 725, 304, "Chemin local", "Sélectionne un fichier audio…", True)
    c.field(438, 725, 326, "Nom de fichier", "Aucun fichier", True)
    c.button(118, 778, 195, "Choisir un fichier audio…", 30, font=TINY)
    c.button(321, 778, 206, "Importer l’audio dans Desktop…", 30, font=TINY)
    c.button(535, 778, 229, "Mesurer l’audio avec FFprobe", 30, font=TINY)
    c.field(118, 817, 112, "Durée (s)", "—", True, 32)
    c.field(238, 817, 112, "Début", "0")
    c.field(358, 817, 112, "Volume", "0,75")
    c.field(478, 817, 136, "Fondu entrée", "0,2")
    c.field(622, 817, 142, "Fondu sortie", "0,5")
    c.button(118, 863, 290, "Écouter l’audio importé dans Desktop", 28, disabled=True, font=MICRO)
    c.text(420, 877, "Aucune empreinte, écoute ou mesure chargée.", MICRO, SUBTLE, "lm")
    c.field(118, 890, 646, "Notes", "Aucune note", True, 34)

    c.card(806, 677, 710, 255, SURFACE, 11)
    c.text(828, 697, "Intro motion optionnelle", HEAD)
    c.check(1373, 704, "Actif", False, AMBER, True)
    c.field(828, 725, 316, "Chemin local", "Sélectionne une intro motion…", True)
    c.field(1160, 725, 334, "Nom de fichier", "Aucun fichier", True)
    c.button(828, 778, 205, "Choisir une intro motion…", 30, font=TINY)
    c.button(1041, 778, 222, "Importer l’intro dans Desktop…", 30, font=TINY)
    c.button(1271, 778, 223, "Mesurer l’intro avec FFprobe", 30, font=TINY)
    c.button(828, 817, 284, "Prévisualiser l’intro dans Desktop", 28, disabled=True, font=MICRO)
    c.text(1124, 831, "Aucune mesure ni empreinte chargée.", MICRO, SUBTLE, "lm")
    c.field(828, 855, 316, "Durée (s)", "—", True, 32)
    c.field(1160, 855, 334, "Empreinte SHA-256", "Pas encore calculée", True, 32)
    c.field(828, 892, 666, "Notes", "Aucune note", True, 34)
    c.text(98, 953, "Les montants min/max restent absents; devise EUR, région À préciser, confiance inconnue.", TINY, MUTED)
    c.im.save(OUT / "comparison-story-active.png")


def draw_control():
    c = Canvas()
    shell(c, "CapCut & résultats", True)
    header(c, True, "CapCut & résultats")
    c.card(96, 318, 854, 360, SURFACE, 11)
    c.label(118, 338, "Précontrôle local de la fiche", RED)
    c.text(118, 360, "5 blocages à résoudre", HEAD)
    blockers = [
        "La durée de la source A doit être connue et supérieure à zéro.",
        "Sélectionne un chemin local absolu pour Source A.",
        "La durée de la source B doit être connue et supérieure à zéro.",
        "Sélectionne un chemin local absolu pour Source B.",
        "Renseigne l’accroche, la révélation et l’appel à l’action, ou désactive les incrustations de texte.",
    ]
    for i, item in enumerate(blockers):
        y = 402 + i * 41
        c.rect((118, y, 928, y + 32), BLACK, LINE, 5)
        c.rect((130, y + 10, 140, y + 20), RED, None, 5)
        c.text(153, y + 16, item, TINY, TEXT, "lm")
    c.text(118, 627, "Ces contrôles portent sur la fiche locale; le précontrôle CapCut reste une action séparée.", MICRO, MUTED)
    c.text(118, 648, "Aucun résultat ni opération n’a été créé dans la fixture.", MICRO, SUBTLE)

    c.card(970, 318, 546, 360, SURFACE, 11)
    c.label(992, 338, "Nouvelle piste CapCut", AMBER)
    c.text(992, 360, "Paramètres d’ajout", HEAD)
    c.rect((992, 400, 1492, 445), BLACK, LINE, 5)
    c.text(1008, 423, "Disposition split  ·  A en haut / B en bas", SMALL, TEXT, "lm")
    c.check(992, 467, "Couper l’audio des sources", True, AMBER)
    c.check(992, 501, "Ajouter les textes", True, AMBER)
    c.check(992, 535, "Ouvrir le brouillon lié après l’ajout", False, AMBER)
    c.line((992, 569, 1492, 569), LINE)
    c.wrap(992, 586,
           "Le précontrôle vérifie le manifeste exporté, l’identité exacte projet/draft, CapCut fermé, les vidéos déjà présentes et le verrou d’écriture.",
           500, TINY, MUTED, 4, 4)
    c.badge(992, 640, 149, "ÉCRITURE APPEND-ONLY", AMBER, AMBER_DARK)

    c.card(96, 698, 1420, 112, SURFACE, 10)
    c.label(118, 716, "Exports locaux", TEAL)
    c.text(118, 737, "Manifeste et plan", MED)
    c.text(118, 766, "Aucun manifeste ou plan exporté pour ce projet.", TINY, MUTED)
    c.button(734, 726, 170, "Copier le manifeste JSON", 34, font=TINY)
    c.button(914, 726, 158, "Copier le plan Markdown", 34, font=TINY)
    c.text(1082, 743, "Export manifeste · bouton d’en-tête", MICRO, SUBTLE, "lm")

    c.card(96, 828, 1420, 102, SURFACE, 10)
    c.label(118, 846, "Actions natives raccordées", BLUE)
    c.rect((118, 867, 802, 910), BLUE_DARK, BLUE, 6)
    c.text(138, 888, "01", MICRO, BLUE, "lm")
    c.text(173, 888, "Précontrôler l’ajout d’une comparaison dans CapCut", SMALL, TEXT, "lm")
    c.text(778, 888, "LECTURE SEULE", MICRO, BLUE, "rm")
    c.rect((820, 867, 1494, 910), AMBER_DARK, AMBER, 6)
    c.text(840, 888, "02", MICRO, AMBER, "lm")
    c.text(875, 888, "Ajouter la comparaison sur de nouvelles pistes CapCut", TINY, TEXT, "lm")
    c.text(1474, 888, "CONFIRMATION DESKTOP", MICRO, AMBER, "rm")
    c.text(98, 953, "Les reçus, artefacts, opérations et erreurs apparaîtront ici après leur création réelle.", TINY, MUTED)
    c.im.save(OUT / "comparison-control-active.png")


def draw_project_gate():
    c = Canvas()
    shell(c, "Sources", False)
    header(c, False, "Sources")
    c.rect((180, 336, 1434, 690), SURFACE, LINE, 16)
    c.rect((220, 370, 280, 430), AMBER_DARK, LINE, 16)
    c.text(250, 400, "▣", HEAD, AMBER, "mm")
    c.label(308, 375, "Contexte requis", AMBER)
    c.text(308, 400, "Aucune comparaison à afficher", TITLE)
    c.wrap(308, 443,
           "Le brouillon de comparaison appartient à un projet Desktop. Sélectionne un projet pour consulter ou reprendre ses sources et sa timeline.",
           1040, REG, MUTED, 5, 3)
    c.line((220, 513, 1394, 513), LINE)
    c.label(220, 535, "Contexte du projet", SUBTLE)
    c.rect((220, 558, 700, 620), BLACK, LINE, 7)
    c.text(242, 578, "projectId", MICRO, SUBTLE)
    c.text(242, 600, "aucun", MED, TEXT)
    c.text(480, 578, "Révision comparaison", MICRO, SUBTLE)
    c.text(480, 600, "0", MED, TEXT)
    c.button(726, 558, 272, "Choisir un projet Desktop", 62, primary=True, accent=BLUE, font=SMALL)
    c.text(1019, 589, "Les sources, la timeline et les exports s’ouvrent après sélection.", TINY, MUTED, "lm")
    c.im.save(OUT / "comparison-needs-project.png")


if __name__ == "__main__":
    draw_sources()
    draw_sequence()
    draw_story()
    draw_control()
    draw_project_gate()
    print(OUT)
