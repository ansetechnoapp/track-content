from pathlib import Path
import sys

from PIL import Image, ImageDraw, ImageFont


OUT = Path(__file__).parent
FONT_DIR = Path("C:/Windows/Fonts")
BG = "#f3f6f2"
PANEL = "#ffffff"
PANEL_ALT = "#f7f9f7"
LINE = "#d9dfdc"
INK = "#17231f"
MUTED = "#6b7873"
SUBTLE = "#98a39e"
GREEN = "#258873"
GREEN_SOFT = "#e0f2eb"
DARK = "#11191c"
GOLD = "#d7a24d"
RED = "#cc6458"
BLUE = "#5688dc"


def font(size, bold=False):
    name = "seguisb.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(str(FONT_DIR / name), size)


def label(d, x, y, value, size=13, fill=INK, bold=False, anchor=None):
    d.text((x, y), value, font=font(size, bold), fill=fill, anchor=anchor)


def box(d, xy, radius=7, fill=PANEL, outline=LINE, width=1):
    d.rounded_rectangle(xy, radius=radius, fill=fill, outline=outline, width=width)


def pill(d, x, y, value, active=False, width=None, color=None):
    f = font(12, active)
    tw = d.textbbox((0, 0), value, font=f)[2]
    width = width or tw + 22
    box(d, (x, y, x + width, y + 27), 6, GREEN_SOFT if active else PANEL_ALT,
        GREEN_SOFT if active else LINE)
    label(d, x + 11, y + 6, value, 12, color or (GREEN if active else MUTED), active)
    return width


def button(d, x, y, value, primary=False, width=None, h=30):
    f = font(12, primary)
    tw = d.textbbox((0, 0), value, font=f)[2]
    width = width or tw + 24
    box(d, (x, y, x + width, y + h), 5, GREEN if primary else PANEL,
        GREEN if primary else LINE)
    label(d, x + (width - tw) / 2, y + (h - 15) / 2, value, 12,
          "#ffffff" if primary else INK, primary)
    return width


def draw_shell(d, w, h):
    d.rectangle((0, 0, w, 30), fill="#f8faf8")
    for x, value, width in [(12, "Fichier", 64), (82, "Modifier", 70), (158, "Affichage", 78), (242, "Aide", 55)]:
        box(d, (x, 4, x + width, 26), 4, "#f0f3f1", LINE)
        label(d, x + 8, 8, value, 11, MUTED)
    label(d, 328, 8, "⌂   Accueil agents     Projets     Nouvelle production", 12, MUTED)
    box(d, (770, 3, 950, 27), 5, GREEN_SOFT, "#c7e2d7")
    label(d, 783, 8, "▶   Studio de montage     ×", 12, GREEN, True)
    d.line((0, 30, w, 30), fill=LINE)
    d.rectangle((0, 31, w, 137), fill=BG)
    label(d, 20, 48, "Studio de montage", 23, INK, True)
    label(d, 20, 80, "Espace de travail · proposition visuelle avant animation", 12, MUTED)
    label(d, max(360, w * .225), 45, "PROJET ACTIF", 9, MUTED, True)
    box(d, (max(360, w * .225), 62, max(600, w * .225) + 310, 97), 5, PANEL, LINE)
    label(d, max(374, w * .225 + 14), 73, "La discipline bat la motivation   ▾", 13, INK)
    button(d, w - 235, 63, "Valider la planche", True, 137)
    label(d, w - 90, 71, "⠿", 19, GREEN)
    d.line((0, 137, w, 137), fill=LINE)


def frame_art(d, xy, variant=0, annotation=None, compact=False):
    x0, y0, x1, y1 = xy
    w, h = x1 - x0, y1 - y0
    palettes = [("#101c27", "#293d47", "#d59a4b"), ("#182421", "#346553", "#d1ad6e"), ("#201a24", "#684458", "#dbbb85")]
    base, accent, light = palettes[variant % len(palettes)]
    d.rounded_rectangle(xy, radius=6, fill=base, outline="#33444a", width=1)
    # Intentional editorial frame art: a dawn horizon, a runner silhouette and typography.
    d.polygon([(x0, y0 + h * .68), (x0 + w * .20, y0 + h * .58),
               (x0 + w * .40, y0 + h * .70), (x0 + w * .62, y0 + h * .56),
               (x1, y0 + h * .68), (x1, y1), (x0, y1)], fill=accent)
    d.polygon([(x0, y0 + h * .81), (x0 + w * .24, y0 + h * .71),
               (x0 + w * .48, y0 + h * .83), (x0 + w * .70, y0 + h * .72),
               (x1, y0 + h * .78), (x1, y1), (x0, y1)], fill="#11191d")
    d.ellipse((x0 + w * .76, y0 + h * .12, x0 + w * .88, y0 + h * .32), fill=light)
    # Runner silhouette, kept in a consistent safe area to support the headline.
    cx, cy = x0 + w * .66, y0 + h * .58
    d.ellipse((cx - w * .025, cy - h * .28, cx + w * .025, cy - h * .19), fill="#0d1417")
    d.line((cx, cy - h * .19, cx - w * .025, cy + h * .02), fill="#0d1417", width=max(3, int(w * .013)))
    d.line((cx - w * .02, cy - h * .12, cx - w * .10, cy - h * .02), fill="#0d1417", width=max(2, int(w * .01)))
    d.line((cx - w * .02, cy - h * .11, cx + w * .07, cy - h * .06), fill="#0d1417", width=max(2, int(w * .01)))
    d.line((cx - w * .025, cy + h * .015, cx - w * .11, cy + h * .12), fill="#0d1417", width=max(3, int(w * .012)))
    d.line((cx - w * .025, cy + h * .015, cx + w * .08, cy + h * .12), fill="#0d1417", width=max(3, int(w * .012)))
    if h >= 120:
        title_size = max(12, int(min(w, h) * (0.095 if compact else 0.088)))
        label(d, x0 + w * .075, y0 + h * .25, "LA DISCIPLINE", title_size, "#f6f2e8", True)
        label(d, x0 + w * .075, y0 + h * .25 + title_size * 1.25, "PRÉCÈDE", title_size, light, True)
        label(d, x0 + w * .075, y0 + h * .25 + title_size * 2.50, "LA MOTIVATION", title_size, "#f6f2e8", True)
    # Annotations are screen-space overlays, shown only to communicate the interaction.
    if annotation == "point":
        px, py = x0 + w * .56, y0 + h * .42
        d.ellipse((px - 11, py - 11, px + 11, py + 11), fill=RED, outline="#ffffff", width=2)
        label(d, px, py, "1", 11, "#ffffff", True, "mm")
    elif annotation == "region":
        d.rectangle((x0 + w * .05, y0 + h * .22, x0 + w * .50, y0 + h * .63), outline="#ff725f", width=3)
    if h >= 120:
        d.rounded_rectangle((x0 + 10, y0 + 9, x0 + min(w - 10, 210), y0 + 31), radius=4,
                            fill="#0c1417", outline="#39494d")
        label(d, x0 + 18, y0 + 14, "STYLEFRAME · VERSION 03", 9, "#d5e0da", True)


def draw_library(d, xy):
    x, y, w, h = xy
    box(d, (x, y, x + w, y + h), 8, PANEL, LINE)
    cx = x + 11
    for name, active, width in [("Compositions", True, 99), ("Assets", False, 53), ("Rendus", False, 55)]:
        pill(d, cx, y + 10, name, active, width)
        cx += width + 5
    box(d, (x + 12, y + 47, x + w - 12, y + 76), 4, PANEL_ALT, LINE)
    label(d, x + 22, y + 55, "Rechercher dans le projet…", 11, SUBTLE)
    label(d, x + 14, y + 91, "SÉQUENCES", 9, MUTED, True)
    entries = [("Ouverture", "00:08 · 3 frames", True), ("Le déclic", "00:14 · 2 frames", False), ("Rituel", "00:21 · 3 frames", False)]
    yy = y + 108
    for i, (name, meta, selected) in enumerate(entries):
        box(d, (x + 10, yy, x + w - 10, yy + 57), 5, GREEN_SOFT if selected else PANEL,
            GREEN if selected else LINE)
        frame_art(d, (x + 17, yy + 7, x + 69, yy + 48), i, compact=True)
        label(d, x + 78, yy + 11, name, 11, INK, selected)
        label(d, x + 78, yy + 31, meta, 9, MUTED)
        yy += 63
    button(d, x + 12, y + h - 39, "+ Nouvelle composition", False, w - 24, 26)


def draw_comments(d, xy, mode, compact=False):
    x, y, w, h = xy
    box(d, (x, y, x + w, y + h), 8, PANEL, LINE)
    label(d, x + 14, y + 14, "Commentaires de la frame", 16, INK, True)
    label(d, x + w - 34, y + 15, "2", 12, GREEN, True)
    d.line((x + 12, y + 42, x + w - 12, y + 42), fill=LINE)
    cx = x + 12
    for name, active, ww in [("Tous", mode == "board", 43), ("À corriger", mode == "annotate", 77),
                             ("En cours", False, 72), ("À vérifier", mode == "correction", 75)]:
        pill(d, cx, y + 52, name, active, ww)
        cx += ww + 4
        if cx + 65 > x + w:
            break
    if compact and mode == "annotate":
        yy = y + 85
        box(d, (x + 12, yy, x + w - 12, yy + 68), 6, PANEL_ALT, LINE)
        pill(d, x + 20, yy + 6, "Remarque", False, 72, BLUE)
        label(d, x + 100, yy + 9, "Le titre doit respirer autour du sujet.", 10, INK, True)
        label(d, x + 20, yy + 43, "Alex · V03 · zone de titre", 9, MUTED)
        label(d, x + 13, yy + 79, "NOUVEAU RETOUR · publié immédiatement", 9, MUTED, True)
        ty = yy + 95
        box(d, (x + 12, ty, x + w - 12, ty + 57), 5, PANEL, LINE)
        label(d, x + 20, ty + 7, "Corriger  ◉    Refaire  ○    Remarque  ○", 10, INK, True)
        label(d, x + 20, ty + 30, "Décris ce qui ne va pas sur cette frame…", 9, SUBTLE)
        label(d, x + 20, ty + 45, "Ancre : zone · révision V03", 8, GREEN)
        button(d, x + 12, ty + 65, "Texte", False, 51, 23)
        button(d, x + 68, ty + 65, "Point", False, 51, 23)
        button(d, x + 124, ty + 65, "Zone", True, 51, 23)
        button(d, x + w - 107, ty + 65, "Publier", True, 95, 23)
        return
    if mode == "correction":
        yy = y + 91
        box(d, (x + 12, yy, x + w - 12, yy + 100), 6, "#fffaf1", "#eadfc8")
        pill(d, x + 22, yy + 9, "À vérifier", True, 80, GOLD)
        label(d, x + 22, yy + 42, "Le titre manque d’espace", 12, INK, True)
        label(d, x + 22, yy + 61, "autour du sujet.", 12, INK)
        label(d, x + 22, yy + 81, "Agent : marge augmentée de 8 %", 10, MUTED)
        button(d, x + 13, yy + 111, "Ouvrir la comparaison", False, min(176, w - 26), 28)
        button(d, x + 13, yy + 146, "Accepter la correction", True, min(178, w - 26), 28)
        button(d, x + 13, yy + 181, "Demander une précision", False, min(178, w - 26), 28)
        label(d, x + 14, yy + 227, "VALIDATION HUMAINE REQUISE", 9, MUTED, True)
        return

    yy = y + 91
    box(d, (x + 12, yy, x + w - 12, yy + 101), 6, PANEL_ALT, LINE)
    pill(d, x + 21, yy + 8, "Remarque", False, 72, BLUE)
    label(d, x + 22, yy + 42, "Le titre est-il trop proche", 11, INK, True)
    label(d, x + 22, yy + 60, "du sujet ? Garder le sujet lisible.", 11, INK)
    label(d, x + 22, yy + 82, "Alex · il y a 2 min · V03", 9, MUTED)
    if mode == "annotate":
        label(d, x + 14, yy + 115, "NOUVEAU RETOUR · publié immédiatement", 9, MUTED, True)
        ty = yy + 132
        box(d, (x + 13, ty, x + w - 13, ty + 75), 5, PANEL, LINE)
        label(d, x + 22, ty + 9, "Corriger  ◉     Refaire  ○     Remarque  ○", 10, INK, True)
        label(d, x + 22, ty + 33, "Précise ce qui ne va pas sur cette frame…", 10, SUBTLE)
        label(d, x + 22, ty + 56, "Ancre : zone encadrée · version 03", 9, GREEN)
        cx = x + 13
        button(d, cx, ty + 83, "Texte", False, 53, 25)
        button(d, cx + 59, ty + 83, "Point", False, 55, 25)
        button(d, cx + 120, ty + 83, "Zone", True, 55, 25)
        button(d, x + w - 112, ty + 83, "Publier", True, 99, 25)
        label(d, x + 14, ty + 118, "Brouillon sauvegardé séparément", 9, MUTED)
    else:
        label(d, x + 14, yy + 120, "Demande corrective : En attente de prise en charge", 10, GOLD, True)
        label(d, x + 14, yy + 143, "La nouvelle image s’affichera en À vérifier.", 10, MUTED)
        button(d, x + 14, yy + 169, "Ajouter une remarque", False, min(170, w - 28), 27)


def draw_frame_detail(d, xy, mode):
    x, y, w, h = xy
    label(d, x, y, "LECTEUR VIDÉO", 9, MUTED, True)
    active = mode != "video"
    pill(d, x + 91, y - 7, "Frame sélectionnée", active, 133)
    pill(d, x + 230, y - 7, "Lecteur vidéo", not active, 105)
    label(d, x + w - 158, y, "Scène 01 · image 02 / 03", 9, MUTED)
    art_y = y + 28
    art_h = max(140, int(min(w * .51, h * .59)))
    art_w = max(220, min(w - 30, int(art_h * 16 / 9)))
    art_x = x + max(0, (w - art_w) // 2)
    if mode == "correction":
        half = (art_w - 8) // 2
        frame_art(d, (art_x, art_y, art_x + half, art_y + art_h), 0)
        frame_art(d, (art_x + half + 8, art_y, art_x + art_w, art_y + art_h), 1)
        pill(d, art_x + 8, art_y + 8, "AVANT · v02", False, 88)
        pill(d, art_x + half + 15, art_y + 8, "PROPOSITION · v03", True, 127)
        label(d, art_x + half + 4, art_y + art_h - 10, "Marge du titre +8 %", 10, "#ffffff", True)
    else:
        annot = "point" if mode == "annotate" else None
        frame_art(d, (art_x, art_y, art_x + art_w, art_y + art_h), 0, annot)
    desc_y = art_y + art_h + 11
    box(d, (x, desc_y, x + w, y + h), 6, PANEL, LINE)
    row = 18 if h < 400 else 22
    label(d, x + 12, desc_y + 8, "INTENTION", 8 if h < 400 else 9, GREEN, True)
    label(d, x + 83, desc_y + 7, "Montrer l’effort comme un choix quotidien, avant l’élan.", 10 if h < 400 else 11, INK)
    label(d, x + 12, desc_y + 8 + row, "CHOIX", 8 if h < 400 else 9, GREEN, True)
    label(d, x + 83, desc_y + 7 + row, "Aube froide + accent chaud : discipline et espoir.", 10 if h < 400 else 11, INK)
    label(d, x + 12, desc_y + 8 + row * 2, "MOUVEMENT", 8 if h < 400 else 9, GREEN, True)
    label(d, x + 83, desc_y + 7 + row * 2, "Le sujet démarre; raccord par match cut vers le rituel.", 10 if h < 400 else 11, INK)
    label(d, x + 12, desc_y + (8 + row * 3 if h >= 400 else 67), "v03 · publiée par l’agent · 12:42", 8 if h < 400 else 9, MUTED)


def draw_board(d, xy, compact=False):
    x, y, w, h = xy
    box(d, (x, y, x + w, y + h), 7, PANEL, LINE)
    label(d, x + 14, y + 11, "Timeline", 14, MUTED)
    pill(d, x + 84, y + 7, "Frames de conception", True, 151)
    label(d, x + 250, y + 14,
          f"3 scènes · 8 frames · {3 if compact else 6} visibles · planche v07", 10, MUTED)
    button(d, x + w - 195, y + 7, "＋ Ajouter une frame", False, 139, 27)
    label(d, x + w - 46, y + 14, "⋯", 17, MUTED)
    d.line((x + 12, y + 40, x + w - 12, y + 40), fill=LINE)
    gap = 9
    count = 3 if compact else 6
    cw = (w - 28 - gap * (count - 1)) // count
    card_y = y + 50
    card_h = h - 60
    cards = [("SCÈNE 01 · OUVERTURE", "L’éveil · v03", 0, True, "À vérifier"),
             ("SCÈNE 02 · LE DÉCLIC", "Le choix · v01", 1, False, "Proposition"),
             ("SCÈNE 03 · LE RITUEL", "Répéter · v02", 2, False, "Approuvée")]
    if not compact:
        cards = [("SCÈNE 01 · OUVERTURE", "L’éveil · v03", 0, True, "À vérifier"),
                 ("SCÈNE 01 · OUVERTURE", "Plan serré · v01", 1, False, "Remarque"),
                 ("SCÈNE 02 · LE DÉCLIC", "Le choix · v01", 1, False, "Proposition"),
                 ("SCÈNE 02 · LE DÉCLIC", "Premier geste · v01", 2, False, "Proposition"),
                 ("SCÈNE 03 · LE RITUEL", "Répéter · v02", 2, False, "Approuvée"),
                 ("SCÈNE 03 · LE RITUEL", "Dernière répétition · v01", 0, False, "Approuvée")]
    for i, (scene, title, variant, selected, status) in enumerate(cards):
        xx = x + 12 + i * (cw + gap)
        box(d, (xx, card_y, xx + cw, card_y + card_h), 5,
            GREEN_SOFT if selected else PANEL_ALT, GREEN if selected else LINE, 2 if selected else 1)
        art_h = min(int(cw * .56), max(58, card_h - 86))
        frame_art(d, (xx + 7, card_y + 7, xx + cw - 7, card_y + 7 + art_h), variant, compact=True)
        label(d, xx + 10, card_y + art_h + 15, scene, 8, MUTED, True)
        label(d, xx + 10, card_y + art_h + 29, title, 10, INK, True)
        color = GOLD if status == "À vérifier" else GREEN if status == "Approuvée" else BLUE
        label(d, xx + cw - 10, card_y + art_h + 30, status, 8, color, True, "ra")
        if card_h > art_h + 54:
            label(d, xx + 10, card_y + art_h + 46,
                  "L’aube installe l’effort; fondu vers le premier geste.", 8, MUTED)
    if compact:
        d.rounded_rectangle((x + 12, y + h - 5, x + w - 12, y + h - 3), radius=1, fill="#e3e9e5")
        d.rounded_rectangle((x + 12, y + h - 5, x + 12 + (w - 24) * .38, y + h - 3), radius=1, fill=GREEN)


def render(w, h, mode, name):
    im = Image.new("RGB", (w, h), BG)
    d = ImageDraw.Draw(im)
    draw_shell(d, w, h)
    content_y, bottom = 145, h - 10
    board_h = min(330, max(198, int(h * .31)))
    board_y = bottom - board_h
    main_h = board_y - content_y - 8
    compact = w < 1100
    left_w = 0 if compact else 274
    right_w = 386 if w >= 1600 else 344 if w >= 1100 else 374
    gap = 8
    left_x = 12
    main_x = 12 if compact else left_x + left_w + gap
    right_x = w - right_w - 12
    center_w = right_x - main_x - gap
    if not compact:
        draw_library(d, (left_x, content_y, left_w, main_h))
    draw_comments(d, (right_x, content_y, right_w, main_h), mode, compact)
    draw_frame_detail(d, (main_x + 9, content_y + 4, center_w - 18, main_h - 10), mode)
    draw_board(d, (8, board_y, w - 16, board_h), compact)
    im.save(OUT / name)


if __name__ == "__main__":
    render(1920, 1080, "board", "styleframes-board-1920x1080.png")
    render(1600, 1000, "annotate", "styleframes-annotation-1600x1000.png")
    render(1600, 1000, "correction", "styleframes-correction-1600x1000.png")
    render(980, 680, "annotate", "styleframes-compact-980x680.png")
