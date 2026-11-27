from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parents[4]
BRIEF_DIR = Path(__file__).resolve().parent
BASELINE = ROOT / "design/native-desktop-mockups/fable-grid-components-2026-11-26/captures/template-reviewed/editing-studio-montage-video.png"
OUTPUT = BRIEF_DIR / "template-reference-panel.png"

baseline_image = Image.open(BASELINE).convert("RGB")
image = baseline_image.copy()
draw = ImageDraw.Draw(image)
font_regular = ImageFont.truetype(r"C:\Windows\Fonts\segoeui.ttf", 14)
font_small = ImageFont.truetype(r"C:\Windows\Fonts\segoeui.ttf", 12)
font_bold = ImageFont.truetype(r"C:\Windows\Fonts\seguisb.ttf", 12)

panel = (27, 30, 34)
raised = (35, 39, 44)
line = (54, 60, 67)
text = (229, 233, 237)
muted = (160, 169, 178)
accent = (8, 194, 205)
warning = (212, 165, 80)

# Keep the existing skill block and the panel frame. Replace only the current
# reference section so this proposal stays anchored to the real screen capture.
draw.rectangle((1345, 224, 1904, 620), fill=panel)

draw.text((1368, 231), "VIDÉO SOURCE", fill=accent, font=font_bold)
draw.text((1368, 250), "@iamwesleysmits  ·  X", fill=text, font=font_regular)
draw.text((1368, 270), "Durée · 00:47.550", fill=muted, font=font_small)

buttons = [
    (1368, 307, 1524, "Fiche de découverte"),
    (1532, 307, 1692, "Publication originale"),
    (1700, 307, 1858, "Vidéo source"),
]
for left, top, right, label in buttons:
    draw.rounded_rectangle((left, top, right, top + 29), radius=5, fill=raised, outline=line, width=1)
    draw.text((left + 9, top + 7), label, fill=text, font=font_small)
    draw.polygon(((right - 16, top + 12), (right - 8, top + 12), (right - 12, top + 16)), fill=muted)

draw.text((1368, 287), "Droits non vérifiés · référence visuelle uniquement", fill=warning, font=font_small)
draw.line((1368, 342, 1888, 342), fill=line, width=1)
draw.text((1368, 350), "PÊLE-MÊLE DE LA SOURCE", fill=muted, font=font_bold)

sheet = baseline_image.crop((1368, 238, 1552, 549)).resize((132, 223), Image.Resampling.LANCZOS)
image.paste(sheet, (1368, 367))
draw.text((1518, 367), "Vignette sélectionnée", fill=muted, font=font_small)
draw.text((1518, 385), "5 sur 16  ·  00:13.400", fill=text, font=font_regular)
focus = baseline_image.crop((1824, 238, 1898, 370))
image.paste(focus, (1814, 367))

draw.text((1518, 423), "SHA-256 de la planche", fill=muted, font=font_small)
draw.text((1518, 441), "cb074467…dacb2337", fill=text, font=font_small)
draw.text((1518, 464), "65 406 octets · ik.imagekit.io", fill=muted, font=font_small)

draw.rounded_rectangle((1518, 495, 1632, 524), radius=5, fill=raised, outline=line, width=1)
draw.text((1528, 503), "Ouvrir la planche", fill=text, font=font_small)
draw.rounded_rectangle((1640, 495, 1761, 524), radius=5, fill=raised, outline=line, width=1)
draw.text((1650, 503), "Copier le lien", fill=text, font=font_small)

OUTPUT.parent.mkdir(parents=True, exist_ok=True)
image.save(OUTPUT, quality=95)
print(OUTPUT)
