from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
OUT = ROOT / "proposed"
W, H = 1600, 1000
FONT_REG = "C:/Windows/Fonts/segoeui.ttf"
FONT_SEMI = "C:/Windows/Fonts/seguisb.ttf"
FONT_BOLD = "C:/Windows/Fonts/segoeuib.ttf"

BG = "#F3F5F3"
SHELL = "#FCFDFC"
RAIL = "#F7F9F7"
PANEL = "#FFFFFF"
INK = "#18232B"
TEXT = "#34414A"
MUTED = "#62717A"
FAINT = "#839097"
BORDER = "#D8E0DC"
LINE = "#E2E7E4"
ACCENT = "#41651D"
ACCENT_DARK = "#315014"
ACCENT_PALE = "#E8F0DC"
ACCENT_LINE = "#A9BC90"
WARN = "#9A5914"
WARN_BG = "#FFF5E6"
CANVAS = "#E8ECEA"
FIELD = "#FBFCFB"


def font(size, weight="regular"):
    path = {"regular": FONT_REG, "semibold": FONT_SEMI, "bold": FONT_BOLD}[weight]
    return ImageFont.truetype(path, size)


def box(d, xy, fill=PANEL, outline=BORDER, radius=12, width=1):
    d.rounded_rectangle(xy, radius=radius, fill=fill, outline=outline, width=width)


def rule(d, x1, y, x2, color=LINE, width=1):
    d.line((x1, y, x2, y), fill=color, width=width)


def v_rule(d, x, y1, y2, color=LINE, width=1):
    d.line((x, y1, x, y2), fill=color, width=width)


def text(d, x, y, value, size=14, color=TEXT, weight="regular", anchor=None):
    d.text((x, y), value, font=font(size, weight), fill=color, anchor=anchor)


def wrap_lines(d, value, max_width, f):
    result = []
    for paragraph in value.split("\n"):
        if not paragraph:
            result.append("")
            continue
        words = paragraph.split()
        line = ""
        for word in words:
            candidate = word if not line else f"{line} {word}"
            if d.textlength(candidate, font=f) <= max_width or not line:
                line = candidate
            else:
                result.append(line)
                line = word
        if line:
            result.append(line)
    return result


def wrapped(d, x, y, value, max_width, size=14, color=TEXT, weight="regular", line_height=None, max_lines=None):
    f = font(size, weight)
    lines = wrap_lines(d, value, max_width, f)
    if max_lines is not None:
        lines = lines[:max_lines]
    step = line_height or size + 5
    for index, line in enumerate(lines):
        text(d, x, y + index * step, line, size, color, weight)
    return y + len(lines) * step


def button(d, xy, label, kind="secondary", disabled=False, size=14, align="center"):
    if disabled:
        fill, outline, fg = "#EEF1EF", "#E1E5E2", "#9AA49E"
    elif kind == "primary":
        fill, outline, fg = ACCENT_DARK, ACCENT_DARK, "#FFFFFF"
    elif kind == "quiet":
        fill, outline, fg = "#F4F7F3", BORDER, TEXT
    else:
        fill, outline, fg = "#FFFFFF", "#CBD5CE", TEXT
    box(d, xy, fill, outline, radius=7)
    x1, y1, x2, y2 = xy
    if align == "left":
        text(d, x1 + 14, (y1 + y2) / 2, label, size, fg, "semibold", anchor="lm")
    else:
        text(d, (x1 + x2) / 2, (y1 + y2) / 2, label, size, fg, "semibold", anchor="mm")


def checkbox(d, x, y, label, checked=False, size=14):
    d.rounded_rectangle((x, y, x + 17, y + 17), radius=3, fill="#FFFFFF", outline=ACCENT if checked else "#9EA9A2", width=1)
    if checked:
        d.line((x + 3, y + 8, x + 7, y + 12, x + 14, y + 4), fill=ACCENT, width=2)
    text(d, x + 27, y - 1, label, size, TEXT)


def pill(d, xy, label, selected=False, disabled=False, size=13):
    if disabled:
        fill, outline, fg = "#F0F2F1", "#E2E6E3", "#9AA49E"
    elif selected:
        fill, outline, fg = ACCENT_PALE, ACCENT_LINE, ACCENT_DARK
    else:
        fill, outline, fg = "#FFFFFF", BORDER, TEXT
    box(d, xy, fill, outline, radius=7)
    x1, y1, x2, y2 = xy
    text(d, (x1 + x2) / 2, (y1 + y2) / 2, label, size, fg, "semibold", anchor="mm")


def icon(d, cx, cy, name, active=False):
    color = ACCENT_DARK if active else "#64716C"
    sw = 2
    if name == "library":
        d.rectangle((cx - 6, cy - 7, cx + 6, cy + 7), outline=color, width=sw)
        d.line((cx - 2, cy - 7, cx - 2, cy + 7), fill=color, width=sw)
    elif name == "home":
        d.line((cx - 8, cy, cx, cy - 7, cx + 8, cy), fill=color, width=sw)
        d.rectangle((cx - 6, cy, cx + 6, cy + 7), outline=color, width=sw)
    elif name == "folder":
        d.line((cx - 8, cy - 4, cx - 2, cy - 4, cx + 1, cy - 1, cx + 8, cy - 1, cx + 8, cy + 7, cx - 8, cy + 7, cx - 8, cy - 4), fill=color, width=sw)
    elif name == "import":
        d.line((cx, cy - 8, cx, cy + 3), fill=color, width=sw)
        d.line((cx - 4, cy - 1, cx, cy + 3, cx + 4, cy - 1), fill=color, width=sw)
        d.line((cx - 7, cy + 6, cx + 7, cy + 6), fill=color, width=sw)
    elif name == "production":
        d.rounded_rectangle((cx - 7, cy - 6, cx + 7, cy + 6), radius=2, outline=color, width=sw)
        d.line((cx - 3, cy - 7, cx - 3, cy - 10, cx + 3, cy - 10, cx + 3, cy - 7), fill=color, width=sw)
        d.line((cx - 3, cy - 2, cx + 1, cy, cx - 3, cy + 2), fill=color, width=sw)
    elif name == "history":
        d.ellipse((cx - 7, cy - 7, cx + 7, cy + 7), outline=color, width=sw)
        d.line((cx, cy - 4, cx, cy, cx + 4, cy + 2), fill=color, width=sw)
    elif name == "settings":
        d.ellipse((cx - 6, cy - 6, cx + 6, cy + 6), outline=color, width=sw)
        d.ellipse((cx - 2, cy - 2, cx + 2, cy + 2), outline=color, width=sw)
        for dx, dy in ((0, -9), (0, 9), (-9, 0), (9, 0)):
            d.line((cx + dx * .72, cy + dy * .72, cx + dx, cy + dy), fill=color, width=sw)
    else:
        d.ellipse((cx - 7, cy - 7, cx + 7, cy + 7), outline=color, width=sw)
        d.line((cx - 6, cy - 3, cx + 6, cy - 3), fill=color, width=1)
        d.line((cx - 6, cy + 2, cx + 6, cy + 2), fill=color, width=1)
        d.arc((cx - 4, cy - 7, cx + 4, cy + 7), 80, 280, fill=color, width=1)
        d.arc((cx - 4, cy - 7, cx + 4, cy + 7), 260, 100, fill=color, width=1)


def draw_shell(active, screen):
    im = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(im)
    d.rectangle((0, 0, W, 40), fill=SHELL)
    rule(d, 0, 39, W, BORDER)
    menu_x = 14
    for label, width in (("Fichier", 57), ("Modifier", 70), ("Affichage", 78), ("Aide", 48)):
        box(d, (menu_x, 4, menu_x + width, 34), "#F0F2F1", "#D7DEDA", radius=5)
        text(d, menu_x + width / 2, 19, label, 13, TEXT, anchor="mm")
        menu_x += width + 9
    tabs = {
        "vectorize": [("Vectoriser une illustration", True, 244), ("Projets", False, 132), ("Nouvelle production", False, 190)],
        "settings": [("Paramètres", True, 164), ("Projets", False, 132), ("Nouvelle production", False, 190)],
        "production": [("Nouvelle production", True, 220), ("Projets", False, 132), ("Nouvelle production (2)", False, 208)],
    }[screen]
    tab_x = 313
    for label, selected, width in tabs:
        fill = ACCENT_PALE if selected else SHELL
        outline = ACCENT_LINE if selected else SHELL
        box(d, (tab_x, 2, tab_x + width, 38), fill, outline, radius=7)
        icon(d, tab_x + 20, 20, "production" if "production" in label.lower() or label == "Paramètres" else "library", selected)
        text(d, tab_x + 36, 20, label, 13, ACCENT_DARK if selected else MUTED, "semibold" if selected else "regular", anchor="lm")
        text(d, tab_x + width - 16, 20, "×", 14, MUTED, "semibold", anchor="mm")
        tab_x += width + 3
    box(d, (1088, 5, 1245, 34), ACCENT_PALE, "#D5E1C7", radius=5)
    text(d, 1103, 20, "Atelier natif", 13, ACCENT_DARK, anchor="lm")
    text(d, 1228, 19, "▼", 10, ACCENT_DARK, anchor="mm")
    # The three small controls mirror the current primary-section and work-panel affordances.
    for cx, kind in ((1472, "info"), (1515, "dock-right"), (1557, "dock-bottom")):
        if kind == "info":
            d.ellipse((cx - 6, 12, cx + 6, 24), outline="#6D7873", width=1)
            text(d, cx, 18, "i", 9, "#5C6862", "semibold", anchor="mm")
        elif kind == "dock-right":
            d.rectangle((cx - 7, 11, cx + 7, 25), outline="#6D7873", width=1)
            d.line((cx + 2, 12, cx + 2, 24), fill="#6D7873", width=2)
        else:
            d.rectangle((cx - 7, 11, cx + 7, 25), outline="#6D7873", width=1)
            d.line((cx - 6, 20, cx + 6, 20), fill="#6D7873", width=2)
    d.rectangle((0, 40, 75, H), fill=RAIL)
    v_rule(d, 75, 40, H, BORDER)
    entries = [("library", 78), ("home", 152), ("folder", 214), ("import", 275), ("production", 337), ("history", 398), ("settings", 470), ("sites", 545)]
    active_name = {"vectorize": "production", "settings": "settings", "production": "production"}[screen]
    for name, cy in entries:
        active_item = name == active_name
        if active_item:
            box(d, (14, cy - 24, 62, cy + 24), ACCENT_PALE, ACCENT_LINE, radius=9)
        icon(d, 38, cy, name, active_item)
        if name == "history":
            rule(d, 13, 437, 62, BORDER)
        if name == "sites":
            rule(d, 13, 510, 62, BORDER)
    return im


def page_header(d, eyebrow, title_value, subtitle):
    text(d, 96, 54, eyebrow.upper(), 11, MUTED, "bold")
    text(d, 96, 75, title_value, 30, INK, "semibold")
    wrapped(d, 97, 112, subtitle, 1420, 15, MUTED, line_height=20)


def draw_vectorize():
    im = draw_shell("vectorize", "vectorize")
    d = ImageDraw.Draw(im)
    page_header(
        d,
        "Illustration",
        "Vectoriser une illustration",
        "Choisis une image déjà présente dans le brouillon CapCut lié. L’inspection ne modifie pas le brouillon.",
    )
    # Project context stays above the work area, but is reduced to one compact, actionable ribbon.
    box(d, (96, 151, 1566, 229), "#FBFCFB", BORDER, radius=10)
    text(d, 116, 169, "PROJET LIÉ", 11, MUTED, "bold")
    text(d, 116, 190, "projectId : aucun  ·  draftId : aucune liaison", 14, TEXT, "semibold")
    button(d, (1376, 166, 1549, 201), "Changer de projet actif…", size=13)
    box(d, (113, 210, 1550, 225), WARN_BG, WARN_BG, radius=5)
    text(d, 123, 217, "Choisis un projet lié au brouillon CapCut exact et dont les titres Studio/CapCut correspondent.", 12, WARN, anchor="lm")

    # Resource controls form a horizontal source rail above one large preview canvas.
    text(d, 97, 244, "Images du brouillon", 18, INK, "semibold")
    text(d, 97, 268, "Aucune lecture effectuée", 13, MUTED)
    button(d, (1365, 239, 1550, 274), "Actualiser les images CapCut", disabled=True, size=12)
    box(d, (96, 287, 1566, 601), CANVAS, BORDER, radius=12)
    d.rounded_rectangle((116, 307, 1546, 578), radius=9, fill="#F6F8F7", outline="#D2DAD5", width=1)
    # Neutral line-art placeholder: it represents the empty preview, not an invented source image.
    cx, cy = 821, 406
    d.rounded_rectangle((cx - 31, cy - 25, cx + 31, cy + 22), radius=5, outline="#8A9991", width=2)
    d.ellipse((cx + 11, cy - 16, cx + 18, cy - 9), outline="#8A9991", width=2)
    d.line((cx - 22, cy + 14, cx - 4, cy - 3, cx + 8, cy + 9, cx + 17, cy + 1, cx + 27, cy + 14), fill="#8A9991", width=2)
    text(d, cx, 454, "Aucune image sélectionnée", 21, INK, "semibold", anchor="mm")
    text(d, cx, 481, "Actualise les ressources, puis sélectionne une photo disponible pour l’afficher ici.", 14, MUTED, anchor="mm")
    text(d, 119, 588, "L’inspection ne modifie pas le brouillon CapCut.", 12, MUTED)

    # Configuration and the registry-backed actions sit below the canvas, not in a permanent inspector rail.
    box(d, (96, 618, 813, 956), PANEL, BORDER, radius=12)
    text(d, 118, 642, "Réglages du traitement", 20, INK, "semibold")
    text(d, 118, 677, "Profil", 13, MUTED, "semibold")
    box(d, (118, 700, 372, 738), FIELD, BORDER, radius=6)
    text(d, 133, 719, "Illustration couleur", 14, TEXT, anchor="lm")
    text(d, 351, 719, "▼", 10, MUTED, anchor="mm")
    text(d, 118, 761, "Prompt associé (facultatif)", 13, MUTED, "semibold")
    box(d, (118, 783, 790, 879), FIELD, BORDER, radius=6)
    wrapped(d, 133, 797, "Décris l’illustration, son usage et l’étape de production…", 630, 14, FAINT, line_height=20)
    text(d, 119, 905, "0 / 600 unités", 12, MUTED)
    button(d, (628, 890, 790, 926), "Copier le prompt", size=13)

    box(d, (830, 618, 1566, 956), PANEL, BORDER, radius=12)
    text(d, 852, 642, "Actions natives déjà raccordées", 20, INK, "semibold")
    wrapped(d, 852, 675, "Les formulaires utilisent les entrées et précontrôles du registre partagé; les écritures et rendus nécessitent une confirmation Desktop.", 686, 12, MUTED, line_height=17)
    for i, label in enumerate((
        "Précontrôler Vectorize",
        "Vectoriser et animer l’illustration",
        "Ajouter le rendu dans une nouvelle piste CapCut",
    )):
        y = 735 + i * 52
        button(d, (852, y, 1544, y + 40), label, kind="quiet", size=13)
    im.save(OUT / "vectorize-workbench-projectless.png")


def settings_row(d, y1, y2, title_value, description, control_drawer, wide=True):
    x1, x2 = 96, 1566
    if y1 > 145:
        rule(d, x1 + 20, y1, x2 - 20)
    text(d, 120, y1 + 21, title_value, 17, INK, "semibold")
    wrapped(d, 120, y1 + 50, description, 260, 12, MUTED, line_height=17)
    v_rule(d, 405, y1 + 15, y2 - 15)
    control_drawer(d, 432, y1, y2)


def draw_settings():
    im = draw_shell("settings", "settings")
    d = ImageDraw.Draw(im)
    page_header(
        d,
        "Application",
        "Paramètres et informations",
        "Préférences propres à ce profil Windows; le projet actif et les règles CapCut ne sont pas modifiés ici.",
    )
    box(d, (96, 150, 1566, 927), PANEL, BORDER, radius=12)

    def appearance_controls(d, x, y1, y2):
        text(d, x, y1 + 19, "Thème de l’application", 13, MUTED, "semibold")
        pill(d, (x, y1 + 43, x + 91, y1 + 76), "Clair")
        pill(d, (x + 99, y1 + 43, x + 194, y1 + 76), "Sombre")
        pill(d, (x + 202, y1 + 43, x + 329, y1 + 76), "Automatique", selected=True)
        text(d, x + 346, y1 + 61, "Thème Windows détecté : clair.", 12, MUTED, anchor="lm")
        text(d, x, y1 + 92, "Densité de l’interface", 13, MUTED, "semibold")
        text(d, x, y1 + 116, "Compact réduit l’espacement des contrôles. Standard conserve la présentation actuelle.", 12, MUTED)
        pill(d, (x + 550, y1 + 91, x + 647, y1 + 124), "Standard", selected=True)
        pill(d, (x + 655, y1 + 91, x + 741, y1 + 124), "Compact")

    settings_row(
        d, 150, 304, "Thème et densité",
        "Automatique suit le thème des applications défini dans Windows.",
        appearance_controls,
    )

    def browser_controls(d, x, y1, y2):
        wrapped(d, x, y1 + 21, "Enregistre les adresses ouvertes et la page active pour la prochaine ouverture du Navigateur. L’historique arrière/avant n’est pas restauré.", 1040, 13, MUTED, line_height=19)
        checkbox(d, x, y1 + 67, "Restaurer les onglets du Navigateur", checked=True, size=14)

    settings_row(
        d, 304, 415, "Navigateur intégré",
        "Restauration des onglets au prochain démarrage.",
        browser_controls,
    )

    def layout_controls(d, x, y1, y2):
        text(d, x, y1 + 21, "Masquer le panneau conserve ses sessions.", 12, MUTED)
        checkbox(d, x, y1 + 51, "Bibliothèque de modules ouverte", checked=False)
        checkbox(d, x + 390, y1 + 51, "Panneau commun visible", checked=False)
        text(d, x, y1 + 93, "Position du panneau", 13, MUTED, "semibold")
        pill(d, (x + 154, y1 + 83, x + 238, y1 + 117), "En bas", selected=True)
        pill(d, (x + 246, y1 + 83, x + 339, y1 + 117), "À droite")
        button(d, (x + 930, y1 + 82, x + 1120, y1 + 118), "Réinitialiser la disposition", size=11)

    settings_row(
        d, 415, 588, "Disposition des panneaux",
        "Ces préférences sont propres à l’application.",
        layout_controls,
    )

    def project_controls(d, x, y1, y2):
        text(d, x, y1 + 28, "Aucun projet sélectionné. Choisis un projet dans Projets.", 14, TEXT)

    settings_row(d, 588, 680, "Projet actif", "", project_controls)

    def path_controls(d, x, y1, y2):
        p = r"C:\Users\kevin\AppData\Local\Temp\track-content-redesign-diagnostics-20261013\profile\TrackContent\Desktop"
        wrapped(d, x, y1 + 20, p, 1100, 13, TEXT, "regular", line_height=19)
        button(d, (x, y1 + 70, x + 138, y1 + 106), "Copier le chemin", size=12)
        button(d, (x + 148, y1 + 70, x + 292, y1 + 106), "Ouvrir le dossier", size=12)

    settings_row(d, 680, 817, "Dossier des données locales", "", path_controls)

    def about_controls(d, x, y1, y2):
        text(d, x, y1 + 22, "Track Content Desktop · version 0.1.0", 14, TEXT, "semibold")
        text(d, x, y1 + 51, "Les projets et artefacts restent dans le dossier local après désinstallation.", 12, MUTED)

    settings_row(d, 817, 927, "À propos", "", about_controls)
    im.save(OUT / "settings-control-table.png")


RECIPES = [
    ("Explication de données", "Explique une idée ou un phénomène avec des données fournies et des graphiques calculés par script.", "Explication / décryptage / classement"),
    ("Présentation d’un produit ou d’un lieu réel", "Présente des caractéristiques observables à partir des médias réels disponibles dans le projet.", "Démonstration / présentation"),
    ("Production hybride", "Combine des médias déjà disponibles avec des éléments créés uniquement lorsque le brief en a besoin.", "À classifier selon le brief"),
    ("Réaction documentée", "Structure une réponse autour d’une affirmation identifiable, des éléments de contexte et d’une démonstration vérifiable.", "Réaction documentée"),
    ("Récit documentaire", "Construit un récit à partir des faits, des événements et des médias fournis; le brief doit préciser le contexte factuel disponible.", "Récit documentaire"),
    ("Récit fictif ou conceptuel", "Construit une histoire inventée à partir du brief; les médias ne sont demandés que si le projet en fournit déjà.", "Récit fictif / conceptuel"),
    ("Test comparatif", "Compare des options avec les mêmes critères et les mêmes types de plans afin que les écarts restent lisibles.", "Test / comparaison"),
    ("Transformation avant / après", "Organise les états avant, pendant et après sans inventer les étapes absentes des sources.", "Transformation / avant-après"),
    ("Tutoriel logiciel", "Montre une procédure réelle, étape par étape, avec annotations et schémas lorsque cela aide à comprendre.", "Tutoriel / formation"),
]


def draw_context(d, y=150):
    box(d, (96, y, 1566, y + 66), "#FBFCFB", BORDER, radius=10)
    text(d, 116, y + 18, "CONTEXTE REQUIS", 11, MUTED, "bold")
    text(d, 116, y + 43, "Aucun projet actif", 14, TEXT, "semibold", anchor="lm")
    v_rule(d, 270, y + 12, y + 54)
    text(d, 288, y + 19, "projectId", 11, MUTED)
    text(d, 288, y + 43, "aucun", 14, TEXT, anchor="lm")
    button(d, (358, y + 15, 529, y + 51), "Changer de projet actif…", size=12)
    text(d, 544, y + 34, "Le titre du plan devra correspondre exactement au projet actif.", 13, WARN, anchor="lm")


def draw_stage_rail(d, y, active):
    labels = ("Profil", "Brief et sources", "Plan", "Revue humaine")
    x1, x2 = 96, 292
    box(d, (x1, y, x2, 995), PANEL, BORDER, radius=12)
    text(d, x1 + 19, y + 23, "ÉTAPES", 11, MUTED, "bold")
    for index, label in enumerate(labels):
        top = y + 55 + index * 79
        selected = index == active
        disabled = index >= 2
        if selected:
            box(d, (x1 + 11, top, x2 - 11, top + 66), ACCENT_PALE, ACCENT_LINE, radius=8)
        elif not disabled:
            box(d, (x1 + 11, top, x2 - 11, top + 66), "#FBFCFB", BORDER, radius=8)
        fg = ACCENT_DARK if selected else (FAINT if disabled else TEXT)
        text(d, x1 + 27, top + 19, f"0{index + 1}", 12, fg, "bold")
        text(d, x1 + 63, top + 19, label, 13, fg, "semibold" if selected else "regular")


def draw_production_header(d):
    page_header(
        d,
        "Atelier natif · Nouvelle production",
        "Choisir une recette et préparer son plan",
        "Le plan reste lié au projectId actif. Aucune étape de production ne démarre depuis cette préparation.",
    )
    draw_context(d, 150)


def draw_production_catalog():
    im = draw_shell("production", "production")
    d = ImageDraw.Draw(im)
    draw_production_header(d)
    rail_y = 228
    draw_stage_rail(d, rail_y, 0)
    main_x, main_right = 313, 1566

    # The selected recipe becomes a full-width dossier above a single, scannable table.
    box(d, (main_x, rail_y, main_right, 390), PANEL, BORDER, radius=12)
    text(d, main_x + 22, rail_y + 20, "FICHE DU PROFIL · SÉLECTIONNÉ", 11, MUTED, "bold")
    text(d, main_x + 22, rail_y + 47, "Explication de données", 24, INK, "semibold")
    pill(d, (main_x + 348, rail_y + 45, main_x + 431, rail_y + 75), "Version 3")
    wrapped(d, main_x + 22, rail_y + 83, RECIPES[0][1], 1160, 14, MUTED, line_height=20)
    rule(d, main_x + 22, rail_y + 121, main_right - 22)
    text(d, main_x + 22, rail_y + 139, "APPROCHE", 10, MUTED, "bold")
    text(d, main_x + 22, rail_y + 159, "Données fournies + graphiques calculés par script", 13, TEXT)
    text(d, main_x + 470, rail_y + 139, "RÈGLE DES SOURCES", 10, MUTED, "bold")
    text(d, main_x + 470, rail_y + 159, "Source(s) de départ à fournir par l’utilisateur", 13, TEXT)
    text(d, main_x + 912, rail_y + 139, "PRÉPARATION", 10, MUTED, "bold")
    text(d, main_x + 912, rail_y + 159, "4 étape(s) · 1 source(s) requise(s)", 13, TEXT)
    button(d, (main_right - 217, rail_y + 101, main_right - 22, rail_y + 137), "Continuer vers le brief", kind="primary", size=13)

    text(d, main_x + 2, 407, "Recettes du catalogue natif", 17, INK, "semibold")
    text(d, main_right - 22, 408, "9 profils", 12, MUTED, anchor="ra")
    # Column headings and full-width rows replace the previous three-column card wall.
    box(d, (main_x, 431, main_right, 937), "#FBFCFB", BORDER, radius=10)
    text(d, main_x + 18, 448, "RECETTE", 10, MUTED, "bold")
    text(d, main_x + 314, 448, "RÉSUMÉ", 10, MUTED, "bold")
    text(d, main_right - 295, 448, "FAMILLE DE CONTENU", 10, MUTED, "bold")
    rule(d, main_x + 14, 465, main_right - 14)
    for index, (title_value, summary, family) in enumerate(RECIPES):
        top = 466 + index * 52
        selected = index == 0
        if selected:
            d.rectangle((main_x + 1, top, main_right - 1, top + 51), fill="#EFF5E7")
            d.rectangle((main_x + 1, top, main_x + 5, top + 51), fill=ACCENT)
        elif index % 2 == 1:
            d.rectangle((main_x + 1, top, main_right - 1, top + 51), fill="#FFFFFF")
        marker_color = ACCENT if selected else "#A8B2AC"
        d.ellipse((main_x + 19, top + 17, main_x + 35, top + 33), outline=marker_color, width=2)
        if selected:
            d.ellipse((main_x + 23, top + 21, main_x + 31, top + 29), fill=ACCENT)
        wrapped(d, main_x + 48, top + 10, title_value, 252, 13, INK if selected else TEXT, "semibold" if selected else "regular", line_height=16, max_lines=2)
        wrapped(d, main_x + 314, top + 10, summary, 620, 12, MUTED, line_height=16, max_lines=2)
        wrapped(d, main_right - 295, top + 11, family, 266, 12, TEXT, line_height=16, max_lines=2)
        if index < len(RECIPES) - 1:
            rule(d, main_x + 14, top + 51, main_right - 14, "#E7EBE8")
    im.save(OUT / "production-recipes-table-projectless.png")


def draw_production_brief():
    im = draw_shell("production", "production")
    d = ImageDraw.Draw(im)
    draw_production_header(d)
    rail_y = 228
    draw_stage_rail(d, rail_y, 1)
    main_x, main_right = 313, 1566

    box(d, (main_x, rail_y, main_right, 299), PANEL, BORDER, radius=10)
    text(d, main_x + 20, rail_y + 18, "PROFIL SÉLECTIONNÉ · Explication de données v3", 11, MUTED, "bold")
    text(d, main_x + 20, rail_y + 43, RECIPES[0][1], 13, TEXT)

    # One sequential editorial form replaces the former side-by-side editor and sources.
    box(d, (main_x, 312, main_right, 705), PANEL, BORDER, radius=12)
    text(d, main_x + 22, 333, "Brief de production", 20, INK, "semibold")
    wrapped(d, main_x + 22, 364, RECIPES[0][1], 1170, 13, MUTED, line_height=18)
    rule(d, main_x + 22, 397, main_right - 22)
    text(d, main_x + 22, 415, "PROJET ACTIF", 10, MUTED, "bold")
    text(d, main_x + 22, 438, "Aucun projet actif", 14, TEXT, "semibold")
    button(d, (main_right - 145, 409, main_right - 22, 440), "Changer…", size=12)
    text(d, main_x + 22, 462, "projectId : aucun", 12, MUTED)
    text(d, main_x + 22, 488, "Titre exact du projet", 12, TEXT, "semibold")
    box(d, (main_x + 22, 510, main_right - 22, 543), FIELD, BORDER, radius=5)
    text(d, main_x + 34, 527, "Titre du projet actif", 13, FAINT, anchor="lm")
    text(d, main_x + 22, 562, "RÉSULTAT ATTENDU · OBLIGATOIRE", 10, MUTED, "bold")
    box(d, (main_x + 22, 582, main_right - 22, 690), FIELD, BORDER, radius=5)
    text(d, main_x + 34, 599, "Décris ce que le public doit apprendre, comprendre ou voir.", 13, FAINT)

    box(d, (main_x, 716, main_right, 932), PANEL, BORDER, radius=12)
    text(d, main_x + 22, 735, "Sources nécessaires", 19, INK, "semibold")
    text(d, main_x + 22, 765, "Fichier de données", 13, TEXT, "semibold")
    text(d, main_x + 22, 783, "Obligatoire", 10, WARN)
    box(d, (main_x + 22, 800, main_right - 22, 832), FIELD, BORDER, radius=5)
    text(d, main_x + 34, 816, "Chemin complet du fichier ou du dossier", 12, FAINT, anchor="lm")
    text(d, main_x + 22, 842, "Le chemin sera vérifié au moment de construire le plan.", 10, MUTED)
    text(d, main_x + 22, 858, "Fichier local contenant les valeurs à expliquer.", 10, MUTED)
    rule(d, main_x + 22, 874, main_right - 22)
    text(d, main_x + 22, 889, "CONTRÔLE DES SOURCES", 10, MUTED, "bold")
    text(d, main_x + 22, 910, "À compléter · Sélectionner un projet actif", 11, WARN)
    text(d, main_x + 450, 910, "À compléter · Décrire le résultat attendu", 11, WARN)
    text(d, main_x + 890, 910, "À compléter · Fournir Fichier de données", 11, WARN)

    box(d, (main_x, 943, main_right, 995), WARN_BG, "#ECD5B4", radius=9)
    text(d, main_x + 18, 958, "PLAN BLOQUÉ", 10, WARN, "bold")
    text(d, main_x + 18, 980, "Complète les éléments signalés avant d’enregistrer le plan.", 12, TEXT)
    button(d, (main_right - 259, 951, main_right - 18, 987), "Construire et enregistrer le plan", disabled=True, size=11)
    im.save(OUT / "production-brief-projectless.png")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    draw_vectorize()
    draw_settings()
    draw_production_catalog()
    draw_production_brief()
    for path in sorted(OUT.glob("*.png")):
        print(f"{path.name}\t{path.stat().st_size}")


if __name__ == "__main__":
    main()
