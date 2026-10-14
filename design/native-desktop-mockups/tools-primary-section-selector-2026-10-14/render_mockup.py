"""Compose the Outils web selector proposal over the user-provided capture."""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
source = Image.open(ROOT / "baseline-user-capture.png").convert("RGB")
width, height = source.size
proposed = source.copy()
draw = ImageDraw.Draw(proposed)

toolbar_bg = source.getpixel((700, 40))
surface_bg = source.getpixel((800, 120))
webview_bg = source.getpixel((1000, 500))

# The three green arrows cross only empty webview space. Restore the two flat
# surfaces they cross, keeping their original boundary at y=150 intact.
arrow_segments = [
    ((924, 61), (958, 150), (970, 181)),
    ((1058, 61), (1080, 150), (1113, 242)),
    ((1194, 61), (1192, 150), (1190, 224)),
]
for start, boundary, tip in arrow_segments:
    draw.line((start, boundary), fill=surface_bg, width=24)
    draw.line((boundary, tip), fill=webview_bg, width=24)
    draw.rectangle(
        (tip[0] - 12, tip[1] - 12, tip[0] + 12, tip[1] + 12),
        fill=webview_bg,
    )
    draw.rectangle(
        (start[0] - 8, 73, start[0] + 16, 91),
        fill=surface_bg,
    )
draw.line((16, 150, 1266, 150), fill=source.getpixel((900, 150)), width=1)

# Remove the three standalone destinations, their toolbar annotations, and the
# original right-side action group before moving that group beside the selector.
draw.rectangle((760, 28, width - 1, 72), fill=toolbar_bg)
actions = source.crop((1270, 28, width, 73))
proposed.paste(actions, (1085, 28))

# Match the shared selected-section control: pale green selection, green outline,
# and a down chevron, aligned at the same 18 px right inset as the other screens.
selector_left = width - 18 - 158
selector_top = 32
selector_right = selector_left + 158
selector_bottom = selector_top + 34
draw.rounded_rectangle(
    (selector_left, selector_top, selector_right, selector_bottom),
    radius=4,
    fill=(226, 235, 208),
    outline=(91, 124, 44),
    width=1,
)
font_path = Path(r"C:\Windows\Fonts\segoeui.ttf")
font = ImageFont.truetype(str(font_path), 13)
draw.text((selector_left + 14, selector_top + 9), "Outils web", font=font, fill=(94, 119, 47))
draw.polygon(
    (
        (selector_right - 22, selector_top + 14),
        (selector_right - 12, selector_top + 14),
        (selector_right - 17, selector_top + 19),
    ),
    fill=(91, 124, 44),
)
divider_x = selector_left - 12
draw.line((divider_x, selector_top + 4, divider_x, selector_bottom - 4), fill=(202, 212, 202), width=1)

proposed.save(ROOT / "mockup-proposed.png")

font_small = ImageFont.truetype(str(font_path), 15)
header_height = 74
comparison = Image.new("RGB", (width, 202), "#edf0e9")
comparison_draw = ImageDraw.Draw(comparison)
comparison_draw.text((16, 5), "Capture utilisateur · trois boutons de destination", font=font_small, fill="#344238")
comparison.paste(source.crop((0, 0, width, header_height)), (0, 27))
comparison_draw.text((16, 104), "Maquette · sélecteur Outils web aligné à droite", font=font_small, fill="#344238")
comparison.paste(proposed.crop((0, 0, width, header_height)), (0, 128))
comparison.save(ROOT / "before-after.png")

post_build_path = ROOT / "post-build-1919x1000" / "tools.png"
if post_build_path.exists():
    post_build = Image.open(post_build_path).convert("RGB")
    comparison_height = 184
    evidence = Image.new("RGB", (width, comparison_height), "#edf0e9")
    evidence_draw = ImageDraw.Draw(evidence)
    evidence_draw.text(
        (16, 5),
        "Capture utilisateur · build non identifié (Terminal et docks visibles)",
        font=font_small,
        fill="#344238",
    )
    evidence.paste(source.crop((0, 28, width, 73)), (0, 27))
    evidence_draw.text(
        (16, 79),
        "Capture native post-build · diagnostic isolé (sélecteur commun à droite)",
        font=font_small,
        fill="#344238",
    )
    evidence.paste(post_build.crop((0, 0, width, 50)), (0, 101))
    evidence.save(ROOT / "comparison-post-build.png")
