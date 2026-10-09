from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
OUT = ROOT / "native"
W, H = 1600, 1000
FONT_ROOT = Path("C:/Windows/Fonts")
REGULAR = FONT_ROOT / "segoeui.ttf"
BOLD = FONT_ROOT / "seguisb.ttf"
if not BOLD.exists():
    BOLD = FONT_ROOT / "segoeuib.ttf"

C = {
    "bg": "#0D1311", "panel": "#151D19", "raised": "#1B2621",
    "raised2": "#22302A", "line": "#35443C", "text": "#E6EEE8",
    "muted": "#A8B6AC", "subtle": "#78887D", "accent": "#C9F27A",
    "accent_dark": "#344522", "warning": "#E8BE67", "black": "#0A0F0D",
    "disabled": "#89948B", "titlebar": "#DDE2DF", "titletext": "#111714",
}
im = Image.new("RGB", (W, H), C["bg"])
d = ImageDraw.Draw(im)


def font(size, bold=False):
    return ImageFont.truetype(str(BOLD if bold else REGULAR), size)


def text(x, y, value, size=12, color=None, bold=False, anchor=None):
    d.text((x, y), str(value), font=font(size, bold), fill=color or C["text"], anchor=anchor)


def rect(box, fill, outline=None, radius=0, width=1):
    d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def line(points, color=None, width=1):
    d.line(points, fill=color or C["line"], width=width)


def lines_for(value, max_width, size=12, bold=False):
    f = font(size, bold)
    result, row = [], ""
    for word in value.split():
        candidate = word if not row else f"{row} {word}"
        if d.textbbox((0, 0), candidate, font=f)[2] <= max_width:
            row = candidate
        else:
            if row:
                result.append(row)
            row = word
    if row:
        result.append(row)
    return result


def wrapped(x, y, value, max_width, size=12, color=None, bold=False, leading=None, max_lines=None):
    rows = lines_for(value, max_width, size, bold)
    if max_lines and len(rows) > max_lines:
        rows = rows[:max_lines]
        rows[-1] = rows[-1].rstrip("…") + "…"
    step = leading or int(size * 1.35)
    for index, row in enumerate(rows):
        text(x, y + index * step, row, size, color, bold)
    return y + len(rows) * step


def panel(x, y, w, h, fill=None, radius=10):
    rect((x, y, x + w, y + h), fill or C["panel"], C["line"], radius)


def button(x, y, w, label, disabled=False, primary=False, outline=False, h=36, size=11):
    if disabled:
        fill, stroke, fg = C["panel"], C["line"], C["disabled"]
    elif primary:
        fill, stroke, fg = C["accent"], C["accent"], C["bg"]
    elif outline:
        fill, stroke, fg = C["panel"], C["line"], C["muted"]
    else:
        fill, stroke, fg = C["raised2"], C["line"], C["text"]
    rect((x, y, x + w, y + h), fill, stroke, 6)
    text(x + w / 2, y + h / 2, label, size, fg, True, "mm")


def icon(kind, cx, cy, color):
    if kind == "home":
        line([(cx - 9, cy), (cx, cy - 8), (cx + 9, cy), (cx + 9, cy + 8), (cx - 9, cy + 8), (cx - 9, cy)], color, 2)
        line([(cx - 3, cy + 8), (cx - 3, cy + 2), (cx + 3, cy + 2), (cx + 3, cy + 8)], color, 2)
    elif kind == "folder":
        line([(cx - 10, cy - 6), (cx - 2, cy - 6), (cx + 1, cy - 3), (cx + 10, cy - 3), (cx + 10, cy + 7), (cx - 10, cy + 7), (cx - 10, cy - 6)], color, 2)
    elif kind == "import":
        line([(cx, cy - 9), (cx, cy + 3), (cx - 5, cy - 1), (cx, cy + 4), (cx + 5, cy - 1)], color, 2)
        line([(cx - 9, cy + 7), (cx + 9, cy + 7)], color, 2)
    elif kind == "production":
        rect((cx - 9, cy - 7, cx + 9, cy + 8), None, color, 2, 2)
        line([(cx - 8, cy - 7), (cx - 3, cy - 11), (cx + 3, cy - 7)], color, 2)
    elif kind == "history":
        d.ellipse((cx - 9, cy - 9, cx + 9, cy + 9), outline=color, width=2)
        line([(cx, cy), (cx, cy - 5), (cx + 4, cy - 2)], color, 2)
    elif kind == "modules":
        for ox, oy in [(-8, -8), (1, -8), (-8, 1), (1, 1)]:
            rect((cx + ox, cy + oy, cx + ox + 6, cy + oy + 6), None, color, 1, 2)
    elif kind == "settings":
        d.ellipse((cx - 7, cy - 7, cx + 7, cy + 7), outline=color, width=2)
        d.ellipse((cx - 2, cy - 2, cx + 2, cy + 2), outline=color, width=2)
        for dx, dy in [(0, -11), (0, 11), (-11, 0), (11, 0), (-8, -8), (8, 8), (-8, 8), (8, -8)]:
            line([(cx + dx * 0.72, cy + dy * 0.72), (cx + dx, cy + dy)], color, 2)


def layout_icon(cx, cy, position, color):
    rect((cx - 8, cy - 7, cx + 8, cy + 7), None, color, 1, 1)
    if position == 0:
        line([(cx - 2, cy - 6), (cx - 2, cy + 6)], color)
    elif position == 1:
        line([(cx - 7, cy - 1), (cx + 7, cy - 1)], color)
    elif position == 2:
        line([(cx + 2, cy - 6), (cx + 2, cy + 6)], color)
    else:
        line([(cx - 7, cy + 1), (cx + 7, cy + 1)], color)


def shell(active):
    rect((0, 0, W, 24), C["titlebar"])
    rect((10, 4, 24, 20), C["accent"], None, 4)
    text(32, 3, "Track Content Desktop", 14, C["titletext"])
    text(W - 91, 3, "—    □    ×", 14, "#27312C")
    rect((0, 24, W, 82), C["panel"], C["line"])
    for x, label in [(16, "Fichier"), (92, "Modifier"), (174, "Affichage"), (268, "Aide")]:
        text(x, 43, label, 12, C["text"], anchor="lm")
    line([(327, 34), (327, 72)])
    rect((344, 32, 623, 73), C["raised2"], C["accent"], 8)
    text(359, 52, "Vectoriser une illustration", 12, C["text"], True, "lm")
    text(609, 52, "×", 12, C["subtle"], anchor="mm")
    rect((635, 32, 738, 73), C["panel"], C["line"], 8)
    text(651, 52, "Projets", 12, C["muted"], anchor="lm")
    rect((748, 32, 938, 73), C["panel"], C["line"], 8)
    text(765, 52, "Nouvelle production", 12, C["muted"], anchor="lm")
    line([(951, 34), (951, 72)])
    text(968, 39, "PROJET ACTIF · DIAGNOSTIC" if active else "PROJET ACTIF", 9, C["subtle"], True)
    text(968, 55, "Fixture synthétique" if active else "Aucun projet actif", 12, C["text"], True)
    rect((1118, 39, 1216, 67), C["accent_dark"], C["accent"], 14)
    text(1167, 53, "Atelier natif", 10, C["accent"], True, "mm")
    text(1224, 48, "Outils web", 10, C["muted"])
    for index, x in enumerate([1280, 1310, 1340, 1370]):
        rect((x, 39, x + 26, 69), C["raised"], C["line"], 5)
        layout_icon(x + 13, 54, index, C["muted"])
    rect((1404, 39, 1488, 69), C["panel"], C["line"], 5)
    text(1446, 54, "Panneau bas", 9, C["muted"], anchor="mm")
    rect((1496, 39, 1592, 69), C["accent_dark"], C["accent"], 5)
    text(1544, 54, ">_ Terminal", 10, C["accent"], True, "mm")

    rect((0, 82, 68, H), C["panel"])
    line([(68, 82), (68, H)])
    for yy, kind in [(111, "home"), (164, "folder"), (217, "import"), (270, "production"), (323, "history")]:
        icon(kind, 34, yy + 15, C["muted"])
    line([(13, 383), (55, 383)])
    rect((8, 398, 60, 455), C["accent_dark"], C["accent"], 9)
    icon("modules", 34, 420, C["accent"])
    text(34, 444, "MODULES", 7, C["accent"], True, "mm")
    line([(13, H - 62), (55, H - 62)])
    icon("settings", 34, H - 36, C["muted"])

    x, y = 1298, 82
    rect((x, y, W, H), C["panel"], C["line"])
    rect((x, y + 18, W, y + 59), C["bg"], C["line"])
    rect((x + 12, y + 24, x + 114, y + 53), C["accent_dark"], C["accent"], 14)
    text(x + 63, y + 38, "Infos projet", 11, C["accent"], True, "mm")
    text(x + 128, y + 38, "Terminal", 11, C["subtle"], anchor="lm")
    text(x + 205, y + 38, "Navigateur", 11, C["subtle"], anchor="lm")
    text(x + 18, y + 86, "CONTEXTE ACTIF", 9, C["accent"], True)
    text(x + 18, y + 111, "Module de production", 17, C["text"], True)
    text(x + 18, y + 147, "Illustration", 12, C["muted"], True)
    wrapped(x + 18, y + 172, "Vectoriser une image, régler son profil et prompt puis exporter l’animation vers CapCut.", 266, 11, C["muted"], leading=15)
    line([(x + 16, y + 238), (W - 16, y + 238)])
    text(x + 18, y + 255, "ÉTAT NATIF", 9, C["accent"], True)
    wrapped(x + 18, y + 278, "Une photo disponible du brouillon est requise avant le précontrôle.", 266, 10, C["muted"], leading=14)
    line([(x + 16, y + 367), (W - 16, y + 367)])
    text(x + 18, y + 386, "PROJET ACTIF", 9, C["accent"], True)
    if active:
        wrapped(x + 18, y + 409, "Diagnostic natif — fixture synthétique", 266, 12, C["text"], True, leading=16)
        text(x + 18, y + 449, "Fixture de diagnostic · aucun média réel", 9, C["subtle"])
        text(x + 18, y + 464, "n’est chargé dans cet état.", 9, C["subtle"])
    else:
        text(x + 18, y + 409, "Aucun projet actif.", 12, C["text"], True)


def project_context(active):
    x, y, w, h = 84, 163, 1198, 62
    panel(x, y, w, h, C["raised"], 8)
    if active:
        text(x + 14, y + 12, "PROJET LIÉ", 8, C["accent"], True)
        text(x + 14, y + 31, "projectId · gui-fixture", 10, C["text"], True)
        text(x + 186, y + 31, "draftId · GUI-FIXTURE-DRAFT", 10, C["muted"])
        text(x + 14, y + 48, "Titre Studio : Diagnostic natif — fixture synthétique · titre CapCut : Diagnostic natif — fixture synthétique", 9, C["muted"])
    else:
        text(x + 14, y + 12, "PROJET LIÉ", 8, C["accent"], True)
        text(x + 14, y + 31, "projectId : aucun · draftId : aucune liaison", 10, C["text"], True)
        text(x + 14, y + 48, "Choisis un projet lié au brouillon CapCut exact et dont les titres Studio/CapCut correspondent.", 9, C["warning"])
    button(x + w - 211, y + 14, 195, "Changer de projet actif…", h=34, size=10)


def empty_symbol(cx, cy):
    # A neutral outline icon. It does not imply that source media has loaded.
    rect((cx - 25, cy - 31, cx + 25, cy + 31), None, C["subtle"], 6, 2)
    d.ellipse((cx + 6, cy - 22, cx + 14, cy - 14), outline=C["subtle"], width=2)
    line([(cx - 18, cy + 19), (cx - 3, cy + 3), (cx + 6, cy + 12), (cx + 13, cy + 5), (cx + 20, cy + 14)], C["subtle"], 2)


def render(active, path):
    global im, d
    im = Image.new("RGB", (W, H), C["bg"])
    d = ImageDraw.Draw(im)
    shell(active)
    x, right = 84, 1282
    text(x, 98, "ATELIER · VECTORISATION", 9, C["accent"], True)
    text(x, 115, "Vectoriser une illustration", 23, C["text"], True)
    text(x, 144, "Choisis une image du brouillon lié, règle son traitement et examine l’aperçu sans modifier la source.", 11, C["muted"])
    project_context(active)

    gap = 10
    left_w, canvas_w, inspector_w = 252, 535, 391
    left_x = x
    canvas_x = left_x + left_w + gap
    inspector_x = canvas_x + canvas_w + gap
    top, height = 237, 635

    # Source library: an explicit entry point and a genuine unloaded state.
    panel(left_x, top, left_w, height)
    text(left_x + 16, top + 16, "RESSOURCES", 8, C["accent"], True)
    text(left_x + 16, top + 34, "Images du brouillon", 15, C["text"], True)
    button(left_x + 14, top + 65, left_w - 28, "Actualiser les images CapCut", disabled=not active, h=34, size=10)
    line([(left_x + 15, top + 116), (left_x + left_w - 15, top + 116)])
    empty_symbol(left_x + left_w / 2, top + 226)
    text(left_x + left_w / 2, top + 277, "Aucune lecture effectuée", 12, C["text"], True, "mm")
    wrapped(left_x + 25, top + 299, "Les photos disponibles apparaîtront ici après l’actualisation du brouillon lié.", left_w - 50, 10, C["muted"], leading=14, max_lines=4)
    if not active:
        wrapped(left_x + 18, top + 383, "Choisis un projet lié avant de lire les ressources CapCut.", left_w - 36, 10, C["warning"], leading=14, max_lines=3)
    text(left_x + 16, top + height - 30, "La source CapCut reste intacte.", 9, C["subtle"])

    # Canvas: the primary work surface remains spacious even before a source is chosen.
    panel(canvas_x, top, canvas_w, height)
    text(canvas_x + 18, top + 16, "APERÇU", 8, C["accent"], True)
    text(canvas_x + 18, top + 34, "Source sélectionnée", 15, C["text"], True)
    rect((canvas_x + 14, top + 70, canvas_x + canvas_w - 14, top + 557), C["black"], C["line"], 8)
    empty_symbol(canvas_x + canvas_w / 2, top + 267)
    text(canvas_x + canvas_w / 2, top + 325, "Aucune image sélectionnée", 13, C["text"], True, "mm")
    wrapped(canvas_x + 90, top + 350, "Actualise les ressources, puis sélectionne une photo disponible pour l’afficher ici.", canvas_w - 180, 10, C["muted"], leading=14, max_lines=3)
    line([(canvas_x + 16, top + 574), (canvas_x + canvas_w - 16, top + 574)])
    text(canvas_x + 18, top + 591, "L’inspection ne modifie pas le brouillon CapCut.", 10, C["muted"])
    text(canvas_x + 18, top + 614, "Dimensions et aperçu de l’image sélectionnée affichés après chargement.", 9, C["subtle"])

    # Inspector: controls are kept together with the commands they govern.
    panel(inspector_x, top, inspector_w, height)
    text(inspector_x + 16, top + 16, "INSPECTEUR", 8, C["accent"], True)
    text(inspector_x + 16, top + 34, "Réglages du traitement", 15, C["text"], True)
    text(inspector_x + 16, top + 70, "Profil", 10, C["muted"], True)
    rect((inspector_x + 16, top + 89, inspector_x + inspector_w - 16, top + 125), C["raised"], C["line"], 6)
    text(inspector_x + 29, top + 107, "Illustration couleur", 11, C["text"], anchor="lm")
    d.polygon([(inspector_x + inspector_w - 34, top + 103), (inspector_x + inspector_w - 24, top + 103), (inspector_x + inspector_w - 29, top + 109)], fill=C["muted"])
    text(inspector_x + 16, top + 143, "Prompt associé (facultatif)", 10, C["muted"], True)
    rect((inspector_x + 16, top + 163, inspector_x + inspector_w - 16, top + 267), C["black"], C["line"], 7)
    wrapped(inspector_x + 28, top + 176, "Décris l’illustration, son usage et l’étape de production…", inspector_w - 55, 10, C["subtle"], leading=14, max_lines=3)
    text(inspector_x + inspector_w - 17, top + 277, "0 / 600 unités", 9, C["subtle"], anchor="ra")
    button(inspector_x + 16, top + 286, 142, "Copier le prompt", h=31, size=10)
    line([(inspector_x + 16, top + 334), (inspector_x + inspector_w - 16, top + 334)])
    wrapped(inspector_x + 16, top + 346, "Sélectionne une photo disponible du brouillon pour lancer le précontrôle Vectorize.", inspector_w - 32, 9, C["warning"], leading=12, max_lines=3)
    action_y, action_h = top + 391, 235
    panel(inspector_x + 10, action_y, inspector_w - 20, action_h, C["raised"], 8)
    text(inspector_x + 22, action_y + 12, "Actions natives déjà raccordées", 10, C["text"], True)
    wrapped(inspector_x + 22, action_y + 31, "Les formulaires utilisent les entrées et précontrôles du registre partagé. Choisir une action ouvre son formulaire; rien ne démarre depuis ces boutons. Les écritures et rendus nécessitent une confirmation Desktop.", inspector_w - 44, 8, C["muted"], leading=10, max_lines=4)
    button(inspector_x + 22, action_y + 67, inspector_w - 44, "Précontrôler Vectorize", outline=True, h=34, size=10)
    button(inspector_x + 22, action_y + 108, inspector_w - 44, "Vectoriser et animer l’illustration", outline=True, h=34, size=9)
    button(inspector_x + 22, action_y + 149, inspector_w - 44, "Ajouter le rendu dans une nouvelle piste CapCut", outline=True, h=34, size=8)

    # A conditional status footer is intentionally absent while there is no report or result.
    out = OUT / path
    out.parent.mkdir(parents=True, exist_ok=True)
    im.save(out, optimize=True)
    print(f"Saved {out} · {W}×{H}")


render(True, "vectorize-linked-empty-workspace.png")
render(False, "vectorize-projectless-workspace.png")
