from __future__ import annotations

import argparse
from pathlib import Path
from types import SimpleNamespace

from PIL import Image, ImageDraw, ImageFont


DEFAULT_SOURCE = Path(
    r"C:\Users\kevin\AppData\Local\Temp\codex-clipboard-d0ab54fa-d740-46d9-83ed-6238624cb1ab.png"
)
DEFAULT_OUTPUT = Path(__file__).parent / "proposal"

BG = (27, 30, 34)
PANEL = (27, 30, 34)
PANEL_ALT = (30, 33, 37)
INPUT = (17, 19, 21)
LINE = (59, 64, 70)
TEXT = (226, 230, 234)
MUTED = (168, 176, 186)
CYAN = (0, 208, 211)
CYAN_BG = (11, 55, 60)
CYAN_LINE = (21, 101, 108)
WARNING = (244, 177, 62)
DISABLED = (102, 108, 115)


def fonts():
    root = Path(r"C:\Windows\Fonts")
    regular = root / "segoeui.ttf"
    semibold = root / "seguisb.ttf"
    bold = root / "segoeuib.ttf"
    if not semibold.exists():
        semibold = bold if bold.exists() else regular
    if not bold.exists():
        bold = semibold

    def load(path: Path, size: int):
        try:
            return ImageFont.truetype(str(path), size)
        except OSError:
            return ImageFont.load_default()

    return SimpleNamespace(
        tiny=load(regular, 9),
        small=load(regular, 11),
        body=load(regular, 12),
        body_bold=load(semibold, 12),
        section=load(semibold, 15),
        heading=load(bold, 17),
        compact=load(regular, 9),
        compact_bold=load(semibold, 10),
    )


F = fonts()


def rounded(draw: ImageDraw.ImageDraw, box, fill, outline=LINE, radius=6, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def text(draw: ImageDraw.ImageDraw, xy, value, font, fill=TEXT, anchor=None):
    draw.text(xy, value, font=font, fill=fill, anchor=anchor)


def wrap(draw: ImageDraw.ImageDraw, value: str, font, width: int):
    lines: list[str] = []
    line = ""
    for word in value.split():
        candidate = f"{line} {word}".strip()
        if line and draw.textlength(candidate, font=font) > width:
            lines.append(line)
            line = word
        else:
            line = candidate
    if line:
        lines.append(line)
    return lines


def wrapped_text(draw, xy, value, font, fill, width, spacing=2):
    x, y = xy
    for line in wrap(draw, value, font, width):
        text(draw, (x, y), line, font, fill)
        y += font.size + spacing
    return y


def button(draw, box, label, font, *, selected=False, disabled=False, centered=True):
    fill = CYAN_BG if selected else (36, 40, 45) if disabled else PANEL_ALT
    outline = CYAN_LINE if selected else LINE
    foreground = CYAN if selected else DISABLED if disabled else TEXT
    rounded(draw, box, fill, outline, radius=5)
    x1, y1, x2, y2 = box
    if centered:
        text(draw, ((x1 + x2) / 2, (y1 + y2) / 2), label, font, foreground, anchor="mm")
    else:
        text(draw, (x1 + 9, (y1 + y2) / 2), label, font, foreground, anchor="lm")


def refresh_button(draw, box, font):
    button(draw, box, "", font, centered=False)
    x1, y1, _, _ = box
    color = MUTED
    draw.arc((x1 + 8, y1 + 6, x1 + 19, y1 + 17), start=35, end=315, fill=color, width=1)
    draw.line((x1 + 8, y1 + 8, x1 + 8, y1 + 12, x1 + 12, y1 + 12), fill=color, width=1)
    text(draw, (x1 + 25, (y1 + box[3] - box[1]) / 2 + y1), "Actualiser", font, TEXT, anchor="lm")


def expand_button(draw, box, font):
    button(draw, box, "", font, centered=False)
    x1, y1, x2, y2 = box
    color = MUTED
    x, y = x1 + 9, y1 + 7
    draw.line((x + 4, y, x, y, x, y + 4), fill=color, width=1)
    draw.line((x + 11, y, x + 15, y, x + 15, y + 4), fill=color, width=1)
    draw.line((x, y + 12, x, y + 16, x + 4, y + 16), fill=color, width=1)
    draw.line((x + 11, y + 16, x + 15, y + 16, x + 15, y + 12), fill=color, width=1)
    text(draw, (x1 + 31, (y1 + y2) / 2), "Agrandir", font, TEXT, anchor="lm")


def source_canvas(source: Image.Image, width: int, height: int, compact: bool) -> Image.Image:
    canvas = Image.new("RGB", (width, height), BG)
    if not compact:
        canvas.paste(source.crop((0, 0, min(width, source.width), height)), (0, 0))
        return canvas

    # Keep the real application chrome and timeline from the supplied capture.
    # The center workspace is redrawn below at its compact viewport.
    canvas.paste(source.crop((0, 0, width, 38)), (0, 0))
    canvas.paste(source.crop((0, 38, 206, height)), (0, 38))
    timeline = source.crop((206, 779, width, 1032))
    canvas.paste(timeline, (206, height - timeline.height))
    return canvas


def draw_preview(draw: ImageDraw.ImageDraw, box, compact=False):
    x1, y1, x2, y2 = box
    width = x2 - x1
    if compact:
        text(draw, (x1, y1), "FRAME DE CONCEPTION", F.small, TEXT)
        refresh_button(draw, (x1, y1 + 17, x1 + 101, y1 + 40), F.compact)
        viewport = (x1, y1 + 48, x2, y2)
        rounded(draw, viewport, INPUT, LINE, radius=6)
        cx = (viewport[0] + viewport[2]) / 2
        cy = (viewport[1] + viewport[3]) / 2
        text(draw, (cx, cy - 8), "Aucune image de conception", F.body_bold, TEXT, anchor="mm")
        text(
            draw,
            (cx, cy + 12),
            "La planche apparaîtra ici quand l’agent aura présenté ses premières images.",
            F.compact,
            MUTED,
            anchor="mm",
        )
        return

    text(draw, (x1, y1), "FRAME DE CONCEPTION", F.small, TEXT)
    refresh_button(draw, (x1, y1 + 18, x1 + 108, y1 + 42), F.small)
    viewport = (x1, y1 + 50, x2, y2)
    rounded(draw, viewport, INPUT, LINE, radius=7)
    cx = (viewport[0] + viewport[2]) / 2
    cy = (viewport[1] + viewport[3]) / 2
    text(draw, (cx, cy - 11), "Aucune image de conception", F.heading, TEXT, anchor="mm")
    text(
        draw,
        (cx, cy + 15),
        "La planche apparaîtra ici quand l’agent aura présenté ses premières images.",
        F.body,
        MUTED,
        anchor="mm",
    )


def draw_board(draw: ImageDraw.ImageDraw, box):
    x1, y1, x2, y2 = box
    rounded(draw, box, PANEL, LINE, radius=7)

    button(draw, (x1 + 12, y1 + 12, x1 + 223, y1 + 40), "Planche de conception (12 frames)", F.body, selected=True)
    text(draw, (x1 + 237, y1 + 26), "Captures vidéo du projet", F.body, TEXT, anchor="lm")

    text(draw, (x1 + 12, y1 + 55), "Frames de conception", F.section, TEXT)
    expand_button(draw, (x2 - 112, y1 + 49, x2 - 12, y1 + 77), F.small)
    text(draw, (x1 + 12, y1 + 82), "L’énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile", F.small, MUTED)
    text(draw, (x1 + 12, y1 + 105), "La planche doit contenir au moins une scène.", F.body, WARNING)
    text(draw, (x1 + 270, y1 + 105), "0 frames", F.body, MUTED)
    draw.line((x1 + 12, y1 + 128, x2 - 12, y1 + 128), fill=LINE, width=1)
    text(draw, (x1 + 12, y1 + 147), "Les scènes de la planche sont en préparation.", F.body, MUTED)


def draw_comments(draw: ImageDraw.ImageDraw, box, compact=False):
    x1, y1, x2, y2 = box
    rounded(draw, box, PANEL, LINE, radius=7)
    pad = 10 if compact else 13
    left_width = 224 if compact else 250
    left_x = x1 + pad
    right_x = left_x + left_width + (8 if compact else 12)
    right_edge = x2 - pad
    font_label = F.compact if compact else F.tiny
    font_body = F.compact if compact else F.small
    font_heading = F.compact_bold if compact else F.section

    # The existing summary, classification, list, status, anchor choices,
    # composer, draft status and publish action remain present.
    text(draw, (left_x, y1 + pad), "Commentaires", font_heading, TEXT)
    title_width = draw.textlength("Commentaires", font=font_heading)
    text(draw, (left_x + title_width + 7, y1 + pad + 2), "FACULTATIF", font_label, CYAN)
    text(draw, (left_x + left_width - 2, y1 + pad + 2), "0", font_body, CYAN, anchor="ra")
    if compact:
        text(draw, (right_edge, y1 + pad + 2), "↓ Planche en dessous", font_label, MUTED, anchor="ra")

    row_y = y1 + pad + (23 if compact else 28)
    button_h = 20 if compact else 24
    gap = 3 if compact else 5
    widths = [57, 54, 66] if compact else [62, 61, 72]
    labels = ["Corriger", "Refaire", "Remarque"]
    cursor = left_x
    for index, label in enumerate(labels):
        button(draw, (cursor, row_y, cursor + widths[index], row_y + button_h), label, font_body, selected=index == 0)
        cursor += widths[index] + gap

    hint_y = row_y + button_h + (7 if compact else 9)
    hint_height = 37 if compact else 34
    wrapped_text(
        draw,
        (left_x, hint_y),
        "Ouvre une frame pour voir ses remarques.",
        font_body,
        MUTED,
        left_width - 4,
        spacing=1,
    )
    status_y = hint_y + hint_height
    status_box = (left_x, status_y, left_x + left_width, min(y2 - pad, status_y + (56 if compact else 58)))
    rounded(draw, status_box, (25, 50, 56), CYAN_LINE, radius=5)
    text(draw, (status_box[0] + 8, status_box[1] + 7), "Le retour est facultatif.", font_body, TEXT)
    wrapped_text(
        draw,
        (status_box[0] + 8, status_box[1] + (22 if compact else 24)),
        "Valide d’abord la planche; le retour reste facultatif.",
        font_label,
        TEXT,
        status_box[2] - status_box[0] - 16,
        spacing=1,
    )

    draw.line((right_x - (6 if compact else 8), y1 + pad, right_x - (6 if compact else 8), y2 - pad), fill=LINE, width=1)
    text(draw, (right_x, y1 + pad + 1), "NOUVELLE REMARQUE · VERSION CIBLÉE", font_label, MUTED)

    anchor_y = y1 + pad + (24 if compact else 27)
    anchor_h = 20 if compact else 23
    anchor_widths = [47, 42, 43] if compact else [55, 48, 52]
    cursor = right_x
    for index, label in enumerate(["Texte", "Point", "Zone"]):
        button(draw, (cursor, anchor_y, cursor + anchor_widths[index], anchor_y + anchor_h), label, font_body, selected=index == 0)
        cursor += anchor_widths[index] + 4
    text(draw, (right_edge, anchor_y + anchor_h / 2), "Image entière", font_label, TEXT, anchor="rm")

    edit_y = anchor_y + anchor_h + (5 if compact else 7)
    edit_h = 49 if compact else 67
    edit_box = (right_x, edit_y, right_edge, edit_y + edit_h)
    rounded(draw, edit_box, INPUT, LINE, radius=5)
    wrapped_text(
        draw,
        (edit_box[0] + 7, edit_box[1] + 6),
        "Décris précisément ce qui fonctionne ou ce qui doit changer…",
        font_label,
        MUTED,
        edit_box[2] - edit_box[0] - 14,
        spacing=1,
    )

    footer_y = edit_box[3] + (5 if compact else 7)
    text(draw, (right_x, footer_y + 10), "Brouillon sauvegardé sur cet ordinateur", font_label, TEXT, anchor="lm")
    button(
        draw,
        (right_edge - (104 if compact else 112), footer_y, right_edge, footer_y + (21 if compact else 24)),
        "Publier le retour",
        font_label,
        disabled=True,
    )


def render_wide(source: Image.Image, out: Path):
    canvas = source_canvas(source, 1920, 1032, compact=False)
    draw = ImageDraw.Draw(canvas)
    draw.rectangle((206, 38, 1919, 777), fill=BG)
    draw.line((205, 38, 205, 777), fill=LINE, width=1)

    left = (222, 52, 928, 766)
    board = (938, 52, 1895, 766)
    draw_preview(draw, (left[0] + 2, left[1] + 2, left[2] - 2, 500))
    draw_comments(draw, (left[0], 512, left[2], left[3]))
    draw_board(draw, board)
    canvas.save(out)


def render_compact(source: Image.Image, out: Path):
    canvas = source_canvas(source, 980, 680, compact=True)
    draw = ImageDraw.Draw(canvas)
    draw.rectangle((206, 38, 979, 429), fill=BG)
    draw.line((205, 38, 205, 429), fill=LINE, width=1)

    draw_preview(draw, (222, 50, 964, 214), compact=True)
    draw_comments(draw, (222, 226, 964, 425), compact=True)
    canvas.save(out)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", type=Path, default=DEFAULT_SOURCE)
    parser.add_argument("--output-dir", type=Path, default=DEFAULT_OUTPUT)
    args = parser.parse_args()
    args.output_dir.mkdir(parents=True, exist_ok=True)
    source = Image.open(args.source).convert("RGB")
    render_wide(source, args.output_dir / "frame-comments-wide.png")
    render_compact(source, args.output_dir / "frame-comments-compact.png")


if __name__ == "__main__":
    main()
