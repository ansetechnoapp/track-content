from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
BASELINE = ROOT / "baseline-user-screen-1273x850.png"
OUTPUT = ROOT / "proposed-session-panel-1273x850.png"

BG = (246, 242, 236)
GUTTER = (239, 235, 228)
PLUM = (53, 39, 58)
MUTED = (125, 108, 123)
CORAL = (238, 119, 104)
GREEN = (145, 190, 95)
BORDER = (220, 212, 204)
TEXT = (58, 48, 59)
SUBTLE = (241, 234, 240)


def font(size: int, semibold: bool = False) -> ImageFont.FreeTypeFont:
    filename = "seguisb.ttf" if semibold else "segoeui.ttf"
    path = Path("C:/Windows/Fonts") / filename
    try:
        return ImageFont.truetype(str(path), size)
    except OSError:
        return ImageFont.load_default()


image = Image.open(BASELINE).convert("RGB")
width, height = image.size
if (width, height) != (1273, 850):
    raise ValueError(f"Unexpected baseline size: {width}x{height}")

# Keep the surrounding native window, but remove the annotation and compress
# the sidebar content below the session menu to match its new natural height.
original = image.copy()
draw = ImageDraw.Draw(image)
draw.rectangle((0, 100, 215, 801), fill=BG)
draw.rectangle((216, 100, 227, 402), fill=GUTTER)
lower_sidebar = original.crop((0, 402, 216, 802))
image.paste(lower_sidebar, (0, 282))
draw = ImageDraw.Draw(image)
draw.rectangle((0, 282 + lower_sidebar.height, 215, 801), fill=BG)
draw.rectangle((7, 280, 215, 283), fill=BG)
draw.rectangle((216, 280, 227, 283), fill=GUTTER)
draw.line((215, 100, 215, 801), fill=(225, 218, 210), width=1)

# Current state shown in the supplied capture: session menu open, Travail active.
draw.text((8, 121), "SESSION", font=font(9, True), fill=MUTED)

selector = (13, 141, 207, 175)
draw.rounded_rectangle(selector, radius=8, fill=(255, 254, 252), outline=BORDER, width=1)
draw.ellipse((21, 153, 29, 161), fill=GREEN)
draw.text((36, 149), "Travail", font=font(12, True), fill=PLUM)
draw.polygon([(191, 154), (199, 154), (195, 159)], fill=MUTED)

card = (13, 181, 207, 285)
draw.rounded_rectangle(card, radius=9, fill=(255, 255, 255), outline=BORDER, width=1)

# Inactive session row.
draw.text((27, 192), "Personnel", font=font(11), fill=TEXT)

# Active session row and its existing rename action.
draw.rounded_rectangle((19, 218, 201, 249), radius=7, fill=SUBTLE)
draw.rounded_rectangle((19, 224, 22, 243), radius=1, fill=CORAL)
draw.ellipse((27, 229, 35, 237), fill=GREEN)
draw.text((41, 224), "Travail", font=font(11, True), fill=PLUM)
rename = (139, 221, 197, 246)
draw.rounded_rectangle(rename, radius=6, fill=(255, 254, 252), outline=(224, 214, 222), width=1)
draw.text((144, 227), "Renommer", font=font(10, True), fill=PLUM)

draw.line((21, 253, 199, 253), fill=(236, 230, 225), width=1)
draw.rounded_rectangle((19, 256, 201, 280), radius=6, fill=(248, 244, 247))
draw.text((23, 258), "+", font=font(13, True), fill=PLUM)
draw.text((36, 260), "Nouvelle session", font=font(10, True), fill=PLUM)

image.save(OUTPUT)
print(OUTPUT)
