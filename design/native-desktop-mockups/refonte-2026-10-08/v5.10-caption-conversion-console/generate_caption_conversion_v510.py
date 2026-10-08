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

BG = "#10141b"
RAIL = "#171d27"
SURFACE = "#1b222d"
SURFACE_2 = "#242d3a"
SURFACE_3 = "#303b4a"
LINE = "#3a4656"
TEXT = "#f4f5f7"
MUTED = "#b3bac4"
SUBTLE = "#828d9c"
BLUE = "#75a9ff"
BLUE_DARK = "#203958"
AMBER = "#edba68"
AMBER_DARK = "#433321"
GREEN = "#84d5a8"
RED = "#e99083"
BLACK = "#0a0e14"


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

    def label(self, x, y, value, color=SUBTLE):
        self.text(x, y, value.upper(), TINY, color)

    def card(self, x, y, w, h, fill=SURFACE):
        self.rect((x, y, x + w, y + h), fill, LINE, 12)

    def button(self, x, y, w, text, h=38, primary=False, accent=BLUE, font=SMALL):
        fill, stroke, fg = (accent, accent, BLACK) if primary else (SURFACE_3, LINE, TEXT)
        self.rect((x, y, x + w, y + h), fill, stroke, 6)
        self.text(x + w / 2, y + h / 2, text, font, fg, "mm")

    def chip(self, x, y, w, text, color=BLUE, fill=BLUE_DARK):
        self.rect((x, y, x + w, y + 26), fill, None, 13)
        self.text(x + w / 2, y + 13, text, MICRO, color, "mm")


def icon(c, x, y, name, color=MUTED):
    d = c.d
    if name == "home":
        d.line((x - 9, y, x, y - 9, x + 9, y), fill=color, width=2)
        d.rectangle((x - 6, y, x + 6, y + 8), outline=color, width=2)
    elif name == "folder":
        d.line((x - 9, y - 5, x - 2, y - 5, x + 1, y - 2, x + 8, y - 2), fill=color, width=2)
        d.rectangle((x - 9, y - 2, x + 9, y + 7), outline=color, width=2)
    elif name == "download":
        d.line((x, y - 9, x, y + 3, x - 5, y - 1), fill=color, width=2)
        d.line((x, y + 3, x + 5, y - 1), fill=color, width=2)
        d.line((x - 8, y + 8, x + 8, y + 8), fill=color, width=2)
    elif name == "film":
        d.rounded_rectangle((x - 9, y - 7, x + 9, y + 7), radius=2, outline=color, width=2)
        d.line((x - 5, y - 7, x - 5, y + 7), fill=color, width=1)
        d.line((x + 5, y - 7, x + 5, y + 7), fill=color, width=1)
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
    elif name == "shield":
        d.polygon(((x, y - 9), (x + 8, y - 5), (x + 7, y + 3), (x, y + 9), (x - 7, y + 3), (x - 8, y - 5)), outline=color)
        d.line((x - 4, y, x - 1, y + 3, x + 5, y - 4), fill=color, width=2)
    elif name == "lock":
        d.rounded_rectangle((x - 7, y - 1, x + 7, y + 9), radius=2, outline=color, width=2)
        d.arc((x - 5, y - 10, x + 5, y + 4), 180, 360, fill=color, width=2)


def shell(c, active):
    c.rect((0, 0, W, 27), "#d5dce6")
    c.rect((13, 6, 27, 20), BLUE, None, 3)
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
    c.rect((0, 72, W, 116), "#121923")
    c.line((0, 115, W, 115), LINE)
    for x, w, label, selected in (
        (94, 225, "Accueil agents", False), (329, 300, "Convertir les légendes CapCut", True),
        (637, 116, "Projets", False), (763, 190, "Nouvelle production", False),
    ):
        c.rect((x, 78, x + w, 109), SURFACE_2 if selected else RAIL,
               BLUE if selected else RAIL, 6)
        c.text(x + 12, 94, label, TINY if w < 150 else SMALL,
               TEXT if selected else MUTED, "lm")
        c.text(x + w - 12, 94, "×", TINY, SUBTLE, "mm")
    project = "Diagnostic natif · fixture synthétique" if active else "Aucun projet actif"
    c.rect((1221, 78, 1584, 109), BLUE_DARK if active else SURFACE_2, LINE, 15)
    c.text(1235, 94, project, TINY, AMBER if active else MUTED, "lm")
    c.rect((0, 116, 76, H), RAIL)
    c.line((75, 116, 75, H), LINE)
    for name, y in (("home", 158), ("folder", 214), ("download", 270),
                    ("film", 326), ("history", 382), ("grid", 438)):
        if name == "film":
            c.rect((10, y - 22, 66, y + 22), SURFACE_3, BLUE, 9)
        icon(c, 38, y, name, BLUE if name == "film" else MUTED)
    c.line((15, 504, 61, 504), LINE)
    icon(c, 38, 550, "settings", MUTED)


def header(c, active):
    c.label(101, 130, "CapCut · reuse", AMBER)
    c.text(100, 151, "Convertir les légendes CapCut", TITLE)
    c.text(101, 184, "Convertir les légendes Pro en textes standards sur une nouvelle piste idempotente.", SMALL, MUTED)
    if active:
        c.rect((1030, 130, 1516, 210), SURFACE, LINE, 10)
        c.label(1046, 140, "Cible synthétique · contexte lié", AMBER)
        c.text(1046, 161, "projectId  gui-fixture", SMALL, TEXT)
        c.text(1046, 180, "draftId  GUI-FIXTURE-DRAFT", SMALL, MUTED)
        c.text(1046, 198, "Diagnostic natif — fixture synthétique · révision 1 · source native", MICRO, MUTED, "lm")
        c.chip(1400, 140, 98, "LIEN ACTIF", GREEN, "#1d392d")
    else:
        c.chip(1340, 139, 176, "PROJET ET DRAFT REQUIS", AMBER, AMBER_DARK)


def draw_active():
    c = Canvas()
    shell(c, True)
    header(c, True)

    # Large horizontal process map: read-only preflight, confirmed write, audited receipt.
    c.card(96, 228, 962, 408)
    c.label(120, 249, "Parcours de conversion", AMBER)
    c.text(120, 273, "Une piste standard, avec garde-fous", HEAD)
    c.text(120, 299, "Le brouillon Pro reste la source; la conversion vérifie la cible avant son ajout.", TINY, MUTED)
    c.line((120, 326, 1034, 326), LINE)

    stages = [
        (120, "01", "Précontrôle", "Lecture seule", "Repère les légendes Pro et vérifie le brouillon exact.", BLUE, BLUE_DARK),
        (430, "02", "Conversion", "Confirmation Desktop", "Sauvegarde vérifiée, piste standard idempotente.", AMBER, AMBER_DARK),
        (740, "03", "Rapport", "Après le run", "ID d’opération, piste ajoutée et état idempotent.", GREEN, "#1d392d"),
    ]
    for x, n, title, tag, description, color, fill in stages:
        c.rect((x, 349, x + 282, 491), BLACK, LINE, 9)
        c.rect((x + 15, 364, x + 48, 397), fill, color, 16)
        c.text(x + 31, 380, n, TINY, color, "mm")
        c.text(x + 60, 364, title, MED, TEXT)
        c.chip(x + 15, 410, 148 if n == "02" else 112, tag, color, fill)
        c.text(x + 15, 450, description.split(" ", 1)[0], MICRO, MUTED)
        remainder = description.split(" ", 1)[1]
        c.text(x + 15, 466, remainder, MICRO, MUTED)
    c.line((403, 420, 422, 420), AMBER, 2)
    c.text(412, 420, "›", HEAD, AMBER, "mm")
    c.line((713, 420, 732, 420), AMBER, 2)
    c.text(722, 420, "›", HEAD, AMBER, "mm")

    c.rect((120, 516, 1034, 610), SURFACE_2, LINE, 8)
    icon(c, 145, 542, "shield", AMBER)
    c.label(170, 526, "Écriture protégée", AMBER)
    c.text(170, 547, "CapCut fermé · sauvegarde vérifiée · pistes existantes préservées.", TINY, TEXT)
    c.text(170, 570, "L’action d’écriture demande une confirmation Desktop et vérifie les miroirs après conversion.", TINY, MUTED)

    # Right-side constraints are evidence to review, not status checks that have passed.
    c.card(1080, 228, 436, 408)
    c.label(1104, 249, "Ce que le précontrôle vérifie", BLUE)
    c.text(1104, 273, "Garde du brouillon", HEAD)
    checks = [
        "CapCut fermé",
        "Marqueurs Pro présents et lisibles",
        "Piste standard déjà convertie détectée",
        "Un seul brouillon CapCut exact",
    ]
    for index, item in enumerate(checks):
        y = 316 + index * 47
        c.rect((1104, y, 1492, y + 36), BLACK, LINE, 6)
        c.d.ellipse((1116, y + 12, 1128, y + 24), outline=BLUE, width=2)
        c.text(1141, y + 18, item, TINY, TEXT, "lm")
    c.line((1104, 513, 1492, 513), LINE)
    c.label(1104, 529, "Sortie attendue", SUBTLE)
    c.text(1104, 551, "Nouvelle piste de textes standards", TINY, TEXT)
    c.text(1104, 572, "Rapport avec identifiant et état idempotent", TINY, MUTED)
    c.text(1104, 605, "Ces contrôles ne sont pas exécutés dans cette fixture.", MICRO, AMBER)

    c.card(96, 654, 1420, 134)
    c.label(120, 675, "Résultat natif · précontrôle et conversion", AMBER)
    c.text(120, 701,
           "Lance d’abord le précontrôle ou la conversion depuis les commandes ci-dessous.", SMALL, TEXT)
    c.text(120, 724,
           "Le run sélectionné restera consultable ici après son retour.", SMALL, MUTED)
    c.text(120, 765, "Aucun résultat chargé · aucune opération n’a été exécutée dans cette fixture.", MICRO, SUBTLE)
    c.button(1286, 730, 205, "Copier l’identifiant du module", 38, False, BLUE, TINY)

    c.rect((96, 798, 1516, 828), SURFACE, LINE, 6)
    c.text(120, 813, "›  Réglages, actions et limites recensés", TINY, MUTED, "lm")
    c.rect((96, 838, 1516, 914), SURFACE, LINE, 10)
    c.label(120, 847, "Commandes natives", AMBER)
    c.text(1492, 847, "Les clics ouvrent les formulaires partagés.", MICRO, MUTED, "rm")
    c.rect((120, 866, 793, 899), BLUE_DARK, BLUE, 6)
    c.text(142, 883, "01", MICRO, BLUE, "lm")
    c.text(174, 883, "Précontrôler la conversion des légendes Pro", SMALL, TEXT, "lm")
    c.text(770, 883, "LECTURE SEULE", MICRO, BLUE, "rm")
    c.rect((811, 866, 1492, 899), AMBER_DARK, AMBER, 6)
    c.text(833, 883, "02", MICRO, AMBER, "lm")
    c.text(865, 883, "Convertir les légendes Pro en textes standards", SMALL, TEXT, "lm")
    c.text(1470, 883, "CONFIRMATION DESKTOP", MICRO, AMBER, "rm")

    c.rect((96, 925, 1516, 978), SURFACE, LINE, 8)
    c.rect((112, 937, 124, 949), AMBER, None, 6)
    c.label(136, 929, "État natif", AMBER)
    c.text(136, 948,
           "Adaptateur partiel · précontrôle en lecture seule · conversion avec sauvegarde vérifiée, rapport SQLite et confirmation Desktop.",
           TINY, TEXT)
    c.text(136, 966,
           "Essai sur copie réelle et validation visuelle GUI encore requis.", MICRO, MUTED)
    c.im.save(OUT / "caption-conversion-active.png")


def draw_project_gate():
    c = Canvas()
    shell(c, False)
    header(c, False)

    # The projectless state keeps the native commands but blocks a false target.
    c.rect((194, 232, 1418, 673), SURFACE, LINE, 16)
    c.rect((228, 266, 294, 332), AMBER_DARK, LINE, 18)
    icon(c, 261, 299, "lock", AMBER)
    c.label(322, 270, "Cible CapCut manquante", AMBER)
    c.text(322, 294, "Sélectionne un projet et son brouillon lié", TITLE)
    c.text(322, 329, "La conversion ajoute une nouvelle piste au draft exact du projet actif.", SMALL, MUTED)
    c.line((228, 374, 1384, 374), LINE)

    c.label(228, 397, "Contexte actuel", BLUE)
    c.rect((228, 421, 755, 494), BLACK, LINE, 8)
    c.text(250, 441, "projectId", TINY, SUBTLE)
    c.text(250, 466, "aucun", MED, TEXT)
    c.line((481, 433, 481, 482), LINE)
    c.text(507, 441, "draftId", TINY, SUBTLE)
    c.text(507, 466, "aucune liaison", MED, TEXT)
    c.rect((775, 421, 1384, 494), AMBER_DARK, "#76582f", 8)
    c.label(797, 435, "Garde active", AMBER)
    c.text(797, 457, "Ce module demande un projectId. Aucun projet n’est encore sélectionné dans le prototype natif.", MICRO, TEXT)
    c.text(797, 477, "Ce parcours demande aussi un draftId CapCut explicite.", TINY, TEXT)

    c.label(228, 522, "Sélectionner le contexte", SUBTLE)
    c.rect((228, 547, 1384, 598), SURFACE_2, LINE, 7)
    icon(c, 254, 572, "folder", BLUE)
    c.text(282, 572, "Changer le projet actif…", MED, TEXT, "lm")
    c.text(1360, 572, "Ouvre Projets pour relier la cible", MICRO, MUTED, "rm")
    c.text(228, 631, "Le précontrôle et la conversion restent des commandes séparées.", SMALL, MUTED)

    c.card(96, 684, 1420, 105)
    c.label(120, 705, "Résultat natif · précontrôle et conversion", AMBER)
    c.text(120, 731, "Lance d’abord le précontrôle ou la conversion depuis les commandes ci-dessous.", SMALL, TEXT)
    c.text(120, 754, "Le run sélectionné restera consultable ici après son retour.", SMALL, MUTED)
    c.button(1286, 730, 205, "Copier l’identifiant du module", 38, False, BLUE, TINY)

    c.rect((96, 797, 1516, 823), SURFACE, LINE, 6)
    c.text(120, 810, "›  Réglages, actions et limites recensés", TINY, MUTED, "lm")
    c.rect((96, 832, 1516, 910), SURFACE, LINE, 10)
    c.label(120, 841, "Commandes natives déjà raccordées", AMBER)
    c.text(1492, 841, "Aucune action exécutée", MICRO, MUTED, "rm")
    c.rect((120, 862, 793, 895), BLUE_DARK, BLUE, 6)
    c.text(142, 879, "01", MICRO, BLUE, "lm")
    c.text(174, 879, "Précontrôler la conversion des légendes Pro", SMALL, TEXT, "lm")
    c.text(770, 879, "LECTURE SEULE", MICRO, BLUE, "rm")
    c.rect((811, 862, 1492, 895), AMBER_DARK, AMBER, 6)
    c.text(833, 879, "02", MICRO, AMBER, "lm")
    c.text(865, 879, "Convertir les légendes Pro en textes standards", SMALL, TEXT, "lm")
    c.text(1470, 879, "CONFIRMATION DESKTOP", MICRO, AMBER, "rm")

    c.rect((96, 920, 1516, 978), SURFACE, LINE, 8)
    c.rect((112, 945, 124, 957), AMBER, None, 6)
    c.label(136, 927, "État du contexte", AMBER)
    c.text(136, 956, "Aucun projet actif · choisis une cible avant d’exécuter une conversion.", TINY, TEXT)
    c.im.save(OUT / "caption-conversion-needs-project.png")


draw_active()
draw_project_gate()
print(OUT)
