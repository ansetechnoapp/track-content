from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent
BASE = (
    ROOT
    / "design/native-desktop-mockups/cef-native-bookmark-bar-2026-10-13/validation/"
    / "right-compact.png"
)

FONT = Path(r"C:\Windows\Fonts\segoeui.ttf")
FONT_BOLD = Path(r"C:\Windows\Fonts\seguisb.ttf")

PANEL = "#111A1D"
PANEL_2 = "#1A272B"
PANEL_3 = "#243337"
EDGE = "#3A4A4E"
TEXT = "#F4F5F0"
MUTED = "#AAB5B2"
SAGE = "#C6E595"
SAGE_DARK = "#2B3E2D"


def font(size: int, bold: bool = False):
    return ImageFont.truetype(str(FONT_BOLD if bold else FONT), size)


def text(draw, xy, label, size=13, color=TEXT, bold=False):
    draw.text(xy, label, font=font(size, bold), fill=color)


def rounded(draw, box, fill, outline=None, radius=8, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def button(draw, box, label, kind="secondary", size=12):
    x1, y1, x2, y2 = box
    if kind == "primary":
        fill, outline, ink = SAGE, SAGE, "#172326"
    elif kind == "disabled":
        fill, outline, ink = "#202A2D", "#303A3D", "#71807C"
    else:
        fill, outline, ink = PANEL_3, EDGE, TEXT
    rounded(draw, box, fill, outline, 8)
    bounds = draw.textbbox((0, 0), label, font=font(size, kind == "primary"))
    w, h = bounds[2] - bounds[0], bounds[3] - bounds[1]
    text(draw, (x1 + (x2 - x1 - w) / 2, y1 + (y2 - y1 - h) / 2 - 2), label, size, ink, kind == "primary")


def draw_panel_header(draw, left=1270, width=330):
    draw.rectangle((left, 40, left + width, 88), fill="#F7F9F4")
    draw.line((left, 87, left + width, 87), fill="#D4DDD4", width=1)
    rounded(draw, (left + 11, 46, left + 78, 79), "#EEF2EB", "#DEE4DC", 8)
    text(draw, (left + 22, 55), "Accueil", 12, "#63706B")
    rounded(draw, (left + 83, 45, left + 172, 80), "#E4EDD8", "#6D8B4D", 8)
    text(draw, (left + 94, 55), "Navigateur", 12, "#2C3A30", True)
    draw.rounded_rectangle((left + 93, 77, left + 163, 80), radius=2, fill="#89AA62")

    bx = left + width - 130
    rounded(draw, (bx, 47, bx + 30, 80), "#EEF2EB", "#D7E0D5", 8)
    text(draw, (bx + 9, 52), "+", 19, "#56645F")
    draw.rounded_rectangle((bx + 47, 56, bx + 61, 70), radius=1, outline="#56645F", width=1)
    draw.line((bx + 47, 60, bx + 52, 55), fill="#56645F", width=1)
    draw.line((bx + 56, 71, bx + 61, 66), fill="#56645F", width=1)
    draw.line((left + width - 27, 57, left + width - 17, 67), fill="#56645F", width=1)
    draw.line((left + width - 17, 57, left + width - 27, 67), fill="#56645F", width=1)


def draw_page_rail(draw, left=1270, top=238, width=47, bottom=980):
    draw.rectangle((left, top, left + width, bottom), fill=PANEL_2)
    draw.line((left + width, top, left + width, bottom), fill=EDGE, width=1)
    button(draw, (left + 7, top + 8, left + 40, top + 41), "+", size=17)
    rounded(draw, (left + 7, top + 49, left + 40, top + 80), SAGE_DARK, "#77945B", 8)
    text(draw, (left + 20, top + 55), "1", 13, SAGE, True)
    rounded(draw, (left + 12, top + 83, left + 35, top + 106), PANEL_3, EDGE, 6)
    text(draw, (left + 19, top + 83), "×", 15, MUTED)


def render():
    image = Image.open(BASE).convert("RGB")
    if image.size != (1600, 980):
        raise ValueError(f"Capture de référence inattendue : {image.size}")
    draw = ImageDraw.Draw(image)

    # Redesign only the egui-owned area. Chromium's real toolbar, bookmarks bar,
    # and web page stay visible in the CEF child window to avoid duplicate UI.
    left, panel_right = 1270, 1600
    cef_left, cef_top = 1317, 238
    draw.rectangle((left, 88, panel_right, cef_top - 1), fill=PANEL)
    draw.line((left, 88, panel_right, 88), fill=EDGE, width=1)
    draw_panel_header(draw, left, panel_right - left)

    text(draw, (left + 18, 97), "Navigateur intégré", 17, TEXT, True)

    # Browser manager shortcuts stay separate from the browser's own Chromium UI.
    button(draw, (left + 18, 127, left + 106, 158), "Favoris")
    button(draw, (left + 113, 127, left + 187, 158), "Ouvrir")

    # Flow controls appear in the shared dock and remain visibly disabled until
    # a native project is chosen, as in the verified compact state.
    button(draw, (left + 18, 167, left + 183, 198), "Sélectionner les médias", "disabled", 11)
    button(draw, (left + 190, 167, left + 294, 198), "Importer (0)", "disabled", 11)
    button(draw, (left + 18, 207, left + 158, 234), "Choisir un projet", "primary", 11)

    # Keep the compact page rail and the CEF child viewport at their observed
    # positions; restyle the egui rail only.
    draw_page_rail(draw, left, cef_top, cef_left - left - 1, image.height)
    draw.line((cef_left, cef_top - 1, panel_right, cef_top - 1), fill=EDGE, width=1)

    image.save(OUT / "browser-panel-concept-compact-1600x980.png", optimize=True)
    image.crop((left, 40, panel_right, image.height)).save(
        OUT / "browser-panel-concept-detail.png", optimize=True
    )


if __name__ == "__main__":
    render()
