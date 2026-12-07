from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
WIDTH, HEIGHT = 1920, 1080
FONT = "C:/Windows/Fonts/segoeui.ttf"
FONT_BOLD = "C:/Windows/Fonts/seguisb.ttf"
MONO = "C:/Windows/Fonts/consola.ttf"

C = {
    "app": "#111215",
    "title": "#181a1f",
    "sidebar": "#15171c",
    "panel": "#1b1d23",
    "surface": "#22242c",
    "hover": "#2a2d37",
    "line": "#343740",
    "text": "#eef0f5",
    "secondary": "#adb1bf",
    "muted": "#7b8091",
    "accent": "#22b8cf",
    "accent_soft": "#17343a",
    "warning": "#f0ca5c",
    "error": "#ff8585",
    "video": "#25536a",
    "audio": "#304d41",
    "text_clip": "#514332",
}


def f(size, bold=False, mono=False):
    return ImageFont.truetype(MONO if mono else (FONT_BOLD if bold else FONT), size)


def box(d, xy, fill, radius=8, outline=None, width=1):
    d.rounded_rectangle(xy, radius=radius, fill=fill, outline=outline, width=width)


def label(d, xy, value, size=12, color=None, bold=False, mono=False, anchor="la"):
    d.text(xy, value, font=f(size, bold, mono), fill=color or C["text"], anchor=anchor)


def button(d, xy, value, active=False, width=None):
    x, y = xy
    width = width or max(72, int(d.textlength(value, font=f(12))) + 22)
    box(d, (x, y, x + width, y + 30), C["accent_soft"] if active else C["surface"], 6)
    label(d, (x + width / 2, y + 15), value, 12, C["accent"] if active else C["secondary"], active, anchor="mm")
    return width


def icon(d, name, center, color=None, size=14):
    cx, cy = center
    c = color or C["secondary"]
    half = size / 2
    if name == "play":
        d.polygon([(cx - half * 0.65, cy - half), (cx + half, cy), (cx - half * 0.65, cy + half)], fill=c)
    elif name == "pause":
        d.rectangle((cx - 4, cy - 6, cx - 1, cy + 6), fill=c)
        d.rectangle((cx + 2, cy - 6, cx + 5, cy + 6), fill=c)
    elif name in ("step_back", "step_forward"):
        direction = -1 if name == "step_back" else 1
        x = cx + direction * 2
        d.polygon([(x, cy - 6), (x - direction * 8, cy), (x, cy + 6)], fill=c)
        bar_x = cx - direction * 5
        d.line((bar_x, cy - 6, bar_x, cy + 6), fill=c, width=2)
    elif name == "stop":
        d.rectangle((cx - 5, cy - 5, cx + 5, cy + 5), fill=c)
    elif name in ("expand", "fullscreen"):
        inset = 2 if name == "fullscreen" else 3
        length = 5
        for sx, sy in [(-1, -1), (1, -1), (-1, 1), (1, 1)]:
            x, y = cx + sx * (half - inset), cy + sy * (half - inset)
            d.line((x, y, x + sx * length, y), fill=c, width=2)
            d.line((x, y, x, y + sy * length), fill=c, width=2)
    elif name == "panels":
        d.rounded_rectangle((cx - 7, cy - 6, cx + 7, cy + 6), radius=2, outline=c, width=1)
        d.line((cx - 2, cy - 5, cx - 2, cy + 5), fill=c, width=2)
    elif name == "add":
        d.line((cx - 6, cy, cx + 6, cy), fill=c, width=2)
        d.line((cx, cy - 6, cx, cy + 6), fill=c, width=2)
    elif name == "select":
        d.polygon([(cx - 5, cy - 7), (cx + 4, cy + 1), (cx, cy + 2), (cx - 1, cy + 7)], fill=c)
    elif name == "move":
        d.line((cx - 6, cy, cx + 6, cy), fill=c, width=1)
        d.line((cx, cy - 6, cx, cy + 6), fill=c, width=1)
        for points in [
            [(cx - 7, cy), (cx - 3, cy - 2), (cx - 3, cy + 2)],
            [(cx + 7, cy), (cx + 3, cy - 2), (cx + 3, cy + 2)],
            [(cx, cy - 7), (cx - 2, cy - 3), (cx + 2, cy - 3)],
            [(cx, cy + 7), (cx - 2, cy + 3), (cx + 2, cy + 3)],
        ]:
            d.polygon(points, fill=c)
    elif name == "zoom":
        d.ellipse((cx - 6, cy - 6, cx + 3, cy + 3), outline=c, width=1)
        d.line((cx + 2, cy + 2, cx + 7, cy + 7), fill=c, width=2)
    elif name == "grid":
        for ox in (-3, 3):
            for oy in (-3, 3):
                d.rectangle((cx + ox - 2, cy + oy - 2, cx + ox + 1, cy + oy + 1), outline=c, width=1)
    elif name in ("undo", "redo"):
        direction = -1 if name == "undo" else 1
        d.arc((cx - 6, cy - 5, cx + 6, cy + 6), 200 if direction < 0 else -20, 330 if direction < 0 else 110, fill=c, width=1)
        tip_x = cx + direction * 6
        d.polygon([(tip_x, cy - 5), (tip_x - direction * 5, cy - 5), (tip_x - direction * 2, cy - 1)], fill=c)
    elif name == "split":
        d.ellipse((cx - 6, cy - 6, cx - 2, cy - 2), outline=c, width=1)
        d.ellipse((cx + 2, cy + 2, cx + 6, cy + 6), outline=c, width=1)
        d.line((cx - 3, cy - 3, cx + 4, cy + 4), fill=c, width=1)
    elif name == "eye":
        d.ellipse((cx - 6, cy - 4, cx + 6, cy + 4), outline=c, width=1)
        d.ellipse((cx - 2, cy - 2, cx + 2, cy + 2), fill=c)
    elif name == "speaker":
        d.polygon([(cx - 6, cy - 3), (cx - 2, cy - 3), (cx + 2, cy - 6), (cx + 2, cy + 6), (cx - 2, cy + 3), (cx - 6, cy + 3)], outline=c)
        d.arc((cx - 3, cy - 6, cx + 7, cy + 6), -55, 55, fill=c, width=1)
    elif name == "lock":
        d.rounded_rectangle((cx - 5, cy - 1, cx + 5, cy + 6), radius=1, outline=c, width=1)
        d.arc((cx - 3, cy - 6, cx + 3, cy + 2), 180, 360, fill=c, width=1)


def icon_button(d, xy, name, active=False, size=30):
    x, y = xy
    box(d, (x, y, x + size, y + size), C["accent_soft"] if active else C["surface"], 6)
    icon(d, name, (x + size / 2, y + size / 2), C["accent"] if active else C["secondary"])


def shell(draw, state):
    draw.rectangle((0, 0, WIDTH, HEIGHT), fill=C["app"])
    draw.rectangle((0, 0, WIDTH, 38), fill=C["title"])
    label(draw, (16, 19), "Track Content", 13, C["text"], True, anchor="lm")
    label(draw, (132, 19), "Fichier     Modifier     Affichage     Aide", 12, C["secondary"], anchor="lm")
    box(draw, (690, 5, 1160, 33), C["surface"], 7)
    label(draw, (710, 19), "Projet actif", 12, C["text"], True, anchor="lm")
    draw.line((1806, 19, 1817, 19), fill=C["secondary"], width=1)
    draw.rectangle((1838, 14, 1847, 23), outline=C["secondary"], width=1)
    draw.line((1863, 14, 1871, 23), fill=C["secondary"], width=1)
    draw.line((1871, 14, 1863, 23), fill=C["secondary"], width=1)

    draw.rectangle((0, 38, WIDTH, 72), fill=C["title"])
    label(draw, (18, 55), "Studio de montage", 12, C["text"], True, anchor="lm")
    label(draw, (225, 55), "Accueil agents", 11, C["muted"], anchor="lm")
    label(draw, (333, 55), "Navigateur", 11, C["muted"], anchor="lm")

    draw.rectangle((0, 72, 205, HEIGHT), fill=C["sidebar"])
    label(draw, (16, 98), "Track Content", 14, C["text"], True, anchor="lm")
    label(draw, (16, 130), "VUES DU STUDIO", 10, C["muted"], True, anchor="lm")
    views = ["Montage vidéo", "Comparaison", "Timeline", "Texte", "Audio",
             "Visuels", "Rythme", "Code & Artefacts", "Frame sélectionnée", "Lecteur vidéo"]
    y = 156
    for view in views:
        if view == "Timeline":
            box(draw, (8, y - 14, 197, y + 14), C["accent_soft"], 7)
            draw.rounded_rectangle((8, y - 14, 11, y + 14), radius=2, fill=C["accent"])
            label(draw, (22, y), view, 12, C["accent"], True, anchor="lm")
        else:
            label(draw, (22, y), view, 12, C["secondary"], anchor="lm")
        y += 34
    draw.line((12, 510, 193, 510), fill=C["line"], width=1)
    button(draw, (15, 526), "+ Nouveau projet / montage", width=175)
    label(draw, (18, 578), "PROJETS ACTIFS", 10, C["muted"], True, anchor="lm")
    label(draw, (22, 604), "Projet actif", 11, C["secondary"], anchor="lm")

    draw.rectangle((205, 72, WIDTH, HEIGHT), fill=C["app"])
    return (215, 80, 1910, 1070)


def draw_timeline(d, top, expanded=False):
    left, right = 215, 1910
    box(d, (left, top, right, 1070), C["panel"], 10)
    d.rectangle((left + 1, top + 1, right - 1, top + 38), fill=C["surface"])
    icon_button(d, (left + 4, top + 4), "add", active=True, size=30)
    button(d, (left + 46, top + 4), "Calque", True, 86)
    for i, name in enumerate(["select", "move", "zoom", "grid", "undo", "redo", "split", "panels"]):
        icon(d, name, (left + 174 + i * 36, top + 20))
    label(d, (left + 700, top + 20), "00:00.000", 12, C["text"], mono=True, anchor="mm")
    label(d, (right - 292, top + 20), "−", 14, C["secondary"], anchor="mm")
    d.line((right - 268, top + 20, right - 207, top + 20), fill=C["muted"], width=2)
    d.ellipse((right - 240, top + 16, right - 232, top + 24), fill=C["text"])
    label(d, (right - 185, top + 20), "+", 14, C["secondary"], anchor="mm")

    ruler_y = top + 40
    d.rectangle((left + 1, ruler_y, right - 1, ruler_y + 30), fill="#17191e")
    label(d, (left + 170, ruler_y + 16), "00:00.000       00:05.000       00:10.000       00:15.000       00:20.000       00:25.000       00:30.000", 10, C["secondary"], mono=True, anchor="lm")
    header_x = left + 10
    lane_x = left + 174
    tracks = [("Vidéo 1", C["video"]), ("Texte 1", C["text_clip"]), ("Audio 1", C["audio"])]
    row_y = ruler_y + 32
    row_h = max(60, int((1070 - row_y - 20) / len(tracks)))
    for idx, (name, clip_color) in enumerate(tracks):
        y = row_y + idx * row_h
        d.rectangle((left + 1, y, right - 1, y + row_h), fill="#191b21" if idx % 2 == 0 else "#17191e")
        d.rectangle((left + 1, y, lane_x, y + row_h), fill=C["sidebar"])
        icon(d, "lock", (header_x + 16, y + 22), size=11)
        icon(d, "eye", (header_x + 39, y + 22), size=11)
        icon(d, "speaker", (header_x + 60, y + 22), size=11)
        label(d, (header_x + 74, y + 22), name, 11, C["text"], anchor="lm")
        d.line((lane_x, y, lane_x, y + row_h), fill=C["line"], width=1)
        for tick in range(1, 12):
            x = lane_x + tick * 132
            d.line((x, y, x, y + row_h), fill="#252832", width=1)
        clip = (lane_x + 12, y + 10, lane_x + 665, y + row_h - 10)
        selected = expanded and idx == 2
        box(d, clip, clip_color, 7, C["accent"] if selected else None, 2 if selected else 1)
        label(d, (clip[0] + 12, clip[1] + 15), f"{name} · Extrait", 10, C["text"], True, anchor="lm")
        if idx == 2:
            for x in range(clip[0] + 18, clip[2] - 8, 11):
                d.line((x, clip[1] + 27, x, clip[3] - 6), fill="#8bd4b0", width=1)
    playhead_x = lane_x + 570
    d.line((playhead_x, ruler_y, playhead_x, 1060), fill=C["accent"], width=2)
    d.polygon([(playhead_x - 6, ruler_y), (playhead_x + 6, ruler_y), (playhead_x, ruler_y + 8)], fill=C["accent"])


def draw_stage(d, rect, state, menu=False):
    x0, y0, x1, y1 = rect
    box(d, rect, C["panel"], 10)
    d.rectangle((x0 + 1, y0 + 1, x1 - 1, y0 + 39), fill=C["surface"])
    label(d, (x0 + 16, y0 + 20), "Lecteur · Chronologie 01", 13, C["text"], True, anchor="lm")
    button(d, (x0 + 252, y0 + 5), "16:9", width=72)
    button(d, (x0 + 332, y0 + 5), "Ajuster", width=82)
    icon(d, "expand", (x1 - 28, y0 + 20))

    vx0, vy0, vx1, vy1 = x0 + 12, y0 + 48, x1 - 12, y1 - 74
    d.rectangle((vx0, vy0, vx1, vy1), fill="#08090c")
    if state == "inspector":
        frame_width = min((vx1 - vx0) * 0.7, (vy1 - vy0) * 1.4)
        frame_height = frame_width * 9 / 16
        frame_left = (vx0 + vx1 - frame_width) / 2
        frame_top = (vy0 + vy1 - frame_height) / 2
        box(d, (frame_left, frame_top, frame_left + frame_width, frame_top + frame_height), "#151a22", 8)
        label(d, ((vx0 + vx1) / 2, (vy0 + vy1) / 2), "Aperçu du clip sélectionné", 14, C["secondary"], anchor="mm")
    else:
        box(d, (vx0 + 520, vy0 + 44, vx1 - 520, vy1 - 48), "#151a22", 8)
        label(d, ((vx0 + vx1) / 2, vy0 + 128), "Lecteur", 14, C["muted"], anchor="mm")

    d.rectangle((x0 + 1, y1 - 66, x1 - 1, y1 - 1), fill=C["surface"])
    for i, name in enumerate(["step_back", "play", "step_forward", "stop"]):
        icon_button(d, (x0 + 14 + i * 34, y1 - 48), name, size=30)
    label(d, (x0 + 240, y1 - 33), "00:08.420 / 00:31.800", 12, C["text"], mono=True, anchor="lm")
    menu_x = x1 - 76
    icon_button(d, (menu_x, y1 - 49), "panels", state == "inspector")
    icon_button(d, (menu_x + 36, y1 - 49), "fullscreen")
    if menu:
        pop = (x1 - 236, y1 - 352, x1 - 12, y1 - 57)
        box(d, pop, C["panel"], 10)
        label(d, (pop[0] + 16, pop[1] + 19), "Panneaux", 13, C["text"], True, anchor="lm")
        d.line((pop[0] + 10, pop[1] + 36, pop[2] - 10, pop[1] + 36), fill=C["line"], width=1)
        rows = ["Médias", "Texte", "Calques", "Skills", "Templates", "Inspecteur", "Bibliothèque"]
        for i, value in enumerate(rows):
            yy = pop[1] + 56 + i * 33
            if value == "Médias":
                box(d, (pop[0] + 8, yy - 14, pop[2] - 8, yy + 14), C["accent_soft"], 5)
            label(d, (pop[0] + 20, yy), value, 12, C["accent"] if value == "Médias" else C["text"], value == "Médias", anchor="lm")
            if value == "Médias":
                d.line((pop[2] - 23, yy, pop[2] - 19, yy + 4), fill=C["accent"], width=2)
                d.line((pop[2] - 19, yy + 4, pop[2] - 12, yy - 4), fill=C["accent"], width=2)


def draw_inspector(d, rect):
    x0, y0, x1, y1 = rect
    box(d, rect, C["panel"], 10)
    d.rectangle((x0 + 1, y0 + 1, x1 - 1, y0 + 38), fill=C["surface"])
    label(d, (x0 + 14, y0 + 20), "Inspecteur", 13, C["text"], True, anchor="lm")
    label(d, (x0 + 14, y0 + 58), "AUDIO", 10, C["accent"], True, anchor="lm")
    label(d, (x0 + 14, y0 + 80), "Clip audio sélectionné", 12, C["text"], True, anchor="lm")
    label(d, (x0 + 14, y0 + 99), "Piste Audio 1", 10, C["secondary"], anchor="lm")
    d.line((x0 + 12, y0 + 116, x1 - 12, y0 + 116), fill=C["line"], width=1)
    label(d, (x0 + 14, y0 + 133), "PAUSES DU CLIP", 10, C["accent"], True, anchor="lm")
    label(d, (x0 + 14, y0 + 157), "Seuil (dB)", 10, C["secondary"], anchor="lm")
    box(d, (x1 - 92, y0 + 143, x1 - 14, y0 + 168), C["surface"], 5)
    label(d, (x1 - 52, y0 + 155), "−36", 11, C["text"], mono=True, anchor="mm")
    label(d, (x0 + 14, y0 + 188), "Durée min. (s)", 10, C["secondary"], anchor="lm")
    box(d, (x1 - 92, y0 + 174, x1 - 14, y0 + 199), C["surface"], 5)
    label(d, (x1 - 52, y0 + 186), "0,60", 11, C["text"], mono=True, anchor="mm")
    label(d, (x0 + 14, y0 + 219), "Garder au bord (s)", 10, C["secondary"], anchor="lm")
    box(d, (x1 - 92, y0 + 205, x1 - 14, y0 + 230), C["surface"], 5)
    label(d, (x1 - 52, y0 + 217), "0,12", 11, C["text"], mono=True, anchor="mm")
    button(d, (x0 + 14, y0 + 239), "Analyser les pauses", True, int(x1 - x0 - 28))
    label(d, (x0 + 14, y0 + 286), "6 plages détectées · 8,32 s au total", 10, C["text"], True, anchor="lm")
    label(d, (x0 + 14, y0 + 306), "8,32 s sélectionnées", 10, C["secondary"], anchor="lm")
    button(d, (x0 + 14, y0 + 316), "Tout cocher", width=94)
    button(d, (x0 + 114, y0 + 316), "Tout décocher", width=112)
    rows = [
        ("00:04.200 – 00:05.320", "1,12 s"),
        ("00:11.300 – 00:12.000", "0,70 s"),
        ("00:25.500 – 00:27.100", "1,60 s"),
    ]
    for i, (tc, duration) in enumerate(rows):
        yy = y0 + 360 + i * 23
        d.rectangle((x0 + 15, yy - 5, x0 + 25, yy + 5), outline=C["accent"], width=1)
        d.line((x0 + 17, yy, x0 + 19, yy + 3), fill=C["accent"], width=1)
        d.line((x0 + 19, yy + 3, x0 + 24, yy - 3), fill=C["accent"], width=1)
        label(d, (x0 + 38, yy), tc, 9, C["text"], mono=True, anchor="lm")
        label(d, (x1 - 12, yy), duration, 9, C["secondary"], anchor="rm")
    d.rounded_rectangle((x1 - 8, y0 + 355, x1 - 6, y0 + 445), radius=1, fill=C["line"])
    d.rounded_rectangle((x1 - 9, y0 + 365, x1 - 5, y0 + 398), radius=2, fill=C["muted"])
    label(d, (x0 + 14, y0 + 455), "Les plages cochées seront retirées.", 9, C["secondary"], anchor="lm")
    button(d, (x0 + 14, y1 - 43), "Appliquer 6 coupes", True, int(x1 - x0 - 28))


def render_default():
    image = Image.new("RGB", (WIDTH, HEIGHT), C["app"])
    d = ImageDraw.Draw(image)
    left, top, right, bottom = shell(d, "default")
    timeline_top = 548
    draw_stage(d, (left, top, right, timeline_top - 8), "default")
    box(d, (WIDTH // 2 - 22, timeline_top - 5, WIDTH // 2 + 22, timeline_top - 1), C["muted"], 2)
    draw_timeline(d, timeline_top)
    image.save(ROOT / "proposal-timeline-default-1920x1080.png")


def render_menu():
    image = Image.new("RGB", (WIDTH, HEIGHT), C["app"])
    d = ImageDraw.Draw(image)
    left, top, right, bottom = shell(d, "menu")
    timeline_top = 548
    draw_stage(d, (left, top, right, timeline_top - 8), "default", menu=True)
    box(d, (WIDTH // 2 - 22, timeline_top - 5, WIDTH // 2 + 22, timeline_top - 1), C["muted"], 2)
    draw_timeline(d, timeline_top)
    image.save(ROOT / "proposal-timeline-panel-menu-1920x1080.png")


def render_inspector():
    image = Image.new("RGB", (WIDTH, HEIGHT), C["app"])
    d = ImageDraw.Draw(image)
    left, top, right, bottom = shell(d, "inspector")
    timeline_top = 548
    content_width = right - left
    left_width, inspector_width, gap = int(content_width * 0.34), int(content_width * 0.31), 8
    preview_left = left + left_width + gap
    preview_right = right - inspector_width - gap
    box(d, (left, top, left + left_width, timeline_top - 8), C["panel"], 10)
    d.rectangle((left + 1, top + 1, left + left_width - 1, top + 38), fill=C["surface"])
    label(d, (left + 14, top + 20), "Médias", 13, C["text"], True, anchor="lm")
    button(d, (left + 14, top + 52), "Importer", True, 82)
    label(d, (left + 14, top + 103), "Médias du projet", 10, C["muted"], True, anchor="lm")
    label(d, (left + 14, top + 134), "Clip vidéo 01", 11, C["text"], anchor="lm")
    label(d, (left + 14, top + 158), "Clip audio 01", 11, C["text"], anchor="lm")
    draw_stage(d, (preview_left, top, preview_right, timeline_top - 8), "inspector")
    draw_inspector(d, (preview_right + gap, top, right, timeline_top - 8))
    box(d, (WIDTH // 2 - 22, timeline_top - 5, WIDTH // 2 + 22, timeline_top - 1), C["muted"], 2)
    draw_timeline(d, timeline_top, expanded=True)
    image.save(ROOT / "proposal-timeline-inspector-pauses-1920x1080.png")


if __name__ == "__main__":
    render_default()
    render_menu()
    render_inspector()
