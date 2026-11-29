"""Maquettes deterministes — Vue Visuels en 3 colonnes redimensionnables.

Reproduit les jetons exacts de `editing_studio_theme.rs` et les libelles reels
de `editing_studio_script_visuals_ui.rs`, `gallery.rs` et `editing_studio_composition_ui.rs`.
Genere :
1. proposal-visuels-3columns-1920x1028.png
2. proposal-visuels-3columns-1280x820.png
3. comparison-before-after-visuels.png
"""

from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

OUT_DIR = Path(
    r"C:\Users\kevin\Allproject\track_content\design\native-desktop-mockups\studio-script-visuals-3columns-2026-11-29"
)
USER_CAPTURE = Path(
    r"C:\Users\kevin\.gemini\antigravity\brain\1fc2a34c-1bbc-4557-b3ce-2e43b2c9889a\.user_uploaded\media_1795948461827_f8c47108.jpg"
)

# Exact tokens from native/track-content-desktop/src/app/editing_studio_theme.rs (dark mode)
APP_BG = (17, 19, 21)
SIDEBAR_BG = (20, 22, 24)
STRIP = (25, 28, 32)
PANEL = (27, 30, 34)
PANEL_HEADER = STRIP
PANEL_RAISED = (35, 39, 44)
CANVAS = (32, 36, 40)
PLAYER_BG = (0, 0, 0)
ROW_SELECTED = (20, 57, 61)
SEPARATOR = (54, 60, 67)
HOVER = (42, 47, 53)
INPUT_BG = (17, 19, 21)
ACCENT = (8, 194, 205)
ON_ACCENT = (6, 40, 43)
TEXT = (229, 233, 237)
TEXT_MUTED = (160, 169, 178)
TEXT_DISABLED = (115, 125, 134)
GRID = (42, 47, 53)
PLAYHEAD_HANDLE = (255, 255, 255)
STATUS_SUCCESS = (133, 220, 170)
WARNING = (212, 165, 80)
ERROR = (211, 112, 103)

CLIP_IMAGE_BODY = (58, 47, 77)
CLIP_IMAGE_HEAD = (155, 132, 214)
CLIP_TEXT_BODY = (33, 59, 49)
CLIP_TEXT_HEAD = (79, 191, 143)
CLIP_AUDIO_BODY = (38, 58, 72)
CLIP_AUDIO_HEAD = (91, 135, 168)

FONT_REG = "C:/Windows/Fonts/segoeui.ttf"
FONT_BOLD = "C:/Windows/Fonts/segoeuib.ttf"
FONT_MONO = "C:/Windows/Fonts/consola.ttf"


def fnt(size, bold=False, mono=False):
    path = FONT_MONO if mono else (FONT_BOLD if bold else FONT_REG)
    return ImageFont.truetype(path, size)


def draw_chevron_down(draw, cx, cy, color):
    draw.polygon([(cx - 4, cy - 2), (cx + 4, cy - 2), (cx, cy + 3)], fill=color)


def draw_chevron_right(draw, cx, cy, color):
    draw.polygon([(cx - 2, cy - 4), (cx + 3, cy), (cx - 2, cy + 4)], fill=color)


def draw_studio_shell(img, w, h):
    draw = ImageDraw.Draw(img)
    draw.rectangle([0, 0, w, h], fill=APP_BG)

    tb_h = 36
    draw.rectangle([0, 0, w, tb_h], fill=STRIP)
    draw.line([(0, tb_h), (w, tb_h)], fill=SEPARATOR, width=1)
    draw.text((14, tb_h // 2), "Menu", font=fnt(12), fill=TEXT_MUTED, anchor="lm")

    picker_x0 = 260 if w < 1400 else 420
    picker_x1 = min(w - 420, picker_x0 + 410)
    draw.rounded_rectangle([picker_x0, 5, picker_x1, 31], radius=5, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.text(
        (picker_x0 + 14, tb_h // 2),
        "L'énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile",
        font=fnt(12, bold=True),
        fill=TEXT,
        anchor="lm",
    )
    draw_chevron_down(draw, picker_x1 - 14, tb_h // 2, TEXT_MUTED)

    exp_x1 = w - 80
    exp_x0 = exp_x1 - 142
    draw.rounded_rectangle([exp_x0, 5, exp_x1, 31], radius=5, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.text(((exp_x0 + exp_x1) // 2, tb_h // 2), "Exporter la timeline", font=fnt(11), fill=TEXT_MUTED, anchor="mm")
    draw.text((exp_x0 - 82, tb_h // 2), "Enregistré", font=fnt(11), fill=STATUS_SUCCESS, anchor="lm")
    draw.text((exp_x0 - 170, tb_h // 2), "Copilote 17", font=fnt(11), fill=TEXT_MUTED, anchor="lm")

    sb_w = 196
    draw.rectangle([0, tb_h + 1, sb_w, h], fill=SIDEBAR_BG)
    draw.line([(sb_w, tb_h + 1), (sb_w, h)], fill=SEPARATOR, width=1)

    draw.text((14, 54), "Track Content", font=fnt(13, bold=True), fill=TEXT, anchor="lm")
    draw.rounded_rectangle([12, 74, sb_w - 12, 102], radius=5, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.text((sb_w // 2, 88), "+ Nouveau projet / montage", font=fnt(11), fill=TEXT, anchor="mm")

    for idx in range(3):
        cx0 = 14 + idx * 58
        draw.rounded_rectangle([cx0, 110, cx0 + 52, 134], radius=5, fill=PANEL_RAISED, outline=SEPARATOR)

    draw.text((14, 156), "VUES DU STUDIO", font=fnt(10, bold=True), fill=TEXT_DISABLED, anchor="lm")
    views = [
        "Montage vidéo",
        "Comparaison",
        "Timeline",
        "Texte",
        "Audio",
        "Visuels",
        "Rythme",
        "Code & Artefacts",
        "Frame sélectionnée",
        "Lecteur vidéo",
    ]
    y = 178
    for v in views:
        is_active = v == "Visuels"
        if is_active:
            draw.rounded_rectangle([8, y - 12, sb_w - 8, y + 12], radius=5, fill=ROW_SELECTED, outline=ACCENT)
        draw.text((28, y), v, font=fnt(12, bold=is_active), fill=TEXT if is_active else TEXT_MUTED, anchor="lm")
        y += 27

    draw_chevron_down(draw, 18, y + 14, TEXT_MUTED)
    draw.text((28, y + 14), "Projets", font=fnt(11, bold=True), fill=TEXT_MUTED, anchor="lm")
    draw.text((140, y + 14), "15 projets", font=fnt(10), fill=TEXT_DISABLED, anchor="lm")
    draw.rounded_rectangle([8, h - 36, sb_w - 8, h - 10], radius=5, fill=ROW_SELECTED, outline=ACCENT)
    draw.text((18, h - 23), "00000016 L'énigme d...", font=fnt(11, bold=True), fill=TEXT, anchor="lm")

    return (sb_w + 1, tb_h + 1, w, h)


def draw_landscape_thumb(draw, rect, variant=0):
    x0, y0, x1, y1 = rect
    draw.rectangle([x0, y0, x1, y1], fill=(28, 42, 54))
    w = x1 - x0
    h = y1 - y0
    if variant == 0:
        # Aerial green mountain valley
        draw.rectangle([x0, y0, x1, y0 + int(h * 0.45)], fill=(76, 118, 156))
        draw.polygon([(x0, y1), (x0, y0 + int(h * 0.35)), (x0 + int(w * 0.45), y0 + int(h * 0.55)), (x1, y0 + int(h * 0.25)), (x1, y1)], fill=(45, 92, 58))
        draw.polygon([(x0 + int(w * 0.3), y1), (x0 + int(w * 0.48), y0 + int(h * 0.48)), (x0 + int(w * 0.62), y1)], fill=(65, 112, 138))
    elif variant == 1:
        # Forest scene markers
        draw.rectangle([x0, y0, x1, y1], fill=(78, 68, 54))
        for mx, my in [(0.2, 0.3), (0.45, 0.55), (0.7, 0.35), (0.35, 0.7), (0.65, 0.72)]:
            px, py = x0 + int(w * mx), y0 + int(h * my)
            draw.rectangle([px, py, px + 18, py + 12], fill=(215, 220, 224), outline=(40, 40, 40))
    else:
        # Forest treeline
        draw.rectangle([x0, y0, x1, y0 + int(h * 0.5)], fill=(120, 152, 185))
        draw.polygon([(x0, y1), (x0, y0 + int(h * 0.42)), (x0 + int(w * 0.55), y0 + int(h * 0.62)), (x1, y0 + int(h * 0.38)), (x1, y1)], fill=(38, 72, 48))


def draw_gallery_column(draw, rect, compact=False):
    x0, y0, x1, y1 = rect
    w = x1 - x0
    draw.rounded_rectangle(rect, radius=6, fill=PANEL, outline=SEPARATOR)
    pad = 10
    ix0, ix1 = x0 + pad, x1 - pad
    cy = y0 + 10

    # Header + filters
    draw.text((ix0, cy + 10), "Galerie visuelle", font=fnt(13, bold=True), fill=TEXT, anchor="lm")
    draw.text((ix0 + 114, cy + 10), "34 visuels", font=fnt(10), fill=TEXT_MUTED, anchor="lm")
    cy += 26

    filters = ["Tout 34", "Médias 26", "Réf. web 8", "Agent 32", "Mes médias 2"]
    fx = ix0
    for idx, flt in enumerate(filters):
        fw = int(draw.textlength(flt, font=fnt(10))) + 12
        if fx + fw > ix1:
            cy += 22
            fx = ix0
        if idx == 0:
            draw.rounded_rectangle([fx, cy, fx + fw, cy + 18], radius=4, fill=ROW_SELECTED, outline=ACCENT)
        draw.text((fx + 6, cy + 9), flt, font=fnt(10), fill=TEXT if idx == 0 else TEXT_MUTED, anchor="lm")
        fx += fw + 6
    if not compact and fx + 120 <= ix1:
        draw.rounded_rectangle([ix1 - 125, cy, ix1, cy + 19], radius=4, fill=INPUT_BG, outline=SEPARATOR)
        draw.text((ix1 - 118, cy + 9), "Rechercher…", font=fnt(10), fill=TEXT_DISABLED, anchor="lm")
        cy += 25
    else:
        cy += 24
        draw.rounded_rectangle([ix0, cy, ix1, cy + 20], radius=4, fill=INPUT_BG, outline=SEPARATOR)
        draw.text((ix0 + 8, cy + 10), "Rechercher…", font=fnt(10), fill=TEXT_DISABLED, anchor="lm")
        cy += 26

    # Compact import strip (replaces oversized grid tile)
    strip_h = 54 if compact else 34
    draw.rounded_rectangle([ix0, cy, ix1, cy + strip_h], radius=5, fill=PANEL_RAISED, outline=ACCENT)
    if not compact:
        draw.text((ix0 + 10, cy + 17), "+ Glisser un fichier (JPG·PNG·MP4·SVG)", font=fnt(10, bold=True), fill=TEXT, anchor="lm")
        btn_w = 112
        url_x1 = ix1 - btn_w - 12
        url_x0 = max(ix0 + 225, url_x1 - 170)
        draw.rounded_rectangle([url_x0, cy + 6, url_x1, cy + 28], radius=4, fill=INPUT_BG, outline=SEPARATOR)
        draw.text((url_x0 + 8, cy + 17), "https://…", font=fnt(10), fill=TEXT_DISABLED, anchor="lm")
        draw.rounded_rectangle([url_x1 + 6, cy + 6, ix1 - 6, cy + 28], radius=4, fill=PANEL, outline=SEPARATOR)
        draw.text(((url_x1 + 6 + ix1 - 6) // 2, cy + 17), "Ajouter la réf.", font=fnt(10), fill=TEXT, anchor="mm")
    else:
        draw.text((ix0 + 8, cy + 13), "+ Glisser un fichier (JPG · PNG · MP4 · SVG)", font=fnt(10, bold=True), fill=TEXT, anchor="lm")
        draw.rounded_rectangle([ix0 + 8, cy + 26, ix1 - 92, cy + 47], radius=4, fill=INPUT_BG, outline=SEPARATOR)
        draw.text((ix0 + 14, cy + 36), "https://…", font=fnt(10), fill=TEXT_DISABLED, anchor="lm")
        draw.rounded_rectangle([ix1 - 86, cy + 26, ix1 - 8, cy + 47], radius=4, fill=PANEL, outline=SEPARATOR)
        draw.text((ix1 - 47, cy + 36), "Ajouter", font=fnt(10), fill=TEXT, anchor="mm")
    cy += strip_h + 10

    # Cards grid: 2 columns when wide, 1 column when compact
    cols = 1 if compact else 2
    grid_w = ix1 - ix0 - 10
    gap = 10
    card_w = (grid_w - gap * (cols - 1)) // cols
    thumb_h = int(card_w * 9 / 16)
    card_h = thumb_h + 74

    cards = [
        ("Vallée forestière Haute-Savoie (ouverture)", "Agent · Recommandé", "Pixabay · 12.7 s · Média local", True, 0),
        ("Combe d'Ire @ Chevaline", "Agent · Recommandé", "Wikimedia Commons · Média local", False, 1),
        ("Route forestière boisée en montée", "Agent · Recommandé", "Pexels · 8.4 s · Média local", False, 2),
        ("Forêt dense alpine (plan moyen)", "Agent · Alternative", "Pexels · 6.2 s · Média local", False, 2),
    ]

    for idx, (title, badge, meta, selected, var) in enumerate(cards):
        col = idx % cols
        row = idx // cols
        cx0 = ix0 + col * (card_w + gap)
        cy0 = cy + row * (card_h + gap)
        if cy0 + 48 > y1 - 8:
            break
        cy1 = min(cy0 + card_h, y1 - 8)
        outline = ACCENT if selected else SEPARATOR
        bg = ROW_SELECTED if selected else PANEL_RAISED
        draw.rounded_rectangle([cx0, cy0, cx0 + card_w, cy1], radius=6, fill=bg, outline=outline)
        th_y1 = min(cy0 + 4 + thumb_h, cy1 - 4)
        if th_y1 > cy0 + 24:
            draw_landscape_thumb(draw, (cx0 + 4, cy0 + 4, cx0 + card_w - 4, th_y1), variant=var)
            draw.rounded_rectangle([cx0 + 10, cy0 + 10, cx0 + 52, cy0 + 26], radius=4, fill=(14, 18, 22))
            draw.polygon([(cx0 + 16, cy0 + 14), (cx0 + 16, cy0 + 22), (cx0 + 22, cy0 + 18)], fill=TEXT)
            draw.text((cx0 + 26, cy0 + 18), "vidéo", font=fnt(9), fill=TEXT, anchor="lm")
        if cy1 - th_y1 >= 52:
            draw.text((cx0 + 8, th_y1 + 12), title[:34] + ("…" if len(title) > 34 else ""), font=fnt(10, bold=True), fill=TEXT, anchor="lm")
            draw.text((cx0 + 8, th_y1 + 27), badge, font=fnt(9), fill=ACCENT, anchor="lm")
            draw.text((cx0 + 8, th_y1 + 41), meta, font=fnt(9), fill=TEXT_MUTED, anchor="lm")
            if cy1 - th_y1 >= 68:
                draw.rounded_rectangle([cx0 + 8, cy1 - 24, cx0 + card_w - 8, cy1 - 6], radius=4, fill=PANEL, outline=SEPARATOR)
                draw.text((cx0 + card_w // 2, cy1 - 15), "Placer sur la timeline", font=fnt(9), fill=TEXT, anchor="mm")

    # Scrollbar hint
    draw.rounded_rectangle([x1 - 8, y0 + 86, x1 - 4, y1 - 14], radius=2, fill=SEPARATOR)


def draw_player_column(draw, rect, compact=False):
    x0, y0, x1, y1 = rect
    draw.rounded_rectangle(rect, radius=6, fill=PANEL, outline=SEPARATOR)
    pad = 10
    ix0, ix1 = x0 + pad, x1 - pad

    # Preview header row (matches editing_studio_composition_ui::preview_panel)
    draw.text((ix0, y0 + 20), "Pilote Acte 1 — Chevaline" if not compact else "Pilote Acte 1", font=fnt(12, bold=True), fill=TEXT, anchor="lm")
    draw.rounded_rectangle([ix1 - 94, y0 + 10, ix1 - 44, y0 + 30], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.text((ix1 - 69, y0 + 20), "16:9", font=fnt(10), fill=TEXT, anchor="mm")
    draw.text((ix1 - 170, y0 + 20), "1920 × 1080", font=fnt(10, mono=True), fill=TEXT_MUTED, anchor="lm")
    draw.rounded_rectangle([ix1 - 38, y0 + 10, ix1 - 4, y0 + 30], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.rectangle([ix1 - 26, y0 + 16, ix1 - 16, y0 + 24], outline=TEXT_MUTED, width=1)

    # 16:9 Video canvas maximizing available column width & height
    avail_w = ix1 - ix0
    avail_h = (y1 - 48) - (y0 + 42)
    vid_w = min(avail_w, int(avail_h * 16 / 9))
    vid_h = int(vid_w * 9 / 16)
    vx0 = ix0 + (avail_w - vid_w) // 2
    vy0 = y0 + 42 + (avail_h - vid_h) // 2
    vx1 = vx0 + vid_w
    vy1 = vy0 + vid_h

    draw.rectangle([vx0, vy0, vx1, vy1], fill=PLAYER_BG, outline=SEPARATOR)
    # Render active preview visual inside 16:9 frame so clarity gain is obvious
    draw_landscape_thumb(draw, (vx0 + 2, vy0 + 2, vx1 - 2, vy1 - 2), variant=0)
    draw.rounded_rectangle([vx0 + 14, vy1 - 40, vx1 - 14, vy1 - 12], radius=4, fill=(17, 19, 21))
    draw.text(((vx0 + vx1) // 2, vy1 - 26), "5 septembre 2012, Haute-Savoie — Combe d'Ire", font=fnt(11, bold=True), fill=TEXT, anchor="mm")

    # Transport bar at bottom of player panel
    ty = y1 - 24
    draw.line([(ix0, y1 - 44), (ix1, y1 - 44)], fill=SEPARATOR, width=1)
    draw.text((ix0, ty), "00:00.000 / 15:42.869", font=fnt(11, mono=True), fill=ACCENT, anchor="lm")
    cx = (ix0 + ix1) // 2 + (30 if compact else 20)
    draw.rounded_rectangle([cx - 32, ty - 12, cx - 4, ty + 12], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.polygon([(cx - 21, ty - 5), (cx - 21, ty + 5), (cx - 12, ty)], fill=TEXT)
    draw.rounded_rectangle([cx + 4, ty - 12, cx + 32, ty + 12], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.rectangle([cx + 14, ty - 4, cx + 22, ty + 4], fill=TEXT_MUTED)
    if not compact:
        draw.rounded_rectangle([ix1 - 68, ty - 12, ix1, ty + 12], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
        draw.text((ix1 - 34, ty), "Boucle", font=fnt(10), fill=TEXT_MUTED, anchor="mm")


def draw_inspector_column(draw, rect, compact=False):
    x0, y0, x1, y1 = rect
    draw.rounded_rectangle(rect, radius=6, fill=PANEL, outline=SEPARATOR)
    pad = 12
    ix0, ix1 = x0 + pad, x1 - pad
    cy = y0 + 14

    # 1. Details du visuel + primary actions
    draw.text((ix0, cy + 6), "Détails du visuel", font=fnt(13, bold=True), fill=TEXT, anchor="lm")
    draw.text((ix1, cy + 6), "Vidéo locale", font=fnt(10), fill=ACCENT, anchor="rm")
    cy += 24
    draw.text((ix0, cy + 4), "Vallée forestière Haute-Savoie (ouverture)", font=fnt(11, bold=True), fill=TEXT, anchor="lm")
    cy += 18
    draw.text((ix0, cy + 4), "Agent · Recommandé  |  transfert reçu · fiche figée", font=fnt(10), fill=ACCENT, anchor="lm")
    cy += 22

    # Primary CTA button
    draw.rounded_rectangle([ix0, cy, ix1, cy + 26], radius=4, fill=ROW_SELECTED, outline=ACCENT)
    draw.text(((ix0 + ix1) // 2, cy + 13), "+ Placer sur la timeline (Visuels · Recherche)", font=fnt(10, bold=True), fill=ACCENT, anchor="mm")
    cy += 34
    draw.line([(ix0, cy), (ix1, cy)], fill=SEPARATOR, width=1)
    cy += 10

    # 2. Inspecteur narratif + Passage lié
    draw.text((ix0, cy + 6), "Inspecteur narratif", font=fnt(12, bold=True), fill=TEXT, anchor="lm")
    cy += 22
    draw.text((ix0, cy + 4), "Passage lié", font=fnt(10, bold=True), fill=TEXT, anchor="lm")
    draw.text((ix0 + 78, cy + 4), "00:00.000 – 00:04.800 · confirmé", font=fnt(10), fill=TEXT_MUTED, anchor="lm")
    cy += 18

    passage_lines = (
        [
            "5 septembre 2012, Haute-Savoie. Au bout de la",
            "route forestière de la Combe d'Ire...",
        ]
        if compact
        else [
            "5 septembre 2012, Haute-Savoie. Au bout de la route",
            "forestière de la Combe d'Ire, le silence retombe.",
        ]
    )
    for line in passage_lines:
        draw.text((ix0, cy + 5), line, font=fnt(10), fill=TEXT, anchor="lm")
        cy += 16
    cy += 4

    draw.rounded_rectangle([ix0, cy, ix0 + 205, cy + 23], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.text((ix0 + 102, cy + 11), "Créer un plan depuis ce passage", font=fnt(10), fill=TEXT, anchor="mm")
    cy += 31

    # 3. Single deduplicated Pourquoi ce visuel + Source
    draw.text((ix0, cy + 5), "Pourquoi ce visuel", font=fnt(10, bold=True), fill=TEXT, anchor="lm")
    cy += 17
    why_lines = (
        ["Plan d'ouverture aérien sur la vallée", "boisée de la Combe d'Ire."]
        if compact
        else ["Plan d'ouverture aérien sur la vallée boisée de la Combe d'Ire."]
    )
    for line in why_lines:
        draw.text((ix0, cy + 5), line, font=fnt(10), fill=TEXT, anchor="lm")
        cy += 16
    draw.text((ix0, cy + 5), "Source · https://pixabay.com/videos/id-305242/", font=fnt(10), fill=TEXT_MUTED, anchor="lm")
    cy += 22
    draw.line([(ix0, cy), (ix1, cy)], fill=SEPARATOR, width=1)
    cy += 10

    # 4. Aperçu vidéo local (now completely visible above the fold!)
    draw.text((ix0, cy + 5), "Aperçu vidéo local", font=fnt(11, bold=True), fill=TEXT, anchor="lm")
    draw.text((ix1, cy + 5), "12.7 s · 1920×1080", font=fnt(10), fill=TEXT_MUTED, anchor="rm")
    cy += 18
    prev_w = min(ix1 - ix0, 260 if compact else 320)
    prev_h = min(int(prev_w * 9 / 16), max(78, y1 - cy - 92))
    if prev_h >= 64:
        draw_landscape_thumb(draw, (ix0, cy, ix0 + prev_w, cy + prev_h), variant=0)
        draw.rounded_rectangle([ix0 + 8, cy + prev_h - 24, ix0 + 68, cy + prev_h - 6], radius=4, fill=(17, 19, 21))
        draw.polygon([(ix0 + 16, cy + prev_h - 19), (ix0 + 16, cy + prev_h - 11), (ix0 + 22, cy + prev_h - 15)], fill=TEXT)
        draw.text((ix0 + 27, cy + prev_h - 15), "Lire", font=fnt(9, bold=True), fill=TEXT, anchor="lm")
        cy += prev_h + 10

    # 5. Collapsing section: Fiche détaillée & droits
    if cy + 32 < y1 - 8:
        draw.rounded_rectangle([ix0, cy, ix1, cy + 26], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
        draw_chevron_right(draw, ix0 + 12, cy + 13, TEXT_MUTED)
        draw.text((ix0 + 24, cy + 13), "Fiche détaillée & droits (Auteur · Licence · Passages)", font=fnt(10, bold=True), fill=TEXT, anchor="lm")
        cy += 34

    if cy + 26 < y1 - 8:
        draw.rounded_rectangle([ix0, cy, ix1, cy + 24], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
        draw.text((ix0 + 10, cy + 12), "Transfert vers le montage · Cible : Pilote Acte 1", font=fnt(10), fill=TEXT_MUTED, anchor="lm")

    draw.rounded_rectangle([x1 - 8, y0 + 14, x1 - 4, y1 - 14], radius=2, fill=SEPARATOR)


def draw_timeline_chassis(draw, rect):
    x0, y0, x1, y1 = rect
    draw.rectangle(rect, fill=PANEL)
    draw.line([(x0, y0), (x1, y0)], fill=SEPARATOR, width=1)
    draw.rounded_rectangle([(x0 + x1) // 2 - 24, y0 + 2, (x0 + x1) // 2 + 24, y0 + 5], radius=2, fill=TEXT_DISABLED)

    # Chronology tabs
    ty = y0 + 18
    tabs = ["Chronologie 01", "Chronologie 02", "Chronologie 03", "Pilote Acte 1 — Chevaline (Script->..."]
    tx = x0 + 12
    for i, t in enumerate(tabs):
        tw = int(draw.textlength(t, font=fnt(11, bold=(i == 3)))) + 18
        if tx + tw > x1 - 20:
            break
        if i == 3:
            draw.rounded_rectangle([tx, ty - 10, tx + tw, ty + 10], radius=4, fill=PANEL_RAISED, outline=ACCENT)
        draw.text((tx + 9, ty), t, font=fnt(11, bold=(i == 3)), fill=TEXT if i == 3 else TEXT_MUTED, anchor="lm")
        tx += tw + 6

    # Toolbar
    tby = y0 + 42
    draw.line([(x0, tby - 12), (x1, tby - 12)], fill=SEPARATOR, width=1)
    draw.rounded_rectangle([x0 + 12, tby - 8, x0 + 210, tby + 10], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.text((x0 + 111, tby + 1), "0 plan validé éligible", font=fnt(10), fill=TEXT_MUTED, anchor="mm")
    draw.text((x1 - 110, tby + 1), "Zoom timeline", font=fnt(10), fill=TEXT_MUTED, anchor="rm")

    # Ruler + rows
    ry = y0 + 62
    hdr_w = 186 if (x1 - x0) < 1150 else 220
    draw.line([(x0, ry), (x1, ry)], fill=GRID, width=1)
    draw.line([(x0 + hdr_w, ry), (x0 + hdr_w, y1)], fill=SEPARATOR, width=1)
    for idx in range(6):
        tx = x0 + hdr_w + 10 + idx * 140
        if tx < x1 - 40:
            draw.text((tx, ry + 10), f"00:{idx * 20:02d}.000", font=fnt(9, mono=True), fill=TEXT_MUTED, anchor="lm")

    rows = [
        ("Script / Passages", CLIP_TEXT_HEAD, CLIP_TEXT_BODY),
        ("Voix · Waveform", WARNING, CLIP_AUDIO_BODY),
        ("Visuels · Recherche (V1)", ACCENT, CLIP_IMAGE_BODY),
        ("Montage · Pilote Acte 1", CLIP_IMAGE_HEAD, CANVAS),
    ]
    cy = ry + 22
    rh = max(32, (y1 - cy - 6) // len(rows))
    for name, acc, body in rows:
        draw.rectangle([x0, cy, x0 + hdr_w - 1, cy + rh], fill=PANEL)
        draw.rectangle([x0, cy, x0 + 4, cy + rh], fill=acc)
        draw.rectangle([x0 + hdr_w + 1, cy, x1, cy + rh], fill=CANVAS)
        draw.line([(x0, cy + rh), (x1, cy + rh)], fill=GRID, width=1)
        draw.text((x0 + 12, cy + rh // 2), name, font=fnt(10, bold=True), fill=TEXT, anchor="lm")
        for b in range(5):
            bx = x0 + hdr_w + 12 + b * 95
            if bx + 80 < x1 - 10:
                draw.rounded_rectangle([bx, cy + 5, bx + 84, cy + rh - 5], radius=4, fill=body, outline=acc)
        cy += rh


def render_mockup(filename, w, h, compact=False):
    img = Image.new("RGB", (w, h), APP_BG)
    cx0, cy0, cx1, cy1 = draw_studio_shell(img, w, h)
    draw = ImageDraw.Draw(img)

    # Top view bar (Visuels | Script & Passages | Skills ...)
    bar_y = cy0 + 18
    tabs = [("Visuels", True), ("Script & Passages", False), ("Skills", False)]
    tx = cx0 + 12
    for label, active in tabs:
        tw = int(draw.textlength(label, font=fnt(11, bold=active))) + 14
        if active:
            draw.rounded_rectangle([tx, bar_y - 10, tx + tw, bar_y + 10], radius=4, fill=ROW_SELECTED, outline=ACCENT)
        draw.text((tx + 7, bar_y), label, font=fnt(11, bold=active), fill=ACCENT if active else TEXT_MUTED, anchor="lm")
        tx += tw + 8

    if not compact:
        draw.text((tx + 8, bar_y), "45 propositions · 22 placements · 50 à illustrer", font=fnt(10), fill=TEXT_MUTED, anchor="lm")
        draw.text((tx + 280, bar_y), "Contrôle qualité : 2 erreur(s)", font=fnt(10), fill=ERROR, anchor="lm")
    draw.rounded_rectangle([cx1 - 190, bar_y - 11, cx1 - 12, bar_y + 11], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.text((cx1 - 101, bar_y), "Importer depuis un montage…", font=fnt(10), fill=TEXT, anchor="mm")

    top_y0 = cy0 + 36
    timeline_h = 240 if compact else 300
    top_y1 = cy1 - timeline_h - 6
    avail_w = (cx1 - cx0) - 16
    gal_w = int(avail_w * (0.34 if compact else 0.36))
    ins_w = int(avail_w * 0.30)
    pre_w = avail_w - gal_w - ins_w - 16

    x_gal0 = cx0 + 8
    x_gal1 = x_gal0 + gal_w
    x_sp1 = x_gal1 + 4
    x_pre0 = x_sp1 + 4
    x_pre1 = x_pre0 + pre_w
    x_sp2 = x_pre1 + 4
    x_ins0 = x_sp2 + 4
    x_ins1 = x_ins0 + ins_w

    draw_gallery_column(draw, (x_gal0, top_y0, x_gal1, top_y1), compact=compact)
    draw.line([(x_sp1, top_y0 + 4), (x_sp1, top_y1 - 4)], fill=SEPARATOR, width=2)
    draw_player_column(draw, (x_pre0, top_y0, x_pre1, top_y1), compact=compact)
    draw.line([(x_sp2, top_y0 + 4), (x_sp2, top_y1 - 4)], fill=SEPARATOR, width=2)
    draw_inspector_column(draw, (x_ins0, top_y0, x_ins1, top_y1), compact=compact)

    draw_timeline_chassis(draw, (cx0, cy1 - timeline_h, cx1, cy1))

    out = OUT_DIR / filename
    img.save(out)
    print("Saved", out)


def render_comparison():
    w, h = 1920, 700
    img = Image.new("RGB", (w, h), APP_BG)
    draw = ImageDraw.Draw(img)

    draw.text((24, 24), "Comparaison Avant / Après — Vue Visuels (zone supérieure)", font=fnt(18, bold=True), fill=TEXT, anchor="lm")
    draw.text(
        (24, 50),
        "À gauche : 2 colonnes figées à 380 px (lecteur minuscule + inspecteur écrasé avec doublons)   |   À droite : 3 colonnes redimensionnables pleine hauteur",
        font=fnt(12),
        fill=TEXT_MUTED,
        anchor="lm",
    )

    panel_w = 924
    panel_h = 560
    y0 = 84

    # Left: baseline user screenshot cropped to studio area
    cap = Image.open(USER_CAPTURE).convert("RGB")
    cw, ch = cap.size
    crop = cap.crop((0, 0, cw, int(ch * 0.94))).resize((panel_w, panel_h), Image.Resampling.LANCZOS)
    img.paste(crop, (24, y0))
    draw.rectangle([24, y0, 24 + panel_w, y0 + panel_h], outline=WARNING, width=2)
    draw.text((24, y0 + panel_h + 18), "AVANT : Colonne droite figée à 380 px · Lecteur et Inspecteur empilés se détruisent mutuellement", font=fnt(12, bold=True), fill=WARNING, anchor="lm")

    # Right: new 3-column mockup
    prop = Image.open(OUT_DIR / "proposal-visuels-3columns-1920x1028.png").convert("RGB")
    prop_r = prop.resize((panel_w, panel_h), Image.Resampling.LANCZOS)
    rx = 24 + panel_w + 24
    img.paste(prop_r, (rx, y0))
    draw.rectangle([rx, y0, rx + panel_w, y0 + panel_h], outline=ACCENT, width=2)
    draw.text((rx, y0 + panel_h + 18), "APRÈS : Galerie (2 col + barre import) | Lecteur 16:9 centré | Inspecteur pleine hauteur dédupliqué", font=fnt(12, bold=True), fill=ACCENT, anchor="lm")

    out = OUT_DIR / "comparison-before-after-visuels.png"
    img.save(out)
    print("Saved", out)


def main():
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    render_mockup("proposal-visuels-3columns-1920x1028.png", 1920, 1028, compact=False)
    render_mockup("proposal-visuels-3columns-1280x820.png", 1280, 820, compact=True)
    render_comparison()


if __name__ == "__main__":
    main()
