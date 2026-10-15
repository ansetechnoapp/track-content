from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
SOURCE = ROOT / "baseline-user-screen.png"
PROPOSAL = ROOT / "proposition-actions-onglet.png"
COMPARISON = ROOT / "comparaison-detail-actions.png"
FONT_PATH = Path("C:/Windows/Fonts/segoeui.ttf")


def font(size: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(FONT_PATH), size=size)


baseline = Image.open(SOURCE).convert("RGB")
proposal = baseline.copy()
draw = ImageDraw.Draw(proposal)

# The selected page row is x=12..208, y=208..247 in the supplied capture.
# Keep its geometry and labels; change only the two action controls.
menu_box = (153, 215, 177, 239)
close_box = (181, 215, 205, 239)
draw.rectangle((148, 212, 207, 242), fill=(48, 34, 53))
draw.rounded_rectangle(
    menu_box,
    radius=5,
    fill=(75, 58, 82),
    outline=(137, 119, 144),
    width=1,
)
draw.rounded_rectangle(
    close_box,
    radius=5,
    fill=(241, 232, 239),
    outline=(205, 190, 203),
    width=1,
)

menu_center = ((menu_box[0] + menu_box[2]) / 2, (menu_box[1] + menu_box[3]) / 2)
for offset in (-5, 0, 5):
    x = menu_center[0] + offset
    draw.ellipse((x - 1.7, menu_center[1] - 1.7, x + 1.7, menu_center[1] + 1.7), fill=(255, 255, 255))

close_center = ((close_box[0] + close_box[2]) / 2, (close_box[1] + close_box[3]) / 2)
half_size = 4.5
draw.line(
    [(close_center[0] - half_size, close_center[1] - half_size), (close_center[0] + half_size, close_center[1] + half_size)],
    fill=(62, 45, 67),
    width=2,
)
draw.line(
    [(close_center[0] + half_size, close_center[1] - half_size), (close_center[0] - half_size, close_center[1] + half_size)],
    fill=(62, 45, 67),
    width=2,
)
proposal.save(PROPOSAL)

# A review image magnifies the exact controls while preserving their appearance.
before = baseline.crop((140, 199, 213, 253)).resize((584, 432), Image.Resampling.NEAREST)
after = proposal.crop((140, 199, 213, 253)).resize((584, 432), Image.Resampling.NEAREST)
comparison = Image.new("RGB", (1200, 492), (248, 246, 242))
comparison_draw = ImageDraw.Draw(comparison)
comparison_draw.text((20, 12), "Avant — capture utilisateur", font=font(18), fill=(49, 36, 54))
comparison_draw.text((620, 12), "Proposition — actions plus visibles", font=font(18), fill=(49, 36, 54))
comparison.paste(before, (8, 48))
comparison.paste(after, (608, 48))
comparison.save(COMPARISON)
