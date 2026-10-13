from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
PANEL_BG = (245, 247, 239)
TOP_BG = (255, 255, 253)
TEXT = (28, 39, 41)
ACCENT = (83, 117, 31)
SELECTION = (226, 235, 208)
BORDER = (210, 220, 215)


def paint_icon(draw: ImageDraw.ImageDraw, box: tuple[int, int, int, int], icon: str, color: tuple[int, int, int]) -> None:
    x0, y0, x1, y1 = box
    # Match shell_icons.rs: a compact window frame with a right or bottom dock.
    left, top, right, bottom = x0 + 2, y0 + 2, x1 - 2, y1 - 2
    draw.rectangle((left, top, right, bottom), outline=color, width=2)
    if icon == "right":
        split = round(left + (right - left) * 0.65)
        draw.line((split, top + 1, split, bottom - 1), fill=color, width=2)
        draw.line((split + 3, top + 4, right - 2, top + 4), fill=color, width=2)
        draw.line((split + 3, (top + bottom) // 2, right - 2, (top + bottom) // 2), fill=color, width=2)
        draw.line((split + 3, bottom - 4, right - 2, bottom - 4), fill=color, width=2)
    elif icon == "bottom":
        split = round(top + (bottom - top) * 0.63)
        draw.line((left + 1, split, right - 1, split), fill=color, width=2)
        draw.line((left + 4, split + 3, left + 10, split + 3), fill=color, width=2)
        draw.line((left + 4, bottom - 4, right - 4, bottom - 4), fill=color, width=2)
    else:
        raise ValueError(f"Unknown icon: {icon}")


def draw_dock_button(draw: ImageDraw.ImageDraw, bounds: tuple[int, int, int, int], icon: str, selected: bool) -> None:
    x0, y0, x1, y1 = bounds
    color = ACCENT if selected else TEXT
    if selected:
        draw.rounded_rectangle((x0, y0, x1 - 1, y1 - 1), radius=4, fill=SELECTION, outline=ACCENT, width=1)
    paint_icon(draw, (x0 + 6, y0 + 5, x1 - 6, y1 - 5), icon, color)


def draw_plus_button(draw: ImageDraw.ImageDraw, y: int) -> None:
    bounds = (1496, y + 1, 1524, y + 29)
    draw.rectangle(bounds, fill=(230, 230, 230), outline=BORDER, width=1)
    font_path = Path("C:/Windows/Fonts/segoeui.ttf")
    font = ImageFont.truetype(str(font_path), 15) if font_path.exists() else ImageFont.load_default()
    draw.text((1510, y + 15), "+", font=font, fill=TEXT, anchor="mm")


def render(source: str, target: str, active_dock: str, panel_header_y: int) -> None:
    image = Image.open(ROOT / source).convert("RGB")
    draw = ImageDraw.Draw(image)

    # Replace the worded Panneau control with two adjacent icon-only dock targets.
    draw.rectangle((1384, 2, 1478, 37), fill=TOP_BG)
    draw_dock_button(draw, (1403, 5, 1435, 35), "right", active_dock == "right")
    draw_dock_button(draw, (1444, 5, 1476, 35), "bottom", active_dock == "bottom")

    # Remove the Position menu and let the plus action sit beside the remaining
    # focus and close controls. The live capture after implementation will verify
    # the precise egui spacing.
    draw.rectangle((1422, panel_header_y + 1, 1452, panel_header_y + 27), fill=PANEL_BG)
    draw.rectangle((1459, panel_header_y + 1, 1526, panel_header_y + 27), fill=PANEL_BG)
    draw_plus_button(draw, panel_header_y)

    image.save(ROOT / target)


render("baseline-right.png", "proposed-right.png", "right", 40)
render("baseline-bottom.png", "proposed-bottom.png", "bottom", 546)
