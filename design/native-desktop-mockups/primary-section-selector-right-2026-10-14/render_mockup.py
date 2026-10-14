"""Compose a deterministic toolbar proposal from the user-provided screenshot."""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
source = Image.open(ROOT / "baseline-user-capture.png").convert("RGB")
width, _ = source.size
header_height = 64

current = source.crop((0, 0, width, header_height))
proposed = current.copy()

# Clear the old selector, icon group, and arrow annotations from the toolbar area.
toolbar_background = source.getpixel((1200, 42))
ImageDraw.Draw(proposed).rectangle(
    (1038, 22, width - 1, header_height - 1), fill=toolbar_background
)

# Keep the same icons and selected value, changing only their horizontal placement.
icons = source.crop((1734, 25, 1890, 59))
proposed.paste(icons, (1567, 25))
selector = source.crop((1261, 25, 1422, 59))
proposed.paste(selector, (1741, 25))

# The existing divider now separates the icon group from the right-aligned selector.
divider_color = (202, 212, 202)
ImageDraw.Draw(proposed).line((1729, 29, 1729, 56), fill=divider_color, width=1)

proposed.save(ROOT / "mockup-proposed-header.png")

font_path = Path(r"C:\Windows\Fonts\segoeui.ttf")
font = ImageFont.truetype(str(font_path), 16)
comparison = Image.new("RGB", (width, 192), "#edf0e9")
draw = ImageDraw.Draw(comparison)
draw.text((16, 5), "Capture utilisateur · état actuel", font=font, fill="#344238")
comparison.paste(current, (0, 28))
draw.text((16, 100), "Maquette · sélecteur placé à droite", font=font, fill="#344238")
comparison.paste(proposed, (0, 124))
comparison.save(ROOT / "before-after.png")
