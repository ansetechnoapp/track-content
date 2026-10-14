from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
image = Image.open(ROOT / "baseline-user.png").convert("RGB")
draw = ImageDraw.Draw(image)

PANEL = (245, 247, 239)
CARD = (255, 255, 253)
PAGE = (255, 255, 255)
ADDRESS = (237, 242, 250)

# Remove the red annotations from the empty status strip and the unobstructed
# space below it. The two status lines are redrawn from the captured labels.
draw.rectangle((0, 319, 400, 369), fill=PANEL)
draw.line((161, 369, 176, 412), fill=PANEL, width=14)
draw.line((176, 412, 201, 486), fill=PAGE, width=14)
draw.line((244, 369, 279, 490), fill=PAGE, width=14)

# Remove the green annotation by painting over each surface it crosses.
draw.line((1492, 378, 1496, 370), fill=ADDRESS, width=14)
draw.line((1496, 370, 1523, 316), fill=PANEL, width=14)
draw.line((1523, 316, 1614, 136), fill=CARD, width=14)
draw.line((1614, 136, 1638, 88), fill=PANEL, width=14)
draw.polygon(((1618, 108), (1647, 79), (1640, 115)), fill=PANEL)
draw.rectangle((1618, 92, 1654, 130), fill=PANEL)

# Clear the Flow card's old divider and button row while preserving its border.
draw.rectangle((15, 260, image.width - 16, 315), fill=CARD)
draw.rectangle((0, 317, 400, 322), fill=PANEL)
border = (210, 220, 215)
draw.line((15, 136, image.width - 16, 136), fill=border, width=1)
draw.line((15, 316, image.width - 16, 316), fill=border, width=1)

# Restore the short stretch of the address bar border touched by the arrow.
draw.line((1488, 376, 1500, 376), fill=(215, 224, 238), width=1)
draw.line((1488, 409, 1500, 409), fill=(215, 224, 238), width=1)

font_path = Path("C:/Windows/Fonts/segoeui.ttf")
small_font = ImageFont.truetype(str(font_path), 10)
button_font = ImageFont.truetype(str(font_path), 11)
status_color = (117, 130, 127)

draw.text((0, 323), "Préparation du navigateur et de la sélection…", font=small_font, fill=status_color)
draw.text(
    (0, 345),
    "Navigateur intégré · ouvre Flow, puis clique sur Sélectionner les médias.",
    font=small_font,
    fill=status_color,
)

# Recreate the existing compact disabled controls beside Favoris and Ouvrir.
button_y = 75
button_h = 16
button_gap = 9
select_width = 156
import_width = 89
group_right = 1695
select_x = group_right - import_width - button_gap - select_width
import_x = group_right - import_width
button_fill = (242, 243, 242)
button_border = (217, 224, 221)
button_text = (160, 169, 170)

for x, width, label in (
    (select_x, select_width, "Sélectionner les médias"),
    (import_x, import_width, "Importer (0)"),
):
    draw.rounded_rectangle(
        (x, button_y, x + width, button_y + button_h),
        radius=2,
        fill=button_fill,
        outline=button_border,
        width=1,
    )
    box = draw.textbbox((0, 0), label, font=button_font)
    text_width = box[2] - box[0]
    text_height = box[3] - box[1]
    text_x = x + (width - text_width) / 2 - box[0]
    text_y = button_y + (button_h - text_height) / 2 - box[1]
    draw.text((text_x, text_y), label, font=button_font, fill=button_text)

image.save(ROOT / "composite-rejected-exploration.png")
