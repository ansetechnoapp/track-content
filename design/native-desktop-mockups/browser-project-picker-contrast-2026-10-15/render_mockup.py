from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
SOURCE = ROOT / "baseline-user-annotated.png"
OUTPUT = ROOT / "comparaison-bouton-projet.png"

image = Image.open(SOURCE).convert("RGB")
before = image.crop((232, 28, 650, 78))

proposal = image.copy()
draw = ImageDraw.Draw(proposal)
draw.rounded_rectangle(
    (476, 49, 590, 76),
    radius=6,
    fill="#F6F2EC",
    outline="#66546D",
    width=1,
)
font_path = Path("C:/Windows/Fonts/segoeuib.ttf")
font = ImageFont.truetype(str(font_path), 11) if font_path.exists() else ImageFont.load_default()
draw.text((533, 62), "Choisir un projet", fill="#302235", font=font, anchor="mm")
after = proposal.crop((232, 28, 650, 78))

scale = 2
margin = 18
label_height = 24
separator = 16
scaled_width = before.width * scale
scaled_height = before.height * scale
canvas = Image.new(
    "RGB",
    (margin * 2 + scaled_width * 2 + separator, margin * 2 + label_height + scaled_height),
    "#F6F2EC",
)
canvas_draw = ImageDraw.Draw(canvas)
label_font_path = Path("C:/Windows/Fonts/segoeui.ttf")
label_font = ImageFont.truetype(str(label_font_path), 13) if label_font_path.exists() else ImageFont.load_default()
canvas_draw.text((margin, margin), "ÉTAT CAPTURÉ", fill="#66546D", font=label_font)
canvas_draw.text(
    (margin + scaled_width + separator, margin),
    "PROPOSITION",
    fill="#66546D",
    font=label_font,
)
canvas.paste(before.resize((scaled_width, scaled_height), Image.Resampling.LANCZOS), (margin, margin + label_height))
canvas.paste(
    after.resize((scaled_width, scaled_height), Image.Resampling.LANCZOS),
    (margin + scaled_width + separator, margin + label_height),
)
canvas.save(OUTPUT)
