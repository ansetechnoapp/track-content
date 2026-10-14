from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
OUT = ROOT / "browser-direct-page-proposal.png"
W, H = 1280, 820

BG = "#f4f7f1"
PANEL = "#ffffff"
LINE = "#d2dbd4"
TEXT = "#2d3933"
MUTED = "#87948c"
GREEN = "#5a7d2b"
SELECTED = "#e3edd6"

image = Image.new("RGB", (W, H), BG)
draw = ImageDraw.Draw(image)


def font(size, bold=False):
    path = Path("C:/Windows/Fonts/segoeuib.ttf" if bold else "C:/Windows/Fonts/segoeui.ttf")
    return ImageFont.truetype(str(path), size)


def text(x, y, value, size=12, fill=TEXT, bold=False):
    draw.text((x, y), value, font=font(size, bold), fill=fill)


def round_rect(box, radius, fill, outline=None, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


# Native window and the simplified Browser shell.
draw.rectangle((0, 0, W, 24), fill="#f1f1f1")
draw.ellipse((9, 6, 21, 18), fill="#202020")
text(28, 4, "Track Content Desktop", 13, "#1e1e1e")
draw.rectangle((0, 24, W, 55), fill="#ffffff")
draw.line((0, 55, W, 55), fill=LINE)
round_rect((1110, 27, 1267, 51), 4, SELECTED, LINE)
text(1122, 30, "Navigateur", 12, GREEN)
text(1243, 29, "▼", 10, GREEN)

# Browser header and its existing Flow context/actions.
draw.rectangle((0, 56, W, 119), fill=BG)
round_rect((14, 65, 46, 97), 9, GREEN)
draw.ellipse((22, 73, 38, 89), outline="#ffffff", width=2)
draw.line((30, 73, 30, 89), fill="#ffffff", width=1)
draw.line((22, 81, 38, 81), fill="#ffffff", width=1)
text(57, 61, "SOURCES · NAVIGATION", 8, MUTED)
text(57, 77, "Navigateur intégré", 18, "#536a70")
round_rect((224, 65, 272, 96), 16, "#edf5e7", LINE)
draw.ellipse((234, 77, 240, 83), fill="#18834e")
text(246, 74, "FLOW", 9, MUTED)
round_rect((282, 65, 520, 96), 6, PANEL, LINE)
text(292, 68, "PROJET CIBLE", 7, MUTED)
draw.line((354, 67, 354, 94), fill=LINE)
text(364, 73, "Une minute pour commencer", 10)
round_rect((914, 67, 1053, 94), 4, "#f0f1ef", LINE)
text(924, 74, "Sélectionner les médias", 10, MUTED)
round_rect((1061, 67, 1150, 94), 4, "#f0f1ef", LINE)
text(1071, 74, "Importer (0)", 10, MUTED)
round_rect((1160, 65, 1265, 97), 5, PANEL, LINE)
draw.line((1174, 73, 1174, 88), fill="#5a6e70", width=2)
draw.line((1185, 73, 1185, 88), fill="#5a6e70", width=2)
draw.line((1174, 73, 1185, 73), fill="#5a6e70", width=2)
draw.line((1174, 88, 1179, 84), fill="#5a6e70", width=2)
draw.line((1179, 84, 1185, 88), fill="#5a6e70", width=2)
text(1193, 73, "Favoris", 11, "#5a6e70")

# The former egui fallback address row is absent. The browser content begins
# directly below the existing heading, with Chromium's own toolbar in it.
draw.rectangle((0, 119, W, 790), fill="#f4f7f1")
rail_right = 176
draw.rectangle((0, 119, rail_right, 790), fill="#f5f7f0")
draw.line((rail_right, 119, rail_right, 790), fill=LINE)
text(8, 134, "ONGLETS", 9, MUTED)
text(124, 136, "03", 8, MUTED)
round_rect((146, 126, 171, 151), 3, "#e9ecea", LINE)
text(154, 127, "+", 16, "#49554d")
draw.line((8, 169, rail_right - 8, 169), fill=LINE)

tabs = [
    (184, "Page locale 1", False),
    (232, "Page locale 2", False),
    (280, "Google", True),
]
for y, title, active in tabs:
    row = (4, y, 170, y + 42)
    if active:
        round_rect(row, 8, SELECTED)
        draw.rounded_rectangle((5, y + 9, 8, y + 33), radius=2, fill=GREEN)
    draw.ellipse((13, y + 10, 35, y + 32), fill="#edf1eb")
    draw.ellipse((18, y + 15, 30, y + 27), outline=GREEN if active else MUTED, width=2)
    draw.line((24, y + 15, 24, y + 27), fill=GREEN if active else MUTED, width=1)
    draw.line((18, y + 21, 30, y + 21), fill=GREEN if active else MUTED, width=1)
    text(42, y + 13, title, 10, TEXT if active else MUTED)
    if active:
        round_rect((91, y + 10, 109, y + 29), 4, "#e4e8e5", LINE)
        text(97, y + 10, "×", 12, TEXT)

# CEF's native Chromium surface begins at the viewport edge and owns its own
# navigation chrome and webpage. No second address field is drawn in egui.
vx, vy, vr, vb = 177, 119, 1279, 790
draw.rectangle((vx, vy, vr, vb), fill=PANEL, outline=LINE)
draw.rectangle((vx + 1, vy + 1, vr - 1, vy + 43), fill="#fafbfc")
draw.line((vx + 27, vy + 22, vx + 14, vy + 22), fill="#5b6269", width=2)
draw.polygon([(vx + 14, vy + 22), (vx + 20, vy + 17), (vx + 20, vy + 27)], fill="#5b6269")
draw.line((vx + 51, vy + 22, vx + 64, vy + 22), fill="#5b6269", width=2)
draw.polygon([(vx + 64, vy + 22), (vx + 58, vy + 17), (vx + 58, vy + 27)], fill="#5b6269")
draw.arc((vx + 78, vy + 11, vx + 96, vy + 29), start=35, end=315, fill="#5b6269", width=2)
draw.polygon([(vx + 94, vy + 11), (vx + 99, vy + 12), (vx + 96, vy + 17)], fill="#5b6269")
round_rect((vx + 111, vy + 7, vr - 87, vy + 34), 14, "#edf2f9")
draw.ellipse((vx + 121, vy + 14, vx + 133, vy + 26), outline="#68747f", width=1)
text(vx + 125, vy + 14, "i", 9, "#68747f")
text(vx + 141, vy + 12, "google.com", 11, "#2e405d")
draw.regular_polygon((vr - 65, vy + 21, 8), 5, rotation=-90, fill="#ffffff", outline="#5b6269")
for dot_y in (vy + 16, vy + 21, vy + 26):
    draw.ellipse((vr - 34, dot_y, vr - 31, dot_y + 3), fill="#5b6269")
draw.rectangle((vx + 1, vy + 44, vr - 1, vy + 78), fill="#ffffff")
for gx in (vx + 14, vx + 20):
    for gy in (vy + 51, vy + 57):
        draw.rectangle((gx, gy, gx + 3, gy + 3), outline="#4e555b")
draw.line((vx + 39, vy + 47, vx + 39, vy + 74), fill="#d9e0ec", width=2)
draw.rectangle((vx + 54, vy + 54, vx + 65, vy + 61), outline="#303840")
text(vx + 73, vy + 52, "Track Content", 10, "#303840")
draw.line((vx + 1, vy + 78, vr - 1, vy + 78), fill=LINE)

# Synthetic webpage content keeps the active browser visibly loaded.
body_top = vy + 79
draw.rectangle((vx + 1, body_top, vr - 1, vb - 1), fill="#ffffff")
logo_font = font(48)
logo_x = int((vx + vr - draw.textlength("Google", font=logo_font)) / 2)
for letter, color in zip("Google", ["#4285f4", "#ea4335", "#fbbc05", "#4285f4", "#34a853", "#ea4335"]):
    draw.text((logo_x, 351), letter, font=logo_font, fill=color)
    logo_x += draw.textlength(letter, font=logo_font)
round_rect((413, 431, 1044, 478), 24, "#ffffff", "#dadce0")
draw.ellipse((436, 445, 451, 460), outline="#68737c", width=2)
draw.line((449, 458, 455, 464), fill="#68737c", width=2)
text(468, 447, "Rechercher sur le Web…", 12, "#8a9199")
round_rect((572, 496, 721, 529), 4, "#f8f9fa")
text(586, 506, "Recherche Google", 10, "#454b52")
round_rect((733, 496, 856, 529), 4, "#f8f9fa")
text(749, 506, "J’ai de la chance", 10, "#454b52")
draw.text((728, 566), "Exemple visuel d’une page CEF active", font=font(11), fill=MUTED, anchor="mm")

# Keep the independent project warning visible, as in the supplied screen.
draw.rectangle((0, 790, W, H), fill="#fff7ed")
draw.line((0, 790, W, 790), fill=LINE)
text(12, 798, "Les données métier de ce projet ne sont pas importées dans Desktop.", 10, "#9e5c12")
round_rect((1224, 796, 1268, 817), 3, "#e9ecea", LINE)
text(1233, 798, "Fermer", 10, TEXT)

image.save(OUT)
print(OUT)
