from pathlib import Path
from functools import lru_cache

from PIL import Image, ImageDraw, ImageFont


OUT = Path(__file__).parent
W, H = 1600, 1000
FONTS = Path("C:/Windows/Fonts")

BG = "#eef1ef"
PANEL = "#ffffff"
PANEL_ALT = "#f7f9f7"
LINE = "#d9dfdc"
TEXT = "#18221f"
MUTED = "#687571"
SUBTLE = "#91a09a"
ACCENT = "#168b70"
ACCENT_SOFT = "#d9eee7"
VIDEO = "#101416"
VIDEO_EDGE = "#293337"
TIMELINE = "#1b2225"
TIMELINE_ALT = "#20292d"
TRACK_LINE = "#354146"
BLUE = "#5688dc"
BLUE_SOFT = "#263c5c"
GOLD = "#e6b552"
RED = "#d9695f"
PURPLE = "#8972d9"


@lru_cache(maxsize=64)
def font(size, semibold=False):
    name = "seguisb.ttf" if semibold else "segoeui.ttf"
    return ImageFont.truetype(str(FONTS / name), size)


def text(d, xy, value, size=14, color=TEXT, bold=False, anchor=None):
    d.text(xy, value, font=font(size, bold), fill=color, anchor=anchor)


def rounded(d, box, radius=8, fill=PANEL, outline=None, width=1):
    d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def line(d, coords, fill=LINE, width=1):
    d.line(coords, fill=fill, width=width)


def pill(d, x, y, label, active=False, w=None, color=None):
    f = font(12, active)
    tw = d.textbbox((0, 0), label, font=f)[2]
    w = w or tw + 22
    rounded(d, (x, y, x + w, y + 26), 7, ACCENT_SOFT if active else PANEL_ALT, LINE if not active else ACCENT_SOFT)
    d.text((x + 11, y + 5), label, font=f, fill=color or (ACCENT if active else MUTED))
    return w


def button(d, x, y, label, primary=False, w=None, small=False):
    size = 12 if small else 13
    f = font(size, primary)
    tw = d.textbbox((0, 0), label, font=f)[2]
    w = w or tw + (24 if not small else 18)
    h = 28 if small else 32
    rounded(d, (x, y, x + w, y + h), 6, ACCENT if primary else PANEL, ACCENT if primary else LINE)
    d.text((x + (w - tw) / 2, y + (h - size) / 2 - 1), label, font=f, fill="#ffffff" if primary else TEXT)
    return w


def draw_shell(im, d):
    d.rectangle((0, 0, W, 36), fill="#fafbfa")
    for x, label in [(18, "Fichier"), (92, "Modifier"), (181, "Affichage"), (287, "Aide")]:
        rounded(d, (x, 5, x + 74, 30), 5, "#f1f3f1", LINE)
        text(d, (x + 12, 10), label, 12, MUTED)
    line(d, (0, 36, W, 36), LINE)
    d.rectangle((0, 37, W, 75), fill="#f5f7f5")
    # Existing global navigation, preserved from the native shell.
    text(d, (20, 50), "Projets", 13, MUTED, True)
    text(d, (105, 50), "Atelier natif", 13, MUTED)
    text(d, (235, 50), "Outils web", 13, MUTED)
    rounded(d, (328, 43, 478, 69), 6, ACCENT_SOFT, "#c2dfd4")
    text(d, (342, 49), "Studio de montage", 13, ACCENT, True)
    line(d, (0, 75, W, 75), LINE)


def draw_header(im, d):
    d.rectangle((0, 76, W, 138), fill=BG)
    text(d, (22, 86), "Studio de montage", 22, TEXT, True)
    text(d, (22, 114), "Espace de travail · séquence active", 12, MUTED)
    # User supplied project title, repeated as context only; all visible media below is synthetic.
    rounded(d, (380, 86, 760, 126), 7, PANEL, LINE)
    text(d, (396, 91), "PROJET ACTIF", 9, MUTED, True)
    text(d, (396, 106), "La discipline bat la motivation  v", 14, TEXT, True)
    pill(d, 783, 94, "Éditeur proposé", True, 135)
    button(d, 1294, 91, "Importer des médias", w=154)
    button(d, 1453, 91, "Exporter la timeline", True, w=135)
    line(d, (0, 138, W, 138), LINE)


def draw_asset_thumb(d, x, y, w, h, kind, seed):
    palettes = [("#183044", "#438b8e", "#e9ba65"), ("#27273a", "#8b5da3", "#e9c77b"), ("#192c2b", "#4b9676", "#d8ab62")]
    a, b, c = palettes[seed % len(palettes)]
    rounded(d, (x, y, x + w, y + h), 4, a, "#46575d")
    if kind == "audio":
        mid = y + h // 2
        for i in range(18):
            xx = x + 8 + i * (w - 16) / 18
            amp = 4 + ((i * 11 + seed * 7) % max(8, h // 2))
            line(d, (xx, mid - amp / 2, xx, mid + amp / 2), c, 2)
    else:
        d.ellipse((x + w * .64, y + h * .15, x + w * .8, y + h * .42), fill=c)
        d.polygon([(x + 2, y + h - 4), (x + w * .35, y + h * .4), (x + w * .56, y + h - 4)], fill=b)
        d.polygon([(x + w * .3, y + h - 4), (x + w * .7, y + h * .34), (x + w - 2, y + h - 4)], fill="#253c45")
        line(d, (x + w * .55, y + h * .4, x + w - 3, y + h * .82), "#c7d6d0", 1)


def checkbox(d, x, y, checked=False):
    rounded(d, (x, y, x + 14, y + 14), 3, ACCENT_SOFT if checked else PANEL, ACCENT if checked else "#aebbb5")
    if checked:
        line(d, (x + 3, y + 7, x + 6, y + 10, x + 11, y + 4), ACCENT, 2)


def composition_sidebar(d, mode):
    left, top, right, bottom = 12, 148, 286, 636
    rounded(d, (left, top, right, bottom), 8, PANEL, LINE)
    # Tabs are proposed editor destinations; Rendus retains the review implementation.
    labels = ["Compositions", "Assets", "Rendus"]
    x = left + 12
    for label in labels:
        active = label.lower() == mode
        x += pill(d, x, top + 12, label, active, {"Compositions": 104, "Assets": 62, "Rendus": 67}[label]) + 5
    rounded(d, (left + 13, top + 51, right - 13, top + 83), 6, PANEL_ALT, LINE)
    text(d, (left + 26, top + 60), "Rechercher dans le projet…", 12, SUBTLE)
    if mode == "compositions":
        text(d, (left + 16, top + 101), "SÉQUENCES", 10, MUTED, True)
        text(d, (right - 25, top + 101), "+", 17, ACCENT, True)
        entries = [
            ("Montage principal", "00:58 · 1920 × 1080", True),
            ("Introduction", "00:08 · 1920 × 1080", False),
            ("Séquence centrale", "00:34 · 1920 × 1080", False),
            ("Conclusion", "00:16 · 1920 × 1080", False),
        ]
        y = top + 122
        for name, meta, selected in entries:
            rounded(d, (left + 11, y, right - 11, y + 66), 6, "#e8f3ee" if selected else PANEL, ACCENT if selected else LINE)
            rounded(d, (left + 20, y + 12, left + 48, y + 40), 5, ACCENT if selected else "#edf1ef")
            text(d, (left + 34, y + 17), "M", 11, "#ffffff" if selected else MUTED, True, "mm")
            text(d, (left + 58, y + 9), name, 12, TEXT, selected)
            text(d, (left + 58, y + 34), meta, 10, MUTED)
            y += 72
        button(d, left + 14, bottom - 48, "+  Nouvelle composition", w=246)
        text(d, (left + 14, bottom - 73), "PROPOSITION · commande à concevoir", 9, MUTED)
    elif mode == "assets":
        text(d, (left + 16, top + 101), "MÉDIAS DU PROJET", 10, MUTED, True)
        x = left + 14
        for label, width, active in [("Tous 12", 56, True), ("Vidéo 7", 60, False), ("Audio 3", 60, False), ("Images 2", 66, False)]:
            x += pill(d, x, top + 117, label, active, width) + 4
        y = top + 157
        assets = [
            ("rush-plans-01.mp4", "VIDÉO · H.264 · 00:18", "video"),
            ("rush-plans-02.mp4", "VIDÉO · H.264 · 00:24", "video"),
            ("voix-off.wav", "AUDIO · WAV · 48 kHz", "audio"),
            ("ambiance.mp3", "AUDIO · MP3 · 03:14", "audio"),
            ("logo-projet.svg", "IMAGE · SVG", "image"),
        ]
        for i, (name, meta, kind) in enumerate(assets):
            draw_asset_thumb(d, left + 14, y + 5, 56, 43, kind, i)
            text(d, (left + 80, y + 8), name, 11, TEXT, i == 0)
            text(d, (left + 80, y + 28), meta, 9, MUTED)
            if i == 0:
                pill(d, right - 73, y + 8, "Utilisé", True, 55)
            line(d, (left + 13, y + 57, right - 13, y + 57), "#edf0ee")
            y += 65
    else:
        text(d, (left + 16, top + 101), "RENDUS ET VERSIONS", 10, MUTED, True)
        button(d, left + 12, top + 114, "+ Ajouter un rendu…", w=156, small=True)
        button(d, right - 87, top + 114, "Actualiser", w=74, small=True)
        button(d, left + 12, top + 143, "Masquer les rendus", w=246, small=True)
        y = top + 176
        rounded(d, (left + 11, y, right - 11, y + 96), 6, "#e8f3ee", ACCENT)
        draw_asset_thumb(d, left + 20, y + 11, 64, 48, "video", 2)
        text(d, (left + 92, y + 10), "Rendu de démonstration", 10, TEXT, True)
        text(d, (left + 92, y + 30), "Version 3 · À vérifier", 9, MUTED)
        text(d, (left + 20, y + 69), "00:58 · 1920 × 1080 · agent", 9, MUTED)
        button(d, left + 13, y + 105, "Ouvrir", w=246, small=True)
        button(d, left + 13, y + 135, "Enregistrer une copie…", w=246, small=True)
        button(d, left + 13, y + 165, "Voir les informations", w=246, small=True)
        text(d, (left + 15, bottom - 26), "Rendus et versions · données synthétiques", 8, MUTED)


def player_art(d, x, y, w, h):
    rounded(d, (x, y, x + w, y + h), 6, VIDEO, VIDEO_EDGE)
    # A deliberately synthetic abstract frame keeps the mockup independent of real media.
    d.polygon([(x + 0, y + h * .73), (x + w * .25, y + h * .33), (x + w * .42, y + h * .7), (x + w * .64, y + h * .28), (x + w, y + h * .67), (x + w, y + h), (x, y + h)], fill="#24393b")
    d.polygon([(x, y + h * .82), (x + w * .27, y + h * .52), (x + w * .43, y + h * .82), (x + w * .65, y + h * .48), (x + w, y + h * .83), (x + w, y + h), (x, y + h)], fill="#172628")
    d.ellipse((x + w * .75, y + h * .12, x + w * .82, y + h * .27), fill="#d7a968")
    rounded(d, (x + 22, y + 19, x + 192, y + 42), 5, "#0d1518", "#3a4c4e")
    text(d, (x + 32, y + 25), "APERÇU · CONTENU SYNTHÉTIQUE", 9, "#d7e4dc", True)
    text(d, (x + w / 2, y + h / 2 - 12), "MONTAGE PRINCIPAL", 21, "#f0f4ef", True, "mm")
    text(d, (x + w / 2, y + h / 2 + 18), "Image d’exemple pour la proposition d’interface", 12, "#b8c8c3", False, "mm")
    line(d, (x + 18, y + h - 20, x + w - 18, y + h - 20), "#48605e")


def draw_transport_icon(d, x, y, name, active=False):
    rounded(d, (x, y, x + 34, y + 34), 6, ACCENT_SOFT if active else PANEL_ALT, LINE if not active else ACCENT_SOFT)
    ink = ACCENT if active else MUTED
    cy = y + 17
    if name == "first":
        line(d, (x + 9, cy, x + 9, cy + 7), ink, 2)
        d.polygon([(x + 25, cy - 7), (x + 15, cy), (x + 25, cy + 7)], fill=ink)
    elif name == "previous":
        d.polygon([(x + 23, cy - 7), (x + 13, cy), (x + 23, cy + 7)], fill=ink)
        d.polygon([(x + 14, cy - 7), (x + 4, cy), (x + 14, cy + 7)], fill=ink)
    elif name == "play":
        d.polygon([(x + 12, cy - 8), (x + 25, cy), (x + 12, cy + 8)], fill=ink)
    elif name == "next":
        d.polygon([(x + 11, cy - 7), (x + 21, cy), (x + 11, cy + 7)], fill=ink)
        d.polygon([(x + 20, cy - 7), (x + 30, cy), (x + 20, cy + 7)], fill=ink)
    elif name == "last":
        d.polygon([(x + 9, cy - 7), (x + 19, cy), (x + 9, cy + 7)], fill=ink)
        line(d, (x + 25, cy - 7, x + 25, cy + 7), ink, 2)
    else:
        d.arc((x + 8, cy - 9, x + 26, cy + 9), 35, 315, fill=ink, width=2)
        d.polygon([(x + 24, cy - 9), (x + 29, cy - 8), (x + 26, cy - 3)], fill=ink)


def draw_player(d):
    x, y, w = 304, 149, 766
    text(d, (x, y), "LECTEUR PROGRAMME", 10, MUTED, True)
    text(d, (x + w - 176, y), "16:9   ·   aperçu proposé", 10, MUTED, False)
    frame_y = y + 21
    frame_h = 431
    player_art(d, x, frame_y, w, frame_h)
    # pro player bar
    by = frame_y + frame_h + 8
    rounded(d, (x, by, x + w, by + 62), 6, PANEL, LINE)
    text(d, (x + 16, by + 14), "00:18.400", 17, TEXT, True)
    text(d, (x + 106, by + 18), "/  00:58.000", 12, MUTED)
    for cx, name in [(x + 246, "first"), (x + 286, "previous"), (x + 326, "play"), (x + 366, "next"), (x + 406, "last")]:
        draw_transport_icon(d, cx, by + 14, name, name == "play")
    text(d, (x + 501, by + 20), "−1 s   +1 s", 10, MUTED)
    text(d, (x + 574, by + 20), "1080p · proposé", 8, MUTED, True)
    text(d, (x + 674, by + 20), "Adapter au cadre", 8, MUTED)
    text(d, (x + 761, by + 20), "100 %", 8, MUTED)
    # The exact time-entry control and keyboard hint from the current review player remain available.
    time_y = by + 67
    text(d, (x + 2, time_y + 8), "00:18.400 · image 553", 10, MUTED)
    rounded(d, (x + 156, time_y + 1, x + 272, time_y + 27), 4, PANEL, LINE)
    text(d, (x + 166, time_y + 7), "00:18.400", 10, TEXT)
    button(d, x + 280, time_y, "Aller", w=52, small=True)
    text(d, (x + 344, time_y + 8), "Maj + flèche : 1 seconde · C : commenter", 9, MUTED)
    text(d, (x + 568, time_y + 8), "Volume", 9, MUTED)
    line(d, (x + 612, time_y + 14, x + 657, time_y + 14), "#a3b5ad", 3)
    d.ellipse((x + 636, time_y + 9, x + 646, time_y + 19), fill=ACCENT, outline="#ffffff")
    button(d, x + 662, time_y + 2, "Son", w=38, small=True)
    # Four-corner fullscreen glyph.
    fx, fy = x + 737, time_y + 4
    for coords in [((fx, fy + 6), (fx, fy), (fx + 6, fy)), ((fx + 16, fy), (fx + 22, fy), (fx + 22, fy + 6)), ((fx, fy + 16), (fx, fy + 22), (fx + 6, fy + 22)), ((fx + 16, fy + 22), (fx + 22, fy + 22), (fx + 22, fy + 16))]:
        line(d, coords, MUTED, 1)


def comment_panel(d):
    x, y, w, h = 1080, 148, 508, 565
    rounded(d, (x, y, x + w, y + h), 8, PANEL, LINE)
    text(d, (x + 16, y + 15), "Commentaires", 18, TEXT, True)
    pill(d, x + w - 54, y + 13, "3", True, 36)
    line(d, (x + 14, y + 48, x + w - 14, y + 48), LINE)
    labels = [("Tous", 44, False), ("À corriger", 84, True), ("En cours", 73, False), ("À vérifier", 79, False), ("Résolus", 63, False)]
    cx = x + 14
    for label, width, active in labels:
        cx += pill(d, cx, y + 61, label, active, width) + 5
    # Existing review interactions are visible: selection, anchor, proof preview,
    # state-specific correction actions, and the exact-frame draft composer.
    rounded(d, (x + 12, y + 101, x + w - 12, y + 233), 7, "#fbfaf7", "#e9dfca")
    checkbox(d, x + 23, y + 112, True)
    pill(d, x + 44, y + 107, "À corriger", False, 80, "#9c6a16")
    anchor_x, anchor_y = x + w - 178, y + 115
    text(d, (anchor_x, anchor_y), "00:18.400 · image 553", 10, ACCENT, True)
    line(d, (anchor_x, anchor_y + 13, anchor_x + 126, anchor_y + 13), ACCENT, 1)
    text(d, (x + 24, y + 147), "Le sujet est trop proche", 12, TEXT, True)
    text(d, (x + 24, y + 165), "du bord à cet instant.", 12, TEXT)
    draw_asset_thumb(d, x + w - 108, y + 143, 78, 44, "video", 2)
    text(d, (x + w - 109, y + 190), "Preuve · cliquable", 8, MUTED)
    button(d, x + 24, y + 198, "Voir l’image", small=True, w=88)
    button(d, x + 118, y + 198, "Modifier", small=True, w=66)
    button(d, x + 191, y + 198, "Historique", small=True, w=78)
    button(d, x + 276, y + 198, "Retirer", small=True, w=66)
    rounded(d, (x + 12, y + 239, x + w - 12, y + 330), 7, PANEL_ALT, LINE)
    pill(d, x + 23, y + 246, "À vérifier", False, 76, ACCENT)
    text(d, (x + w - 111, y + 253), "00:41.100", 10, MUTED)
    text(d, (x + 24, y + 274), "Fondu corrigé · vérifier avant la sortie.", 11, TEXT)
    button(d, x + 24, y + 293, "Voir la correction", small=True, w=104)
    button(d, x + 133, y + 293, "Valider la correction", small=True, w=128)
    button(d, x + 266, y + 293, "Rouvrir", small=True, w=62)
    button(d, x + 333, y + 293, "Retirer", small=True, w=62)
    text(d, (x + 16, y + 334), "1 autre remarque dans la liste", 9, MUTED)
    text(d, (x + 16, y + 348), "NOUVELLE REMARQUE · brouillon ouvert", 9, MUTED, True)
    button(d, x + w - 164, y + 343, "Annuler le commentaire", small=True, w=152)
    text(d, (x + 25, y + 364), "Ancrage figé · 00:18.400 · image 553", 9, ACCENT, True)
    draw_asset_thumb(d, x + 24, y + 377, 78, 43, "video", 2)
    text(d, (x + 108, y + 380), "Preuve PNG exacte", 9, MUTED)
    button(d, x + 108, y + 394, "Utiliser l’image courante", small=True, w=164)
    rounded(d, (x + 13, y + 426, x + w - 13, y + 470), 6, PANEL, LINE)
    text(d, (x + 25, y + 440), "Écrivez votre remarque sur cette image…", 10, SUBTLE)
    text(d, (x + 16, y + 476), "Brouillon en cours de sauvegarde…", 8, MUTED)
    button(d, x + w - 190, y + 474, "Enregistrer le commentaire", True, 176, True)
    text(d, (x + 16, y + 510), "DEMANDE GROUPÉE", 9, MUTED, True)
    text(d, (x + 16, y + 530), "1 remarque sélectionnée", 9, MUTED)
    button(d, x + w - 188, y + 524, "Demander les corrections", w=174, small=True)


def track_header(d, x, y, name, kind, selected=False):
    d.rectangle((x, y, x + 178, y + 41), fill="#242e32" if selected else "#20292c")
    line(d, (x, y + 41, x + 178, y + 41), TRACK_LINE)
    text(d, (x + 14, y + 10), name, 12, "#e3ebe7", True)
    text(d, (x + 14, y + 28), kind, 9, "#9fb0aa")
    # Eye, lock, and mute/solo indicators are vector-drawn to avoid missing glyphs.
    d.ellipse((x + 125, y + 14, x + 137, y + 22), outline="#9fb0aa", width=1)
    d.ellipse((x + 130, y + 16, x + 133, y + 19), fill="#9fb0aa")
    rounded(d, (x + 145, y + 17, x + 153, y + 24), 1, None, "#9fb0aa")
    d.arc((x + 146, y + 11, x + 152, y + 20), 180, 360, fill="#9fb0aa", width=1)
    d.ellipse((x + 164, y + 17, x + 170, y + 23), fill=ACCENT if selected else "#788983")


def timeline(d):
    x, y, w, h = 12, 722, 1576, 266
    rounded(d, (x, y, x + w, y + h), 8, TIMELINE, "#2d393d")
    text(d, (x + 17, y + 13), "Timeline", 16, "#edf3ef", True)
    text(d, (x + 92, y + 16), "Montage principal", 11, "#a8b7b2")
    line(d, (x + 226, y + 10, x + 226, y + 35), TRACK_LINE)
    cx = x + 241
    for label, active, width in [("Annuler", False, 58), ("Rétablir", False, 63), ("Sélection", True, 84), ("Lame", False, 55), ("Aimant", True, 66), ("Lier", True, 47), ("+ Piste", False, 64)]:
        rounded(d, (cx, y + 9, cx + width, y + 37), 5, "#2d423c" if active else "#252d31", "#39534a" if active else "#3b4649")
        text(d, (cx + width / 2, y + 23), label, 9, "#a9dec9" if active else "#c2cfca", active, "mm")
        cx += width + 5
    text(d, (x + w - 226, y + 17), "Zoom  100 %   +   Ajuster", 10, "#c1ccc8")
    line(d, (x + 1, y + 41, x + w - 1, y + 41), TRACK_LINE)

    label_w = 178
    ruler_top = y + 43
    ruler_bottom = y + 68
    track_left = x + label_w
    track_right = x + w - 10
    duration = 58.0
    px = (track_right - track_left) / duration
    d.rectangle((x + 1, ruler_top, x + w - 1, ruler_bottom), fill="#20292c")
    for sec in range(0, 60, 5):
        xx = track_left + sec * px
        if xx <= track_right:
            line(d, (xx, ruler_top, xx, ruler_bottom), "#425054")
            text(d, (xx + 4, ruler_top + 6), f"00:{sec:02d}", 9, "#aab7b2")
    # Tracks and synthetic clips.
    track_y = y + 69
    heights = 41
    row_names = [("V2", "TITRES"), ("V1", "VIDÉO"), ("A1", "VOIX OFF"), ("A2", "MUSIQUE")]
    for i, (name, kind) in enumerate(row_names):
        yy = track_y + i * heights
        d.rectangle((x + 1, yy, x + w - 1, yy + heights), fill=TIMELINE_ALT if i % 2 == 0 else TIMELINE)
        track_header(d, x + 1, yy, name, kind, i == 1)
        line(d, (track_left, yy + heights - 1, track_right, yy + heights - 1), TRACK_LINE)
        for sec in range(0, 60, 5):
            xx = track_left + sec * px
            if xx <= track_right:
                line(d, (xx, yy, xx, yy + heights), "#2e3a3e")
    # V2 title overlays.
    for start, end, label in [(3, 10, "Titre d’ouverture"), (40, 49, "Carton final")]:
        xx = track_left + start * px
        ww = (end - start) * px
        rounded(d, (xx, track_y + 4, xx + ww, track_y + 36), 5, "#35445c", "#6079a3")
        text(d, (xx + 8, track_y + 14), label, 9, "#e1eaff", True)
    # V1 picture clips with synthetic scene thumbnails.
    for i, (start, end, label) in enumerate([(0, 18, "Plan 01"), (18, 36, "Plan 02"), (36, 58, "Plan 03")]):
        xx = track_left + start * px + 2
        ww = (end - start) * px - 4
        rounded(d, (xx, track_y + heights + 3, xx + ww, track_y + heights + 38), 5, ["#24515a", "#394564", "#365447"][i], ["#437c82", "#697ca8", "#6d9b7f"][i])
        for thumb in range(int(ww // 62)):
            draw_asset_thumb(d, xx + 5 + thumb * 62, track_y + heights + 7, 48, 26, "video", i + thumb)
        text(d, (xx + 7, track_y + heights + 26), label, 8, "#f1f4ee", True)
    # Audio clips and waveforms.
    for row, start, end, label, color in [(2, 0, 31, "Voix off · prise retenue", "#61b7a0"), (2, 31, 58, "Voix off · suite", "#61b7a0"), (3, 0, 58, "Ambiance · musique", "#8997df")]:
        yy = track_y + row * heights + 3
        xx = track_left + start * px + 2
        ww = (end - start) * px - 4
        rounded(d, (xx, yy, xx + ww, yy + 35), 5, "#263d39" if row == 2 else "#323950", "#3d6c5d" if row == 2 else "#58648d")
        text(d, (xx + 8, yy + 3), label, 8, "#edf3ef", True)
        mid = yy + 23
        for j in range(int(ww // 5)):
            amp = 3 + ((j * 13 + row * 7) % 12)
            line(d, (xx + 8 + j * 5, mid - amp // 2, xx + 8 + j * 5, mid + amp // 2), color, 1)
    # Comment markers and playhead are proposed timeline overlays.
    for sec, marker_color in [(18.4, GOLD), (41.1, BLUE)]:
        xx = track_left + sec * px
        d.ellipse((xx - 6, ruler_top + 4, xx + 6, ruler_top + 16), fill=marker_color, outline="#fff3d7")
    playhead_x = track_left + 18.4 * px
    line(d, (playhead_x, ruler_top - 3, playhead_x, track_y + heights * 4), ACCENT, 2)
    d.polygon([(playhead_x - 6, ruler_top), (playhead_x + 6, ruler_top), (playhead_x, ruler_top + 9)], fill=ACCENT)
    text(d, (x + 14, y + h - 15), "Verrouiller · afficher · solo/muet    |    Marqueurs de commentaire liés à l’image", 8, "#93a39d")
    text(d, (x + w - 260, y + h - 15), "PROPOSITION · MULTIPISTE", 8, "#b7d8c8", True)


def render(mode, filename):
    im = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(im)
    draw_shell(im, d)
    draw_header(im, d)
    composition_sidebar(d, mode)
    draw_player(d)
    comment_panel(d)
    timeline(d)
    # A persistent proposal label prevents synthetic content from reading as project data.
    rounded(d, (1328, 44, 1588, 68), 6, "#fff7e3", "#e8d5a7")
    text(d, (1340, 50), "MAQUETTE · DONNÉES SYNTHÉTIQUES", 9, "#88651e", True)
    im.save(OUT / filename)


def compact_mockup():
    # A separate compact proposal illustrates responsive priorities at the existing 980×680 target.
    cw, ch = 980, 680
    im = Image.new("RGB", (cw, ch), BG)
    d = ImageDraw.Draw(im)
    d.rectangle((0, 0, cw, 30), fill="#fafbfa")
    for x, label in [(12, "Fichier"), (81, "Modifier"), (165, "Affichage"), (260, "Aide")]:
        text(d, (x, 9), label, 11, MUTED)
    d.rectangle((0, 31, cw, 64), fill="#f5f7f5")
    text(d, (16, 42), "Projets     Atelier natif     Outils web", 12, MUTED)
    rounded(d, (325, 36, 461, 59), 5, ACCENT_SOFT)
    text(d, (337, 42), "Studio de montage", 11, ACCENT, True)
    # Compact editor header.
    text(d, (16, 76), "Studio de montage", 18, TEXT, True)
    text(d, (16, 101), "La discipline bat la motivation  v", 12, MUTED)
    pill(d, 680, 82, "Maquette · synthétique", True, 161)
    button(d, 850, 81, "+", True, 34, True)
    line(d, (0, 119, cw, 119), LINE)
    # On compact widths, the library moves to a drawer and the comments column retains the current 320 px minimum.
    button(d, 10, 132, "Bibliothèque", w=104, small=True)
    text(d, (124, 142), "Montage principal", 12, TEXT, True)
    text(d, (124, 160), "LECTEUR  ·  00:18.400 / 00:58.000", 10, MUTED)
    rounded(d, (10, 177, 640, 413), 7, VIDEO, VIDEO_EDGE)
    player_art(d, 118, 180, 414, 233)
    # Compact but still precise review controls fit below the player.
    rounded(d, (10, 419, 640, 456), 6, PANEL, LINE)
    text(d, (22, 431), "00:18.400", 12, TEXT, True)
    text(d, (112, 432), "Début   Préc.   Lecture   Suiv.   Fin", 9, MUTED)
    text(d, (400, 432), "−1 s   +1 s   1080p proposé", 8, MUTED)
    rounded(d, (10, 462, 454, 489), 5, PANEL, LINE)
    text(d, (21, 470), "00:18.400 · image 553", 9, MUTED)
    rounded(d, (201, 466, 303, 485), 3, PANEL_ALT, LINE)
    text(d, (209, 471), "00:18.400", 8, TEXT)
    button(d, 310, 464, "Aller", w=49, small=True)
    text(d, (366, 471), "C : commenter", 8, MUTED)
    # Comments remain readable and operable at the documented minimum width.
    rounded(d, (650, 130, 970, 524), 7, PANEL, LINE)
    text(d, (665, 143), "Commentaires", 14, TEXT, True)
    pill(d, 908, 138, "3", True, 42)
    pill(d, 664, 169, "Tous", False, 42)
    pill(d, 711, 169, "À corriger", True, 82)
    pill(d, 798, 169, "En cours", False, 74)
    pill(d, 664, 199, "À vérifier", False, 79)
    pill(d, 748, 199, "Résolus", False, 68)
    rounded(d, (662, 232, 958, 339), 6, "#fbfaf7", "#e9dfca")
    checkbox(d, 675, 242, True)
    pill(d, 696, 237, "À corriger", False, 76, "#9c6a16")
    text(d, (777, 244), "00:18.400 · image 553", 8, ACCENT, True)
    line(d, (777, 254, 879, 254), ACCENT, 1)
    text(d, (675, 270), "Le sujet est trop proche", 9, TEXT, True)
    text(d, (675, 285), "du bord à cet instant.", 9, TEXT)
    draw_asset_thumb(d, 899, 266, 48, 31, "video", 2)
    button(d, 674, 308, "Voir l’image", small=True, w=76)
    button(d, 754, 308, "Modifier", small=True, w=58)
    button(d, 815, 308, "Historique", small=True, w=70)
    button(d, 890, 308, "Retirer", small=True, w=57)
    text(d, (665, 348), "2 autres remarques", 9, MUTED)
    text(d, (665, 358), "NOUVELLE REMARQUE · brouillon ouvert", 8, MUTED, True)
    rounded(d, (663, 369, 957, 444), 5, PANEL_ALT, LINE)
    text(d, (676, 375), "Ancrage figé · 00:18.400 · image 553", 8, ACCENT, True)
    draw_asset_thumb(d, 676, 389, 42, 26, "video", 2)
    button(d, 724, 390, "Utiliser l’image courante", small=True, w=151)
    text(d, (676, 423), "Écrire une remarque sur cette image…", 8, SUBTLE)
    button(d, 738, 448, "Annuler", small=False, w=58)
    button(d, 804, 448, "Enregistrer le commentaire", True, 153, True)
    text(d, (665, 480), "DEMANDE GROUPÉE · 1 sélectionnée", 8, MUTED, True)
    button(d, 665, 495, "Demander les corrections", w=180, small=True)
    # Compact multiline timeline remains full-width and keeps the highest-value controls.
    rounded(d, (10, 535, 970, 670), 7, TIMELINE, "#2d393d")
    text(d, (22, 542), "Timeline", 12, "#edf3ef", True)
    text(d, (114, 544), "Annuler   Rétablir   Sélection   Lame   Aimant", 8, "#b9c9c3")
    track_left, ruler_top = 82, 562
    for sec in range(0, 60, 10):
        xx = track_left + sec * 14.2
        if xx < 960:
            text(d, (xx + 2, ruler_top), f"00:{sec:02d}", 8, "#aab7b2")
            line(d, (xx, ruler_top + 11, xx, 665), "#354247")
    for i, (name, color) in enumerate([("V1", "#39586a"), ("A1", "#28473f")]):
        yy = 582 + i * 33
        text(d, (22, yy + 6), name, 9, "#dfe9e4", True)
        rounded(d, (track_left, yy, track_left + 400 + i * 40, yy + 25), 3, color, "#5f827a")
    phx = track_left + 18 * 14.2
    line(d, (phx, 558, phx, 660), ACCENT, 2)
    d.ellipse((phx - 5, 556, phx + 5, 566), fill=ACCENT)
    rounded(d, (724, 540, 965, 559), 5, "#fff7e3", "#e8d5a7")
    text(d, (735, 545), "TIMELINE PROPOSÉE · MAQUETTE", 8, "#88651e", True)
    im.save(OUT / "studio-pro-compact-980x680.png")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    render("compositions", "studio-pro-composition-1600x1000.png")
    render("assets", "studio-pro-assets-1600x1000.png")
    render("rendus", "studio-pro-rendus-1600x1000.png")
    compact_mockup()
