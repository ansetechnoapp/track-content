from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
BASELINE = (
    ROOT.parent
    / "studio-de-montage-2026-10-11"
    / "post-build-captures-2026-10-12"
    / "studio-review-1280x820-final-r5"
    / "editing-studio.png"
)
W, H = 1280, 820

BG = "#f7f8f5"
PANEL = "#ffffff"
LINE = "#d7ddd6"
TEXT = "#24312d"
MUTED = "#68756e"
ACCENT = "#648b36"
ACCENT_LIGHT = "#edf4df"
DARK = "#161a18"
DARK2 = "#202522"

FONT_REG = "C:/Windows/Fonts/segoeui.ttf"
FONT_BOLD = "C:/Windows/Fonts/segoeuib.ttf"


def font(size, bold=False):
    path = FONT_BOLD if bold else FONT_REG
    return ImageFont.truetype(path, size)


def text(draw, xy, value, size=13, color=TEXT, bold=False):
    draw.text(xy, value, font=font(size, bold), fill=color)


def box(draw, rect, fill, outline=None, radius=0, width=1):
    if radius:
        draw.rounded_rectangle(rect, radius=radius, fill=fill, outline=outline, width=width)
    else:
        draw.rectangle(rect, fill=fill, outline=outline, width=width)


def button(draw, rect, label, selected=False, filled=False, size=12):
    fill = ACCENT if filled else (ACCENT_LIGHT if selected else PANEL)
    outline = ACCENT if selected or filled else LINE
    color = "#ffffff" if filled else (ACCENT if selected else TEXT)
    box(draw, rect, fill, outline, radius=4)
    bounds = draw.textbbox((0, 0), label, font=font(size))
    width = bounds[2] - bounds[0]
    height = bounds[3] - bounds[1]
    x = rect[0] + max(7, (rect[2] - rect[0] - width) / 2)
    y = rect[1] + max(3, (rect[3] - rect[1] - height) / 2 - 1)
    text(draw, (int(x), int(y)), label, size=size, color=color)


def shell_canvas():
    image = Image.open(BASELINE).convert("RGB")
    draw = ImageDraw.Draw(image)
    # The existing menus and surrounding app shell stay from the observed build.
    box(draw, (312, 1, 526, 27), "#f4f6f2")
    box(draw, (312, 1, 526, 27), "#e7f0d8", outline=ACCENT, radius=5)
    box(draw, (320, 7, 337, 22), ACCENT, radius=7)
    text(draw, (325, 8), "H", 10, "#ffffff", True)
    text(draw, (345, 6), "HyperFrames Studio", 12, TEXT, True)
    text(draw, (506, 7), "×", 13, MUTED)

    # Rebuild the right side of the existing single command row. The shell
    # capture places these destinations on the same row as the menu and tabs.
    box(draw, (690, 0, W, 50), "#fbfcfa")
    draw.line((690, 0, 690, 50), fill=LINE, width=1)
    button(draw, (700, 7, 797, 43), "Atelier natif")
    button(draw, (802, 7, 884, 43), "Outils web")
    button(draw, (888, 7, 1009, 43), "Studio de montage")
    button(draw, (1013, 6, 1158, 44), "HyperFrames Studio", selected=True, size=11)
    draw.line((1165, 8, 1165, 42), fill=LINE, width=1)
    text(draw, (1177, 17), "◫", 12, MUTED)
    text(draw, (1205, 17), "▱", 12, MUTED)
    text(draw, (1231, 17), ">_ Terminal", 11, TEXT)

    box(draw, (0, 50, W, H), BG)
    return image


def draw_native_header(draw, connected):
    draw.rectangle((0, 50, W, 88), fill=PANEL)
    draw.line((0, 87, W, 87), fill=LINE, width=1)
    text(draw, (12, 56), "HyperFrames Studio", 17, TEXT, True)
    status = "Connecté" if connected else "Hors ligne"
    status_fill = "#eaf4e7" if connected else "#fff1e8"
    status_color = "#347347" if connected else "#a34720"
    box(draw, (823, 56, 904, 81), status_fill, radius=12)
    text(draw, (835, 61), status.upper(), 10, status_color, True)
    text(draw, (916, 61), "http://localhost:3002/", 12, MUTED)
    button(draw, (1138, 53, 1265, 84), "Actualiser" if connected else "Réessayer", filled=True)


def draw_site_header(draw):
    draw.rectangle((0, 88, W, 128), fill="#fbfcfa")
    draw.line((0, 127, W, 127), fill=LINE, width=1)
    box(draw, (13, 96, 31, 115), "#159a69", radius=5)
    text(draw, (16, 97), "H", 11, "#ffffff", True)
    text(draw, (38, 97), "HyperFrames", 14, TEXT, True)
    draw.line((134, 95, 134, 119), fill=LINE, width=1)
    text(draw, (147, 100), "Studio", 12, MUTED)
    button(draw, (899, 93, 976, 121), "Capture", size=11)
    button(draw, (982, 93, 1065, 121), "Inspector", selected=True, size=11)
    text(draw, (1080, 99), "◐", 14, MUTED)
    button(draw, (1107, 93, 1185, 121), "Window", size=11)
    button(draw, (1192, 93, 1267, 121), "Export", filled=True, size=11)


def draw_editor(draw):
    # Three observed web panels.
    box(draw, (4, 128, 326, 450), PANEL, outline=LINE)
    box(draw, (330, 128, 912, 450), PANEL, outline=LINE)
    box(draw, (916, 128, 1276, 450), PANEL, outline=LINE)

    # Composition browser.
    text(draw, (17, 138), "Compositions", 12, TEXT, True)
    for label, left, right in [
        ("Assets", 126, 174),
        ("Code", 183, 224),
        ("Catalog", 233, 294),
    ]:
        text(draw, (left, 153), label, 11, MUTED)
    draw.line((12, 166, 316, 166), fill=LINE, width=1)
    for index, y in enumerate((176, 239, 302, 365)):
        box(draw, (15, y, 84, y + 49), "#edf0ec", radius=5)
        box(draw, (22, y + 6, 77, y + 43), "#dbe1d9", radius=3)
        box(draw, (29, y + 12, 70, y + 37), "#f8faf7", outline="#e5e9e2", radius=2)
        text(draw, (95, y + 7), f"Composition {index + 1}", 11, TEXT)
        text(draw, (95, y + 26), "composition locale", 9, MUTED)
        text(draw, (286, y + 16), "↓", 12, MUTED)
        draw.line((15, y + 56, 315, y + 56), fill="#edf0ec", width=1)
    button(draw, (118, 418, 211, 444), "Lint", size=11)

    # Preview.
    text(draw, (344, 138), "Preview", 12, TEXT, True)
    draw.line((337, 166, 905, 166), fill=LINE, width=1)
    box(draw, (348, 174, 894, 321), DARK, radius=7)
    box(draw, (449, 183, 793, 311), "#f4f5f0", radius=2)
    box(draw, (486, 198, 756, 296), "#e1e8da", radius=2)
    text(draw, (535, 238), "Aperçu de composition", 12, "#59655d")
    for index, label in enumerate(("✎", "□", "▣", "▦")):
        box(draw, (817 + index * 25, 181, 839 + index * 25, 204), "#39403b", radius=3)
        text(draw, (822 + index * 25, 184), label, 10, "#ffffff")
    button(draw, (355, 329, 418, 354), "00:00", size=10)
    button(draw, (423, 329, 479, 354), "Play", size=10)
    text(draw, (488, 335), "Volume", 10, MUTED)
    box(draw, (532, 339, 632, 345), "#e5e9e2", radius=3)
    box(draw, (532, 339, 612, 345), ACCENT, radius=3)
    text(draw, (638, 333), "100%", 9, MUTED)
    button(draw, (683, 329, 722, 354), "1×", size=10)
    button(draw, (727, 329, 766, 354), "⟳", size=10)
    button(draw, (771, 329, 812, 354), "□", size=10)
    button(draw, (817, 329, 895, 354), "Shortcuts", size=9)
    text(draw, (354, 365), "00:00.000", 9, MUTED)
    button(draw, (423, 359, 533, 385), "Image précédente", size=9)
    button(draw, (538, 359, 642, 385), "Image suivante", size=9)
    button(draw, (650, 359, 715, 385), "− 1 s", size=9)
    button(draw, (720, 359, 785, 385), "+ 1 s", size=9)
    text(draw, (354, 399), "Aperçu, lecture, volume et navigation par image", 9, MUTED)

    # Design inspector.
    text(draw, (932, 138), "Design", 12, TEXT, True)
    for label, x in [("Layers", 991), ("Renders", 1053), ("Variables", 1126)]:
        text(draw, (x, 153), label, 11, MUTED)
    draw.line((923, 166, 1269, 166), fill=LINE, width=1)
    text(draw, (1022, 220), "Nothing selected", 14, TEXT, True)
    text(draw, (956, 245), "Click any element on the canvas to edit it,", 9, MUTED)
    text(draw, (1004, 260), "or drag to select several.", 9, MUTED)
    button(draw, (952, 288, 1241, 318), "Record a gesture", size=10)
    button(draw, (952, 328, 1241, 358), "Describe a change to the agent", size=10)


def draw_timeline(draw):
    box(draw, (4, 455, 1276, 816), PANEL, outline=LINE)
    text(draw, (17, 465), "Timeline", 12, TEXT, True)
    icons = ("↶", "↷", "↖", "↔", "⌁", "⇄", "◉", "◇", "▰", "＋", "⊞", "Fit")
    for index, icon in enumerate(icons):
        x = 105 + index * 42
        button(draw, (x, 461, x + (38 if icon != "Fit" else 48), 489), icon, size=10)
    draw.rectangle((5, 495, 1275, 524), fill="#f5f7f4")
    for x, label in [(260, "00:00"), (450, "00:10"), (640, "00:20"), (830, "00:30"), (1020, "00:40"), (1200, "00:50")]:
        text(draw, (x, 502), label, 9, MUTED)
        draw.line((x, 523, x, 810), fill="#e9ede7", width=1)
    tracks = [
        ("Scene 01", 270, 395),
        ("Scene 02", 400, 545),
        ("Scene 03", 550, 676),
        ("Scene 04", 682, 776),
        ("Scene 05", 782, 936),
        ("Scene 06", 941, 1098),
        ("Scene 07", 1105, 1240),
    ]
    for index, (name, left, right) in enumerate(tracks):
        y = 526 + index * 39
        text(draw, (14, y + 4), name, 10, TEXT)
        draw.line((5, y + 37, 1275, y + 37), fill="#eff1ed", width=1)
        box(draw, (left, y + 2, right, y + 31), "#e7eedc", outline="#d8e3cb", radius=3)
        box(draw, (left, y + 2, right, y + 12), "#2b322d", radius=3)
    draw.line((264, 523, 264, 811), fill=ACCENT, width=2)


def draw_online():
    image = shell_canvas()
    draw = ImageDraw.Draw(image)
    draw_native_header(draw, True)
    draw_site_header(draw)
    draw_editor(draw)
    draw_timeline(draw)
    # Annotation is outside the product UI, marking the sample content honestly.
    text(draw, (12, 801), "MAQUETTE · contenu de démonstration synthétique", 8, MUTED)
    image.save(ROOT / "hyperframes-studio-online.png")


def draw_offline():
    image = shell_canvas()
    draw = ImageDraw.Draw(image)
    draw_native_header(draw, False)
    draw.rounded_rectangle((4, 88, 1276, 816), radius=6, fill=BG, outline=LINE, width=1)
    box(draw, (434, 272, 846, 602), PANEL, outline=LINE, radius=10)
    box(draw, (594, 304, 686, 396), "#fff4ed", radius=46)
    draw.ellipse((624, 334, 656, 366), fill="#c95f31")
    draw.line((634, 342, 646, 358), fill="#ffffff", width=3)
    draw.line((646, 342, 634, 358), fill="#ffffff", width=3)
    text(draw, (507, 422), "HyperFrames Studio est hors ligne", 19, TEXT, True)
    text(draw, (476, 460), "Le service local n’est pas accessible sur", 13, MUTED)
    text(draw, (548, 482), "http://localhost:3002/.", 13, MUTED)
    text(draw, (470, 518), "Démarre le service, puis réessaie.", 12, MUTED)
    text(draw, (12, 801), "MAQUETTE · état de connexion indisponible", 8, MUTED)
    image.save(ROOT / "hyperframes-studio-offline.png")


if __name__ == "__main__":
    draw_online()
    draw_offline()
