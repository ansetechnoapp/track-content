from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
OUT = ROOT / "native"
OUT.mkdir(parents=True, exist_ok=True)
W, H = 1600, 1000
FONT = Path("C:/Windows/Fonts")
REG = ImageFont.truetype(str(FONT / "segoeui.ttf"), 14)
SMALL = ImageFont.truetype(str(FONT / "segoeui.ttf"), 12)
TINY = ImageFont.truetype(str(FONT / "segoeui.ttf"), 10)
MICRO = ImageFont.truetype(str(FONT / "segoeui.ttf"), 9)
MED = ImageFont.truetype(str(FONT / "seguisb.ttf"), 14)
HEAD = ImageFont.truetype(str(FONT / "seguisb.ttf"), 18)
TITLE = ImageFont.truetype(str(FONT / "seguisb.ttf"), 28)
LARGE = ImageFont.truetype(str(FONT / "seguisb.ttf"), 32)

BG = "#0d1420"
RAIL = "#111b2a"
SURFACE = "#151f2d"
SURFACE_2 = "#1b2939"
SURFACE_3 = "#223349"
LINE = "#30465d"
TEXT = "#f2f6fb"
MUTED = "#a7b7ca"
SUBTLE = "#7489a2"
ACCENT = "#75a9ff"
ACCENT_DARK = "#1a345a"
LIME = "#b3e47b"
GOOD = "#7fd8a7"
WARNING = "#f1c16b"
RED = "#f08d84"
BLACK = "#080e17"


class Canvas:
    def __init__(self):
        self.im = Image.new("RGB", (W, H), BG)
        self.d = ImageDraw.Draw(self.im)

    def rect(self, box, fill, outline=None, radius=0, width=1):
        self.d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)

    def line(self, x1, y1, x2, y2, fill=LINE, width=1):
        self.d.line((x1, y1, x2, y2), fill=fill, width=width)

    def text(self, x, y, value, font=REG, fill=TEXT, anchor=None):
        self.d.text((x, y), value, font=font, fill=fill, anchor=anchor)

    def label(self, x, y, value, fill=SUBTLE):
        self.text(x, y, value.upper(), TINY, fill)

    def card(self, x, y, w, h, fill=SURFACE):
        self.rect((x, y, x + w, y + h), fill, LINE, 12)

    def button(self, x, y, w, value, primary=False, h=34, font=SMALL, disabled=False):
        if disabled:
            fill, stroke, fg = BG, LINE, SUBTLE
        elif primary:
            fill, stroke, fg = ACCENT, ACCENT, BLACK
        else:
            fill, stroke, fg = SURFACE_3, LINE, TEXT
        self.rect((x, y, x + w, y + h), fill, stroke, 6)
        self.text(x + w / 2, y + h / 2, value, font, fg, "mm")

    def field(self, x, y, w, value, h=31, muted=False):
        self.rect((x, y, x + w, y + h), BLACK, LINE, 5)
        self.text(x + 10, y + h / 2, value, SMALL, MUTED if muted else TEXT, "lm")

    def pill(self, x, y, w, value, selected=False, color=ACCENT):
        self.rect((x, y, x + w, y + 28), ACCENT_DARK if selected else SURFACE_2,
                  color if selected else LINE, 14)
        self.text(x + w / 2, y + 14, value, TINY if w < 150 else SMALL,
                  color if selected else MUTED, "mm")

    def dropdown(self, x, y, w, label, value):
        self.label(x, y, label)
        self.rect((x, y + 15, x + w, y + 47), BLACK, LINE, 5)
        self.text(x + 10, y + 31, value, SMALL, TEXT, "lm")
        self.text(x + w - 14, y + 31, "⌄", MED, MUTED, "mm")

    def checkbox(self, x, y, label, checked=False):
        self.rect((x, y, x + 16, y + 16), ACCENT if checked else BLACK,
                  ACCENT if checked else LINE, 3)
        if checked:
            self.line(x + 4, y + 8, x + 7, y + 11, BLACK, 2)
            self.line(x + 7, y + 11, x + 13, y + 4, BLACK, 2)
        self.text(x + 25, y + 8, label, SMALL, TEXT, "lm")


def draw_icon(c, cx, cy, kind, color=MUTED):
    d = c.d
    if kind == "home":
        d.line((cx - 9, cy, cx, cy - 9, cx + 9, cy), fill=color, width=2)
        d.rectangle((cx - 6, cy, cx + 6, cy + 8), outline=color, width=2)
    elif kind == "folder":
        d.line((cx - 9, cy - 5, cx - 2, cy - 5, cx + 1, cy - 2, cx + 8, cy - 2), fill=color, width=2)
        d.rectangle((cx - 9, cy - 2, cx + 9, cy + 7), outline=color, width=2)
    elif kind == "download":
        d.line((cx, cy - 9, cx, cy + 3, cx - 5, cy - 1), fill=color, width=2)
        d.line((cx, cy + 3, cx + 5, cy - 1), fill=color, width=2)
        d.line((cx - 8, cy + 8, cx + 8, cy + 8), fill=color, width=2)
    elif kind == "film":
        d.rounded_rectangle((cx - 9, cy - 7, cx + 9, cy + 7), radius=2, outline=color, width=2)
        d.line((cx - 5, cy - 7, cx - 5, cy + 7), fill=color, width=1)
        d.line((cx + 5, cy - 7, cx + 5, cy + 7), fill=color, width=1)
    elif kind == "history":
        d.ellipse((cx - 8, cy - 8, cx + 8, cy + 8), outline=color, width=2)
        d.line((cx, cy - 5, cx, cy, cx + 5, cy + 2), fill=color, width=2)
    elif kind == "grid":
        for ox in (-6, 2):
            for oy in (-6, 2):
                d.rectangle((cx + ox, cy + oy, cx + ox + 4, cy + oy + 4), outline=color, width=1)
    elif kind == "settings":
        d.ellipse((cx - 7, cy - 7, cx + 7, cy + 7), outline=color, width=2)
        d.ellipse((cx - 2, cy - 2, cx + 2, cy + 2), fill=color)
    elif kind == "lock":
        d.rounded_rectangle((cx - 7, cy - 1, cx + 7, cy + 9), radius=2, outline=color, width=2)
        d.arc((cx - 5, cy - 9, cx + 5, cy + 4), 180, 360, fill=color, width=2)


def draw_shell(c, active=True):
    c.rect((0, 0, W, 27), "#d5dce6")
    c.rect((13, 6, 27, 20), ACCENT, None, 3)
    c.text(37, 6, "Track Content Desktop", SMALL, "#172338")
    c.text(W - 88, 6, "—   □   ×", SMALL, "#172338")
    c.rect((0, 27, W, 72), RAIL)
    c.line(0, 71, W, 71, LINE)
    for i, name in enumerate(("Fichier", "Modifier", "Affichage", "Aide")):
        c.text(16 + i * 78, 50, name, SMALL, TEXT, "lm")
    c.line(315, 35, 315, 64, LINE)
    c.text(338, 50, "Atelier natif", SMALL, ACCENT, "lm")
    c.text(448, 50, "Outils web", SMALL, MUTED, "lm")
    for x, symbol in ((1028, "▣"), (1074, "⌘"), (1120, "▤"), (1166, "◫")):
        c.rect((x, 34, x + 34, 66), SURFACE_2, LINE, 5)
        c.text(x + 17, 50, symbol, MED, ACCENT, "mm")
    c.line(1213, 35, 1213, 64, LINE)
    c.text(1236, 50, "Panneau bas", SMALL, MUTED, "lm")
    c.rect((1390, 34, 1578, 66), SURFACE_2, LINE, 6)
    c.text(1484, 50, ">_ Terminal", SMALL, ACCENT, "mm")

    c.rect((0, 72, W, 116), "#121d2b")
    c.line(0, 115, W, 115, LINE)
    tabs = [(94, 225, "Accueil agents", False), (329, 300, "Animation des captures CapCut", True),
            (637, 116, "Projets", False), (763, 190, "Nouvelle production", False)]
    for x, w, title, selected in tabs:
        c.rect((x, 78, x + w, 109), SURFACE_2 if selected else RAIL,
               ACCENT if selected else RAIL, 6)
        c.text(x + 12, 94, title, TINY if w < 150 else SMALL,
               TEXT if selected else MUTED, "lm")
        c.text(x + w - 12, 94, "×", TINY, SUBTLE, "mm")
    project = "Diagnostic natif · fixture synthétique" if active else "Aucun projet actif"
    c.rect((1221, 78, 1584, 109), ACCENT_DARK if active else SURFACE_2,
           LINE, 16)
    c.text(1235, 94, project, TINY, WARNING if active else MUTED, "lm")

    c.rect((0, 116, 76, H), RAIL)
    c.line(75, 116, 75, H, LINE)
    items = [("home", 158), ("folder", 214), ("download", 270),
             ("film", 326), ("history", 382), ("grid", 438)]
    selected = 326
    for kind, cy in items:
        if cy == selected:
            c.rect((10, cy - 22, 66, cy + 22), SURFACE_3, ACCENT, 9)
        draw_icon(c, 38, cy, kind, ACCENT if cy == selected else MUTED)
    c.line(15, 504, 61, 504, LINE)
    draw_icon(c, 38, 550, "settings", MUTED)


def draw_header(c, active):
    c.label(101, 130, "CapCut · création d’animation", ACCENT)
    c.text(100, 151, "Animation des captures CapCut", TITLE)
    c.text(101, 183, "Inspecter les sources, régler le montage, puis envoyer le rendu vers le brouillon lié.", SMALL, MUTED)
    if active:
        c.rect((1030, 130, 1516, 208), SURFACE, LINE, 10)
        c.label(1047, 140, "Contexte projet · diagnostic synthétique", WARNING)
        c.text(1047, 161, "projectId  gui-fixture", SMALL, TEXT)
        c.text(1047, 180, "draftId  GUI-FIXTURE-DRAFT", SMALL, MUTED)
        c.text(1047, 198, "Titre Studio / CapCut : Diagnostic natif — fixture synthétique", MICRO, MUTED, "lm")
        c.rect((1400, 141, 1499, 163), "#183b31", None, 11)
        c.text(1449, 152, "LIÉ", MICRO, GOOD, "mm")
    else:
        c.rect((1337, 139, 1516, 172), SURFACE_2, LINE, 16)
        draw_icon(c, 1355, 155, "lock", WARNING)
        c.text(1372, 155, "CONTEXTE REQUIS", MICRO, WARNING, "lm")


def draw_active():
    c = Canvas()
    draw_shell(c, True)
    draw_header(c, True)

    # The former long, vertically stacked form becomes three task areas.
    x1, x2, x3 = 96, 502, 1080
    w1, w2, w3 = 392, 564, 438
    top, bottom = 219, 790
    c.card(x1, top, w1, bottom - top)
    c.card(x2, top, w2, bottom - top)
    c.card(x3, top, w3, bottom - top)

    # 01 — inputs and timeline capture.
    c.rect((112, 237, 145, 270), ACCENT_DARK, ACCENT, 16)
    c.text(128, 254, "01", TINY, ACCENT, "mm")
    c.label(155, 240, "Sources & cadence", ACCENT)
    c.text(112, 281, "Capture de la timeline", HEAD)
    c.line(112, 307, 472, 307)
    c.rect((112, 320, 472, 419), BLACK, LINE, 9)
    c.label(128, 334, "Vidéos visibles dans le brouillon")
    draw_icon(c, 143, 376, "film", SUBTLE)
    c.text(164, 363, "Aucun rapport chargé.", MED, TEXT)
    c.button(128, 385, 328, "Inspecter le brouillon CapCut", True, 28, TINY)

    c.dropdown(112, 435, 170, "Mode", "Une vidéo")
    c.dropdown(296, 435, 176, "Densité", "Auto · 2 images/s")
    c.label(112, 496, "Durée de l’animation")
    c.rect((112, 514, 472, 549), BLACK, LINE, 5)
    c.line(129, 532, 374, 532, SURFACE_3, 5)
    c.line(129, 532, 366, 532, ACCENT, 5)
    c.d.ellipse((358, 524, 374, 540), fill=ACCENT)
    c.text(449, 532, "5 s", SMALL, TEXT, "rm")
    c.checkbox(112, 566, "Extraire les extraits audio", False)
    c.line(112, 600, 472, 600)
    c.label(112, 614, "Sélection source")
    c.text(112, 637, "0 vidéo(s) sélectionnée(s)", MED, TEXT)
    c.text(112, 662, "Choix explicite après inspection · aucune source", TINY, MUTED)
    c.text(112, 678, "n’est déduite automatiquement.", TINY, MUTED)
    c.rect((112, 716, 472, 763), SURFACE_2, LINE, 7)
    c.text(128, 732, "Résultats de capture", TINY, SUBTLE)
    c.text(128, 750, "Les aperçus JPEG apparaissent après capture.", TINY, MUTED)

    # 02 — a visible preset library and its real editable parameters.
    c.rect((518, 237, 551, 270), "#233a2d", LIME, 16)
    c.text(534, 254, "02", TINY, LIME, "mm")
    c.label(561, 240, "Template & style", LIME)
    c.text(518, 281, "Templates et réglages", HEAD)
    c.line(518, 307, 1050, 307)
    names = ["Flipbook rapide", "Montage photo animé", "Collage animé",
             "Pellicule", "Cartes éditoriales", "Grille dynamique"]
    for index, name in enumerate(names):
        col, row = index % 3, index // 3
        px, py = 518 + col * 178, 320 + row * 43
        selected = index == 0
        c.rect((px, py, px + 168, py + 35), ACCENT_DARK if selected else BLACK,
               ACCENT if selected else LINE, 6)
        if selected:
            c.rect((px + 8, py + 9, px + 14, py + 26), ACCENT, None, 3)
        c.text(px + (24 if selected else 11), py + 17, name,
               TINY if col == 1 else SMALL, TEXT if selected else MUTED, "lm")
    c.line(518, 413, 1050, 413)
    c.label(518, 425, "Flipbook rapide · paramètres éditables", LIME)
    c.text(518, 448, "Nom", TINY, SUBTLE)
    c.field(574, 437, 476, "Flipbook rapide", 30)
    c.dropdown(518, 477, 254, "Mise en page", "flipbook")
    c.dropdown(786, 477, 264, "Ordre", "chronological")
    c.label(518, 536, "Intensité")
    c.rect((518, 554, 772, 585), BLACK, LINE, 5)
    c.line(531, 570, 702, 570, ACCENT, 4)
    c.d.ellipse((694, 563, 710, 579), fill=ACCENT)
    c.text(754, 570, "0.80", TINY, TEXT, "rm")
    c.dropdown(786, 536, 126, "Mouvement", "none")
    c.dropdown(926, 536, 124, "Transition", "cut")
    c.dropdown(518, 596, 254, "Espacement", "0")
    c.dropdown(786, 596, 264, "Images fortes", "12")
    c.label(518, 656, "Palette du template", SUBTLE)
    c.text(518, 680, "Fond", SMALL, MUTED)
    c.rect((558, 666, 582, 690), "#09090b", LINE, 4)
    c.text(590, 680, "#09090b", TINY, TEXT, "lm")
    c.text(701, 680, "Accent", SMALL, MUTED)
    c.rect((754, 666, 778, 690), "#f8fafc", LINE, 4)
    c.text(786, 680, "#f8fafc", TINY, TEXT, "lm")
    c.line(518, 704, 1050, 704)
    c.label(518, 714, "Templates JSON", SUBTLE)
    c.field(518, 733, 250, "Chemin d’un template JSON", 28, True)
    c.button(776, 733, 155, "Importer et enregistrer", False, 28, MICRO)
    c.field(518, 759, 250, "Chemin .json", 24, True)
    c.button(776, 757, 155, "Exporter JSON", False, 28, MICRO)

    # 03 — no output is represented as complete; only live defaults are shown.
    c.rect((1096, 237, 1129, 270), "#332c21", WARNING, 16)
    c.text(1112, 254, "03", TINY, WARNING, "mm")
    c.label(1139, 240, "Destination & contrôle", WARNING)
    c.text(1096, 281, "Sortie CapCut", HEAD)
    c.line(1096, 307, 1502, 307)
    c.label(1096, 320, "Estimation actuelle", SUBTLE)
    metrics = [("30", "captures prévues"), ("0,0 s", "timeline visible"), ("5 s", "animation")]
    for index, (value, label) in enumerate(metrics):
        mx = 1096 + index * 138
        c.rect((mx, 340, mx + 128, 397), BLACK, LINE, 7)
        c.text(mx + 12, 354, value, HEAD, ACCENT if index == 0 else TEXT)
        c.text(mx + 12, 381, label, MICRO, MUTED)
    c.text(1096, 421, "Nom de la piste CapCut", TINY, SUBTLE)
    c.field(1096, 439, 406, "Animation des captures", 33)
    c.dropdown(1096, 486, 406, "Insertion", "Fin du montage")
    c.line(1096, 550, 1502, 550)
    c.label(1096, 566, "Précontrôle", SUBTLE)
    c.rect((1096, 586, 1502, 650), BLACK, LINE, 7)
    c.rect((1110, 604, 1122, 616), WARNING, None, 6)
    c.text(1132, 604, "Non lancé", MED, TEXT, "lm")
    c.text(1110, 630, "Aucun rapport, aucune session ni aucun rendu.", TINY, MUTED)
    c.text(1096, 672, "Insertion sécurisée dans le draft lié exact.", TINY, MUTED)
    c.text(1096, 691, "Le rendu et l’écriture demandent une confirmation Desktop.", MICRO, SUBTLE)
    c.text(1096, 739, "Précontrôle disponible dans la rangée d’actions natives.", MICRO, SUBTLE)
    c.text(1096, 763, "Aucun résultat chargé dans cet état.", MICRO, SUBTLE)

    # The five existing commands are kept distinct and visible in workflow order.
    c.label(98, 808, "Actions natives · ouvrent leurs formulaires partagés", ACCENT)
    c.text(1501, 808, "Rendus et écritures : confirmation Desktop requise", MICRO, MUTED, "rm")
    actions = [
        ("Inspecter les vidéos visibles", "d’un brouillon CapCut"),
        ("Précontrôler une session", "de captures"),
        ("Capturer les portions vidéo", "visibles"),
        ("Rendre l’animation MP4", "des captures"),
        ("Insérer l’animation sur une", "nouvelle piste CapCut"),
    ]
    for index, (line1, line2) in enumerate(actions):
        bx = 96 + index * 286
        c.rect((bx, 831, bx + 276, 899), SURFACE_2, LINE, 8)
        c.text(bx + 14, 845, f"0{index + 1}", TINY, ACCENT, "lm")
        c.text(bx + 43, 842, line1, MICRO, TEXT)
        c.text(bx + 43, 856, line2, MICRO, TEXT)
        c.text(bx + 43, 879, "Ouvrir le formulaire →", MICRO, MUTED)

    c.rect((96, 915, 1516, 977), SURFACE, LINE, 8)
    c.rect((112, 932, 124, 944), WARNING, None, 6)
    c.label(136, 925, "État natif", WARNING)
    c.text(136, 945,
           "Adaptateur partiel · inspection, préflight, captures persistées, JPEG, MP4 et insertion transactionnelle allowlistés.",
           TINY, TEXT)
    c.text(136, 962,
           "Validation restante : GUI métier complète et empaquetage des derniers correctifs. Aucun résultat de production dans cette fixture.",
           MICRO, MUTED)
    c.im.save(OUT / "frame-animation-active.png")


def draw_project_gate():
    c = Canvas()
    draw_shell(c, False)
    draw_header(c, False)

    # A dedicated gate instead of leaving an empty stack of configuration cards.
    c.rect((198, 232, 1418, 742), SURFACE, LINE, 16)
    c.rect((230, 266, 296, 332), ACCENT_DARK, LINE, 18)
    draw_icon(c, 263, 299, "lock", WARNING)
    c.label(322, 270, "Avant d’ouvrir le studio", WARNING)
    c.text(322, 294, "Reliez un projet au brouillon CapCut", TITLE)
    c.text(322, 329,
           "Les réglages, captures, rendus et reçus restent attachés à un projectId et à un draftId précis.",
           SMALL, MUTED)
    c.line(230, 373, 1386, 373)

    c.label(230, 397, "Contexte actif", ACCENT)
    c.rect((230, 422, 763, 495), BLACK, LINE, 8)
    c.text(250, 441, "projectId", TINY, SUBTLE)
    c.text(250, 466, "aucun", MED, TEXT)
    c.line(486, 434, 486, 483, LINE)
    c.text(510, 441, "draftId", TINY, SUBTLE)
    c.text(510, 466, "aucune liaison", MED, TEXT)
    c.rect((783, 422, 1386, 495), "#332c21", "#604b2a", 8)
    c.text(805, 439, "CONDITION DE LIAISON", MICRO, WARNING)
    c.text(805, 463, "Choisis un projet lié à un seul draftId dont le titre Studio", MICRO, TEXT)
    c.text(805, 480, "correspond exactement au titre CapCut.", MICRO, TEXT)

    c.label(230, 523, "Pour débloquer la page", SUBTLE)
    steps = [("01", "Choisir un projet natif"), ("02", "Lier un seul brouillon CapCut"),
             ("03", "Vérifier l’égalité exacte des titres")]
    for index, (number, title) in enumerate(steps):
        sx = 230 + index * 386
        c.rect((sx, 548, sx + 369, 600), SURFACE_2, LINE, 7)
        c.rect((sx + 12, 558, sx + 45, 590), ACCENT_DARK, ACCENT, 15)
        c.text(sx + 28, 574, number, MICRO, ACCENT, "mm")
        c.text(sx + 57, 574, title, TINY, TEXT, "lm")
    c.button(230, 632, 353, "Changer le projet actif…", True, 42, REG)
    c.text(230, 692, "Les commandes natives restent visibles; aucune source ou sortie n’est inventée.", TINY, MUTED)

    c.label(98, 776, "Actions natives déjà raccordées", ACCENT)
    c.text(1501, 776, "Le choix d’une action ouvre son formulaire partagé.", MICRO, MUTED, "rm")
    actions = [
        ("Inspecter les vidéos visibles", "d’un brouillon CapCut"),
        ("Précontrôler une session", "de captures"),
        ("Capturer les portions vidéo", "visibles"),
        ("Rendre l’animation MP4", "des captures"),
        ("Insérer l’animation sur une", "nouvelle piste CapCut"),
    ]
    for index, (line1, line2) in enumerate(actions):
        bx = 96 + index * 286
        c.rect((bx, 801, bx + 276, 873), SURFACE_2, LINE, 8)
        c.text(bx + 14, 816, f"0{index + 1}", TINY, ACCENT, "lm")
        c.text(bx + 43, 811, line1, MICRO, TEXT)
        c.text(bx + 43, 825, line2, MICRO, TEXT)
        c.text(bx + 43, 850, "Aucune commande exécutée →", MICRO, MUTED)

    c.rect((96, 892, 1516, 960), SURFACE, LINE, 8)
    c.rect((112, 912, 124, 924), WARNING, None, 6)
    c.label(136, 901, "État du contexte", WARNING)
    c.text(136, 923, "Aucun projet actif. Choisis un projet pour charger l’éditeur et ses données.", TINY, TEXT)
    c.text(136, 942, "Adaptateur natif partiel · voir le module lié à son projet après sélection.", MICRO, MUTED)
    c.im.save(OUT / "frame-animation-needs-project.png")


draw_active()
draw_project_gate()
print(OUT)
