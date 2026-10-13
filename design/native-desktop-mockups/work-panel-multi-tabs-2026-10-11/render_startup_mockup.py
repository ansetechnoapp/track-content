from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
IMAGE = Image.open(ROOT / "baseline-home-build.png").convert("RGB")
DRAW = ImageDraw.Draw(IMAGE)
FONT = r"C:\Windows\Fonts\segoeui.ttf"
FONT_BOLD = r"C:\Windows\Fonts\seguisb.ttf"


def font(size, bold=False):
    return ImageFont.truetype(FONT_BOLD if bold else FONT, size=size)


def box(rect, fill, outline=None, radius=7):
    DRAW.rounded_rectangle(rect, radius=radius, fill=fill, outline=outline, width=1)


# The source is a current diagnostic capture of the Home panel (projectless fixture).
# Keep its shell and dashboard; replace the old view selector row and view cards only.
DRAW.rectangle((75, 700, 1599, 740), fill=(17, 23, 25))
DRAW.line((75, 700, 1599, 700), fill=(52, 68, 72), width=1)
box((91, 706, 178, 734), (32, 45, 39), (194, 235, 91), radius=5)
DRAW.text((106, 712), "Accueil", fill=(225, 233, 230), font=font(14, True))
DRAW.line((101, 732, 168, 732), fill=(194, 235, 91), width=2)

# Keep plus, expand and hide fixed at the right edge. No secondary tab is open at startup.
box((1498, 706, 1526, 734), (40, 51, 54), (52, 68, 72), radius=3)
DRAW.text((1506, 704), "+", fill=(222, 231, 228), font=font(22))
box((1536, 706, 1567, 734), (40, 51, 54), (52, 68, 72), radius=3)
DRAW.rectangle((1545, 714, 1558, 725), outline=(184, 198, 197), width=1)
DRAW.line((1545, 717, 1558, 717), fill=(184, 198, 197), width=1)
box((1571, 706, 1599, 734), (40, 51, 54), (52, 68, 72), radius=3)
DRAW.line((1580, 714, 1590, 724), fill=(184, 198, 197), width=1)
DRAW.line((1590, 714, 1580, 724), fill=(184, 198, 197), width=1)
DRAW.line((75, 740, 1599, 740), fill=(52, 68, 72), width=1)

# The view order now gives Browser first priority after Home. No synthetic activity is added.
DRAW.rectangle((76, 829, 1599, 999), fill=(16, 23, 25))
DRAW.text((88, 838), "VUES", fill=(194, 235, 91), font=font(10, True))

cards = [
    ("Navigateur", "Ouvrir le navigateur intégré"),
    ("Journal", "Suivre le journal de /tools"),
    ("Sortie", "Consulter les sorties d’exécution"),
    ("Ports", "Repérer les ports locaux actifs"),
    ("Terminal", "Accéder aux sessions PowerShell"),
]
lefts = (88, 843)
for index, (title, description) in enumerate(cards):
    column = index % 2
    row = index // 2
    x = lefts[column]
    y = 855 + row * 70
    box((x, y, x + 744, y + 55), (29, 41, 44), (52, 68, 72), radius=8)
    DRAW.text((x + 12, y + 8), title, fill=(225, 233, 230), font=font(13, True))
    DRAW.text((x + 12, y + 30), description, fill=(153, 171, 173), font=font(10))
    DRAW.text((x + 719, y + 14), "›", fill=(194, 235, 91), font=font(19))

IMAGE.save(ROOT / "proposed-startup-home.png")
print(ROOT / "proposed-startup-home.png")
