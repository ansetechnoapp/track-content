"""Create the pre-code mockup by moving the rendered control in the live capture."""

from pathlib import Path

from PIL import Image


FOLDER = Path(__file__).parent
image = Image.open(FOLDER / "baseline-live.png").convert("RGB")
background = image.getpixel((1360, 75))

# The FocusPanel glyph as rendered in the baseline capture (exclusive right/bottom).
glyph = image.crop((1363, 80, 1374, 90))

# Remove the control from its current position; the surrounding tab row is empty.
image.paste(background, (1358, 76, 1379, 94))

# The panel's right content edge is x=1912; center the existing 28 px control there.
image.paste(glyph, (1893, 80))

image.save(FOLDER / "proposed-before-code.png")
