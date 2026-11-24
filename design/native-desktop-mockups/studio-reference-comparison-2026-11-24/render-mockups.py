from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
FONT_PATH = Path(r"C:\Windows\Fonts\segoeui.ttf")
FONT_BOLD_PATH = Path(r"C:\Windows\Fonts\segoeuib.ttf")

BG = "#f6f7f9"
STRIP = "#eff2f5"
PANEL = "#ffffff"
PANEL_HEADER = "#f5f7f9"
RAISED = "#f1f4f7"
SEPARATOR = "#d8dce1"
TEXT = "#1f2328"
MUTED = "#555d66"
DISABLED = "#858e96"
ACCENT = "#0e7490"
ACCENT_PALE = "#d8eff3"
VIDEO = "#000000"
CLIP_VIDEO = "#d4ecef"
CLIP_HEAD = "#0e7490"
CLIP_TEXT = "#d9efe2"
CLIP_TEXT_HEAD = "#228056"


def font(size, bold=False):
    path = FONT_BOLD_PATH if bold else FONT_PATH
    try:
        return ImageFont.truetype(str(path), size)
    except OSError:
        return ImageFont.load_default()


def rounded(draw, box, fill, outline=None, radius=6, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def label(draw, xy, text, size=14, color=TEXT, bold=False, anchor=None):
    draw.text(xy, text, font=font(size, bold), fill=color, anchor=anchor)


def button(draw, box, text, active=False, primary=False, muted=False, size=13):
    fill = ACCENT_PALE if active else (ACCENT if primary else PANEL)
    outline = ACCENT if active or primary else SEPARATOR
    color = "#ffffff" if primary else (ACCENT if active else (DISABLED if muted else TEXT))
    rounded(draw, box, fill, outline, radius=5)
    x1, y1, x2, y2 = box
    label(draw, ((x1 + x2) / 2, (y1 + y2) / 2), text, size, color, anchor="mm")


def play_icon(draw, cx, cy, color=TEXT, paused=False):
    if paused:
        draw.rounded_rectangle((cx - 5, cy - 7, cx - 1, cy + 7), radius=1, fill=color)
        draw.rounded_rectangle((cx + 2, cy - 7, cx + 6, cy + 7), radius=1, fill=color)
    else:
        draw.polygon(((cx - 4, cy - 8), (cx + 7, cy), (cx - 4, cy + 8)), fill=color)


def top_chrome(draw, width):
    draw.rectangle((0, 0, width, 35), fill=STRIP)
    draw.line((0, 35, width, 35), fill=SEPARATOR)
    label(draw, (12, 10), "▣", 14, MUTED, bold=True)
    for x, text in [(48, "Fichier"), (113, "Modifier"), (191, "Affichage"), (281, "Aide")]:
        label(draw, (x, 10), text, 13, MUTED)
    picker_w = 300 if width > 1500 else 250
    cx = width // 2
    rounded(draw, (cx - picker_w // 2, 4, cx + picker_w // 2, 31), PANEL, SEPARATOR, radius=6)
    label(draw, (cx - picker_w // 2 + 14, 10), "Maison dans la forêt", 13, TEXT, bold=True)
    label(draw, (cx + picker_w // 2 - 20, 10), "v", 13, MUTED, bold=True)
    for x, name in [(width - 290, "Copilote"), (width - 205, "Enregistré")]:
        rounded(draw, (x, 6, x + 76, 29), PANEL, SEPARATOR, radius=10)
        label(draw, (x + 38, 17), name, 11, MUTED, anchor="mm")
    for x in (width - 90, width - 60, width - 30):
        draw.line((x - 5, 17, x + 5, 17), fill=MUTED, width=1)


def page_title(draw, width, y):
    draw.rectangle((0, y, width, y + 35), fill=BG)
    label(draw, (8, y + 8), "Comparaison", 18, TEXT, bold=True)
    rounded(draw, (width - 35, y + 4, width - 6, y + 31), PANEL, SEPARATOR, radius=5)
    label(draw, (width - 20, y + 17), "+", 19, MUTED, anchor="mm")


def toolbar(draw, width, y, compact=False):
    if not compact:
        draw.rectangle((0, y, width, y + 42), fill=STRIP)
        draw.line((0, y + 41, width, y + 41), fill=SEPARATOR)
        label(draw, (14, y + 14), "Exemples", 12, MUTED, bold=True)
        x = 100
        for n in range(1, 5):
            button(draw, (x, y + 7, x + 34, y + 35), str(n), active=n == 4, size=12)
            x += 36
        button(draw, (x + 4, y + 7, x + 94, y + 35), "Médias", size=12)
        x += 110
        button(draw, (x, y + 7, x + 92, y + 35), "Montage", active=True, size=12)
        x += 100
        button(draw, (x, y + 7, x + 122, y + 35), "Lire sélection", size=12)
        x += 130
        button(draw, (x, y + 7, x + 55, y + 35), "Prec. 1f", size=11)
        x += 61
        button(draw, (x, y + 7, x + 55, y + 35), "Suiv. 1f", size=11)
        x += 61
        button(draw, (x, y + 7, x + 84, y + 35), "Tout lire", size=12)
        x += 90
        button(draw, (x, y + 7, x + 98, y + 35), "Tout pause", size=12)
        share_w = 230
        button(draw, (width - share_w - 12, y + 6, width - 12, y + 36), "Copier comparaison (1 clic)", primary=True, size=12)
        return y + 42

    draw.rectangle((0, y, width, y + 69), fill=STRIP)
    draw.line((0, y + 68, width, y + 68), fill=SEPARATOR)
    label(draw, (12, y + 8), "Exemples", 12, MUTED, bold=True)
    x = 88
    for n in range(1, 5):
        button(draw, (x, y + 4, x + 34, y + 31), str(n), active=n == 1, size=12)
        x += 36
    button(draw, (x + 4, y + 4, x + 91, y + 31), "Médias", size=12)
    button(draw, (12, y + 36, 111, y + 63), "Montage", active=True, size=12)
    button(draw, (117, y + 36, 240, y + 63), "Lire sélection", size=12)
    button(draw, (246, y + 36, 305, y + 63), "Prec. 1f", size=11)
    button(draw, (311, y + 36, 372, y + 63), "Suiv. 1f", size=11)
    button(draw, (378, y + 36, 458, y + 63), "Tout lire", size=12)
    button(draw, (464, y + 36, 558, y + 63), "Tout pause", size=12)
    button(draw, (width - 218, y + 36, width - 12, y + 63), "Copier comparaison", primary=True, size=12)
    return y + 69


def stylized_frame(draw, rect, index):
    x1, y1, x2, y2 = rect
    w, h = x2 - x1, y2 - y1
    palettes = [
        ("#243547", "#e0a65f", "#c65c3d"),
        ("#202d42", "#6bb3b7", "#e0c171"),
        ("#42354d", "#d7a56c", "#87b7a8"),
        ("#252d34", "#d56c52", "#e5c680"),
    ]
    sky, accent, ground = palettes[index % len(palettes)]
    draw.rectangle(rect, fill=sky)
    draw.ellipse((x1 + w * .65, y1 + h * .14, x1 + w * .78, y1 + h * .34), fill="#f3d89a")
    draw.polygon(((x1, y1 + h * .72), (x1 + w * .27, y1 + h * .35), (x1 + w * .52, y1 + h * .75)), fill="#526571")
    draw.polygon(((x1 + w * .28, y1 + h * .78), (x1 + w * .62, y1 + h * .38), (x2, y1 + h * .8)), fill="#74817d")
    draw.rectangle((x1, y1 + h * .72, x2, y2), fill=ground)
    draw.rounded_rectangle((x1 + w * .44, y1 + h * .47, x1 + w * .57, y1 + h * .82), radius=max(2, int(w * .008)), fill=accent)
    # Minimal, deliberately synthetic composition frame; no user media is implied.
    draw.rectangle((x1 + w * .035, y1 + h * .07, x1 + w * .22, y1 + h * .1), fill="#ffffff")
    draw.rectangle((x1 + w * .035, y1 + h * .13, x1 + w * .17, y1 + h * .15), fill="#ffffff")


def draw_video_panel(draw, rect, title, compact=False):
    x1, y1, x2, y2 = rect
    draw.rectangle(rect, fill=PANEL, outline=SEPARATOR)
    draw.rectangle((x1, y1, x2, y1 + 34), fill=PANEL_HEADER)
    draw.line((x1, y1 + 34, x2, y1 + 34), fill=SEPARATOR)
    label(draw, (x1 + 10, y1 + 10), title, 13 if compact else 14, TEXT, bold=True)
    meta = "1920 × 1080 · 30 i/s"
    label(draw, (x2 - 150, y1 + 11), meta, 11, MUTED)
    pad = 10
    transport_h = 31
    video_top = y1 + 42
    video_bottom = y2 - transport_h - 12
    avail_w, avail_h = x2 - x1 - 2 * pad, video_bottom - video_top
    frame_w = min(avail_w, int(avail_h * 16 / 9))
    frame_h = int(frame_w * 9 / 16)
    vx = (x1 + x2 - frame_w) // 2
    vy = video_top + max(0, (avail_h - frame_h) // 2)
    draw.rectangle((vx, vy, vx + frame_w, vy + frame_h), fill=VIDEO)
    label(draw, (vx + frame_w // 2, vy + frame_h // 2), "Ajoute une vidéo pour démarrer l’aperçu", 12, "#8d969e", anchor="mm")
    base = y2 - 25
    label(draw, (x1 + 12, base), "00:00.000 / 00:00.000", 11, ACCENT)
    cx = (x1 + x2) // 2
    for px in (cx - 38, cx, cx + 38):
        rounded(draw, (px - 15, base - 10, px + 15, base + 17), PANEL, SEPARATOR, radius=5)
    play_icon(draw, cx, base + 3)
    return (vx, vy, vx + frame_w, vy + frame_h)


def draw_reference_card(draw, rect, index, menu_open=False, compact=False):
    x1, y1, x2, y2 = rect
    draw.rectangle(rect, fill=PANEL, outline=SEPARATOR)
    header_h = 30 if compact else 32
    draw.rectangle((x1, y1, x2, y1 + header_h), fill=PANEL_HEADER)
    draw.line((x1, y1 + header_h, x2, y1 + header_h), fill=SEPARATOR)
    label(draw, (x1 + 8, y1 + 8), f"Ex {index + 1}", 12 if compact else 13, ACCENT, bold=True)
    name = f"reference_{index + 1:02d}.mp4"
    label(draw, (x1 + 50, y1 + 8), name, 11 if compact else 12, TEXT)
    meta = "1920 × 1080 · 30 i/s"
    meta_w = 116 if x2 - x1 > 560 else 0
    if meta_w:
        label(draw, (x2 - 236, y1 + 9), meta, 9, MUTED)
    menu_w = 77
    button(draw, (x2 - menu_w - 48, y1 + 3, x2 - 48, y1 + header_h - 3), "Médias v", size=10)
    button(draw, (x2 - 42, y1 + 3, x2 - 5, y1 + header_h - 3), "Focus", size=9)

    footer_h = 51 if compact else 48
    video_top = y1 + header_h + 5
    video_bottom = y2 - footer_h - 3
    avail_w, avail_h = x2 - x1 - 12, video_bottom - video_top
    frame_w = min(avail_w, int(avail_h * 16 / 9))
    frame_h = int(frame_w * 9 / 16)
    vx = (x1 + x2 - frame_w) // 2
    vy = video_top + max(0, (avail_h - frame_h) // 2)
    stylized_frame(draw, (vx, vy, vx + frame_w, vy + frame_h), index)

    if menu_open:
        menu_x = x2 - min(290, x2 - x1 - 24)
        menu_y = y1 + header_h + 3
        menu_w = x2 - menu_x - 8
        menu_h = min(250, y2 - menu_y - 8)
        rounded(draw, (menu_x, menu_y, menu_x + menu_w, menu_y + menu_h), PANEL, SEPARATOR, radius=7)
        label(draw, (menu_x + 12, menu_y + 11), "+ Importer une vidéo exemple…", 11, TEXT)
        draw.line((menu_x + 8, menu_y + 34, menu_x + menu_w - 8, menu_y + 34), fill=SEPARATOR)
        label(draw, (menu_x + 12, menu_y + 43), "Références du projet", 10, MUTED, bold=True)
        for j, text in enumerate(("ref_inspiration.mp4", "scene_source.mov")):
            label(draw, (menu_x + 16, menu_y + 63 + j * 23), text, 11, TEXT)
        draw.line((menu_x + 8, menu_y + 112, menu_x + menu_w - 8, menu_y + 112), fill=SEPARATOR)
        label(draw, (menu_x + 12, menu_y + 121), "Vidéos du montage", 10, MUTED, bold=True)
        for j, text in enumerate(("clip_01.mp4", "clip_02.mp4")):
            label(draw, (menu_x + 16, menu_y + 141 + j * 23), text, 11, TEXT)

    # Scrub and individual controls stay grouped with this source.
    track_y = y2 - 37
    label(draw, (x1 + 8, track_y - 11), "00:42.100 / 01:12.000", 10, MUTED)
    sx1, sx2 = x1 + 125, x2 - 12
    draw.line((sx1, track_y - 4, sx2, track_y - 4), fill=SEPARATOR, width=3)
    draw.line((sx1, track_y - 4, sx1 + (sx2 - sx1) * .58, track_y - 4), fill=ACCENT, width=3)
    draw.ellipse((sx1 + (sx2 - sx1) * .58 - 4, track_y - 8, sx1 + (sx2 - sx1) * .58 + 4, track_y), fill=ACCENT)
    controls_y = y2 - 26
    label(draw, (x1 + 9, controls_y - 5), "Lire   Prec. 1f   Suiv. 1f", 10, TEXT)
    button(draw, (x1 + 108, controls_y - 12, x1 + 154, controls_y + 13), "Lier", active=index < 2, size=10)
    label(draw, (x1 + 162, controls_y - 5), "Muet", 10, MUTED)
    if x2 - x1 > 400:
        label(draw, (x1 + 204, controls_y - 5), "A     B     Boucle", 10, MUTED)
        button(draw, (x2 - 74, controls_y - 12, x2 - 8, controls_y + 13), "Copier", size=10)
    return (vx, vy, vx + frame_w, vy + frame_h)


def draw_timeline(draw, width, top, bottom, compact=False):
    draw.rectangle((0, top, width, bottom), fill=PANEL, outline=SEPARATOR)
    header_h = 34 if compact else 38
    draw.rectangle((0, top, width, top + header_h), fill=STRIP)
    label(draw, (12, top + 10), "Timeline", 13, TEXT, bold=True)
    label(draw, (width - 255, top + 10), "Zoom   -   [---------]   +", 11, MUTED)
    ruler_y = top + header_h + 7
    label(draw, (12, ruler_y + 2), "00:00.000", 10, MUTED)
    track_x = 172 if width > 1500 else 132
    usable = width - track_x - 10
    tick_step = usable / 10
    for i in range(11):
        x = track_x + i * tick_step
        draw.line((x, ruler_y + 16, x, bottom - 8), fill="#e6e9ec")
        if i < 10:
            label(draw, (x + 3, ruler_y + 1), f"00:{i:02d}.000", 9, MUTED)
    tracks_top = ruler_y + 22
    row_h = 42 if compact else 48
    for i, name in enumerate(("Piste 1", "Piste 2")):
        y = tracks_top + i * row_h
        draw.rectangle((0, y, track_x - 1, y + row_h - 1), fill=STRIP)
        label(draw, (12, y + 14), name, 11, TEXT)
        draw.line((track_x, y + row_h - 1, width, y + row_h - 1), fill=SEPARATOR)
    if bottom - tracks_top > row_h + 6:
        clip = (track_x + 2, tracks_top + 4, track_x + min(usable * .27, 240), tracks_top + row_h - 4)
        rounded(draw, clip, CLIP_VIDEO, "#a6cdd2", radius=4)
        draw.rectangle((clip[0], clip[1], clip[0] + 6, clip[3]), fill=CLIP_HEAD)
        label(draw, (clip[0] + 12, clip[1] + 8), "Plan · vidéo", 10, TEXT)
        clip2 = (clip[2] + 5, clip[1], min(width - 14, clip[2] + 260), clip[3])
        rounded(draw, clip2, CLIP_TEXT, "#b6d7c3", radius=4)
        draw.rectangle((clip2[0], clip2[1], clip2[0] + 6, clip2[3]), fill=CLIP_TEXT_HEAD)
        label(draw, (clip2[0] + 12, clip2[1] + 8), "Titre · texte", 10, TEXT)
    playhead_x = track_x + usable * .31
    draw.line((playhead_x, ruler_y - 3, playhead_x, bottom - 7), fill="#68737c", width=2)
    draw.polygon(((playhead_x - 5, ruler_y - 5), (playhead_x + 5, ruler_y - 5), (playhead_x, ruler_y + 3)), fill="#68737c")


def render_wide(menu_open=False):
    width, height = 1920, 1028
    image = Image.new("RGB", (width, height), BG)
    d = ImageDraw.Draw(image)
    top_chrome(d, width)
    page_title(d, width, 36)
    toolbar_bottom = toolbar(d, width, 72, compact=False)
    main_top, timeline_top = toolbar_bottom + 6, 680
    timeline_bottom = height - 1
    # The plan's 45/55 split keeps the composition and examples visible together.
    split = 860
    d.rectangle((0, main_top, width, timeline_top - 9), fill=BG)
    draw_video_panel(d, (8, main_top, split - 5, timeline_top - 14), "Aperçu du montage")
    right = (split + 4, main_top, width - 8, timeline_top - 14)
    d.rectangle(right, fill=BG, outline=SEPARATOR)
    d.rectangle((right[0], right[1], right[2], right[1] + 34), fill=PANEL_HEADER)
    label(d, (right[0] + 10, right[1] + 10), "Lecteurs exemples · 4", 14, TEXT, bold=True)
    label(d, (right[2] - 178, right[1] + 11), "00:42.100 · 30 i/s", 11, MUTED)
    gx1, gy1, gx2, gy2 = right[0] + 8, right[1] + 42, right[2] - 8, right[3] - 8
    gap_x, gap_y = 8, 7
    cw = (gx2 - gx1 - gap_x) // 2
    ch = (gy2 - gy1 - gap_y) // 2
    for i in range(4):
        row, col = divmod(i, 2)
        x1 = gx1 + col * (cw + gap_x)
        y1 = gy1 + row * (ch + gap_y)
        draw_reference_card(d, (x1, y1, x1 + cw, y1 + ch), i, menu_open=menu_open and i == 0)
    draw_timeline(d, width, timeline_top, timeline_bottom)
    return image


def render_compact(menu_open=False):
    width, height = 1280, 820
    image = Image.new("RGB", (width, height), BG)
    d = ImageDraw.Draw(image)
    top_chrome(d, width)
    page_title(d, width, 36)
    toolbar_bottom = toolbar(d, width, 72, compact=True)
    main_top, timeline_top = toolbar_bottom + 5, 540
    split = 576
    d.rectangle((0, main_top, width, timeline_top - 8), fill=BG)
    draw_video_panel(d, (6, main_top, split - 4, timeline_top - 12), "Aperçu")
    right = (split + 4, main_top, width - 6, timeline_top - 12)
    d.rectangle(right, fill=PANEL, outline=SEPARATOR)
    draw_reference_card(d, (right[0] + 6, right[1] + 6, right[2] - 6, right[3] - 6), 0,
                        menu_open=menu_open, compact=True)
    draw_timeline(d, width, timeline_top, height - 1, compact=True)
    return image


if __name__ == "__main__":
    ROOT.mkdir(parents=True, exist_ok=True)
    render_wide().save(ROOT / "comparison-wide-four-examples.png")
    render_compact().save(ROOT / "comparison-compact-one-example.png")
    render_compact(menu_open=True).save(ROOT / "comparison-compact-media-menu.png")
