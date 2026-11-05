from pathlib import Path

from PIL import Image, ImageDraw


ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "baseline" / "user-capture.png"
OUTPUT = ROOT / "mockup" / "drag-sequence-to-track.png"
ACCENT = (0, 205, 220, 245)

image = Image.open(SOURCE).convert("RGBA")
width, height = image.size
overlay = Image.new("RGBA", image.size, (0, 0, 0, 0))
draw = ImageDraw.Draw(overlay)

# The user capture is 1919 x 1029 px. Scale the interaction overlay if the
# original capture is later replaced with a different resolution.
sx, sy = width / 1919, height / 1029
point = lambda x, y: (round(x * sx), round(y * sy))
box = lambda x1, y1, x2, y2: (*point(x1, y1), *point(x2, y2))

# Piste 2 is empty at the selected sequence clip's current timeline position.
target_row = box(702, 779, 1905, 833)
draw.rectangle(target_row, fill=(0, 205, 220, 30), outline=ACCENT, width=max(2, round(2 * sx)))

# Ghost of the selected 3 s rush on Piste 2, aligned with its current start.
ghost = box(703, 789, 823, 823)
draw.rounded_rectangle(
    ghost,
    radius=max(3, round(5 * sx)),
    fill=(0, 205, 220, 92),
    outline=(62, 244, 250, 255),
    width=max(2, round(3 * sx)),
)

# Dashed pointer trail from the selected item in Séquences to the target row.
start = point(500, 297)
end = point(764, 806)
segments = 24
for index in range(0, segments, 2):
    t0, t1 = index / segments, min((index + 1) / segments, 1.0)
    x0 = round(start[0] + (end[0] - start[0]) * t0)
    y0 = round(start[1] + (end[1] - start[1]) * t0)
    x1 = round(start[0] + (end[0] - start[0]) * t1)
    y1 = round(start[1] + (end[1] - start[1]) * t1)
    draw.line((x0, y0, x1, y1), fill=ACCENT, width=max(2, round(3 * sx)))

# Pointer tip at the drop location.
cx, cy = end
draw.polygon(
    [(cx, cy), (cx + round(4 * sx), cy + round(23 * sy)),
     (cx + round(9 * sx), cy + round(17 * sy)),
     (cx + round(16 * sx), cy + round(27 * sy)),
     (cx + round(21 * sx), cy + round(24 * sy)),
     (cx + round(14 * sx), cy + round(14 * sy)),
     (cx + round(22 * sx), cy + round(12 * sy))],
    fill=(245, 251, 252, 255),
    outline=(11, 31, 34, 255),
)

Image.alpha_composite(image, overlay).convert("RGB").save(OUTPUT, quality=95)
