from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageOps


ROOT = Path(__file__).parent
SOURCE = Path(
    r"C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\f0f6c65e99d2298c437fb707ceab4baa2536dfa662fb02659994003958d820c1.png"
)
OUTPUT = ROOT / "effects-video-selected-1920x1028.png"

image = Image.open(SOURCE).convert("RGB")
draw = ImageDraw.Draw(image)

FONT_PATH = Path(r"C:\Windows\Fonts\segoeui.ttf")
FONT_BOLD_PATH = Path(r"C:\Windows\Fonts\segoeuib.ttf")


def font(size: int, bold: bool = False):
    path = FONT_BOLD_PATH if bold and FONT_BOLD_PATH.exists() else FONT_PATH
    try:
        return ImageFont.truetype(str(path), size)
    except OSError:
        return ImageFont.load_default()


BG = "#1c1d21"
PANEL = "#202126"
RAISED = "#25272d"
SELECTED = "#18383a"
TEXT = "#d9dadd"
MUTED = "#92949b"
ACCENT = "#00c6d2"
LINE = "#34363d"
BLACK = "#090a0d"


def text(x, y, value, size=11, color=TEXT, bold=False):
    draw.text((x, y), value, font=font(size, bold), fill=color)


def rounded(box, fill, outline=None, radius=6, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def button(box, label, fill=RAISED, color=TEXT, outline=LINE, size=10):
    rounded(box, fill, outline, 4)
    text(box[0] + 8, box[1] + 6, label, size, color, True)


def make_lab_frame():
    frame = Image.new("RGB", (640, 360), "#dfe5e4")
    scene = ImageDraw.Draw(frame)
    scene.rectangle((0, 0, 640, 245), fill="#b8c5c5")
    for x in (24, 220, 416):
        scene.rounded_rectangle((x, 20, x + 174, 176), radius=5, fill="#d8e2e1", outline="#68797c", width=5)
        scene.line((x + 87, 23, x + 87, 173), fill="#8c9b9c", width=4)
        scene.line((x + 3, 98, x + 171, 98), fill="#8c9b9c", width=4)
        scene.rectangle((x + 9, 31, x + 81, 90), fill="#9eb2b5")
        scene.rectangle((x + 94, 107, x + 165, 164), fill="#9eb2b5")
    scene.rectangle((0, 205, 640, 233), fill="#536367")
    for x in range(38, 640, 96):
        scene.rectangle((x, 181, x + 48, 200), fill="#e9eeeb", outline="#758286", width=3)
        scene.rectangle((x + 8, 187, x + 40, 194), fill="#91a8aa")
    scene.polygon([(0, 249), (640, 249), (640, 360), (0, 360)], fill="#919c9b")
    scene.rectangle((0, 236, 640, 262), fill="#48565a")
    scene.rectangle((32, 263, 610, 280), fill="#d4dad6")
    # Three simplified researchers keep the preview legible at small sizes.
    for cx, skin, coat in [(154, "#946b52", "#f1f1eb"), (337, "#8a644e", "#faf9f3"), (520, "#b08367", "#e9ece8")]:
        scene.ellipse((cx - 36, 108, cx + 36, 180), fill=skin, outline="#26363a", width=4)
        scene.pieslice((cx - 39, 98, cx + 39, 178), 180, 360, fill="#30393a")
        scene.ellipse((cx - 19, 140, cx - 11, 148), fill="#182225")
        scene.ellipse((cx + 11, 140, cx + 19, 148), fill="#182225")
        scene.arc((cx - 13, 151, cx + 13, 164), 5, 175, fill="#3d2821", width=3)
        scene.polygon([(cx - 52, 183), (cx + 52, 183), (cx + 76, 294), (cx - 74, 294)], fill=coat, outline="#536064")
        scene.line((cx - 35, 202, cx + 39, 259), fill="#93a0a0", width=6)
        scene.line((cx + 35, 201, cx - 38, 257), fill="#a1aaaa", width=6)
        scene.polygon([(cx - 18, 188), (cx, 232), (cx + 18, 188)], fill="#c7d0ce")
    # Benchtop apparatus gives the monochrome filter a clear, crisp subject.
    scene.rectangle((58, 292, 588, 301), fill="#39474b")
    for x, top, color in [(105, 266, "#6a9da1"), (236, 259, "#ba9865"), (435, 264, "#76a5a2"), (548, 269, "#a8a9a1")]:
        scene.polygon([(x - 16, 294), (x - 12, top + 16), (x - 8, top), (x + 8, top), (x + 12, top + 16), (x + 16, 294)], fill=color, outline="#26363a")
        scene.rectangle((x - 8, top - 7, x + 8, top), fill="#dbe2df", outline="#26363a", width=2)
    scene.rectangle((40, 311, 600, 335), fill="#69777a")
    return frame


# Keep the actual app shell and panel geometry from the live Montage video capture.
# Replace only the left catalog, preview canvas, Inspector and synthetic timeline state.
rounded((8, 176, 434, 645), PANEL, LINE, 6)
draw.rectangle((15, 183, 427, 221), fill=RAISED)
for x, label, width in [(22, "Séquences", 93), (119, "Médias", 74), (204, "Effects", 64), (274, "Bibliothèque", 128)]:
    text(x, 195, label, 10, ACCENT if label == "Effects" else TEXT, label == "Effects")
draw.line((197, 218, 261, 218), fill=ACCENT, width=2)
draw.line((18, 221, 423, 221), fill=LINE, width=1)

text(20, 235, "EFFETS VIDÉO · 3", 10, ACCENT, True)
text(20, 253, "Ajoute un effet au clip sélectionné. Le lecteur montre le montage.", 9, TEXT)

rounded((20, 274, 422, 308), SELECTED, LINE, 5)
text(29, 280, "CLIP SÉLECTIONNÉ", 8, ACCENT, True)
text(29, 293, "atelier-laboratoire.mp4 · 00:00–00:10", 10, TEXT, True)

rounded((20, 316, 422, 345), RAISED, LINE, 4)
text(29, 324, "⌕  Rechercher un effet", 10, MUTED)
for x, label, width, active in [(20, "Tous", 52, True), (78, "Couleur", 68, False), (152, "Flou", 54, False)]:
    rounded((x, 352, x + width, 375), SELECTED if active else PANEL, ACCENT if active else LINE, 11)
    text(x + 10, 358, label, 9, ACCENT if active else MUTED, active)

# The same synthetic source frame is used to illustrate three catalog thumbnails.
source_frame = ImageOps.fit(make_lab_frame(), (520, 292), method=Image.Resampling.LANCZOS)
grayscale_frame = ImageOps.grayscale(source_frame).convert("RGB")
thumbs = [
    ImageOps.fit(grayscale_frame, (72, 48), method=Image.Resampling.LANCZOS),
    ImageOps.fit(ImageOps.colorize(ImageOps.grayscale(source_frame), "#322516", "#f1d49c"), (72, 48), method=Image.Resampling.LANCZOS),
    ImageOps.fit(source_frame.filter(ImageFilter.GaussianBlur(2.5)), (72, 48), method=Image.Resampling.LANCZOS),
]
effects = [
    ("Noir et blanc", "Couleur · intensité réglable", "Ajouté", thumbs[0]),
    ("Sépia", "Couleur · intensité réglable", "+ Ajouter", thumbs[1]),
    ("Flou gaussien", "Flou · intensité réglable", "+ Ajouter", thumbs[2]),
]
for index, (title, detail, action, thumb) in enumerate(effects):
    y = 383 + index * 66
    selected = index == 0
    rounded((20, y, 422, y + 58), SELECTED if selected else PANEL, ACCENT if selected else LINE, 5)
    image.paste(thumb, (27, y + 5))
    draw = ImageDraw.Draw(image)
    text(108, y + 10, title, 10, TEXT, True)
    text(108, y + 28, detail, 8, MUTED)
    button(
        (335, y + 16, 414, y + 42),
        action,
        fill=SELECTED if selected else ACCENT,
        color=ACCENT if selected else "#07191b",
        outline=ACCENT if selected else None,
        size=8,
    )

text(20, 591, "Les réglages et la suppression sont dans l’Inspecteur.", 9, MUTED)

# Replace the blank embedded preview area with the selected clip's illustrative output.
preview = grayscale_frame
image.paste(preview, (630, 279))
draw = ImageDraw.Draw(image)
draw.rectangle((565, 229, 1214, 595), outline="#25272c", width=1)
rounded((815, 190, 945, 221), RAISED, LINE, 4)
text(824, 199, "Ajuster", 9, TEXT)
draw.rectangle((1177, 604, 1294, 629), fill=RAISED)
text(1181, 610, "00:04.200", 9, ACCENT)
text(1241, 610, "/ 01:00.000", 9, TEXT)

# Inspector content is a proposed extension of the existing selected-video inspector.
draw.rectangle((1347, 177, 1904, 644), fill=PANEL)
text(1358, 193, "Inspecteur", 12, TEXT, True)
button((1755, 189, 1893, 214), "Partager cette sélection", RAISED, MUTED, LINE, 8)
draw.line((1357, 223, 1894, 223), fill=LINE, width=1)
text(1358, 237, "CLIP VIDÉO · Piste vidéo", 9, ACCENT, True)
text(1358, 253, "atelier-laboratoire.mp4", 12, TEXT, True)

text(1358, 282, "⌄  BORNES TEMPORELLES DU CLIP", 9, ACCENT, True)
for y, label, value in [(305, "Position", "0.000 s"), (330, "Entrée source", "0.000 s"), (355, "Durée", "10.000 s")]:
    text(1360, y, label, 9, MUTED)
    rounded((1545, y - 4, 1693, y + 16), RAISED, LINE, 3)
    text(1553, y, value, 9, TEXT)
draw.line((1358, 385, 1893, 385), fill=LINE, width=1)
text(1358, 398, "⌄  CADRAGE & TRANSFORMATION", 9, ACCENT, True)
text(1370, 418, "Échelle", 9, MUTED)
rounded((1450, 414, 1586, 433), RAISED, LINE, 3)
text(1458, 418, "100 %", 9, TEXT)
text(1608, 418, "Position", 9, MUTED)
rounded((1672, 414, 1880, 433), RAISED, LINE, 3)
text(1680, 418, "X 0     Y 0", 9, TEXT)
text(1370, 442, "Opacité  100 %", 9, MUTED)
text(1568, 442, "Vitesse  1×", 9, MUTED)
draw.line((1358, 470, 1893, 470), fill=LINE, width=1)

text(1358, 483, "⌄  EFFETS APPLIQUÉS · 1", 9, ACCENT, True)
rounded((1358, 506, 1893, 630), RAISED, LINE, 5)
text(1370, 517, "Noir et blanc", 10, TEXT, True)
rounded((1813, 514, 1881, 535), SELECTED, ACCENT, 10)
draw.ellipse((1850, 516, 1870, 533), fill=ACCENT)
text(1370, 545, "Intensité", 9, MUTED)
text(1833, 545, "85 %", 9, TEXT, True)
rounded((1370, 565, 1879, 571), "#393b42", None, 3)
rounded((1370, 565, 1802, 571), ACCENT, None, 3)
draw.ellipse((1795, 559, 1809, 573), fill="#e6e7e9")
draw.line((1370, 592, 1880, 592), fill=LINE, width=1)
text(1370, 604, "Supprimer l’effet", 9, "#ef9693", True)
text(1358, 636, "La revue des pauses et les autres contrôles restent dans l’Inspecteur.", 8, MUTED)

# A synthetic selected visual clip is shown directly on the timeline. The effect
# remains attached to that clip; it does not create a separate effect track.
draw.rectangle((12, 729, 1907, 975), fill="#151619")
draw.rectangle((12, 729, 1907, 851), fill="#202126")
draw.rectangle((12, 852, 1907, 974), fill="#151619")
draw.line((12, 851, 1907, 851), fill=LINE, width=1)
text(20, 779, "Piste vidéo", 9, TEXT)
text(20, 900, "Piste 2", 9, TEXT)

clip = ImageOps.fit(source_frame, (286, 80), method=Image.Resampling.LANCZOS)
clip = ImageOps.grayscale(clip).convert("RGB")
image.paste(clip, (175, 735))
draw = ImageDraw.Draw(image)
draw.rectangle((174, 734, 462, 849), outline=ACCENT, width=2)
draw.rectangle((176, 736, 460, 756), fill="#162a28")
text(183, 740, "atelier-laboratoire.mp4 · 00:10", 9, TEXT, True)
rounded((382, 738, 452, 754), "#13373a", ACCENT, 3)
text(391, 742, "FX · 1", 8, ACCENT, True)
draw.line((295, 703, 295, 975), fill="#f0f1f4", width=1)
draw.polygon([(291, 698), (299, 698), (295, 706)], fill="#f0f1f4")
text(1800, 661, "Curseur · 4.200 s", 9, MUTED)

OUTPUT.parent.mkdir(parents=True, exist_ok=True)
image.save(OUTPUT)
print(OUTPUT)
