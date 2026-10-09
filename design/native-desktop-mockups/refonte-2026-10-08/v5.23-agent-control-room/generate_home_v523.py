from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


OUT = Path(__file__).parent / "native"
OUT.mkdir(parents=True, exist_ok=True)
W, H = 1600, 1000
BG = "#F5F7EF"
SURFACE = "#FFFFFD"
INK = "#1C2729"
MUTED = "#526263"
SOFT = "#788687"
LINE = "#D2DCD7"
ACCENT = "#53751F"
ACCENT_LIGHT = "#E2EBD0"
PALE = "#ECF1E8"
NAVY = "#101A2E"
FONT_PATH = Path("C:/Windows/Fonts/segoeui.ttf")
FONT_BOLD_PATH = Path("C:/Windows/Fonts/segoeuib.ttf")


def f(size, bold=False):
    return ImageFont.truetype(str(FONT_BOLD_PATH if bold else FONT_PATH), size)


def text(d, xy, value, size=14, color=INK, bold=False):
    d.text(xy, value, font=f(size, bold), fill=color)


def roundrect(d, box, radius=10, fill=SURFACE, outline=LINE, width=1):
    d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def line(d, xy, color=LINE, width=1):
    d.line(xy, fill=color, width=width)


def centered(d, box, value, size=14, color=INK, bold=False):
    x1, y1, x2, y2 = box
    bbox = d.textbbox((0, 0), value, font=f(size, bold))
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    text(d, (x1 + (x2 - x1 - tw) / 2, y1 + (y2 - y1 - th) / 2 - bbox[1]), value, size, color, bold)


def button(d, x, y, value, width, *, disabled=False, primary=False):
    if disabled:
        fill, outline, color = "#A7B692", "#A7B692", "#F2F5EB"
    elif primary:
        fill, outline, color = ACCENT, ACCENT, "#FFFFFF"
    else:
        fill, outline, color = SURFACE, LINE, INK
    roundrect(d, (x, y, x + width, y + 38), 7, fill, outline)
    centered(d, (x, y, x + width, y + 38), value, 13, color, primary)


def icon(d, kind, x, y, color):
    if kind == "home":
        d.line((x + 1, y + 9, x + 10, y + 1, x + 19, y + 9), fill=color, width=2)
        d.rectangle((x + 4, y + 9, x + 16, y + 19), outline=color, width=2)
        d.rectangle((x + 9, y + 13, x + 12, y + 19), fill=color)
    elif kind == "folder":
        d.rounded_rectangle((x + 1, y + 5, x + 20, y + 18), 2, outline=color, width=2)
        d.line((x + 2, y + 8, x + 9, y + 8), fill=color, width=2)
    elif kind == "import":
        d.line((x + 10, y + 1, x + 10, y + 13), fill=color, width=2)
        d.line((x + 5, y + 8, x + 10, y + 13, x + 15, y + 8), fill=color, width=2)
        d.line((x + 3, y + 17, x + 17, y + 17), fill=color, width=2)
    elif kind == "production":
        d.rectangle((x + 2, y + 5, x + 19, y + 18), outline=color, width=2)
        d.line((x + 3, y + 4, x + 7, y, x + 19, y), fill=color, width=2)
    elif kind == "history":
        d.ellipse((x + 1, y + 1, x + 19, y + 19), outline=color, width=2)
        d.line((x + 10, y + 4, x + 10, y + 10, x + 15, y + 13), fill=color, width=2)
    elif kind == "ops":
        d.rounded_rectangle((x + 2, y + 2, x + 19, y + 18), 3, outline=color, width=2)
        d.line((x + 6, y + 7, x + 15, y + 7), fill=color, width=2)
        d.line((x + 6, y + 12, x + 13, y + 12), fill=color, width=2)
    elif kind == "settings":
        d.ellipse((x + 4, y + 4, x + 17, y + 17), outline=color, width=2)
        d.ellipse((x + 9, y + 9, x + 12, y + 12), fill=color)
    elif kind == "modules":
        for dx, dy in ((2, 2), (11, 2), (2, 11), (11, 11)):
            d.rounded_rectangle((x + dx, y + dy, x + dx + 6, y + dy + 6), 1, outline=color, width=1)


def panel(d, box, title, eyebrow=None):
    roundrect(d, box, 12, SURFACE, LINE, 1)
    x1, y1, _, _ = box
    if eyebrow:
        text(d, (x1 + 20, y1 + 16), eyebrow.upper(), 10, ACCENT, True)
        text(d, (x1 + 20, y1 + 37), title, 18, INK, True)
    else:
        text(d, (x1 + 20, y1 + 18), title, 18, INK, True)


def create():
    im = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(im)

    # Current native shell state: menu and tabs in one command band, rail only.
    d.rectangle((0, 0, W, 39), fill="#F1F3F6")
    for x, value in ((15, "Fichier"), (81, "Modifier"), (159, "Affichage"), (245, "Aide")):
        text(d, (x, 11), value, 13, "#33404B")
    roundrect(d, (314, 2, 496, 37), 8, ACCENT_LIGHT, ACCENT)
    icon(d, "home", 327, 9, ACCENT)
    text(d, (353, 10), "Accueil agents", 13, INK, True)
    text(d, (473, 11), "×", 13, MUTED)
    icon(d, "folder", 518, 10, MUTED)
    text(d, (550, 11), "Projets", 13, MUTED)
    text(d, (619, 11), "×", 13, MUTED)
    icon(d, "production", 662, 10, MUTED)
    text(d, (696, 11), "Nouvelle production", 13, MUTED)
    text(d, (841, 11), "×", 13, MUTED)
    roundrect(d, (1028, 5, 1118, 34), 6, ACCENT_LIGHT, LINE)
    text(d, (1042, 13), "Atelier natif", 12, ACCENT, True)
    text(d, (1137, 13), "Outils web", 12, MUTED)
    for x, mark in zip((1228, 1270, 1312, 1354), ("▤", ">_", "i", "║")):
        roundrect(d, (x, 3, x + 32, 35), 5, SURFACE, LINE)
        centered(d, (x, 3, x + 32, 35), mark, 12, MUTED, True)
    roundrect(d, (1398, 4, 1470, 35), 6, SURFACE, LINE)
    centered(d, (1398, 4, 1470, 35), "Panneau bas", 10, MUTED)
    roundrect(d, (1478, 4, 1588, 35), 6, SURFACE, LINE)
    centered(d, (1478, 4, 1588, 35), ">_ Terminal", 11, MUTED)
    line_y = 40
    d.line((0, line_y, W, line_y), fill=LINE)

    # Destination rail, with the active home destination clearly named.
    d.rectangle((0, 41, 75, H), fill=BG)
    d.line((75, 41, 75, H), fill=LINE)
    rail = [("home", "Accueil"), ("folder", "Projets"), ("import", "Import"),
            ("production", "Production"), ("history", "Historique"), ("modules", "Modules"),
            ("ops", "Opérations"), ("settings", "Paramètres")]
    y = 56
    for kind, _name in rail:
        active = kind == "home"
        if active:
            roundrect(d, (12, y, 63, y + 48), 10, ACCENT_LIGHT, ACCENT)
        icon(d, kind, 27, y + 13, ACCENT if active else MUTED)
        y += 65

    # Page heading and truthful disabled action for the projectless state.
    left = 100
    text(d, (left, 53), "Espace de production des agents", 28, INK, True)
    text(d, (left, 91), "Prépare les plans, garde le contexte projet visible et retrouve chaque module de production.", 14, MUTED)
    button(d, 1375, 53, "Créer un plan agent", 216, disabled=True)

    # A project-context ribbon keeps the blocked precondition near the page title.
    roundrect(d, (100, 126, 1591, 226), 12, SURFACE, LINE)
    d.rounded_rectangle((100, 126, 106, 226), radius=3, fill=ACCENT)
    roundrect(d, (124, 143, 260, 165), 5, ACCENT_LIGHT, None)
    centered(d, (124, 143, 260, 165), "PROJET REQUIS", 10, ACCENT, True)
    text(d, (124, 175), "Aucun projet importé ou sélectionné.", 19, INK, True)
    text(d, (124, 201), "Sélectionne un projet pour associer les plans et les résultats à son projectId.", 13, MUTED)

    # Existing actions remain a compact command row; no extra actions are invented.
    y = 242
    actions = [("Projets", 80), ("Voir les exécutions", 150),
               ("Consulter les ressources Stickman", 244), ("Actualiser le suivi", 156)]
    x = 100
    for value, width in actions:
        button(d, x, y, value, width)
        x += width + 10

    # Four live metrics, displayed as tiles to make the project-scoped summary scan quickly.
    metrics = [
        ("PLANS RÉCENTS", "0", "liés au projet actif"),
        ("EXÉCUTIONS", "0", "historique de scripts"),
        ("ACTIVES", "0", "en cours"),
        ("À REPRENDRE", "0", "erreurs non résolues"),
    ]
    x0, gap, width, top, bottom = 100, 14, 361, 296, 386
    for i, (label, value, detail) in enumerate(metrics):
        x = x0 + i * (width + gap)
        roundrect(d, (x, top, x + width, bottom), 10, SURFACE, LINE)
        text(d, (x + 17, top + 12), label, 10, MUTED, True)
        text(d, (x + 17, top + 34), value, 25, INK, True)
        text(d, (x + 58, top + 45), detail, 12, MUTED)

    # Three distinct work areas share the available width and the same visual weight.
    gap = 14
    card_w = (1491 - gap * 2) // 3
    top, bottom = 404, 877
    cards = [100, 100 + card_w + gap, 100 + (card_w + gap) * 2]

    panel(d, (cards[0], top, cards[0] + card_w, bottom), "Plan et tâches", "Planification")
    d.line((cards[0] + 20, top + 80, cards[0] + card_w - 20, top + 80), fill=LINE)
    roundrect(d, (cards[0] + 20, top + 105, cards[0] + card_w - 20, top + 210), 9, PALE, None)
    text(d, (cards[0] + 35, top + 123), "Choisis un projet actif pour afficher", 14, MUTED)
    text(d, (cards[0] + 35, top + 146), "ses plans et tâches.", 14, MUTED)
    button(d, cards[0] + 20, top + 231, "Ouvrir les projets ›", 190, primary=True)
    text(d, (cards[0] + 20, top + 293), "Les tâches apparaissent ici après la création d’un plan.", 12, SOFT)

    panel(d, (cards[1], top, cards[1] + card_w, bottom), "Exécutions récentes", "Activité locale")
    text(d, (cards[1] + 20, top + 78), "0 exécution(s) de scripts · 0 active(s)", 12, MUTED)
    d.line((cards[1] + 20, top + 104, cards[1] + card_w - 20, top + 104), fill=LINE)
    roundrect(d, (cards[1] + 20, top + 128, cards[1] + card_w - 20, top + 252), 9, PALE, None)
    centered(d, (cards[1] + 30, top + 148, cards[1] + card_w - 30, top + 190), "Aucune exécution de script récente", 14, MUTED)
    centered(d, (cards[1] + 30, top + 184, cards[1] + card_w - 30, top + 220), "dans le périmètre actif.", 14, MUTED)
    text(d, (cards[1] + 20, top + 274), "Choisis un projet pour afficher ses plans récents.", 12, SOFT)

    panel(d, (cards[2], top, cards[2] + card_w, bottom), "Échecs et validations à reprendre", "À reprendre · 0")
    d.line((cards[2] + 20, top + 80, cards[2] + card_w - 20, top + 80), fill=LINE)
    roundrect(d, (cards[2] + 20, top + 105, cards[2] + card_w - 20, top + 210), 9, PALE, None)
    centered(d, (cards[2] + 30, top + 124, cards[2] + card_w - 30, top + 160), "Aucun échec non résolu.", 14, MUTED)
    centered(d, (cards[2] + 30, top + 158, cards[2] + card_w - 30, top + 192), "Les anciennes tentatives restent", 13, MUTED)
    centered(d, (cards[2] + 30, top + 184, cards[2] + card_w - 30, top + 208), "dans l’historique.", 13, MUTED)
    button(d, cards[2] + 20, top + 231, "Consulter tous les résultats ›", card_w - 40)

    im.save(OUT / "home-projectless-control-room.png", optimize=True)


if __name__ == "__main__":
    create()
