from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
BASE = ROOT / "baseline"
OUT = ROOT
SOURCE = Image.open(BASE / "user-montage-video-1919x1031.png").convert("RGB")
W, H = SOURCE.size

# Balanced work zones for the revised expert mockup.
ASSET_BOX = (20, 182, 614, 650)         # 32% of the work area
PREVIEW_BOX = (626, 182, 1331, 650)     # 38%
INSPECTOR_BOX = (1343, 182, 1899, 650)  # 30%
TIMELINE_BOX = (8, 666, 1911, 1018)

BG = "#141414"
SURFACE = "#1E1E1E"
PANEL = "#262626"
ROW = "#292929"
BORDER = "#3B3B3B"
TEXT = "#F5F5F5"
MUTED = "#A6A6A6"
ICON = "#B1B1B1"
ACCENT = "#00C1CD"
ACCENT_DARK = "#1A5F64"
ACCENT_DEEP = "#004D52"
ERROR = "#E65E5E"
ERROR_PANEL = "#332021"
DISABLED = "#747474"

FONT_DIR = Path("C:/Windows/Fonts")
FONT_REGULAR = FONT_DIR / "segoeui.ttf"
FONT_SEMIBOLD = FONT_DIR / "seguisb.ttf"


def font(size, bold=False):
    path = FONT_SEMIBOLD if bold and FONT_SEMIBOLD.exists() else FONT_REGULAR
    if path.exists():
        return ImageFont.truetype(str(path), size=size)
    return ImageFont.load_default()


def txt(draw, xy, value, size=14, color=TEXT, bold=False, anchor=None):
    draw.text(xy, value, fill=color, font=font(size, bold), anchor=anchor)


def clipped_txt(draw, xy, value, max_width, size=12, color=TEXT, bold=False):
    face = font(size, bold)
    text = value
    while text and draw.textlength(text, font=face) > max_width:
        text = text[:-2].rstrip() + "…"
    draw.text(xy, text, fill=color, font=face)


def rr(draw, box, fill, outline=None, radius=8, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def line(draw, xy, fill=BORDER, width=1):
    draw.line(xy, fill=fill, width=width)


def button(draw, x, y, w, label, fill=SURFACE, color=TEXT, outline=BORDER, h=32, size=13, bold=False):
    rr(draw, (x, y, x + w, y + h), fill, outline, radius=6)
    txt(draw, (x + w / 2, y + h / 2), label, size, color, bold, anchor="mm")


def small_icon(draw, x, y, kind, color=ICON):
    cx, cy = x + 11, y + 11
    if kind == "eye":
        draw.ellipse((x + 3, y + 6, x + 19, y + 16), outline=color, width=1)
        draw.ellipse((cx - 2, cy - 2, cx + 2, cy + 2), fill=color)
    elif kind == "lock":
        rr(draw, (x + 5, y + 9, x + 17, y + 19), SURFACE, color, radius=2)
        draw.arc((x + 7, y + 3, x + 15, y + 13), 180, 360, fill=color, width=1)
    elif kind == "speaker":
        draw.polygon([(x + 4, y + 8), (x + 8, y + 8), (x + 14, y + 4), (x + 14, y + 18), (x + 8, y + 14), (x + 4, y + 14)], outline=color)
        draw.arc((x + 10, y + 5, x + 20, y + 17), -55, 55, fill=color, width=1)
    elif kind == "play":
        draw.polygon([(x + 6, y + 4), (x + 18, y + 11), (x + 6, y + 18)], fill=color)
    elif kind == "stop":
        rr(draw, (x + 5, y + 5, x + 17, y + 17), color, radius=2)
    elif kind == "cut":
        draw.ellipse((x + 3, y + 3, x + 9, y + 9), outline=color, width=1)
        draw.ellipse((x + 13, y + 3, x + 19, y + 9), outline=color, width=1)
        line(draw, (x + 7, y + 8, x + 17, y + 19), color, 1)
        line(draw, (x + 15, y + 8, x + 5, y + 19), color, 1)
    elif kind == "trash":
        rr(draw, (x + 6, y + 7, x + 16, y + 19), SURFACE, color, radius=1)
        line(draw, (x + 4, y + 6, x + 18, y + 6), color)
        line(draw, (x + 8, y + 3, x + 14, y + 3), color)
    elif kind == "magnet":
        draw.arc((x + 4, y + 3, x + 18, y + 19), 0, 180, fill=color, width=2)
        line(draw, (x + 4, y + 11, x + 4, y + 16), color, 2)
        line(draw, (x + 18, y + 11, x + 18, y + 16), color, 2)
    elif kind == "link":
        draw.arc((x + 2, y + 5, x + 13, y + 17), 300, 125, fill=color, width=2)
        draw.arc((x + 10, y + 5, x + 21, y + 17), 120, 305, fill=color, width=2)
        line(draw, (x + 8, y + 11, x + 15, y + 11), color, 2)
    elif kind == "undo":
        line(draw, (x + 5, y + 7, x + 11, y + 3, x + 17, y + 7, x + 17, y + 14, x + 12, y + 18), color, 2)
    elif kind == "redo":
        line(draw, (x + 17, y + 7, x + 11, y + 3, x + 5, y + 7, x + 5, y + 14, x + 10, y + 18), color, 2)
    elif kind == "pointer":
        draw.polygon([(x + 5, y + 3), (x + 16, y + 14), (x + 11, y + 15), (x + 13, y + 20)], fill=color)


def make_shell(state):
    im = Image.new("RGB", (W, H), BG)
    im.paste(SOURCE.crop((0, 0, W, 80)), (0, 0))
    d = ImageDraw.Draw(im)
    d.rectangle((0, 80, W, H), fill=BG)
    line(d, (0, 79, W, 79), "#4B4B4B")

    # One proposed action row: project/composition context on the left, actions on the right.
    txt(d, (22, 84), "Expérience avec une bouteille Mirinda", 16, TEXT, True)
    button(d, 22, 106, 178, "Montage des rushs", SURFACE, TEXT, BORDER, h=20, size=11)
    d.polygon([(187, 114), (194, 114), (190, 118)], fill=MUTED)

    button(d, 1724, 91, 164, "Exporter la timeline", ACCENT, "#102326", ACCENT, h=32, size=13, bold=True)
    button(d, 1594, 91, 120, "Bibliothèque", SURFACE, TEXT, BORDER, h=32)
    button(d, 1430, 91, 154, "Importer des médias", SURFACE, TEXT, BORDER, h=32)
    button(d, 1260, 91, 98, "Enregistrer", "#242424", DISABLED, "#303030", h=32, size=12)
    txt(d, (1371, 107), "Enregistré", 11, MUTED)
    # Existing context icon in the native title bar; red status badge shown only for an error.
    if state == "error":
        draw = ImageDraw.Draw(im)
        draw.ellipse((1665, 8, 1677, 20), fill=ERROR)
        txt(draw, (1671, 14), "!", 9, "#FFFFFF", True, anchor="mm")

    d.rectangle((0, 128, W, 168), fill=SURFACE)
    line(d, (0, 167, W, 167), BORDER)
    tabs = [(20, 160, "Montage vidéo", True), (180, 110, "Timeline", False), (290, 160, "Texte & audio", False)]
    for x, w, label, active in tabs:
        color = TEXT if active else MUTED
        txt(d, (x + w / 2, 148), label, 14, color, active, anchor="mm")
        if active:
            rr(d, (x + 8, 164, x + w - 8, 167), ACCENT, radius=1)
    return im


def draw_asset_panel(draw, thumbnail, empty=False, box=ASSET_BOX):
    x, y, right, bottom = box
    width = right - x
    inner_x, inner_right = x + 14, right - 14
    rr(draw, box, PANEL, BORDER, radius=8)
    tab_gap = 4
    tab_width = (width - 32 - tab_gap) // 2
    button(draw, inner_x, y + 12, tab_width, "Séquences", SURFACE, MUTED, SURFACE, h=32)
    button(draw, inner_x + tab_width + tab_gap, y + 12, tab_width, "Médias", ACCENT_DARK, "#DFFFFF", ACCENT_DARK, h=32, bold=True)
    txt(draw, (inner_x, y + 60), "MÉDIAS DE LA COMPOSITION", 12, ACCENT, True)
    import_width = 135
    button(draw, inner_right - import_width, y + 53, import_width, "Importer au montage", SURFACE, TEXT, BORDER, h=30, size=12)
    search_y = y + 96
    rr(draw, (inner_x, search_y, inner_right, search_y + 35), SURFACE, BORDER, radius=5)
    txt(draw, (inner_x + 14, search_y + 8), "⌕", 17, MUTED)
    draw.ellipse((inner_x + 14, search_y + 9, inner_x + 26, search_y + 21), outline=MUTED, width=1)
    line(draw, (inner_x + 24, search_y + 19, inner_x + 30, search_y + 25), MUTED, 1)
    txt(draw, (inner_x + 40, search_y + 10), "Rechercher dans les médias…", 12, MUTED)

    # Proposed, not implemented: type filters make the composition bin easier to scan.
    chip_y = search_y + 44
    chip_gap = 6
    chip_width = (inner_right - inner_x - chip_gap * 3) // 4
    for index, label in enumerate(("Tout", "Vidéo", "Image", "Audio")):
        chip_x = inner_x + index * (chip_width + chip_gap)
        selected = label == "Vidéo" and not empty
        button(draw, chip_x, chip_y, chip_width, label, ACCENT_DARK if selected else SURFACE,
               TEXT if selected else MUTED, ACCENT_DARK if selected else BORDER, h=27, size=11)

    card_y = chip_y + 42
    if empty:
        rr(draw, (inner_x, card_y, inner_right, card_y + 124), "#222222", BORDER, radius=7)
        center_x = (inner_x + inner_right) // 2
        txt(draw, (center_x, card_y + 25), "Aucun média importé dans ce montage", 14, TEXT, True, anchor="mm")
        txt(draw, (center_x, card_y + 52), "Les sources ajoutées seront copiées", 12, MUTED, anchor="mm")
        txt(draw, (center_x, card_y + 71), "dans le projet actif.", 12, MUTED, anchor="mm")
        button(draw, center_x - 79, card_y + 88, 158, "Importer au montage", ACCENT_DARK, "#E8FCFE", ACCENT_DARK, h=30, size=12)
    else:
        rr(draw, (inner_x, card_y, inner_right, card_y + 78), "#222222", BORDER, radius=7)
        thumb = thumbnail.resize((78, 58), Image.Resampling.LANCZOS)
        draw._im.paste(thumb, (inner_x + 9, card_y + 10))
        txt(draw, (inner_x + 100, card_y + 10), "snaptik_7688080020069240086_v3.mp4", 12, TEXT)
        txt(draw, (inner_x + 100, card_y + 32), "VIDÉO  ·  155.367 s", 11, MUTED)
        txt(draw, (inner_x + 100, card_y + 53), "Glisser sur une piste pour créer un clip", 10, MUTED)

    txt(draw, (inner_x, bottom - 24), "1 média" if not empty else "0 média", 11, MUTED)


def draw_preview(draw, im, thumbnail, empty=False, box=PREVIEW_BOX):
    x, y, right, bottom = box
    width = right - x
    rr(draw, box, PANEL, BORDER, radius=8)
    txt(draw, (x + 20, y + 14), "APERÇU DU MONTAGE", 12, ACCENT, True)
    txt(draw, (x + 20, y + 37), "576 × 1024", 12, MUTED)
    button(draw, right - 244, y + 8, 84, "Agrandir", SURFACE, TEXT, BORDER, h=28, size=11)
    button(draw, right - 152, y + 8, 138, "Partager cet instant", SURFACE, TEXT, BORDER, h=28, size=11)

    vh = bottom - y - 90
    vw = min(236, round(vh * 9 / 16))
    vx, vy = x + (width - vw) // 2, y + 50
    rr(draw, (vx - 7, vy - 7, vx + vw + 7, vy + vh + 7), "#111111", "#383838", radius=5)
    if empty:
        rr(draw, (vx, vy, vx + vw, vy + vh), "#0A0A0A", None, radius=1)
        txt(draw, (vx + vw / 2, vy + vh / 2 - 10), "Ajoute une vidéo pour", 13, MUTED, anchor="mm")
        txt(draw, (vx + vw / 2, vy + vh / 2 + 12), "démarrer l’aperçu", 13, MUTED, anchor="mm")
    else:
        still = thumbnail.resize((vw, vh), Image.Resampling.LANCZOS)
        im.paste(still, (vx, vy))

    # Transport controls and current time stay directly under the player.
    controls_y = bottom - 32
    small_icon(draw, x + 22, controls_y, "play", TEXT)
    small_icon(draw, x + 54, controls_y, "stop", MUTED)
    slider_left, slider_right = x + 92, min(x + 360, right - 180)
    rr(draw, (slider_left, controls_y + 9, slider_right, controls_y + 13), "#555555", None, radius=2)
    knob_x = slider_left + round((slider_right - slider_left) * 0.4)
    draw.ellipse((knob_x - 6, controls_y + 3, knob_x + 6, controls_y + 19), fill=TEXT)
    txt(draw, (right - 20, controls_y + 2), "00:10.800 / 00:20.000" if not empty else "00:00.000 / 00:00.000", 11, MUTED, anchor="ra")


def draw_inspector(draw, empty=False, box=INSPECTOR_BOX):
    x, y, right, bottom = box
    width = right - x
    rr(draw, box, PANEL, BORDER, radius=8)
    txt(draw, (x + 20, y + 16), "INSPECTEUR", 12, ACCENT, True)
    line(draw, (x + 20, y + 40, right - 20, y + 40), BORDER)
    button(draw, x + 20, y + 53, min(184, width - 40), "Partager cette sélection", SURFACE, TEXT, BORDER, h=31, size=11)
    if empty:
        txt(draw, (x + 20, y + 111), "COMPOSITION", 11, ACCENT, True)
        txt(draw, (x + 20, y + 138), "Sélectionne un élément dans la piste", 12, TEXT)
        txt(draw, (x + 20, y + 158), "pour régler ses propriétés.", 12, TEXT)
        line(draw, (x + 20, y + 180, right - 20, y + 180), BORDER)
        txt(draw, (x + 20, y + 198), "0 médias utilisés  ·  0 éléments", 12, MUTED)
        txt(draw, (x + 20, y + 222), "576 × 1024  ·  30 i/s", 12, MUTED)
        txt(draw, (x + 20, y + 266), "Les réglages du montage apparaîtront ici.", 11, MUTED)
        return

    line(draw, (x + 20, y + 100, right - 20, y + 100), BORDER)
    txt(draw, (x + 20, y + 114), "CLIP VIDÉO", 11, ACCENT, True)
    clipped_txt(draw, (x + 20, y + 136), "snaptik_7688080020069240086_v3.mp4", width - 40, 12, TEXT, True)
    txt(draw, (x + 20, y + 160), "BORNES", 11, MUTED, True)

    field_gap = 12
    field_width = (width - 40 - field_gap) // 2
    fields = [
        (x + 20, y + 183, field_width, "Position timeline", "00:08.967 s"),
        (x + 20 + field_width + field_gap, y + 183, field_width, "Entrée source", "00:08.967 s"),
        (x + 20, y + 252, field_width, "Durée", "00:11.033 s"),
    ]
    for fx, fy, fw, label, value in fields:
        txt(draw, (fx, fy), label, 11, MUTED)
        rr(draw, (fx, fy + 19, fx + fw, fy + 51), SURFACE, BORDER, radius=5)
        txt(draw, (fx + 10, fy + 27), value, 13, TEXT)
    button(draw, x + 20, y + 328, 168, "Appliquer les bornes", "#2E2E2E", DISABLED, "#343434", h=31, size=11)


def draw_toolbar(draw, empty=False, box=TIMELINE_BOX):
    x0, top_panel, right_panel, bottom_panel = box
    rr(draw, box, SURFACE, BORDER, radius=6)
    # Resize handle, matching the existing full-width separator proposal.
    line(draw, (20, top_panel - 5, 1899, top_panel - 5), BORDER)
    center_x = (x0 + right_panel) // 2
    rr(draw, (center_x - 24, top_panel - 11, center_x + 24, top_panel - 1), "#383838", "#666666", radius=5)
    toolbar_y = top_panel + 8
    button(draw, 17, toolbar_y, 34, "+", ACCENT_DARK, "#E8FCFE", ACCENT_DARK, h=32, size=20, bold=True)
    button(draw, 56, toolbar_y, 83, "Piste", SURFACE, TEXT, BORDER, h=32)
    small_icon(draw, 147, toolbar_y + 10, "pointer", TEXT)
    line(draw, (174, toolbar_y + 3, 174, toolbar_y + 30), BORDER)
    small_icon(draw, 185, toolbar_y + 10, "undo", MUTED)
    small_icon(draw, 215, toolbar_y + 10, "redo", MUTED)
    line(draw, (242, toolbar_y + 3, 242, toolbar_y + 30), BORDER)
    small_icon(draw, 253, toolbar_y + 10, "cut", ICON)
    small_icon(draw, 285, toolbar_y + 10, "trash", ICON)
    txt(draw, (319, toolbar_y + 10), "Raccord", 11, MUTED)
    line(draw, (373, toolbar_y + 3, 373, toolbar_y + 30), BORDER)
    button(draw, 381, toolbar_y, 92, "− 1 image", SURFACE, TEXT, BORDER, h=32, size=11)
    button(draw, 480, toolbar_y, 94, "00:10.800 s" if not empty else "00:00.000 s", "#383838", TEXT, "#454545", h=32, size=12)
    button(draw, 581, toolbar_y, 92, "+ 1 image", SURFACE, TEXT, BORDER, h=32, size=11)
    line(draw, (681, toolbar_y + 3, 681, toolbar_y + 30), BORDER)
    button(draw, 693, toolbar_y, 78, "Voix off", SURFACE, TEXT, BORDER, h=32, size=11)
    button(draw, 778, toolbar_y, 100, "Aimantation", SURFACE, TEXT, BORDER, h=32, size=11)
    button(draw, 885, toolbar_y, 55, "Lier", SURFACE, TEXT, BORDER, h=32, size=11)
    line(draw, (947, toolbar_y + 3, 947, toolbar_y + 30), BORDER)
    txt(draw, (959, toolbar_y + 11), "Zoom", 11, MUTED)
    rr(draw, (996, toolbar_y + 15, 1082, toolbar_y + 19), "#555555", None, radius=2)
    draw.ellipse((1030, toolbar_y + 9, 1042, toolbar_y + 25), fill=TEXT)
    button(draw, 1090, toolbar_y, 74, "Ajuster", SURFACE, TEXT, BORDER, h=32, size=11)
    txt(draw, (1200, toolbar_y + 11), "Sélection de passages", 12, MUTED)

    # Ruler and track body. Empty tracks are pruned in the current source proposal.
    top = top_panel + 54
    line(draw, (20, top, 1899, top), BORDER)
    ruler_h = 28
    header_x = 25
    track_left = 190
    track_right = 1890
    rr(draw, (20, top + 1, track_left - 2, top + ruler_h), "#222222", None, radius=0)
    rr(draw, (track_left, top + 1, track_right, top + ruler_h), "#222222", None, radius=0)
    span = track_right - track_left
    seconds = 20
    for second in range(seconds + 1):
        x = track_left + round(span * second / seconds)
        line(draw, (x, top + 13, x, bottom_panel - 10), "#353535", 1)
        if second % 2 == 0:
            txt(draw, (x + 3, top + 4), f"00:{second:02d}.000", 9, MUTED)
        line(draw, (x, top + 23, x, top + ruler_h), "#777777" if second % 2 == 0 else "#505050", 1)

    row_y = top + ruler_h + 1
    row_h = 64
    draw.rectangle((20, row_y, track_left - 2, row_y + row_h), fill="#242424")
    draw.rectangle((track_left, row_y, track_right, row_y + row_h), fill=ROW)
    line(draw, (20, row_y + row_h, track_right, row_y + row_h), BORDER)
    for second in range(seconds + 1):
        x = track_left + round(span * second / seconds)
        line(draw, (x, row_y, x, bottom_panel - 10), "#353535", 1)
    small_icon(draw, 26, row_y + 17, "lock", DISABLED)
    small_icon(draw, 52, row_y + 17, "eye", DISABLED)
    small_icon(draw, 78, row_y + 17, "speaker", DISABLED)
    txt(draw, (112, row_y + 23), "Piste 1", 11, TEXT)

    if not empty:
        first_end = track_left + round(span * 9 / seconds)
        second_end = track_right
        for start, end, selected in [(track_left, first_end, False), (first_end, second_end, True)]:
            rr(draw, (start + 1, row_y + 4, end - 1, row_y + row_h - 4), ACCENT_DEEP, ACCENT if selected else "#276B70", radius=4, width=2 if selected else 1)
            label_h = 18
            draw.rectangle((start + 2, row_y + 5, end - 2, row_y + 5 + label_h), fill=ACCENT_DARK)
            clipped_txt(draw, (start + 9, row_y + 7), "VIDÉO · snaptik_7688080020069240086_v3.mp4", max(0, end - start - 18), 9, "#E8FCFE")
            thumb_h = row_h - label_h - 10
            x = start + 3
            thumb = SOURCE.crop((906, 375, 1053, 638)).resize((68, thumb_h), Image.Resampling.LANCZOS)
            while x + 2 < end - 2:
                crop_w = min(68, end - 2 - x)
                draw._im.paste(thumb.crop((0, 0, crop_w, thumb_h)), (x, row_y + 5 + label_h))
                x += 68
        playhead = track_left + round(span * (0 if empty else 10.8) / seconds)
        line(draw, (playhead, top - 4, playhead, bottom_panel - 10), TEXT, 2)
        rr(draw, (playhead - 5, top - 5, playhead + 5, top + 5), TEXT, None, radius=2)
    else:
        txt(draw, (track_left + 18, row_y + 24), "La piste apparaîtra ici dès qu’un clip sera ajouté.", 11, MUTED)

    # The remaining track viewport is a neutral workspace, not a stack of empty tracks.
    draw.rectangle((track_left, row_y + row_h + 1, track_right, bottom_panel - 10), fill="#242424")
    line(draw, (track_left, row_y + row_h + 1, track_right, row_y + row_h + 1), "#353535")


def draw_context_error(draw):
    x, y, w, h = 1310, 78, 378, 303
    rr(draw, (x + 5, y + 7, x + w + 5, y + h + 7), "#070707", None, radius=10)
    rr(draw, (x, y, x + w, y + h), "#182124", "#A6C85A", radius=10, width=1)
    txt(draw, (x + 18, y + 14), "CONTEXTE ACTIF", 10, "#C8E96C", True)
    txt(draw, (x + 18, y + 37), "Studio de montage", 18, TEXT, True)
    line(draw, (x + 18, y + 66, x + w - 18, y + 66), "#3B4A4C")
    txt(draw, (x + 18, y + 78), "MESSAGES DU STUDIO", 10, "#C8E96C", True)
    rr(draw, (x + 16, y + 96, x + w - 16, y + 193), "#202B2E", "#3C5154", radius=7)
    rr(draw, (x + 17, y + 104, x + 21, y + 184), ERROR, None, radius=2)
    txt(draw, (x + 32, y + 109), "ÉCHEC DU RENDU", 10, "#F08B8B", True)
    txt(draw, (x + 32, y + 134), "Le rendu a échoué.", 12, TEXT)
    txt(draw, (x + 32, y + 157), "La page de rendu du logiciel a été fermée.", 11, "#F08B8B")
    line(draw, (x + 18, y + 207, x + w - 18, y + 207), "#3B4A4C")
    txt(draw, (x + 18, y + 218), "PROJET ACTIF", 10, "#C8E96C", True)
    txt(draw, (x + 18, y + 240), "Expérience avec une bouteille Mirinda", 12, TEXT, True)
    txt(draw, (x + 18, y + 264), "Un projet CapCut est associé.", 11, "#A3D6A6")


def render(state, filename):
    empty = state == "empty"
    im = make_shell(state)
    im_draw = ImageDraw.Draw(im)
    im_draw._im = im
    video = SOURCE.crop((906, 375, 1053, 638))
    draw_asset_panel(im_draw, video, empty=empty, box=ASSET_BOX)
    draw_preview(im_draw, im, video, empty=empty, box=PREVIEW_BOX)
    draw_inspector(im_draw, empty=empty, box=INSPECTOR_BOX)
    draw_toolbar(im_draw, empty=empty, box=TIMELINE_BOX)
    if state == "error":
        draw_context_error(ImageDraw.Draw(im))
    im.save(OUT / filename, optimize=True)


if __name__ == "__main__":
    render("selected", "01-montage-clip-selection.png")
    render("empty", "02-montage-vide.png")
    render("error", "03-montage-erreur-rendu.png")
