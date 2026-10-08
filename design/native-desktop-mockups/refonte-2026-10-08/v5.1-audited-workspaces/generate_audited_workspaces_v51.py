from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
OUT = ROOT / "native" / "voice-active-fixture.png"
OUT_VECTORIZE = ROOT / "native" / "vectorize-active-fixture.png"
W, H = 1600, 1000

COLORS = {
    "bg": "#0D1311",
    "surface": "#151D19",
    "surface2": "#1B2621",
    "surface3": "#22302A",
    "line": "#35443C",
    "text": "#E6EEE8",
    "muted": "#A8B6AC",
    "subtle": "#78887D",
    "accent": "#C9F27A",
    "accent_dark": "#344522",
    "warning": "#E8BE67",
    "black": "#0A0F0D",
    "disabled": "#748078",
}

FONT_ROOT = Path("C:/Windows/Fonts")
FONT_REG = FONT_ROOT / "segoeui.ttf"
FONT_BOLD = FONT_ROOT / "seguisb.ttf"
if not FONT_BOLD.exists():
    FONT_BOLD = FONT_ROOT / "segoeuib.ttf"


def font(size: int, bold: bool = False):
    return ImageFont.truetype(str(FONT_BOLD if bold else FONT_REG), size)


image = Image.new("RGB", (W, H), COLORS["bg"])
d = ImageDraw.Draw(image)


def rect(box, fill, outline=None, radius=0, width=1):
    d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def line(points, fill=None, width=1):
    d.line(points, fill=fill or COLORS["line"], width=width)


def text(x, y, value, size=14, color=None, bold=False, anchor=None):
    d.text((x, y), str(value), font=font(size, bold), fill=color or COLORS["text"], anchor=anchor)


def wrap_lines(value, width, size=13, bold=False):
    f = font(size, bold)
    lines, current = [], ""
    for word in str(value).split():
        candidate = word if not current else current + " " + word
        if d.textbbox((0, 0), candidate, font=f)[2] <= width:
            current = candidate
        else:
            if current:
                lines.append(current)
            current = word
    if current:
        lines.append(current)
    return lines


def wrapped(x, y, value, width, size=13, color=None, bold=False, leading=None, max_lines=None):
    rows = wrap_lines(value, width, size, bold)
    if max_lines and len(rows) > max_lines:
        rows = rows[:max_lines]
        rows[-1] = rows[-1].rstrip("…") + "…"
    step = leading or round(size * 1.35)
    for i, row in enumerate(rows):
        text(x, y + i * step, row, size, color, bold)
    return y + len(rows) * step


def button(x, y, width, label, *, disabled=False, primary=False, outline=False, height=34, size=12):
    fill = COLORS["surface2"]
    stroke = COLORS["line"]
    foreground = COLORS["muted"]
    if disabled:
        fill, stroke, foreground = COLORS["surface"], COLORS["line"], COLORS["disabled"]
    elif primary:
        fill, stroke, foreground = COLORS["accent"], COLORS["accent"], COLORS["bg"]
    elif not outline:
        fill, stroke, foreground = COLORS["surface3"], COLORS["surface3"], COLORS["text"]
    rect((x, y, x + width, y + height), fill, stroke, 7)
    text(x + width / 2, y + height / 2, label, size, foreground, True, "mm")


def pill(x, y, width, label, selected=False, height=30):
    fill = COLORS["accent_dark"] if selected else COLORS["surface2"]
    stroke = COLORS["accent"] if selected else COLORS["line"]
    foreground = COLORS["accent"] if selected else COLORS["muted"]
    rect((x, y, x + width, y + height), fill, stroke, height // 2)
    text(x + width / 2, y + height / 2, label, 11, foreground, True, "mm")


def card(x, y, width, height, fill=None):
    rect((x, y, x + width, y + height), fill or COLORS["surface"], COLORS["line"], 12)


def checkbox(x, y, label, checked=False, disabled=False, label_width=None):
    stroke = COLORS["line"] if disabled else COLORS["muted"]
    fill = COLORS["accent_dark"] if checked else COLORS["surface2"]
    rect((x, y, x + 15, y + 15), fill, stroke, 3)
    if checked:
        line([(x + 3, y + 8), (x + 6, y + 11), (x + 12, y + 4)], COLORS["accent"], 2)
    wrapped(x + 23, y - 1, label, label_width or 430, 11, COLORS["muted"], leading=14, max_lines=2)


def nav_icon(cx, cy, kind, color):
    if kind == "home":
        line([(cx - 9, cy), (cx, cy - 8), (cx + 9, cy), (cx + 9, cy + 8), (cx - 9, cy + 8), (cx - 9, cy)], color, 2)
        line([(cx - 3, cy + 8), (cx - 3, cy + 2), (cx + 3, cy + 2), (cx + 3, cy + 8)], color, 2)
    elif kind == "folder":
        line([(cx - 10, cy - 6), (cx - 2, cy - 6), (cx + 1, cy - 3), (cx + 10, cy - 3), (cx + 10, cy + 7), (cx - 10, cy + 7), (cx - 10, cy - 6)], color, 2)
        line([(cx - 10, cy - 1), (cx + 10, cy - 1)], color, 1)
    elif kind == "import":
        line([(cx, cy - 9), (cx, cy + 3)], color, 2)
        line([(cx - 5, cy - 1), (cx, cy + 4), (cx + 5, cy - 1)], color, 2)
        line([(cx - 9, cy + 7), (cx + 9, cy + 7)], color, 2)
    elif kind == "production":
        rect((cx - 9, cy - 7, cx + 9, cy + 8), None, color, 2, 2)
        line([(cx - 8, cy - 7), (cx - 3, cy - 11), (cx + 3, cy - 7)], color, 2)
        line([(cx + 1, cy - 7), (cx + 6, cy - 11), (cx + 9, cy - 8)], color, 2)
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
    elif kind == "panels":
        rect((cx - 8, cy - 7, cx - 1, cy + 7), None, color, 1, 2)
        rect((cx + 2, cy - 7, cx + 9, cy + 7), None, color, 1, 2)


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


def shell(tab_label="Voix · Nettoyage et narration"):
    # Native window frame and consolidated command/navigation row.
    rect((0, 0, W, 24), "#DDE2DF")
    rect((10, 4, 24, 20), COLORS["accent"], None, 4)
    text(32, 3, "Track Content Desktop", 14, "#111714")
    text(W - 91, 3, "—    □    ×", 14, "#27312C")
    rect((0, 24, W, 82), COLORS["surface"], COLORS["line"])
    for x, label in [(16, "Fichier"), (92, "Modifier"), (174, "Affichage"), (268, "Aide")]:
        text(x, 43, label, 12, COLORS["text"], anchor="lm")
    line([(327, 34), (327, 72)], COLORS["line"])
    rect((344, 32, 623, 73), COLORS["surface3"], COLORS["accent"], 8)
    text(359, 52, tab_label, 12, COLORS["text"], True, "lm")
    text(609, 52, "×", 12, COLORS["subtle"], anchor="mm")
    rect((635, 32, 738, 73), COLORS["surface"], COLORS["line"], 8)
    text(651, 52, "Projets", 12, COLORS["muted"], anchor="lm")
    rect((748, 32, 938, 73), COLORS["surface"], COLORS["line"], 8)
    text(765, 52, "Nouvelle production", 12, COLORS["muted"], anchor="lm")
    line([(951, 34), (951, 72)], COLORS["line"])
    text(968, 39, "PROJET ACTIF · DIAGNOSTIC", 9, COLORS["subtle"], True)
    text(968, 55, "Fixture synthétique", 12, COLORS["text"], True)
    line([(1110, 34), (1110, 72)], COLORS["line"])
    pill(1118, 39, 98, "Atelier natif", True, 28)
    text(1224, 48, "Outils web", 10, COLORS["muted"])
    for index, x in enumerate([1280, 1310, 1340, 1370]):
        rect((x, 39, x + 26, 69), COLORS["surface2"], COLORS["line"], 5)
        layout_icon(x + 13, 54, index, COLORS["muted"])
    rect((1404, 39, 1488, 69), COLORS["surface"], COLORS["line"], 5)
    text(1446, 54, "Panneau bas", 9, COLORS["muted"], anchor="mm")
    rect((1496, 39, 1592, 69), COLORS["accent_dark"], COLORS["accent"], 5)
    text(1544, 54, ">_ Terminal", 10, COLORS["accent"], True, "mm")

    # Destination rail: the module library is opened on demand.
    rect((0, 82, 68, H), COLORS["surface"])
    line([(68, 82), (68, H)], COLORS["line"])
    for yy, kind, active in [(111, "home", False), (164, "folder", False), (217, "import", False), (270, "production", False), (323, "history", False)]:
        if active:
            rect((8, yy - 5, 60, yy + 38), COLORS["accent_dark"], None, 9)
        nav_icon(34, yy + 15, kind, COLORS["muted"])
    line([(13, 383), (55, 383)], COLORS["line"])
    rect((8, 398, 60, 455), COLORS["accent_dark"], COLORS["accent"], 9)
    nav_icon(34, 420, "modules", COLORS["accent"])
    text(34, 444, "MODULES", 7, COLORS["accent"], True, "mm")
    line([(13, H - 62), (55, H - 62)], COLORS["line"])
    nav_icon(34, H - 36, "settings", COLORS["muted"])


def context_panel(page="voice"):
    x, y, width = 1298, 82, 302
    if page == "vectorize":
        category = "Illustration"
        summary = "Vectoriser une image, régler son profil et prompt puis exporter l’animation vers CapCut."
        state = "Une photo disponible du brouillon est requise avant le précontrôle."
    else:
        category = "Audio"
        summary = "Nettoie une prise locale sans TTS, ou prépare une narration Edge TTS après son audition confirmée."
        state = "Audition à écouter et valider avant la narration complète. Nettoyage local sans remplacement de la source."
    rect((x, y, W, H), COLORS["surface"], COLORS["line"])
    rect((x, y + 18, W, y + 59), COLORS["bg"], COLORS["line"])
    pill(x + 12, y + 24, 102, "Infos projet", True, 29)
    text(x + 128, y + 38, "Terminal", 11, COLORS["subtle"], anchor="lm")
    text(x + 205, y + 38, "Navigateur", 11, COLORS["subtle"], anchor="lm")
    text(x + 18, y + 86, "CONTEXTE ACTIF", 9, COLORS["accent"], True)
    text(x + 18, y + 111, "Module de production", 17, COLORS["text"], True)
    text(x + 18, y + 147, category, 12, COLORS["muted"], True)
    wrapped(x + 18, y + 172, summary, width - 36, 11, COLORS["muted"], leading=15)
    line([(x + 16, y + 238), (W - 16, y + 238)])
    text(x + 18, y + 255, "ÉTAT NATIF", 9, COLORS["accent"], True)
    wrapped(x + 18, y + 278, state, width - 36, 10, COLORS["muted"], leading=14)
    line([(x + 16, y + 367), (W - 16, y + 367)])
    text(x + 18, y + 386, "PROJET ACTIF", 9, COLORS["accent"], True)
    wrapped(x + 18, y + 409, "Diagnostic natif — fixture synthétique", width - 36, 12, COLORS["text"], True, leading=16)
    text(x + 18, y + 449, "Fixture de diagnostic · aucun média réel", 9, COLORS["subtle"])
    text(x + 18, y + 464, "n’est chargé dans cet état.", 9, COLORS["subtle"])


def main_content_voice():
    left, right = 86, 1278
    width = right - left
    text(left, 99, "WORKSPACE · AUDIO", 10, COLORS["accent"], True)
    text(left, 119, "Voix · Nettoyage et narration", 25, COLORS["text"], True)
    text(left, 153, "Nettoie une prise locale sans TTS, ou prépare une narration Edge TTS après son audition confirmée.", 12, COLORS["muted"])
    line([(left, 178), (right, 178)], COLORS["line"])

    # Explicit context keeps the diagnostic fixture distinguishable from a real project.
    card(left, 190, width, 68, COLORS["surface2"])
    text(left + 16, 202, "CONTEXTE DESKTOP", 9, COLORS["accent"], True)
    text(left + 16, 221, "projectId · gui-fixture", 11, COLORS["text"])
    text(left + 210, 221, "draftId · GUI-FIXTURE-DRAFT", 11, COLORS["muted"])
    text(left + 518, 221, "Fixture synthétique", 10, COLORS["warning"], True)
    button(right - 205, 207, 188, "Changer le projet actif…", outline=True, height=32, size=10)

    # Shared review state is present in the baseline capture and stays separate from local TTS.
    card(left, 270, width, 72)
    text(left + 16, 282, "REGISTRE PARTAGÉ DES DÉCISIONS", 9, COLORS["accent"], True)
    text(left + 16, 300, "À écouter et valider", 16, COLORS["text"], True)
    text(left + 16, 323, "◌  Lecture des demandes partagées…", 11, COLORS["muted"])
    button(right - 126, 289, 108, "Actualiser", outline=True, height=30, size=10)

    gap = 12
    clean_w = 358
    tts_x = left + clean_w + gap
    tts_w = right - tts_x
    panel_y, panel_h = 354, 584
    card(left, panel_y, clean_w, panel_h)
    text(left + 16, panel_y + 16, "SOURCE ORIGINALE INTACTE", 9, COLORS["accent"], True)
    wrapped(left + 16, panel_y + 40, "Nettoyer un enregistrement importé", clean_w - 32, 18, COLORS["text"], True, leading=22, max_lines=2)
    wrapped(left + 16, panel_y + 95, "Choisis une prise locale. Desktop propose un nouveau WAV et un rapport JSON sans remplacer de fichier existant.", clean_w - 32, 11, COLORS["muted"], leading=15, max_lines=4)
    line([(left + 16, panel_y + 163), (left + clean_w - 16, panel_y + 163)])
    text(left + 16, panel_y + 180, "FICHIER SOURCE", 9, COLORS["subtle"], True)
    button(left + 16, panel_y + 203, clean_w - 32, "Choisir un fichier audio…", outline=True, height=36, size=11)
    text(left + 16, panel_y + 258, "Aucun enregistrement sélectionné.", 11, COLORS["muted"])
    text(left + 16, panel_y + 301, "DOSSIER DE SORTIE", 9, COLORS["subtle"], True)
    button(left + 16, panel_y + 324, clean_w - 32, "Choisir le dossier de sortie…", disabled=True, height=36, size=11)
    line([(left + 16, panel_y + 439), (left + clean_w - 16, panel_y + 439)])
    button(left + 16, panel_y + 463, clean_w - 32, "Préparer le nettoyage local", disabled=True, height=38, size=11)

    card(tts_x, panel_y, tts_w, panel_h)
    text(tts_x + 16, panel_y + 15, "AUDITION AVANT NARRATION", 9, COLORS["accent"], True)
    text(tts_x + 16, panel_y + 36, "Narration Edge TTS", 19, COLORS["text"], True)
    text(tts_x + 16, panel_y + 63, "Le texte reste local jusqu’à la génération confirmée; prépare une demande, vérifie les dépendances puis lance un profil à la fois.", 9, COLORS["muted"])
    pill(tts_x + 16, panel_y + 84, 137, "Audition courte", True, 28)
    pill(tts_x + 160, panel_y + 84, 160, "Narration complète", False, 28)
    checkbox(tts_x + 16, panel_y + 124, "Comparer les quatre profils en une seule audition batch", False, label_width=tts_w - 55)
    text(tts_x + 16, panel_y + 155, "TEXTE D’AUDITION REPRÉSENTATIF", 9, COLORS["subtle"], True)
    text(tts_x + 16, panel_y + 173, "Colle une ouverture et un passage chiffré représentatifs. L’extrait est limité à 1 500 caractères; écoute-le puis valide la voix avant de préparer la narration complète.", 8, COLORS["muted"])
    rect((tts_x + 16, panel_y + 197, right - 16, panel_y + 278), COLORS["bg"], COLORS["line"], 7)
    text(tts_x + 28, panel_y + 210, "Ouverture + passage chiffré à écouter…", 11, COLORS["subtle"])
    text(right - 18, panel_y + 284, "0 / 1 500 caractères · 0 mots · texte conservé dans la demande Desktop locale", 9, COLORS["subtle"], anchor="ra")

    # Exact initial selectors and settings from the active diagnostic fixture.
    selector_y = panel_y + 306
    selector_gap = 10
    selector_w = (tts_w - 32 - 2 * selector_gap) / 3
    selectors = [("Langue", "auto"), ("Voix", "male"), ("Profil", "natural")]
    for i, (label, value) in enumerate(selectors):
        xx = tts_x + 16 + i * (selector_w + selector_gap)
        text(xx, selector_y, label, 10, COLORS["muted"], True)
        rect((xx, selector_y + 17, xx + selector_w, selector_y + 49), COLORS["surface2"], COLORS["line"], 6)
        text(xx + 10, selector_y + 33, value, 11, COLORS["text"], anchor="lm")
        d.polygon([(xx + selector_w - 17, selector_y + 30), (xx + selector_w - 9, selector_y + 30), (xx + selector_w - 13, selector_y + 35)], fill=COLORS["muted"])

    settings_y = panel_y + 370
    text(tts_x + 16, settings_y, "RÉGLAGES VOCAUX", 9, COLORS["accent"], True)
    settings = [
        ("Cadence", "2 %"),
        ("Tonalité", "0 Hz"),
        ("Volume", "0 %"),
        ("Graves", "0 dB"),
        ("Présence", "0 dB"),
        ("Brillance", "0 dB"),
    ]
    cell_gap = 8
    cell_w = (tts_w - 32 - 2 * cell_gap) / 3
    for i, (label, value) in enumerate(settings):
        row, col = divmod(i, 3)
        xx = tts_x + 16 + col * (cell_w + cell_gap)
        yy = settings_y + 20 + row * 39
        rect((xx, yy, xx + cell_w, yy + 32), COLORS["surface2"], COLORS["line"], 6)
        text(xx + 9, yy + 10, label, 9, COLORS["muted"], anchor="lm")
        text(xx + cell_w - 9, yy + 10, value, 10, COLORS["text"], True, "rm")
    action_y = settings_y + 111
    action_gap = 8
    action_w = (tts_w - 32 - action_gap) / 2
    button(tts_x + 16, action_y, action_w, "Préparer l’audition et le précontrôle", disabled=True, height=38, size=10)
    button(tts_x + 16 + action_w + action_gap, action_y, action_w, "Passer à la génération Edge TTS >", disabled=True, height=38, size=10)
    # A slim in-canvas scroll indicator signals conditional result/history content below.
    rect((right - 4, 190, right, 938), COLORS["surface2"], None, 2)
    rect((right - 4, 190, right, 530), COLORS["accent_dark"], None, 2)


def main_content_vectorize():
    left, right = 86, 1278
    width = right - left
    text(left, 99, "WORKSPACE · ILLUSTRATION", 10, COLORS["accent"], True)
    text(left, 119, "Vectoriser une illustration", 25, COLORS["text"], True)
    text(left, 153, "Choisis une image déjà présente dans le brouillon CapCut lié. L’inspection ne modifie pas le brouillon.", 12, COLORS["muted"])
    line([(left, 178), (right, 178)], COLORS["line"])

    card(left, 190, width, 102, COLORS["surface2"])
    text(left + 16, 202, "PROJET LIÉ", 9, COLORS["accent"], True)
    text(left + 16, 222, "projectId : gui-fixture · draftId : GUI-FIXTURE-DRAFT", 11, COLORS["text"])
    wrapped(left + 16, 246, "Titre Studio : Diagnostic natif — fixture synthétique · titre CapCut : Diagnostic natif — fixture synthétique", width - 250, 10, COLORS["muted"], leading=14, max_lines=2)
    button(right - 210, 204, 192, "Changer de projet actif…", outline=True, height=32, size=10)

    button(left, 307, 254, "Actualiser les images CapCut", outline=True, height=36, size=11)

    card(left, 360, width, 252)
    text(left + 18, 377, "Réglages du traitement", 18, COLORS["text"], True)
    text(left + 18, 415, "Profil", 11, COLORS["muted"], True)
    rect((left + 18, 436, left + 468, 470), COLORS["surface2"], COLORS["line"], 6)
    text(left + 31, 453, "Illustration couleur", 11, COLORS["text"], anchor="lm")
    d.polygon([(left + 446, 451), (left + 454, 451), (left + 450, 456)], fill=COLORS["muted"])

    text(left + 18, 487, "Prompt associé (facultatif)", 11, COLORS["muted"], True)
    rect((left + 18, 509, right - 18, 571), COLORS["bg"], COLORS["line"], 7)
    text(left + 31, 521, "Décris l’illustration, son usage et l’étape de production…", 10, COLORS["subtle"])
    text(right - 132, 576, "0 / 600 unités", 9, COLORS["subtle"], anchor="ra")
    button(left + 18, 576, 134, "Copier le prompt", outline=True, height=28, size=10)

    text(left, 628, "Sélectionne une photo disponible du brouillon pour lancer le précontrôle Vectorize.", 11, COLORS["warning"])
    card(left, 654, width, 150)
    text(left + 18, 670, "Actions natives déjà raccordées", 15, COLORS["text"], True)
    text(left + 18, 695, "Les formulaires utilisent les entrées et précontrôles du registre partagé; les écritures et rendus nécessitent une confirmation Desktop.", 10, COLORS["subtle"])
    gap = 10
    button_w = (width - 36 - gap * 2) / 3
    actions = ["Précontrôler Vectorize", "Vectoriser et animer l’illustration", "Ajouter le rendu dans une nouvelle piste CapCut"]
    for index, label in enumerate(actions):
        button(left + 18 + index * (button_w + gap), 734, button_w, label, disabled=True, height=42, size=10)


def render_page(tab_label, panel, content, output):
    global image, d
    image = Image.new("RGB", (W, H), COLORS["bg"])
    d = ImageDraw.Draw(image)
    shell(tab_label)
    content()
    context_panel(panel)
    output.parent.mkdir(parents=True, exist_ok=True)
    image.save(output, optimize=True)
    print(f"Saved {output} · {W}×{H}")


render_page("Voix · Nettoyage et narration", "voice", main_content_voice, OUT)
render_page("Vectoriser une illustration", "vectorize", main_content_vectorize, OUT_VECTORIZE)
