from pathlib import Path

from PIL import Image, ImageDraw
from PIL import ImageFont


ROOT = Path(__file__).resolve().parent
BASELINE = Path(
    "C:/Users/kevin/Allproject/track_content/design/native-desktop-mockups/"
    "right-dock-navigator-redesign-2026-10-15/postbuild-final-diagnostics/"
    "sites-browser-tabs-wide-dock.png"
)
CLOSED = ROOT / "navigator-dock-full-width-closed.png"
OPEN = ROOT / "navigator-dock-overlay-open.png"

PLUM = "#302235"
PLUM_PILL = "#45354b"
PLUM_EDGE = "#66546d"
WHITE = "#ffffff"
ICON = "#f5edf7"


def font(size: int, bold: bool = False):
    name = "segoeuib.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(Path("C:/Windows/Fonts") / name, size)


def line(draw, points, color, width=2):
    draw.line(points, fill=color, width=width)


def toolbar_button(draw, x, y, kind):
    draw.rounded_rectangle(
        (x, y, x + 32, y + 32), radius=7, fill=PLUM_PILL, outline=PLUM_EDGE, width=1
    )
    if kind == "select":
        draw.rectangle((x + 8, y + 8, x + 22, y + 22), outline=ICON, width=1)
        line(draw, [(x + 10, y + 19), (x + 14, y + 15), (x + 17, y + 18), (x + 21, y + 12)], ICON, 1)
        line(draw, [(x + 22, y + 7), (x + 22, y + 13)], ICON)
        line(draw, [(x + 19, y + 10), (x + 25, y + 10)], ICON)
    elif kind == "download":
        line(draw, [(x + 16, y + 7), (x + 16, y + 19)], ICON)
        line(draw, [(x + 11, y + 15), (x + 16, y + 20), (x + 21, y + 15)], ICON)
        line(draw, [(x + 9, y + 22), (x + 9, y + 25), (x + 23, y + 25), (x + 23, y + 22)], ICON)
    elif kind == "bookmark":
        line(draw, [(x + 11, y + 7), (x + 21, y + 7), (x + 21, y + 25), (x + 16, y + 21), (x + 11, y + 25), (x + 11, y + 7)], ICON)
    elif kind == "navigation":
        draw.rectangle((x + 8, y + 7, x + 24, y + 25), outline=ICON, width=1)
        line(draw, [(x + 14, y + 8), (x + 14, y + 24)], ICON, 1)
        for row in (12, 16, 20):
            line(draw, [(x + 10, y + row), (x + 12, y + row)], ICON, 1)


def render_closed() -> Image.Image:
    image = Image.open(BASELINE).convert("RGB")
    draw = ImageDraw.Draw(image)
    dock_left, dock_right = 560, 1280
    body_top, footer_top = 40, 763

    # Restore the viewport to the full dock width while preserving the real shell/footer.
    draw.rectangle((dock_left, body_top, dock_right, footer_top), fill=WHITE)
    draw.rectangle((dock_left, body_top, dock_right, 106), fill=PLUM)
    draw.rounded_rectangle(
        (dock_left + 20, 57, dock_left + 86, 89),
        radius=8,
        fill=PLUM_PILL,
        outline=PLUM_EDGE,
        width=1,
    )
    draw.ellipse((dock_left + 30, 69, dock_left + 38, 77), fill="#63c48d")
    draw.text((dock_left + 46, 67), "FLOW", font=font(9), fill="#f7f2f8")
    draw.text((dock_left + 110, 50), "PROJET CIBLE", font=font(8, True), fill="#d2c2d8")
    draw.text(
        (dock_left + 110, 67),
        "Diagnostic natif — fixture synthétique",
        font=font(12),
        fill="#f7f2f8",
    )

    # Existing Flow actions remain in the toolbar; the new navigation icon opens the drawer.
    for x, kind in ((1096, "select"), (1140, "download"), (1184, "bookmark"), (1228, "navigation")):
        toolbar_button(draw, x, 57, kind)

    # Chromium remains the owner of web navigation. The diagnostic fixture is still opening.
    draw.rectangle((dock_left, 106, dock_right, 138), fill="#efebe4")
    for x, kind in ((dock_left + 20, "back"), (dock_left + 52, "forward"), (dock_left + 84, "refresh")):
        cx, cy = x + 7, 122
        if kind == "back":
            line(draw, [(cx + 4, cy - 5), (cx - 1, cy), (cx + 4, cy + 5)], "#7b7f83")
            line(draw, [(cx - 1, cy), (cx + 7, cy)], "#7b7f83")
        elif kind == "forward":
            line(draw, [(cx - 4, cy - 5), (cx + 1, cy), (cx - 4, cy + 5)], "#7b7f83")
            line(draw, [(cx - 1, cy), (cx + 7, cy)], "#7b7f83")
        else:
            draw.arc((cx - 7, cy - 7, cx + 7, cy + 7), 35, 320, fill="#7b7f83", width=2)

    # Recenter the exact loading state from the matching synthetic egui capture.
    source = Image.open(BASELINE).convert("RGB")
    loading = source.crop((880, 339, 1180, 526))
    image.paste(loading, (770, 350))
    return image


def render_open(closed: Image.Image) -> Image.Image:
    image = closed.convert("RGBA")
    overlay = Image.new("RGBA", image.size, (0, 0, 0, 0))
    shade = ImageDraw.Draw(overlay)
    shade.rectangle((560, 40, 1279, 762), fill=(30, 24, 34, 88))
    image = Image.alpha_composite(image, overlay)

    source = Image.open(BASELINE).convert("RGBA")
    rail = source.crop((560, 40, 780, 763))
    shadow = Image.new("RGBA", image.size, (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rectangle((558, 40, 784, 763), fill=(25, 20, 28, 36))
    image = Image.alpha_composite(image, shadow)
    image.paste(rail, (560, 40))

    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle((746, 50, 770, 74), radius=5, fill="#ffffff", outline="#d8d1ca", width=1)
    line(draw, [(754, 58), (762, 66)], "#625b63", 2)
    line(draw, [(762, 58), (754, 66)], "#625b63", 2)
    return image.convert("RGB")


if __name__ == "__main__":
    closed = render_closed()
    closed.save(CLOSED)
    render_open(closed).save(OPEN)
