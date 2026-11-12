from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
SOURCE = ROOT / "baseline-user.png"
OUTPUT = ROOT / "mockup-drag-clip-new-track.png"

image = Image.open(SOURCE).convert("RGBA")
width, height = image.size
if width < 1900 or height < 1000:
    raise SystemExit(f"Unexpected baseline size: {width}x{height}")

# The active timeline has four rows. Showing the provisional fifth row divides
# the same viewport height among five rows, matching the current row-count rule.
tracks_top = 675
tracks_bottom = 975
tracks_height = tracks_bottom - tracks_top
visible_rows = 4
row_count_with_drop_target = visible_rows + 1
compressed_height = round(tracks_height * visible_rows / row_count_with_drop_target)
new_row_top = tracks_top + compressed_height
new_row_height = tracks_bottom - new_row_top

original = image.copy()
rows = original.crop((0, tracks_top, width, tracks_bottom)).resize(
    (width, compressed_height), Image.Resampling.LANCZOS
)
image.alpha_composite(rows, (0, tracks_top))

# Reuse the actual track controls, then update the provisional lane label.
source_row_top = 903
track_gutter = original.crop((9, source_row_top, 173, tracks_bottom)).resize(
    (164, new_row_height), Image.Resampling.LANCZOS
)
image.alpha_composite(track_gutter, (9, new_row_top))

overlay = Image.new("RGBA", image.size, (0, 0, 0, 0))
draw = ImageDraw.Draw(overlay)
lane_bg = (41, 41, 41, 255)
separator = (48, 48, 48, 255)
grid = (49, 51, 53, 255)
accent = (0, 205, 196, 255)

draw.rectangle((173, new_row_top, width - 10, tracks_bottom), fill=lane_bg)
draw.line((10, new_row_top, width - 10, new_row_top), fill=separator, width=1)
draw.line((10, tracks_bottom - 1, width - 10, tracks_bottom - 1), fill=grid, width=1)
draw.line((173, new_row_top, 173, tracks_bottom), fill=separator, width=1)

# Extend the existing two-second grid through the temporary lane.
for x in range(174, width - 10, 88):
    draw.line((x, new_row_top, x, tracks_bottom - 1), fill=grid, width=1)

image.alpha_composite(overlay)

highlight = Image.new("RGBA", image.size, (0, 0, 0, 0))
highlight_draw = ImageDraw.Draw(highlight)
highlight_draw.rectangle((10, new_row_top, width - 10, tracks_bottom), fill=(0, 205, 196, 38))
highlight_draw.rectangle((10, new_row_top, width - 10, tracks_bottom), outline=accent, width=1)
image.alpha_composite(highlight)

foreground = Image.new("RGBA", image.size, (0, 0, 0, 0))
draw = ImageDraw.Draw(foreground)
font_path = Path("C:/Windows/Fonts/segoeui.ttf")
font = ImageFont.truetype(str(font_path), 10) if font_path.exists() else ImageFont.load_default()
label_area = (114, new_row_top, 171, tracks_bottom)
draw.rectangle(label_area, fill=(32, 63, 62, 255))
draw.text((116, new_row_top + new_row_height / 2 - 6), "Piste 5", font=font, fill=(230, 230, 230, 255))

# The selected text clip starts at 1.223 s and spans 10.467 s in the baseline.
# Its target ghost stays at that time and extends into the new lane.
ghost = (229, new_row_top + 4, 690, tracks_bottom - 4)
draw.rounded_rectangle(ghost, radius=3, fill=(24, 58, 47, 145))
dash = 7
gap = 5
for x in range(ghost[0], ghost[2], dash + gap):
    draw.line((x, ghost[1], min(x + dash, ghost[2]), ghost[1]), fill=accent, width=2)
    draw.line((x, ghost[3], min(x + dash, ghost[2]), ghost[3]), fill=accent, width=2)
for y in range(ghost[1], ghost[3], dash + gap):
    draw.line((ghost[0], y, ghost[0], min(y + dash, ghost[3])), fill=accent, width=2)
    draw.line((ghost[2], y, ghost[2], min(y + dash, ghost[3])), fill=accent, width=2)
draw.text(
    (ghost[0] + 5, ghost[1] + 7),
    "TEXTE · 25 DOUILLES · 4 VICTIMES",
    font=font,
    fill=(220, 228, 226, 255),
)

# Continue the existing playhead through the provisional row.
draw.line((598, tracks_top, 598, tracks_bottom), fill=(196, 196, 196, 210), width=1)

image.alpha_composite(foreground)
image.convert("RGB").save(OUTPUT, quality=95)
print(f"Saved {OUTPUT} ({width}x{height}); provisional row {new_row_top}:{tracks_bottom}")
