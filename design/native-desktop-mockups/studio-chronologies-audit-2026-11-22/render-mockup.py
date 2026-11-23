from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
OUT = ROOT / "proposal-chronology-tabs-overflow-980x140.png"
W, H = 980, 140

image = Image.new("RGB", (W, H), (39, 39, 39))
draw = ImageDraw.Draw(image)
font_regular = ImageFont.truetype(r"C:\Windows\Fonts\segoeui.ttf", 13)
font_small = ImageFont.truetype(r"C:\Windows\Fonts\segoeui.ttf", 11)
font_title = ImageFont.truetype(r"C:\Windows\Fonts\segoeui.ttf", 12)

draw.text((14, 12), "MONTAGE VIDÉO  /  CHRONOLOGIES", font=font_title, fill=(224, 224, 224))
draw.text((14, 31), "12 chronologies synthétiques · dernière sélection active", font=font_small, fill=(156, 156, 156))

bar = (8, 52, 972, 102)
draw.rectangle(bar, fill=(48, 48, 48))
draw.line((bar[0], bar[3], bar[2], bar[3]), fill=(64, 64, 64), width=1)

tabs = [
    ("Chronologie 07", False, 145),
    ("Chronologie 08", False, 145),
    ("Chronologie 09", False, 145),
    ("Chronologie 10", False, 145),
    ("Chronologie 11", False, 145),
    ("Chronologie 12 — version finale de l’enquête Chevaline pour diffusion", True, 220),
]
left = 12
for label, active, width in tabs:
    right = left + width
    if active:
        draw.rounded_rectangle((left, 54, right, 94), radius=5, fill=(59, 59, 59))
    color = (235, 235, 235) if active else (156, 156, 156)
    text_left = left + 10
    text_right = right - (27 if active else 8)
    max_text_width = text_right - text_left
    rendered = label
    while draw.textbbox((0, 0), rendered, font=font_regular)[2] > max_text_width:
        rendered = rendered[:-1]
    if rendered != label:
        while draw.textbbox((0, 0), rendered + "…", font=font_regular)[2] > max_text_width:
            rendered = rendered[:-1]
        rendered += "…"
    draw.text((text_left, 66), rendered, font=font_regular, fill=color)
    if active:
        draw.text((right - 21, 64), "≡", font=font_regular, fill=color)
    left = right

track_y = 98
draw.rounded_rectangle((12, track_y, 968, track_y + 3), radius=2, fill=(68, 68, 68))
draw.rounded_rectangle((645, track_y, 967, track_y + 3), radius=2, fill=(31, 186, 194))
draw.text((14, 111), "Défilement visible seulement si nécessaire · le nom complet reste accessible au survol", font=font_small, fill=(156, 156, 156))

image.save(OUT)
print(OUT)
