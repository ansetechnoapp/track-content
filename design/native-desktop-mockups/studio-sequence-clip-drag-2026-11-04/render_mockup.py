from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
baseline = Image.open(ROOT / "baseline-user-capture.png").convert("RGBA")
image = baseline.copy()
draw = ImageDraw.Draw(image, "RGBA")

font_path = Path(r"C:\Windows\Fonts\segoeui.ttf")
font = ImageFont.truetype(str(font_path), 15) if font_path.exists() else ImageFont.load_default()
small_font = ImageFont.truetype(str(font_path), 12) if font_path.exists() else ImageFont.load_default()

# The selected occurrence in Piste 1 is previewed in Piste 2 at the same time.
source = baseline.crop((704, 720, 822, 775)).resize((118, 40), Image.Resampling.LANCZOS)
tint = Image.new("RGBA", source.size, (0, 210, 220, 90))
source = Image.alpha_composite(source, tint)
image.alpha_composite(source, (704, 788))

# Dashed cyan outline marks a temporary drop preview, not a second clip.
left, top, right, bottom = 701, 785, 825, 831
dash = 7
for x in range(left, right, dash * 2):
    draw.line((x, top, min(x + dash, right), top), fill=(34, 225, 232, 255), width=2)
    draw.line((x, bottom, min(x + dash, right), bottom), fill=(34, 225, 232, 255), width=2)
for y in range(top, bottom, dash * 2):
    draw.line((left, y, left, min(y + dash, bottom)), fill=(34, 225, 232, 255), width=2)
    draw.line((right, y, right, min(y + dash, bottom)), fill=(34, 225, 232, 255), width=2)

# A short connector makes clear that this is the selected clip being moved.
draw.line((763, 777, 763, 785), fill=(34, 225, 232, 230), width=2)

# Drop hint is placed in unused space on the target track.
hint = (837, 787, 1157, 830)
draw.rounded_rectangle(hint, radius=6, fill=(28, 31, 38, 245), outline=(34, 225, 232, 255), width=2)
draw.text((849, 791), "Déposer sur Piste 2", font=font, fill=(64, 226, 233, 255))
draw.text((849, 811), "même plan · ordre narratif conservé", font=small_font, fill=(224, 229, 232, 255))

image.convert("RGB").save(ROOT / "proposition-deplacement-piste.png", optimize=True)
