from __future__ import annotations

import argparse
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
COLORS = {
    "page": "#151619",
    "panel": "#202227",
    "panel2": "#25282e",
    "raised": "#2a2d34",
    "stroke": "#383c45",
    "soft_stroke": "#30343b",
    "text": "#eef0f4",
    "muted": "#a2a8b3",
    "subtle": "#737b88",
    "cyan": "#39c8d7",
    "cyan_dark": "#153f46",
    "violet": "#a988f0",
    "violet_dark": "#352c4d",
    "green": "#53d6a0",
    "green_dark": "#1b4236",
    "amber": "#f1b65c",
    "red": "#ec7777",
}


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    names = [
        "C:/Windows/Fonts/seguisb.ttf" if bold else "C:/Windows/Fonts/segoeui.ttf",
        "C:/Windows/Fonts/arialbd.ttf" if bold else "C:/Windows/Fonts/arial.ttf",
    ]
    for name in names:
        if Path(name).exists():
            return ImageFont.truetype(name, size)
    return ImageFont.load_default()


def rounded(draw: ImageDraw.ImageDraw, box, fill, outline=None, radius=7, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def text(draw, xy, value, size=12, fill=None, bold=False, anchor=None):
    effective_size = max(9, round(size * 1.08))
    draw.text(xy, value, font=font(effective_size, bold), fill=fill or COLORS["text"], anchor=anchor)


def button(draw, box, label, *, fill=None, outline=None, color=None, size=11, bold=False):
    rounded(
        draw,
        box,
        fill or COLORS["raised"],
        outline or COLORS["stroke"],
        radius=5,
    )
    x0, y0, x1, y1 = box
    text(draw, ((x0 + x1) / 2, (y0 + y1) / 2), label, size, color, bold, "mm")


def pill(draw, x, y, label, color, fill, *, size=9, pad_x=7, height=19):
    width = int(draw.textlength(label, font=font(size, True))) + pad_x * 2
    rounded(draw, (x, y, x + width, y + height), fill, fill, radius=9)
    text(draw, (x + pad_x, y + height / 2), label, size, color, True, "lm")
    return width


def scenic_image(width: int, height: int, scene: str) -> Image.Image:
    image = Image.new("RGB", (width, height), "#192433")
    d = ImageDraw.Draw(image)
    if scene == "street":
        d.rectangle((0, 0, width, int(height * 0.56)), fill="#415e78")
        d.rectangle((0, int(height * 0.56), width, height), fill="#62584f")
        d.ellipse((int(width * 0.67), int(height * 0.08), int(width * 0.80), int(height * 0.40)), fill="#e9bf78")
        d.polygon([(0, height), (0, height * 0.33), (width * 0.34, height * 0.38), (width * 0.58, height),], fill="#a57853")
        d.polygon([(width, height), (width, height * 0.30), (width * 0.69, height * 0.34), (width * 0.48, height),], fill="#87674e")
        d.polygon([(width * 0.23, height), (width * 0.50, height * 0.55), (width * 0.76, height),], fill="#343b43")
        window_w = max(6, int(width * .045))
        window_h = max(8, int(height * .15))
        for bx, by in [(0.07, .47), (.18, .47), (.80, .43), (.90, .44)]:
            x, y = int(width * bx), int(height * by)
            d.rectangle((x, y, x + window_w, y + window_h), fill="#29313a")
            d.rectangle((x + 2, y + 2, x + window_w - 2, y + window_h - 2), fill="#d7b17a")
        d.line((width * .5, height * .57, width * .5, height), fill="#b9a78c", width=max(1, width // 210))
    elif scene == "river":
        d.rectangle((0, 0, width, height * .52), fill="#3c4667")
        d.rectangle((0, height * .52, width, height), fill="#294c5a")
        d.ellipse((width * .13, height * .10, width * .31, height * .43), fill="#d8a365")
        d.polygon([(0, height * .69), (width * .30, height * .44), (width * .52, height * .54), (width, height * .42), (width, height), (0, height)], fill="#37616b")
        d.polygon([(0, height * .79), (width * .34, height * .52), (width * .47, height * .57), (width * .72, height), (0, height)], fill="#253d50")
        d.line((width * .43, height * .60, width * .92, height * .60), fill="#d0a166", width=max(2, width // 70))
        for k in range(5):
            y = int(height * (.70 + k * .055))
            d.line((width * .50, y, width * .95, y), fill="#7ea0a1", width=1)
    else:
        d.rectangle((0, 0, width, height), fill="#30364a")
        d.polygon([(width * .50, height * .04), (width * .88, height * .50), (width * .50, height * .96), (width * .12, height * .50)], fill="#9978bd")
        d.polygon([(width * .50, height * .10), (width * .78, height * .50), (width * .50, height * .90), (width * .22, height * .50)], fill="#4a87a0")
        d.polygon([(width * .50, height * .18), (width * .68, height * .50), (width * .50, height * .82), (width * .32, height * .50)], fill="#e1bb79")
        d.line((width * .5, 0, width * .5, height), fill="#d8c5a4", width=max(1, width // 150))
        d.line((0, height * .5, width, height * .5), fill="#d8c5a4", width=max(1, width // 150))
    return image


def image_card(canvas, box, scene, selected=False, *, video=False, title="", badge="", badge_color=None, badge_fill=None, duration=""):
    d = ImageDraw.Draw(canvas)
    x0, y0, x1, y1 = box
    rounded(
        d,
        box,
        COLORS["panel2"],
        COLORS["cyan"] if selected else COLORS["soft_stroke"],
        radius=7,
        width=2 if selected else 1,
    )
    pad = 6
    iw = max(24, x1 - x0 - pad * 2)
    ih = int(iw * 9 / 16)
    thumbnail = scenic_image(iw, ih, scene)
    canvas.paste(thumbnail, (x0 + pad, y0 + pad))
    image_draw = ImageDraw.Draw(canvas)
    if video:
        cx, cy = x0 + pad + iw // 2, y0 + pad + ih // 2
        image_draw.ellipse((cx - 12, cy - 12, cx + 12, cy + 12), fill="#11151a", outline="#ffffff")
        image_draw.polygon([(cx - 3, cy - 6), (cx - 3, cy + 6), (cx + 6, cy)], fill="#ffffff")
    if badge:
        pill(image_draw, x0 + pad + 5, y0 + pad + 5, badge, badge_color or COLORS["cyan"], badge_fill or COLORS["cyan_dark"], size=8, pad_x=5, height=17)
    if duration:
        rounded(image_draw, (x1 - 49, y0 + pad + 5, x1 - pad - 3, y0 + pad + 22), "#11151ad9", "#11151ad9", radius=8)
        text(image_draw, (x1 - 26, y0 + pad + 13), duration, 8, "#ffffff", True, "mm")
    title_y = y0 + pad + ih + 7
    text(image_draw, (x0 + pad + 1, title_y), title, 10, COLORS["text"], True)
    text(image_draw, (x0 + pad + 1, title_y + 16), "Archive locale · passage lié", 8, COLORS["muted"])


def draw_header(canvas, x, width, right):
    d = ImageDraw.Draw(canvas)
    d.rounded_rectangle((x, 46, right, 108), radius=8, fill="#303338", outline="#484c53", width=1)
    text(d, (x + 12, 61), "Visuels", 15, COLORS["text"], True)
    text(d, (x + 12, 82), "Diagnostic natif · fixture synthétique", 8, COLORS["muted"])
    text(d, (right - 265, 66), "Enregistré · rév. 4", 8, COLORS["muted"], anchor="rm")
    button(d, (right - 252, 53, right - 188, 79), "Recharger", size=8)
    button(d, (right - 180, 53, right - 112, 79), "Enregistrer", size=8)
    button(d, (right - 104, 53, right - 14, 79), "Tout transférer", fill="#2b2d32", outline="#383a41", color="#7c838d", size=8)

    labels = ["Montage vidéo", "Timeline", "Texte", "Audio", "Visuels", "Frame", "Lecteur vidéo"]
    widths = [112, 70, 52, 52, 68, 58, 98]
    cur = x + 10
    for label, tab_w in zip(labels, widths):
        if label == "Visuels":
            d.rounded_rectangle((cur, 87, cur + tab_w - 2, 105), radius=5, fill="#30333a")
            d.rectangle((cur + 7, 104, cur + tab_w - 9, 106), fill=COLORS["cyan"])
            color = COLORS["text"]
        else:
            color = COLORS["muted"]
        text(d, (cur + tab_w / 2, 96), label, 8, color, label == "Visuels", "mm")
        cur += tab_w


def draw_gallery(canvas, box, compact=False):
    d = ImageDraw.Draw(canvas)
    x0, y0, x1, y1 = box
    rounded(d, box, COLORS["panel"], COLORS["stroke"], radius=8)
    text(d, (x0 + 14, y0 + 17), "Galerie visuelle", 12, COLORS["text"], True)
    text(d, (x1 - 13, y0 + 18), "8 propositions", 8, COLORS["muted"], anchor="rm")
    chips_y = y0 + 34
    x = x0 + 12
    x += pill(d, x, chips_y, "Tout 8", COLORS["text"], COLORS["raised"], size=8, pad_x=7, height=18) + 5
    x += pill(d, x, chips_y, "Agent 5", COLORS["cyan"], COLORS["cyan_dark"], size=8, pad_x=7, height=18) + 5
    x += pill(d, x, chips_y, "Mes médias 3", COLORS["green"], COLORS["green_dark"], size=8, pad_x=7, height=18) + 7
    search_right = x1 - 12
    search_width = min(156, max(88, search_right - x))
    rounded(d, (search_right - search_width, chips_y, search_right, chips_y + 18), "#181a1e", COLORS["stroke"], radius=5)
    text(d, (search_right - search_width + 8, chips_y + 9), "⌕  Rechercher…", 8, COLORS["subtle"], anchor="lm")

    pad = 12
    content_left = x0 + pad
    content_width = x1 - x0 - pad * 2
    columns = 2 if compact else 3
    gap = 7
    card_width = (content_width - (columns - 1) * gap) // columns
    card_y = chips_y + 27
    card_h = min(183 if compact else 190, y1 - card_y - 12)
    import_box = (content_left, card_y, content_left + card_width, card_y + card_h)
    rounded(d, import_box, "#1b2126", "#4a7d85", radius=7, width=1)
    ix0, iy0, ix1, iy1 = import_box
    # Dashed inset outline communicates the real drop target without implying a modal.
    for px in range(ix0 + 8, ix1 - 8, 10):
        d.line((px, iy0 + 8, min(px + 5, ix1 - 8), iy0 + 8), fill="#47727a", width=1)
        d.line((px, iy1 - 8, min(px + 5, ix1 - 8), iy1 - 8), fill="#47727a", width=1)
    for py in range(iy0 + 8, iy1 - 8, 10):
        d.line((ix0 + 8, py, ix0 + 8, min(py + 5, iy1 - 8)), fill="#47727a", width=1)
        d.line((ix1 - 8, py, ix1 - 8, min(py + 5, iy1 - 8)), fill="#47727a", width=1)
    d.ellipse((ix0 + card_width // 2 - 15, iy0 + 22, ix0 + card_width // 2 + 15, iy0 + 52), fill=COLORS["cyan_dark"], outline=COLORS["cyan"])
    text(d, (ix0 + card_width / 2, iy0 + 37), "+", 22, COLORS["cyan"], anchor="mm")
    text(d, (ix0 + card_width / 2, iy0 + 68), "Glisser un fichier", 9, COLORS["text"], True, "mm")
    text(d, (ix0 + card_width / 2, iy0 + 83), "ou coller une URL", 8, COLORS["muted"], anchor="mm")
    rounded(d, (ix0 + 8, iy0 + 99, ix1 - 8, iy0 + 123), "#17191d", COLORS["stroke"], radius=4)
    text(d, (ix0 + 15, iy0 + 111), "https://…", 8, COLORS["subtle"], anchor="lm")
    button(d, (ix0 + 8, iy0 + 132, ix1 - 8, iy0 + 157), "Ajouter", fill="#273c40", outline="#395c62", color=COLORS["cyan"], size=9, bold=True)
    text(d, (ix0 + card_width / 2, iy1 - 11), "JPG · PNG · WebP · MP4", 7, COLORS["subtle"], anchor="mm")

    candidate_x = content_left + card_width + gap
    image_card(canvas, (candidate_x, card_y, candidate_x + card_width, card_y + card_h), "street", True, video=True, title="Rue ancienne à l’aube", badge="🤖 Recommandé", badge_color=COLORS["cyan"], badge_fill=COLORS["cyan_dark"], duration="3,8 s")
    if columns > 2:
        candidate_x += card_width + gap
        image_card(canvas, (candidate_x, card_y, candidate_x + card_width, card_y + card_h), "river", False, title="Quai au crépuscule", badge="Alternative", badge_color=COLORS["violet"], badge_fill=COLORS["violet_dark"], duration="2,4 s")
    strip_y = card_y + card_h + 7
    text(d, (content_left + 2, strip_y), "Autres propositions", 8, COLORS["muted"], True)
    mini_y = strip_y + 14
    mini_h = max(49, y1 - mini_y - 11)
    mini_names = [
        ("river", "Quai au crépuscule", "Alternative", COLORS["violet"], COLORS["violet_dark"]),
        ("glass", "Vitraux · média perso", "Perso", COLORS["green"], COLORS["green_dark"]),
        ("street", "Rue sous la pluie", "Alternative", COLORS["violet"], COLORS["violet_dark"]),
    ]
    mini_count = min(columns, len(mini_names))
    mini_gap = 6
    mini_w = (content_width - (mini_count - 1) * mini_gap) // mini_count
    for index, (scene, title, role, role_color, role_fill) in enumerate(mini_names[:mini_count]):
        mx = content_left + index * (mini_w + mini_gap)
        rounded(d, (mx, mini_y, mx + mini_w, mini_y + mini_h), "#24272d", "#353942", radius=5)
        thumb_w = min(54, max(42, mini_h - 10))
        thumb_h = mini_h - 10
        canvas.paste(scenic_image(thumb_w, thumb_h, scene), (mx + 5, mini_y + 5))
        d = ImageDraw.Draw(canvas)
        label_x = mx + thumb_w + 12
        text(d, (label_x, mini_y + 14), title, 8, COLORS["text"], True)
        pill(d, label_x, mini_y + 22, role, role_color, role_fill, size=7, pad_x=5, height=15)
    text(d, (x0 + 14, y1 - 9), "Origine : Agent / Alternative / Perso · la sélection ouvre l’inspecteur", 8, COLORS["subtle"], anchor="lm")


def draw_inspector(canvas, box, compact=False):
    d = ImageDraw.Draw(canvas)
    x0, y0, x1, y1 = box
    rounded(d, box, COLORS["panel"], COLORS["stroke"], radius=8)
    text(d, (x0 + 14, y0 + 17), "Inspecteur narratif", 12, COLORS["text"], True)
    text(d, (x1 - 13, y0 + 18), "VIDÉO", 8, COLORS["muted"], anchor="rm")

    pad = 12
    preview_x0, preview_y0 = x0 + pad, y0 + 31
    preview_w = x1 - x0 - pad * 2
    preview_h = min(int(preview_w * 9 / 16), 128 if compact else 145)
    preview = scenic_image(preview_w, preview_h, "street")
    canvas.paste(preview, (preview_x0, preview_y0))
    d = ImageDraw.Draw(canvas)
    d.rounded_rectangle((preview_x0, preview_y0 + preview_h - 22, preview_x0 + preview_w, preview_y0 + preview_h), radius=0, fill="#101318")
    d.ellipse((preview_x0 + preview_w // 2 - 16, preview_y0 + preview_h // 2 - 16, preview_x0 + preview_w // 2 + 16, preview_y0 + preview_h // 2 + 16), fill="#101318", outline="#ffffff")
    d.polygon([(preview_x0 + preview_w // 2 - 4, preview_y0 + preview_h // 2 - 8), (preview_x0 + preview_w // 2 - 4, preview_y0 + preview_h // 2 + 8), (preview_x0 + preview_w // 2 + 9, preview_y0 + preview_h // 2)], fill="#ffffff")
    text(d, (preview_x0 + 8, preview_y0 + preview_h - 11), "▶  00:02.1 / 00:03.8", 8, "#ffffff", anchor="lm")
    text(d, (preview_x0 + preview_w - 8, preview_y0 + preview_h - 11), "↻ Boucle", 8, "#d9dee6", anchor="rm")

    info_y = preview_y0 + preview_h + 7
    text(d, (x0 + 13, info_y), "Rue ancienne à l’aube", 10, COLORS["text"], True)
    pill(d, x1 - 108, info_y - 4, "🤖 Recommandé", COLORS["cyan"], COLORS["cyan_dark"], size=8, pad_x=6, height=17)
    passage_y = info_y + 17
    text(d, (x0 + 13, passage_y), "PASSAGE LIÉ", 7, COLORS["subtle"], True)
    text(d, (x0 + 13, passage_y + 13), "La lumière traverse la vieille ville.", 9, COLORS["text"])
    text(d, (x0 + 13, passage_y + 27), "00:04.200 → 00:07.700  ·  3,5 s", 8, COLORS["muted"])
    why_y = passage_y + 43
    text(d, (x0 + 13, why_y), "POURQUOI CE VISUEL", 7, COLORS["subtle"], True)
    rationale = "Le travelling révèle les façades à l’aube et suit le ton contemplatif de la phrase."
    max_chars = 55 if compact else 70
    words = rationale.split()
    lines, line = [], ""
    for word in words:
        test = f"{line} {word}".strip()
        if len(test) > max_chars and line:
            lines.append(line)
            line = word
        else:
            line = test
    if line:
        lines.append(line)
    for index, value in enumerate(lines[:2]):
        text(d, (x0 + 13, why_y + 12 + index * 12), value, 8, COLORS["text"])
    source_y = why_y + 39
    text(d, (x0 + 13, source_y), "Archive locale · droits à confirmer", 7, COLORS["amber"])
    actions_y = min(y1 - 55, source_y + 14)
    button(d, (x0 + 12, actions_y, x0 + 12 + int((x1 - x0 - 31) * .43), actions_y + 23), "Valider ce plan", fill=COLORS["cyan_dark"], outline=COLORS["cyan_dark"], color=COLORS["cyan"], size=8, bold=True)
    second_x = x0 + 18 + int((x1 - x0 - 31) * .43)
    button(d, (second_x, actions_y, second_x + int((x1 - x0 - 31) * .30), actions_y + 23), "Remplacer", size=8)
    third_x = second_x + int((x1 - x0 - 31) * .30) + 5
    button(d, (third_x, actions_y, x1 - 12, actions_y + 23), "Réserver", size=8)
    text(d, (x0 + 13, y1 - 14), "□ Droits à confirmer", 8, COLORS["muted"], anchor="lm")
    button(d, (x1 - 154, y1 - 26, x1 - 12, y1 - 4), "Envoyer vers Montage", fill="#2b2d32", outline="#373a41", color="#777e88", size=8)


def draw_timeline(canvas, box, compact=False):
    d = ImageDraw.Draw(canvas)
    x0, y0, x1, y1 = box
    rounded(d, box, COLORS["panel"], COLORS["stroke"], radius=8)
    text(d, (x0 + 14, y0 + 17), "Timeline indépendante", 11, COLORS["text"], True)
    text(d, (x0 + 170, y0 + 17), "Script / Voix + Visuels · sans effet sur Montage avant transfert", 8, COLORS["muted"])
    button(d, (x1 - 202, y0 + 5, x1 - 143, y0 + 28), "−  100%  +", size=8)
    button(d, (x1 - 136, y0 + 5, x1 - 75, y0 + 28), "Tout voir", size=8)
    button(d, (x1 - 68, y0 + 5, x1 - 12, y0 + 28), "⌕  00:06.2", size=8)

    plot_x = x0 + 104
    plot_right = x1 - 12
    plot_w = plot_right - plot_x
    ruler_y = y0 + 45
    for fraction, label in [(0, "00:00"), (.22, "00:04"), (.44, "00:08"), (.66, "00:12"), (.88, "00:16")]:
        x = plot_x + int(plot_w * fraction)
        d.line((x, ruler_y + 8, x, y1 - 12), fill="#363a42", width=1)
        text(d, (x + 2, ruler_y), label, 7, COLORS["subtle"])

    script_y = y0 + 62
    visual_y = y0 + (124 if compact else 129)
    row_h = 46
    rounded(d, (x0 + 8, script_y, x1 - 8, script_y + row_h), "#1b2028", "#2f3540", radius=5)
    rounded(d, (x0 + 8, visual_y, x1 - 8, visual_y + 66), "#1b2028", "#2f3540", radius=5)
    text(d, (x0 + 16, script_y + row_h / 2), "Script / Voix", 8, COLORS["muted"], True, "lm")
    text(d, (x0 + 16, visual_y + 31), "Visuels", 8, COLORS["muted"], True, "lm")

    segments = [(.00, .21, "La ville s’éveille…"), (.22, .43, "La lumière traverse…"), (.44, .66, "Les fenêtres s’allument…"), (.67, .91, "Puis la rue s’anime.")]
    for index, (start, end, label) in enumerate(segments):
        left = plot_x + int(plot_w * start) + 2
        right = plot_x + int(plot_w * end) - 2
        fill = "#415d7d" if index != 1 else "#315f6c"
        rounded(d, (left, script_y + 5, right, script_y + row_h - 5), fill, fill, radius=4)
        if right - left > 50:
            text(d, (left + 6, script_y + row_h / 2), label, 8, "#f0f2f5", anchor="lm")

    # Two placed clips use deterministic thumbnails; the dashed slot stays an editable target.
    placement = (plot_x + int(plot_w * .22), visual_y + 5, plot_x + int(plot_w * .43), visual_y + 61)
    thumb = scenic_image(max(20, placement[2] - placement[0]), placement[3] - placement[1], "street")
    canvas.paste(thumb, (placement[0], placement[1]))
    d = ImageDraw.Draw(canvas)
    rounded(d, placement, None, COLORS["cyan"], radius=4, width=2)
    d.rectangle((placement[0] + 3, placement[1] + 3, placement[0] + 3 + 9, placement[3] - 3), fill=COLORS["cyan"])
    empty = (plot_x + int(plot_w * .48), visual_y + 7, plot_x + int(plot_w * .67), visual_y + 59)
    rounded(d, empty, "#25272c", "#77717e", radius=4)
    ex0, ey0, ex1, ey1 = empty
    for px in range(ex0 - (ey1 - ey0), ex1, 11):
        d.line((px, ey1, px + (ey1 - ey0), ey0), fill="#46434c", width=1)
    d.rectangle(empty, outline="#7f7887", width=1)
    text(d, ((ex0 + ex1) / 2, (ey0 + ey1) / 2 - 5), "⚠ À illustrer", 8, "#d0c7d8", True, "mm")
    text(d, ((ex0 + ex1) / 2, (ey0 + ey1) / 2 + 9), "déposer un visuel", 7, COLORS["muted"], anchor="mm")

    other = (plot_x + int(plot_w * .67), visual_y + 5, plot_x + int(plot_w * .90), visual_y + 61)
    thumb2 = scenic_image(max(20, other[2] - other[0]), other[3] - other[1], "river")
    canvas.paste(thumb2, (other[0], other[1]))
    d = ImageDraw.Draw(canvas)
    rounded(d, other, None, COLORS["cyan"], radius=4, width=1)
    playhead_x = plot_x + int(plot_w * .35)
    d.line((playhead_x, ruler_y + 7, playhead_x, visual_y + 65), fill="#f4d571", width=2)
    d.polygon([(playhead_x - 5, ruler_y + 2), (playhead_x + 5, ruler_y + 2), (playhead_x, ruler_y + 9)], fill="#f4d571")
    text(d, (plot_x + 5, y1 - 11), "Cliquer / glisser pour lire · poignée de bord pour ajuster · aimant sur images et coupures", 7, COLORS["subtle"], anchor="lm")


def render(baseline: Path, output: Path):
    image = Image.open(baseline).convert("RGB")
    width, height = image.size
    compact = width < 1_100
    x0 = 8
    right = width - 8
    draw_header(image, x0, width, right)
    d = ImageDraw.Draw(image)
    d.rectangle((x0, 108, right, height - 1), fill=COLORS["page"])
    local_y = 114
    button(d, (x0 + 10, local_y, x0 + 94, local_y + 24), "Visuels", fill=COLORS["cyan_dark"], outline=COLORS["cyan_dark"], color=COLORS["cyan"], size=9, bold=True)
    button(d, (x0 + 100, local_y, x0 + 230, local_y + 24), "Script & Passages", size=9)
    text(d, (x0 + 244, local_y + 12), "8 propositions · 4 placements · 1 à illustrer", 8, COLORS["muted"], anchor="lm")

    body_top = 151
    bottom_margin = 12
    timeline_h = 223 if height < 850 else 245
    gap = 8
    timeline_y = height - bottom_margin - timeline_h
    top_h = timeline_y - body_top - gap
    inspector_w = min(410, max(286, int((right - x0) * .355)))
    gallery_x0, gallery_x1 = x0 + 8, right - inspector_w - 12
    inspector_x0, inspector_x1 = gallery_x1 + gap, right - 8
    draw_gallery(image, (gallery_x0, body_top, gallery_x1, body_top + top_h), compact)
    draw_inspector(image, (inspector_x0, body_top, inspector_x1, body_top + top_h), compact)
    draw_timeline(image, (x0 + 8, timeline_y, right - 8, height - bottom_margin), compact)
    output.parent.mkdir(parents=True, exist_ok=True)
    image.save(output)


def main():
    parser = argparse.ArgumentParser(description="Render a deterministic, clearly synthetic Visuels workbench mockup over a diagnostic baseline.")
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    render(args.baseline, args.output)


if __name__ == "__main__":
    main()
