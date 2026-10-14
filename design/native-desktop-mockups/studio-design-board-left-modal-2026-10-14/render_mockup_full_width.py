from pathlib import Path

from PIL import Image, ImageDraw, ImageFont, ImageOps


ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
CAPTURE = ROOT / "post-build-42f7de0"
FIXTURES = REPO / "design/native-desktop-mockups/studio-rebuild-2026-10-13/fixtures"
FONT_DIR = Path(r"C:\Windows\Fonts")

PANEL = "#141D21"
CARD = "#182529"
EDGE = "#2D3E42"
TEXT = "#E8F0ED"
MUTED = "#9BAEAA"
TEAL = "#109C80"
ACTIVE = "#1B4B40"


def font(size: int, bold: bool = False):
    filename = "segoeuib.ttf" if bold else "segoeui.ttf"
    fallback = "arialbd.ttf" if bold else "arial.ttf"
    candidate = FONT_DIR / filename
    if not candidate.exists():
        candidate = FONT_DIR / fallback
    return ImageFont.truetype(str(candidate), size)


def label(draw, xy, value, size=14, color=TEXT, bold=False):
    draw.text(xy, value, fill=color, font=font(size, bold))


def button(draw, box, text, *, selected=False, width=None, height=29):
    x, y, w = box[0], box[1], width or box[2]
    fill = ACTIVE if selected else "#1A262A"
    outline = TEAL if selected else EDGE
    ink = "#DDF6EE" if selected else MUTED
    draw.rounded_rectangle((x, y, x + w, y + height), radius=5, fill=fill, outline=outline, width=1)
    f = font(12, selected)
    bounds = draw.textbbox((0, 0), text, font=f)
    draw.text((x + (w - (bounds[2] - bounds[0])) / 2, y + (height - (bounds[3] - bounds[1])) / 2 - 1), text, fill=ink, font=f)


def paste_fit(canvas, path, box):
    x, y, width, height = box
    image = Image.open(path).convert("RGB")
    fitted = ImageOps.contain(image, (width, height), method=Image.Resampling.LANCZOS)
    tile = Image.new("RGB", (width, height), "#0E171A")
    tile.paste(fitted, ((width - fitted.width) // 2, (height - fitted.height) // 2))
    canvas.paste(tile, (x, y))


def draw_card(canvas, box, image_index, sequence, title, rationale, *, horizontal=False, selected=False):
    x, y, width, height = box
    draw = ImageDraw.Draw(canvas)
    draw.rounded_rectangle((x, y, x + width, y + height), radius=8, fill=CARD, outline=TEAL if selected else EDGE, width=2 if selected else 1)
    pad = 8
    if horizontal:
        thumb_w = min(280, max(195, int(width * 0.32)))
        thumb_h = height - pad * 2
        paste_fit(canvas, FIXTURES / f"styleframe-{image_index:02}.png", (x + pad, y + pad, thumb_w, thumb_h))
        tx = x + pad * 2 + thumb_w
        label(draw, (tx, y + 14), f"{sequence} · v1", 16, TEXT, True)
        label(draw, (tx, y + 39), "Ouvert", 12, "#39C8A4")
        label(draw, (tx, y + 68), title, 15, TEXT, True)
        label(draw, (tx, y + 94), rationale, 13, MUTED)
        label(draw, (tx, y + 122), "Version 1", 12, MUTED)
    else:
        thumb_w = width - pad * 2
        thumb_h = min(145, int(thumb_w * 9 / 16))
        paste_fit(canvas, FIXTURES / f"styleframe-{image_index:02}.png", (x + pad, y + pad, thumb_w, thumb_h))
        label(draw, (x + pad, y + pad + thumb_h + 8), f"{sequence} · v1", 12, TEXT, True)
        label(draw, (x + width - 74, y + pad + thumb_h + 9), "Ouvert", 10, "#39C8A4")
        label(draw, (x + pad, y + pad + thumb_h + 30), title, 12, TEXT, True)
        label(draw, (x + pad, y + pad + thumb_h + 50), rationale, 10, MUTED)


def render(width, height, columns, filename):
    base_name = f"frame-{width}x{height}.png"
    base = Image.open(CAPTURE / base_name).convert("RGBA")
    base.alpha_composite(Image.new("RGBA", base.size, (5, 9, 10, 132)))
    draw = ImageDraw.Draw(base)

    # Full-width board sheet begins below the persistent Studio header/nav.
    top = 188 if width >= 1100 else 220
    left, right, bottom = 12, width - 12, height - 8
    panel_w, panel_h = right - left, bottom - top
    draw.rounded_rectangle((left, top, right, bottom), radius=10, fill=PANEL, outline=TEAL, width=1)
    label(draw, (left + 16, top + 13), "Frames de conception", 20)
    button(draw, (right - 92, top + 10, 76), "Fermer", width=76)
    draw.line((left + 14, top + 48, right - 14, top + 48), fill=EDGE, width=1)

    content_left = left + 18
    content_right = right - 18
    label(draw, (content_left, top + 61), "Diagnostic natif — fixture synthétique", 14, TEXT, True)
    label(draw, (content_left, top + 83), "PLANCHE · RÉVISION 11", 9, MUTED)
    button(draw, (content_left, top + 112, 286), "Valider la planche et autoriser l’animation", width=286, height=28)
    button(draw, (content_left + 294, top + 112, 154), "Actualiser la planche", width=154, height=28)

    selector_label = "Cartes par ligne"
    selector_width = 270
    selector_x = content_right - selector_width
    label(draw, (selector_x, top + 119), selector_label, 12, MUTED)
    buttons_x = selector_x + 112
    for index, count in enumerate((1, 6, 12)):
        button(draw, (buttons_x + index * 48, top + 111, 42), str(count), selected=columns == count, width=42, height=29)

    label(draw, (content_left, top + 151), "3 scènes · proposition à vérifier", 12, MUTED)
    scene_top = top + 180

    # The primary synthetic scene has six frame cards so the six-column layout is visible.
    scene_gap = 10
    lane_x = content_left
    lane_w = content_right - content_left
    lane_inner_x = lane_x + 12
    lane_inner_w = lane_w - 24
    image_indices = (1, 2, 3, 4, 1, 2)
    titles = ("L’éveil", "Plan serré", "Le choix", "Répéter", "Le départ", "Le geste")
    rationales = (
        "Aube froide et accent chaud.",
        "Le contraste garde le geste lisible.",
        "Une palette froide isole le sujet.",
        "Le cadre respire autour du mouvement.",
        "Une lumière franche donne l’impulsion.",
        "Le retour ferme la boucle visuelle.",
    )

    draw.rounded_rectangle((lane_x, scene_top, lane_x + lane_w, scene_top + 306), radius=8, fill="#141F22", outline=EDGE, width=1)
    label(draw, (lane_x + 12, scene_top + 12), "SCÈNE 01", 9, TEAL, True)
    draw.line((lane_x + 73, scene_top + 10, lane_x + 73, scene_top + 30), fill=EDGE, width=1)
    label(draw, (lane_x + 84, scene_top + 9), "Ouverture", 18)
    label(draw, (lane_x + lane_w - 84, scene_top + 15), "6 frame(s)", 10, MUTED)
    card_top = scene_top + 42
    gap = 8

    if columns == 1:
        card_h = 140 if width < 1100 else 162
        x, y = lane_inner_x, card_top
        draw_card(base, (x, y, lane_inner_w, card_h), image_indices[0], 1, titles[0], rationales[0], horizontal=True, selected=True)
    else:
        # Requested column count is an upper bound. Narrow windows fall back to
        # the largest number of columns that preserves a 142 px card minimum.
        effective_columns = min(columns, max(1, int((lane_inner_w + gap) / (142 + gap))))
        card_w = int((lane_inner_w - gap * (effective_columns - 1)) / effective_columns)
        thumb_h = min(145, int((card_w - 16) * 9 / 16))
        card_h = thumb_h + 76
        for index in range(effective_columns):
            x = lane_inner_x + index * (card_w + gap)
            draw_card(base, (x, card_top, card_w, card_h), image_indices[index], index + 1, titles[index], rationales[index], selected=index == 0)

    second_top = scene_top + 322 if columns == 1 else scene_top + card_h + 54
    draw.rounded_rectangle((lane_x, second_top, lane_x + lane_w, second_top + 190), radius=8, fill="#141F22", outline=EDGE, width=1)
    label(draw, (lane_x + 12, second_top + 12), "SCÈNE 02", 9, TEAL, True)
    draw.line((lane_x + 73, second_top + 10, lane_x + 73, second_top + 30), fill=EDGE, width=1)
    label(draw, (lane_x + 84, second_top + 9), "Le déclic", 18)
    label(draw, (lane_x + lane_w - 84, second_top + 15), "1 frame(s)", 10, MUTED)

    if columns == 1:
        draw_card(base, (lane_inner_x, second_top + 42, lane_inner_w, 140), 3, 7, "Le choix", "Une palette froide isole le sujet.", horizontal=True)

    # A light outline shows that blank space above the sheet is the dismiss area.
    # It is an annotation in the spec, not part of the product UI.
    base.convert("RGB").save(ROOT / filename, optimize=True)


def main():
    render(1600, 1000, 6, "mockup-wide-board-6-per-row.png")
    render(980, 680, 1, "mockup-compact-board-1-per-row.png")


if __name__ == "__main__":
    main()
