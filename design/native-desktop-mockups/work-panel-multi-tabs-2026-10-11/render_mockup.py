from pathlib import Path
import math

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
SOURCE = ROOT / "baseline-user.png"
OUTPUT = ROOT / "proposed-browser-open.png"

image = Image.open(SOURCE).convert("RGB")
draw = ImageDraw.Draw(image)

FONT_NORMAL = r"C:\Windows\Fonts\segoeui.ttf"
FONT_SEMIBOLD = r"C:\Windows\Fonts\seguisb.ttf"


def font(size: int, strong: bool = False) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(FONT_SEMIBOLD if strong else FONT_NORMAL, size=size)


def rounded_box(box, fill, outline=None, radius=5, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def centered_text(box, value, selected=False):
    x1, y1, x2, y2 = box
    label_font = font(15, selected)
    bounds = draw.textbbox((0, 0), value, font=label_font)
    text_width = bounds[2] - bounds[0]
    text_height = bounds[3] - bounds[1]
    draw.text(
        (x1 + (x2 - x1 - text_width) / 2, y1 + (y2 - y1 - text_height) / 2 - bounds[1]),
        value,
        fill=(224, 232, 229) if selected else (160, 177, 178),
        font=label_font,
    )


def draw_tab(x, label, width, selected=False, closable=True):
    y1, y2 = 373, 402
    fill = (32, 45, 39) if selected else (20, 29, 31)
    outline = (194, 235, 91) if selected else (50, 66, 70)
    rounded_box((x, y1, x + width, y2), fill, outline, radius=5)
    label_font = font(14, selected)
    draw.text((x + 11, y1 + 6), label, fill=(225, 233, 230) if selected else (164, 180, 181), font=label_font)
    if closable:
        cx, cy = x + width - 12, y1 + 14
        draw.line((cx - 3, cy - 3, cx + 3, cy + 3), fill=(145, 162, 164), width=1)
        draw.line((cx + 3, cy - 3, cx - 3, cy + 3), fill=(145, 162, 164), width=1)
    if selected:
        draw.rounded_rectangle((x + 10, y2 - 2, x + width - 10, y2), radius=1, fill=(194, 235, 91))


# Keep the supplied application shell and dashboard as the verified baseline.
# Recompose only the shared panel so the red annotation is absent and the proposal
# shows the requested multi-tab behavior.
draw.rectangle((75, 367, 1918, 1022), fill=(16, 23, 25))
draw.line((75, 367, 1918, 367), fill=(52, 68, 72), width=1)

# Home and Browser are the only open tabs in this interaction state. The other
# views in the plus menu remain closed until the user explicitly opens them.
draw_tab(91, "Accueil", 87, closable=False)
draw_tab(184, "Navigateur", 130, selected=True)

# The plus button stays at the panel's existing right edge, beside the dock controls.
rounded_box((1818, 373, 1845, 402), (40, 51, 54), (52, 68, 72), radius=3)
draw.text((1825, 372), "+", fill=(222, 231, 228), font=font(22))
rounded_box((1853, 373, 1884, 402), (40, 51, 54), (52, 68, 72), radius=3)
draw.rectangle((1862, 382, 1875, 393), outline=(184, 198, 197), width=1)
draw.line((1862, 385, 1875, 385), fill=(184, 198, 197), width=1)
rounded_box((1890, 373, 1918, 402), (40, 51, 54), (52, 68, 72), radius=3)
draw.line((1899, 382, 1909, 392), fill=(184, 198, 197), width=1)
draw.line((1909, 382, 1899, 392), fill=(184, 198, 197), width=1)
draw.line((75, 407, 1918, 407), fill=(52, 68, 72), width=1)

# Existing Browser content and empty state are transcribed from the supplied capture.
draw.text((76, 421), "Navigateur intégré", fill=(171, 187, 188), font=font(18))
draw.text(
    (76, 449),
    "Ouvre un favori ou saisis une adresse HTTP/HTTPS. Tous les domaines sont accessibles.",
    fill=(167, 181, 182),
    font=font(10),
)

draw.text((76, 478), "Favoris", fill=(164, 179, 180), font=font(12))
rounded_box((126, 470, 226, 498), (55, 66, 69), (61, 76, 80), radius=3)
draw.text((139, 476), "Meta AI", fill=(228, 234, 232), font=font(12))
draw.polygon([(204, 481), (214, 481), (209, 487)], fill=(216, 226, 223))
rounded_box((235, 470, 267, 498), (55, 66, 69), (61, 76, 80), radius=3)
star_points = []
for point in range(10):
    angle = -math.pi / 2 + point * math.pi / 5
    radius = 7 if point % 2 == 0 else 3
    star_points.append((251 + math.cos(angle) * radius, 484 + math.sin(angle) * radius))
draw.polygon(star_points, outline=(228, 234, 232))
rounded_box((275, 470, 326, 498), (55, 66, 69), (61, 76, 80), radius=3)
draw.text((285, 477), "Gérer", fill=(228, 234, 232), font=font(12))
rounded_box((335, 470, 391, 498), (55, 66, 69), (61, 76, 80), radius=3)
draw.text((345, 477), "Ouvrir", fill=(228, 234, 232), font=font(12))
rounded_box((400, 470, 433, 498), (55, 66, 69), (61, 76, 80), radius=3)
draw.rectangle((410, 478, 423, 490), outline=(210, 222, 219), width=1)
rounded_box((442, 470, 475, 498), (55, 66, 69), (61, 76, 80), radius=3)
draw.rectangle((451, 478, 464, 490), outline=(210, 222, 219), width=1)
draw.arc((488, 476, 506, 494), 40, 320, fill=(210, 222, 219), width=2)
draw.polygon([(500, 475), (505, 476), (502, 481)], fill=(210, 222, 219))

rounded_box((76, 515, 1864, 543), (11, 17, 19), (53, 68, 72), radius=2)
draw.text((80, 520), "Adresse de destination · https://exemple.com", fill=(121, 137, 139), font=font(12))
rounded_box((1871, 515, 1918, 543), (49, 62, 66), (61, 76, 80), radius=2)
draw.text((1881, 520), "Aller", fill=(226, 233, 231), font=font(12))
draw.text((76, 551), "Navigation sur tous les domaines en HTTP ou HTTPS.", fill=(160, 175, 177), font=font(9))

rounded_box((76, 577, 1918, 1022), (29, 41, 44), (52, 68, 72), radius=5)
empty_state = "Choisis un favori ou saisis une adresse Web."
empty_font = font(14)
empty_bounds = draw.textbbox((0, 0), empty_state, font=empty_font)
empty_width = empty_bounds[2] - empty_bounds[0]
empty_height = empty_bounds[3] - empty_bounds[1]
draw.text(
    (76 + (1918 - 76 - empty_width) / 2, 577 + (1022 - 577 - empty_height) / 2 - empty_bounds[1]),
    empty_state,
    fill=(164, 181, 182),
    font=empty_font,
)

# The menu demonstrates tab-opening choices. No check means the tab remains closed.
menu = (1638, 397, 1845, 654)
rounded_box((menu[0] + 2, menu[1] + 3, menu[2] + 2, menu[3] + 3), (7, 11, 12), radius=5)
rounded_box(menu, (21, 29, 31), (57, 72, 75), radius=5)
draw.text((1648, 406), "OUVRIR UN ONGLET", fill=(127, 145, 147), font=font(9, True))

items = [
    ("Terminal", False),
    ("Journal", False),
    ("Ports", False),
    ("Sortie", False),
]
for index, (label, already_open) in enumerate(items):
    y = 425 + index * 30
    if index == 0:
        rounded_box((1643, y - 2, 1840, y + 26), (42, 55, 58), radius=3)
    draw.text((1650, y + 3), label, fill=(228, 235, 232), font=font(12))
    if already_open:
        draw.line((1819, y + 11, 1823, y + 15), fill=(194, 235, 91), width=2)
        draw.line((1823, y + 15, 1831, y + 6), fill=(194, 235, 91), width=2)

draw.line((1647, 550, 1836, 550), fill=(54, 68, 71), width=1)
draw.text((1650, 560), "Nouveau terminal", fill=(228, 235, 232), font=font(12))
draw.text((1650, 590), "Navigateur intégré", fill=(228, 235, 232), font=font(12))
draw.line((1819, 598, 1823, 602), fill=(194, 235, 91), width=2)
draw.line((1823, 602, 1831, 593), fill=(194, 235, 91), width=2)
draw.text((1650, 620), "Ouvrir une image ou une vidéo…", fill=(228, 235, 232), font=font(11))

image.save(OUTPUT)
print(OUTPUT)
