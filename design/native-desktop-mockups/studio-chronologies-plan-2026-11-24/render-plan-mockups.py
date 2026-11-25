from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
CAPTURES = ROOT
FONT_PATH = r"C:\Windows\Fonts\segoeui.ttf"
FONT_BOLD_PATH = r"C:\Windows\Fonts\segoeuib.ttf"

BG = (29, 32, 36)
PANEL = (31, 34, 38)
PANEL_RAISED = (38, 38, 38)
STRIP = (48, 48, 48)
CARD = (51, 53, 56)
THUMB = (30, 33, 37)
SEPARATOR = (66, 69, 73)
GRID = (53, 57, 61)
TEXT = (224, 229, 229)
MUTED = (156, 160, 164)
ACCENT = (0, 193, 205)
ACCENT_BG = (27, 59, 62)


def font(size: int, bold: bool = False):
    return ImageFont.truetype(BOLD_PATH if bold else FONT_PATH, size)


BOLD_PATH = FONT_BOLD_PATH


def rounded(draw, box, radius, fill, outline=None, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def draw_pin(draw, x, y, color):
    draw.ellipse((x + 4, y + 1, x + 11, y + 8), outline=color, width=1)
    draw.line((x + 7.5, y + 7, x + 7.5, y + 15), fill=color, width=1)
    draw.line((x + 7.5, y + 11, x + 3, y + 15), fill=color, width=1)


def draw_plus(draw, x, y, radius=11):
    draw.ellipse((x - radius, y - radius, x + radius, y + radius), fill=ACCENT_BG, outline=ACCENT, width=1)
    draw.line((x - 4, y, x + 4, y), fill=TEXT, width=2)
    draw.line((x, y - 4, x, y + 4), fill=TEXT, width=2)


def draw_tabs(draw, active="02"):
    draw.rectangle((0, 494, 1280, 529), fill=STRIP)
    draw.line((0, 528, 1280, 528), fill=SEPARATOR, width=1)
    tabs = [
        (9, 500, 150, 525, "01", True),
        (151, 500, 299, 525, "02", False),
    ]
    for left, top, right, bottom, number, pinned in tabs:
        selected = number == active
        if selected:
            rounded(draw, (left, top, right, bottom), 5, PANEL_RAISED)
        label_color = TEXT if selected else MUTED
        text_x = left + 10
        if pinned:
            draw_pin(draw, text_x, top + 5, label_color)
            text_x += 18
        draw.text((text_x, top + 5), f"Chronologie {number}", font=font(12), fill=label_color)
        if selected:
            draw.text((right - 21, top + 3), "≡", font=font(15, True), fill=TEXT)


def draw_reader_identity(image, chronology):
    draw = ImageDraw.Draw(image)
    draw.rectangle((438, 54, 884, 97), fill=(29, 32, 36))
    draw.text((444, 66), f"Lecteur · Chronologie {chronology}", font=font(12), fill=TEXT)
    for box, label in [((601, 60, 694, 86), "1920 × 1080"),
                       ((700, 60, 780, 86), "16:9"),
                       ((786, 60, 866, 86), "Ajuster")]:
        rounded(draw, box, 5, CARD, SEPARATOR)
        draw.text((box[0] + 8, box[1] + 6), label, font=font(11), fill=TEXT)
        if label != "1920 × 1080":
            cx, cy = box[2] - 11, box[1] + 13
            draw.polygon([(cx - 3, cy - 1), (cx + 3, cy - 1), (cx, cy + 3)], fill=MUTED)


def draw_toolbar_and_empty_timeline(image):
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 529, 1280, 820), fill=PANEL)
    draw.line((0, 529, 1280, 529), fill=SEPARATOR)
    # The timeline creation control is a plain plus action, with no menu marker.
    rounded(draw, (7, 534, 36, 563), 4, PANEL_RAISED, SEPARATOR)
    draw.line((15, 548, 28, 548), fill=TEXT, width=2)
    draw.line((21.5, 541, 21.5, 555), fill=TEXT, width=2)
    draw.text((44, 542), "↖", font=font(16), fill=ACCENT)
    draw.text((89, 542), "↶", font=font(17), fill=MUTED)
    draw.text((125, 542), "↷", font=font(17), fill=MUTED)
    draw.text((160, 542), "□", font=font(15), fill=MUTED)
    draw.text((197, 542), "⌫", font=font(15), fill=MUTED)
    draw.text((232, 542), "▱", font=font(15), fill=MUTED)
    draw.line((0, 569, 1280, 569), fill=SEPARATOR)

    rail_left = 0
    track_left = 153
    ruler_top = 570
    ruler_bottom = 601
    draw.rectangle((0, ruler_top, 1280, ruler_bottom), fill=(27, 30, 34))
    for second in range(0, 17, 2):
        x = track_left + second * 67
        draw.line((x, ruler_top + 6, x, 810), fill=GRID, width=1)
        draw.text((x + 3, ruler_top + 8), f"00:{second:02d}.000", font=font(10), fill=MUTED)

    rows = [(602, 666, "Piste vidéo 1", "VIDÉO"), (667, 728, "Piste texte 1", "TEXTE"), (729, 790, "Piste audio 1", "AUDIO")]
    for top, bottom, name, role in rows:
        draw.rectangle((rail_left, top, 1280, bottom), fill=PANEL)
        draw.rectangle((0, top, 152, bottom), fill=(29, 32, 36))
        draw.line((0, top, 1280, top), fill=GRID)
        draw.line((8, top + 23, 19, top + 23), fill=MUTED, width=1)
        draw.line((8, top + 27, 19, top + 27), fill=MUTED, width=1)
        draw.ellipse((26, top + 20, 33, top + 27), outline=MUTED, width=1)
        draw.ellipse((40, top + 20, 47, top + 27), outline=MUTED, width=1)
        draw.text((99, top + 21), name, font=font(10), fill=TEXT)
        draw.line((track_left, top, track_left, bottom), fill=SEPARATOR)

    empty_box = (169, 612, 556, 656)
    for start in range(empty_box[0], empty_box[2], 10):
        draw.line((start, empty_box[1], min(start + 5, empty_box[2]), empty_box[1]), fill=MUTED)
        draw.line((start, empty_box[3], min(start + 5, empty_box[2]), empty_box[3]), fill=MUTED)
    for start in range(empty_box[1], empty_box[3], 10):
        draw.line((empty_box[0], start, empty_box[0], min(start + 5, empty_box[3])), fill=MUTED)
        draw.line((empty_box[2], start, empty_box[2], min(start + 5, empty_box[3])), fill=MUTED)
    draw.rectangle((187, 623, 204, 641), outline=ACCENT, width=1)
    draw.line((191, 637, 198, 629), fill=ACCENT, width=1)
    draw.ellipse((193, 626, 197, 630), fill=ACCENT)
    draw.text((214, 626), "Fais glisser les ressources ici et commence à créer", font=font(12), fill=TEXT)


def proposal_empty_chronology():
    source = CAPTURES / "current-build-composition-1280x820-r3" / "editing-studio-montage-video.png"
    image = Image.open(source).convert("RGB")
    draw = ImageDraw.Draw(image)

    # Recompose the source list with clearly synthetic, available media cards.
    draw.rectangle((0, 213, 435, 493), fill=PANEL)
    chips = [(9, "Tous (3)", True, 64), (78, "Vidéo (1)", False, 72),
             (155, "Image fixe (1)", False, 100), (260, "Audio (1)", False, 77)]
    for left, label, selected, width in chips:
        rounded(draw, (left, 215, left + width, 239), 12, ACCENT_BG if selected else CARD,
                ACCENT if selected else SEPARATOR)
        draw.text((left + 9, 220), label, font=font(10), fill=TEXT if selected else MUTED)

    entries = [
        ("VIDÉO", "Plan vidéo synthétique.mp4", "VIDÉO · 6,0 s", (67, 104, 135)),
        ("IMAGE", "Visuel synthétique.png", "IMAGE · 1280 × 720", (91, 85, 110)),
        ("AUDIO", "Voix synthétique.wav", "AUDIO · 6,0 s", (89, 102, 88)),
    ]
    for index, (kind, name, detail, swatch) in enumerate(entries):
        top = 246 + index * 76
        rounded(draw, (9, top, 422, top + 68), 5, CARD, SEPARATOR)
        rounded(draw, (21, top + 6, 95, top + 62), 4, THUMB)
        if kind == "IMAGE" or kind == "VIDÉO":
            draw.rectangle((25, top + 13, 91, top + 55), fill=swatch)
            draw.ellipse((70, top + 17, 82, top + 29), fill=(224, 196, 143))
            draw.polygon([(25, top + 51), (45, top + 32), (58, top + 45), (72, top + 35), (91, top + 55)], fill=(38, 52, 58))
        else:
            draw.line((29, top + 34, 87, top + 34), fill=swatch, width=1)
            for wave_x in range(31, 86, 4):
                half = 7 + ((wave_x * 11) % 15)
                draw.line((wave_x, top + 34 - half, wave_x, top + 34 + half), fill=(168, 139, 238), width=1)
        draw.text((105, top + 13), name, font=font(11), fill=TEXT)
        draw.text((105, top + 36), detail, font=font(10), fill=MUTED)
        draw_plus(draw, 83, top + 54, 11)

    draw_reader_identity(image, "02")
    draw_tabs(draw, active="02")
    draw_toolbar_and_empty_timeline(image)
    image.save(ROOT / "proposal-empty-chronology-1280x820.png")


def proposal_text_panel():
    source = CAPTURES / "current-build-text-panel-1280x820" / "editing-studio-montage-video.png"
    image = Image.open(source).convert("RGB")
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 103, 435, 493), fill=PANEL)
    draw.text((9, 108), "Texte", font=font(16, True), fill=TEXT)
    draw.text((9, 131), "Titres, textes standards et import de sous-titres.", font=font(11), fill=TEXT)
    rounded(draw, (9, 143, 219, 169), 5, CARD, SEPARATOR)
    draw.text((19, 149), "Templates et transitions CapCut…", font=font(10), fill=TEXT)

    rounded(draw, (9, 177, 410, 319), 7, PANEL, SEPARATOR)
    draw.text((20, 187), "Ajouter du texte", font=font(12, True), fill=TEXT)
    tile = (20, 209, 116, 305)
    rounded(draw, tile, 8, PANEL_RAISED, SEPARATOR)
    draw.text((68, 244), "Texte par", font=font(14, True), fill=TEXT, anchor="mm")
    draw.text((68, 264), "défaut", font=font(14, True), fill=TEXT, anchor="mm")
    draw_plus(draw, 100, 289, 11)
    draw.text((129, 219), "Clique sur + ou glisse la tuile", font=font(10), fill=MUTED)
    draw.text((129, 237), "sur une piste pour ajouter un texte", font=font(10), fill=MUTED)
    draw.text((129, 255), "à la tête de lecture.", font=font(10), fill=MUTED)
    draw.text((20, 307), "1 clip de texte dans le montage actif.", font=font(9), fill=MUTED)

    draw.line((9, 333, 423, 333), fill=SEPARATOR)
    draw.text((9, 343), "Sous-titres & Légendes (CapCut)", font=font(12, True), fill=TEXT)
    draw.text((9, 366), "Précontrôle, conversion sécurisée et import direct comme clips", font=font(10), fill=TEXT)
    draw.text((9, 382), "de texte éditables.", font=font(10), fill=TEXT)
    rounded(draw, (9, 404, 351, 474), 6, PANEL_RAISED, SEPARATOR)
    draw.text((18, 412), "Projet CapCut lié", font=font(11, True), fill=TEXT)
    draw.text((18, 432), "projectId : gui-fixture", font=font(9), fill=MUTED)
    draw.text((18, 447), "Titre : Diagnostic natif — fixture synthétique", font=font(9), fill=MUTED)
    draw.text((18, 462), "Fixture synthétique uniquement", font=font(9), fill=(223, 190, 91))

    draw_reader_identity(image, "01")
    draw_tabs(draw, active="01")
    # Preserve the actual synthetic clips and existing control bar under the tab strip.
    draw.rectangle((0, 494, 1280, 529), fill=STRIP)
    draw.line((0, 528, 1280, 528), fill=SEPARATOR)
    pin_x, pin_y = 19, 505
    draw_pin(draw, pin_x, pin_y, TEXT)
    rounded(draw, (9, 500, 169, 525), 5, PANEL_RAISED)
    draw_pin(draw, 19, 505, TEXT)
    draw.text((37, 505), "Chronologie 01", font=font(12), fill=TEXT)
    draw.text((183, 505), "Chronologie 02", font=font(12), fill=MUTED)
    draw.rectangle((7, 534, 36, 563), fill=PANEL_RAISED)
    draw.line((15, 548, 28, 548), fill=TEXT, width=2)
    draw.line((21.5, 541, 21.5, 555), fill=TEXT, width=2)
    image.save(ROOT / "proposal-text-default-tile-1280x820.png")


def proposal_track_context_menu():
    image = Image.new("RGB", (620, 390), BG)
    draw = ImageDraw.Draw(image)
    draw.text((18, 15), "MONTAGE VIDÉO  /  MENU CONTEXTUEL DE PISTE", font=font(12, True), fill=TEXT)
    draw.text((18, 36), "État proposé · données synthétiques", font=font(10), fill=MUTED)
    draw.rectangle((0, 72, 620, 390), fill=PANEL)
    draw.rectangle((0, 107, 188, 168), fill=(36, 56, 59))
    draw.line((0, 107, 620, 107), fill=GRID)
    draw.line((15, 132, 26, 132), fill=MUTED, width=1)
    draw.line((15, 136, 26, 136), fill=MUTED, width=1)
    draw.ellipse((33, 129, 40, 136), outline=MUTED, width=1)
    draw.ellipse((47, 129, 54, 136), outline=MUTED, width=1)
    draw.text((105, 128), "Piste vidéo 1", font=font(11), fill=TEXT)
    draw.text((105, 148), "Piste vidéo / image", font=font(9), fill=ACCENT)
    draw.rectangle((188, 107, 620, 168), fill=PANEL)
    draw.line((188, 107, 188, 168), fill=SEPARATOR)

    menu = (105, 154, 384, 360)
    rounded(draw, menu, 7, (35, 37, 40), SEPARATOR)
    draw.text((120, 166), "Actions de la piste · Piste vidéo 1", font=font(10, True), fill=TEXT)
    draw.line((116, 190, 373, 190), fill=SEPARATOR)
    rows = [
        (200, "Renommer…", TEXT),
        (232, "Ajouter une piste au-dessus", TEXT),
        (264, "Ajouter une piste en dessous", TEXT),
        (304, "Déplacer vers le haut", MUTED),
        (336, "Supprimer la piste", (222, 111, 111)),
    ]
    for y, label, color in rows:
        draw.text((122, y), label, font=font(11), fill=color)
    draw.line((116, 296, 373, 296), fill=SEPARATOR)
    image.save(ROOT / "proposal-track-context-menu-620x390.png")


proposal_empty_chronology()
proposal_text_panel()
proposal_track_context_menu()
print("Maquettes proposées écrites dans", ROOT)
