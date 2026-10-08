from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
OUT = ROOT / "native"
OUT.mkdir(parents=True, exist_ok=True)
W, H = 1600, 1000
FONT_DIR = Path("C:/Windows/Fonts")
REG = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 14)
SMALL = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 12)
TINY = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 10)
MICRO = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 9)
MED = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 14)
HEAD = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 17)
TITLE = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 25)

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
GOOD = "#91dfb0"
WARNING = "#e8bd66"
NAVY = "#12182d"
GOLD = "#f8c84e"
RED = "#ee5b4d"


class Canvas:
    def __init__(self):
        self.im = Image.new("RGB", (W, H), BG)
        self.d = ImageDraw.Draw(self.im)

    def rect(self, box, fill, outline=None, radius=0, width=1):
        self.d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)

    def text(self, x, y, value, font=REG, fill=TEXT, anchor=None):
        self.d.text((x, y), value, font=font, fill=fill, anchor=anchor)

    def line(self, x1, y1, x2, y2, fill=LINE, width=1):
        self.d.line((x1, y1, x2, y2), fill=fill, width=width)

    def card(self, x, y, w, h, fill=SURFACE):
        self.rect((x, y, x + w, y + h), fill, LINE, 10)

    def label(self, x, y, value, fill=SUBTLE):
        self.text(x, y, value.upper(), TINY, fill)

    def button(self, x, y, w, value, enabled=True, primary=False, h=34, font=SMALL):
        if not enabled:
            fill, stroke, fg = SURFACE_2, LINE, DISABLED
        elif primary:
            fill, stroke, fg = ACCENT, ACCENT, BLACK
        else:
            fill, stroke, fg = SURFACE_3, LINE, TEXT
        self.rect((x, y, x + w, y + h), fill, stroke, 6)
        self.text(x + w / 2, y + h / 2, value, font, fg, "mm")

    def field(self, x, y, w, value, h=32, fill=BG):
        self.rect((x, y, x + w, y + h), fill, LINE, 5)
        self.text(x + 10, y + h / 2, value, SMALL, TEXT, "lm")

    def icon(self, cx, cy, kind, color=MUTED):
        if kind == "home":
            self.line(cx - 8, cy, cx, cy - 8, color, 2)
            self.line(cx, cy - 8, cx + 8, cy, color, 2)
            self.d.rectangle((cx - 6, cy - 1, cx + 6, cy + 7), outline=color, width=2)
        elif kind == "folder":
            self.line(cx - 8, cy - 4, cx - 2, cy - 4, color, 2)
            self.line(cx - 2, cy - 4, cx + 1, cy - 1, color, 2)
            self.d.rectangle((cx - 8, cy - 3, cx + 8, cy + 7), outline=color, width=2)
        elif kind == "download":
            self.line(cx, cy - 8, cx, cy + 3, color, 2)
            self.line(cx - 4, cy, cx, cy + 4, color, 2)
            self.line(cx, cy + 4, cx + 4, cy, color, 2)
            self.line(cx - 7, cy + 8, cx + 7, cy + 8, color, 2)
        elif kind == "film":
            self.d.rectangle((cx - 8, cy - 6, cx + 8, cy + 6), outline=color, width=2)
            self.line(cx - 8, cy - 2, cx + 8, cy - 2, color, 2)
        elif kind == "history":
            self.d.ellipse((cx - 7, cy - 7, cx + 7, cy + 7), outline=color, width=2)
            self.line(cx, cy - 4, cx, cy, color, 2)
            self.line(cx, cy, cx + 4, cy + 2, color, 2)
        elif kind == "grid":
            for ox in (-5, 3):
                for oy in (-5, 3):
                    self.d.rectangle((cx + ox, cy + oy, cx + ox + 4, cy + oy + 4), outline=color, width=2)
        elif kind == "settings":
            self.d.ellipse((cx - 6, cy - 6, cx + 6, cy + 6), outline=color, width=2)
            self.d.ellipse((cx - 2, cy - 2, cx + 2, cy + 2), fill=color)
        elif kind == "check":
            self.d.ellipse((cx - 9, cy - 9, cx + 9, cy + 9), outline=color, width=2)
            self.line(cx - 4, cy, cx - 1, cy + 3, color, 2)
            self.line(cx - 1, cy + 3, cx + 5, cy - 4, color, 2)


def draw_shell(c, tab_title, project_label):
    c.rect((0, 0, W, 27), "#d6d8d8")
    c.rect((12, 6, 26, 20), ACCENT, None, 4)
    c.text(35, 6, "Track Content Desktop", REG, "#172023")
    c.text(W - 85, 6, "—   □   ×", REG, "#172023")
    c.rect((0, 27, W, 82), "#151d20")
    for i, name in enumerate(("Fichier", "Modifier", "Affichage", "Aide")):
        c.text(16 + i * 76, 46, name, SMALL, TEXT, "lm")
    c.line(314, 27, 314, 82)
    tabs = [(332, 140, "Accueil agents", False), (482, 160, tab_title, True), (650, 108, "Projets", False), (768, 188, "Nouvelle production", False)]
    for x, w, name, active in tabs:
        c.rect((x, 35, x + w, 73), SURFACE_2 if active else SURFACE, ACCENT if active else LINE, 7)
        c.text(x + 12, 54, name, REG if active else SMALL, TEXT if active else MUTED, "lm")
        c.text(x + w - 13, 54, "×", SMALL, MUTED, "mm")
    c.line(974, 27, 974, 82)
    c.text(993, 43, "PROJET ACTIF", TINY, SUBTLE)
    c.text(993, 62, project_label, SMALL, TEXT, "lm")
    c.line(1232, 27, 1232, 82)
    c.rect((1248, 35, 1360, 73), ACCENT_DARK, None, 17)
    c.text(1304, 54, "Atelier natif", SMALL, ACCENT, "mm")
    c.text(1374, 54, "Outils web", SMALL, MUTED, "lm")
    for x in (1456, 1497, 1538):
        c.rect((x, 35, x + 32, 73), SURFACE, LINE, 6)
        c.d.rectangle((x + 8, 44, x + 24, 64), outline=MUTED, width=2)
    c.rect((0, 82, 76, H), RAIL)
    c.line(75, 82, 75, H)
    for kind, cy in (("home", 123), ("folder", 184), ("download", 245), ("film", 306), ("history", 367), ("grid", 428)):
        c.icon(38, cy, kind, ACCENT if kind == "film" else MUTED)
    c.rect((12, 284, 64, 328), SURFACE_2, ACCENT, 8)
    c.icon(38, 306, "film", ACCENT)
    c.line(16, 940, 60, 940)
    c.icon(38, 970, "settings", MUTED)


def draw_active():
    c = Canvas()
    draw_shell(c, "Quiz vidéo", "Diagnostic natif — fixture synthétique")
    c.text(98, 100, "Quiz vidéo · Drapeaux d’Afrique", TITLE)
    c.text(99, 137, "Compose le script, vérifie la structure en 9 étapes, puis prépare le rendu local.", SMALL, MUTED)
    c.rect((1354, 98, 1570, 132), ACCENT_DARK, LINE, 17)
    c.icon(1373, 115, "check", GOOD)
    c.text(1390, 115, "Précontrôle prêt", SMALL, GOOD, "lm")
    c.card(96, 158, 1474, 46)
    c.label(112, 171, "Project ID", SUBTLE)
    c.text(179, 180, "gui-fixture", SMALL, TEXT, "lm")
    c.line(302, 167, 302, 195)
    c.label(320, 171, "Draft ID CapCut", SUBTLE)
    c.text(418, 180, "GUI-FIXTURE-DRAFT", SMALL, TEXT, "lm")
    c.rect((1308, 165, 1552, 195), SURFACE_2, LINE, 14)
    c.text(1430, 180, "Fixture synthétique", TINY, WARNING, "mm")

    # Editorial brief: every current input remains available and editable.
    c.card(96, 220, 450, 722)
    c.label(116, 239, "Brief éditorial · sauvegarde par projet", ACCENT)
    c.text(116, 262, "Cible et direction", HEAD)
    c.label(116, 291, "PAYS CIBLE")
    countries = [(116, 92, "Ghana", True), (216, 100, "Sénégal", False), (324, 94, "Nigeria", False)]
    for x, w, name, active in countries:
        c.button(x, 307, w, name, True, active, 31, TINY)
    c.label(116, 352, "TEMPLATE D’ANIMATION")
    templates = [
        (116, 129, "Mosaïque éclat", True),
        (253, 134, "Scanner national", False),
        (395, 132, "Scoreboard express", False),
    ]
    for x, w, name, active in templates:
        c.button(x, 368, w, name, True, active, 35, MICRO)
    c.text(116, 416, "Les couleurs du drapeau se construisent en tuiles, puis les réponses poppent une par une.", MICRO, MUTED)
    c.line(116, 438, 526, 438)
    c.text(116, 458, "Script", MED)
    c.label(116, 484, "TITRE DU RÉSULTAT")
    c.field(116, 499, 410, "Quiz drapeaux d’Afrique · Ghana", 31)
    c.label(116, 540, "ACCROCHE ÉDITORIALE")
    c.field(116, 555, 410, "Tu reconnais ce drapeau ?", 31)
    c.label(116, 596, "QUESTION")
    c.field(116, 611, 410, "Quel pays correspond à ce drapeau ?", 42)
    c.label(116, 668, "RÉPONSES · CHOISIS LA BONNE RÉPONSE")
    options = [("A", "Ghana", True), ("B", "Éthiopie", False), ("C", "Sénégal", False)]
    for i, (letter, value, selected) in enumerate(options):
        y = 688 + i * 38
        c.button(116, y, 34, letter, True, selected, 30, SMALL)
        c.field(160, y, 366, value, 30)
    c.label(116, 813, "EXPLICATION DE LA RÉPONSE")
    c.rect((116, 828, 526, 884), BG, LINE, 5)
    c.text(126, 840, "Le Ghana se reconnaît à ses bandes rouge, jaune et", SMALL, TEXT)
    c.text(126, 858, "verte, avec une étoile noire.", SMALL, TEXT)
    c.label(116, 900, "DURÉE")
    c.field(168, 888, 94, "9 s", 33)
    c.text(276, 905, "La réflexion dure 9 secondes · 9:16 · 30 fps", TINY, MUTED, "lm")

    # Structural preview, not an invented rendered video.
    c.card(562, 220, 600, 460)
    c.label(582, 239, "Aperçu structurel · pas de rendu animé", ACCENT)
    c.text(582, 262, "Scène verticale 9:16", HEAD)
    c.text(1142, 264, "Mosaïque éclat", TINY, MUTED, "rm")
    phone = (750, 280, 975, 680)
    c.rect(phone, NAVY, LINE, 20, 2)
    # Template palette, used as restrained structure cues only.
    c.rect((767, 299, 958, 307), GOLD, None, 4)
    c.text(862, 326, "QUIZ · DRAPEAUX D’AFRIQUE", TINY, GOLD, "mm")
    c.text(862, 360, "Quel pays correspond", MED, TEXT, "mm")
    c.text(862, 380, "à ce drapeau ?", MED, TEXT, "mm")
    c.text(862, 409, "INDICE VISUEL · SANS NOM DE PAYS", MICRO, MUTED, "mm")
    for i, value in enumerate(("A · Ghana", "B · Éthiopie", "C · Sénégal")):
        y = 429 + i * 45
        c.rect((773, y, 951, y + 34), SURFACE_3, LINE, 7)
        c.text(787, y + 17, value, SMALL, TEXT, "lm")
    c.text(862, 575, "Réponse cible : A · révélée à la fin", MICRO, GOLD, "mm")
    c.text(862, 598, "Mosaïque éclat · 9 s · 30 fps", MICRO, MUTED, "mm")
    c.text(862, 621, "Aucun mouvement ou MP4 n’est simulé.", MICRO, SUBTLE, "mm")

    # Sequence map preserves all nine keyframes from the renderer contract.
    c.card(562, 696, 600, 246)
    c.label(582, 713, "Séquence · 9 visuels clés", ACCENT)
    keyframes = [
        ("01 · Fond sujet", "0,00–0,35 s", "Installer la palette Afrique et le rythme."),
        ("02 · Badge quiz", "0,35–0,70 s", "Identifier le format en un regard."),
        ("03 · Question unique", "0,70–1,35 s", "Supprimer l’accroche redondante et poser une seule consigne."),
        ("04 · Indice drapeau", "1,35–1,90 s", "Montrer l’indice visuel sans écrire le nom du pays."),
        ("05 · Option A", "1,90–2,35 s", "Faire apparaître un premier choix neutre et lisible."),
        ("06 · Options B/C", "2,35–2,85 s", "Compléter les choix sans marquer la réponse correcte."),
        ("07 · Temps de réflexion", "2,85–3,85 s", "Maintenir les choix et afficher une progression claire."),
        ("08 · Révélation différée", "3,85–4,55 s", "Révéler la bonne réponse seulement après l’attente."),
        ("09 · Explication + CTA", "4,55–5,00 s", "Donner le fait à retenir puis inviter à commenter."),
    ]
    c.text(590, 737, "ÉTAPE", MICRO, SUBTLE)
    c.text(790, 737, "REPÈRE", MICRO, SUBTLE)
    c.text(902, 737, "OBJECTIF", MICRO, SUBTLE)
    c.line(582, 750, 1142, 750)
    for idx, (name, timing, purpose) in enumerate(keyframes):
        y = 755 + idx * 20
        if idx % 2 == 0:
            c.rect((582, y, 1142, y + 19), SURFACE_2, None, 2)
        c.text(590, y + 10, name, MICRO, TEXT, "lm")
        c.text(790, y + 10, timing, MICRO, ACCENT, "lm")
        c.text(902, y + 10, purpose, MICRO, MUTED, "lm")

    # One side rail for readiness, file outputs and engine entry points.
    c.card(1178, 220, 392, 722)
    c.label(1198, 239, "État du brief", ACCENT)
    c.icon(1209, 276, "check", GOOD)
    c.text(1232, 270, "Précontrôle prêt", HEAD)
    c.text(1232, 294, "Aucun blocage ni avertissement.", TINY, MUTED)
    c.line(1198, 316, 1550, 316)
    c.text(1198, 337, "Prompts et fichiers", MED)
    c.button(1198, 355, 352, "Copier le prompt", True, False, 34)
    c.button(1198, 397, 352, "Copier le manifeste JSON", True, False, 34)
    c.button(1198, 439, 352, "Copier le JSON de rendu v1", True, False, 34)
    c.button(1198, 481, 352, "Enregistrer le manifeste et le prompt", True, True, 38, TINY)
    c.line(1198, 540, 1550, 540)
    c.text(1198, 560, "Actions natives", MED)
    c.text(1198, 582, "Le clic ouvre le formulaire HyperFrames.", TINY, MUTED)
    c.button(1198, 602, 352, "Précontrôler un rendu Quiz vidéo", True, False, 36, TINY)
    c.button(1198, 646, 352, "Rendre le quiz vidéo", True, False, 36)
    c.rect((1198, 702, 1550, 912), BG, LINE, 7)
    c.label(1214, 719, "GARDE DE PRODUCTION")
    c.text(1214, 744, "Le précontrôle valide données, moteur,", TINY, TEXT)
    c.text(1214, 761, "dépendances et ressources avant le rendu.", TINY, TEXT)
    c.text(1214, 790, "Le rendu attend ensuite la confirmation", TINY, TEXT)
    c.text(1214, 807, "Desktop et vérifie le MP4 avant stockage.", TINY, TEXT)
    c.line(1214, 837, 1534, 837)
    c.text(1214, 860, "HyperFrames ne modifie aucun projet CapCut.", MICRO, MUTED)
    c.text(1214, 878, "Résultats et artefacts restent liés au projet.", MICRO, MUTED)

    c.im.save(OUT / "quiz-video-studio.png")


def draw_empty():
    c = Canvas()
    draw_shell(c, "Quiz vidéo", "Aucun projet actif")
    # An intentional empty-state composition rather than the old wide banner.
    c.rect((76, 82, W, H), BG)
    c.rect((0, 82, 76, H), RAIL)
    c.line(75, 82, 75, H)
    c.icon(38, 123, "home", MUTED)
    c.icon(38, 184, "folder", ACCENT)
    c.icon(38, 245, "download", MUTED)
    c.icon(38, 306, "film", MUTED)
    c.icon(38, 367, "history", MUTED)
    c.icon(38, 428, "grid", MUTED)
    c.rect((12, 162, 64, 206), SURFACE_2, ACCENT, 8)
    c.icon(38, 184, "folder", ACCENT)
    c.line(16, 940, 60, 940)
    c.icon(38, 970, "settings", MUTED)
    c.text(98, 101, "Quiz vidéo", TITLE)
    c.text(99, 137, "Le brouillon et ses résultats suivent le projet natif sélectionné.", SMALL, MUTED)
    c.card(332, 228, 936, 500)
    c.rect((748, 283, 852, 387), ACCENT_DARK, None, 26)
    c.icon(800, 335, "folder", ACCENT)
    c.text(800, 426, "CONTEXTE REQUIS", TINY, ACCENT, "mm")
    c.text(800, 464, "Choisis un projet natif", TITLE, TEXT, "mm")
    rows = [
        "Les quiz et leurs résultats sont enregistrés avec le projectId actif.",
        "Sélectionne un projet pour reprendre son brouillon ou en créer un.",
    ]
    for idx, row in enumerate(rows):
        c.text(800, 505 + idx * 23, row, SMALL, MUTED, "mm")
    c.button(624, 572, 352, "Choisir un projet…", True, True, 44, REG)
    c.rect((491, 648, 1109, 692), SURFACE_2, LINE, 7)
    c.text(800, 670, "Aucun résultat ne peut être enregistré sans projet.", SMALL, "#e8bd66", "mm")
    c.im.save(OUT / "quiz-video-needs-project.png")


draw_active()
draw_empty()
print(OUT)
