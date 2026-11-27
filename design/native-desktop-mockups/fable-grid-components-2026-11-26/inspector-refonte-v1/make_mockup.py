from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).parent
CAPTURES = HERE.parent / "captures"
BASE = CAPTURES / "template-playbook-diagnostic-baseline.png"
OUT_PRIMARY = HERE / "inspector-playbook-v1.png"
OUT_COMPONENTS = HERE / "inspector-composants-v1.png"
PANEL_X, PANEL_TOP, PANEL_BOTTOM = 1338, 38, 608

FONT_DIR = Path("C:/Windows/Fonts")
def font(size, bold=False):
    return ImageFont.truetype(str(FONT_DIR / ("segoeuib.ttf" if bold else "segoeui.ttf")), size)

f10, f11, f12, f13, f14, f16 = [font(s) for s in (10, 11, 12, 13, 14, 16)]
fb10, fb11, fb12, fb13, fb16 = [font(s, True) for s in (10, 11, 12, 13, 16)]
PANEL, RAISED = "#1d2024", "#272b30"
LINE, TEXT, MUTED, DIM = "#3a4047", "#e5e9ed", "#a0a9b2", "#707983"
CYAN, LIME, WHITE = "#08c2cd", "#c6ff33", "#f3f5f7"

def base_image():
    im = Image.open(BASE).convert("RGB")
    return im, ImageDraw.Draw(im)

def box(d, xy, fill, outline=None, radius=0, width=1):
    if radius:
        d.rounded_rectangle(xy, radius=radius, fill=fill, outline=outline, width=width)
    else:
        d.rectangle(xy, fill=fill, outline=outline, width=width)

def txt(d, x, y, s, f=f12, c=TEXT):
    d.text((x, y), s, font=f, fill=c)

def draw_tabs(d):
    txt(d, PANEL_X+14, 48, "Gabarit", fb12, TEXT)
    txt(d, PANEL_X+94, 48, "Animation", f12, MUTED)
    d.line((PANEL_X+12, 71, PANEL_X+82, 71), fill=CYAN, width=2)
    d.line((PANEL_X, 74, 1919, 74), fill=LINE, width=1)

def draw_primary():
    im, d = base_image()
    box(d, (PANEL_X, PANEL_TOP, 1919, PANEL_BOTTOM), PANEL)
    draw_tabs(d)
    txt(d, PANEL_X+18, 81, "GABARIT MOTION", f10, CYAN)
    txt(d, PANEL_X+18, 96, "FABLE · LE PROMPT PREND FORME", fb16, TEXT)
    txt(d, PANEL_X+18, 121, "28 s", fb12, TEXT)
    txt(d, PANEL_X+62, 121, "·  39 calques natifs  ·  déplié", f11, MUTED)
    box(d, (PANEL_X+14, 142, PANEL_X+222, 173), RAISED, LINE, 5)
    txt(d, PANEL_X+26, 151, "Replier en piste maître", f11, TEXT)
    box(d, (PANEL_X+230, 142, PANEL_X+350, 173), RAISED, LINE, 5)
    txt(d, PANEL_X+244, 151, "Fond visible", f11, TEXT)

    txt(d, PANEL_X+18, 182, "SECTIONS DU PLAYBOOK", fb11, MUTED)
    box(d, (PANEL_X+12, 200, 1906, 553), RAISED, LINE, 7)
    box(d, (PANEL_X+13, 201, 1905, 237), "#2c3238", None, 7)
    box(d, (PANEL_X+13, 227, 1905, 238), "#2c3238")
    txt(d, PANEL_X+26, 212, "⌄  1 · Fable Hook Split 50/50", fb13, TEXT)
    box(d, (1793, 209, 1894, 232), "#1d3035", None, 10)
    txt(d, 1806, 214, "00:00.000", f10, CYAN)

    fields = [
        ("Mention viseur", "REC 00:00:04 · 60FPS"),
        ("Accroche haute", "I'M TAKING YOUR"),
        ("Question centrale", "frontend?"),
        ("Badge incliné", "light work."),
    ]
    y = 244
    for label, value in fields:
        txt(d, PANEL_X+26, y, label, f11, MUTED)
        box(d, (PANEL_X+24, y+15, 1895, y+38), "#111315", LINE, 5)
        txt(d, PANEL_X+34, y+18, value, f12, TEXT)
        y += 42
    for label, swatch in [("Couleur split acide", LIME), ("Couleur moitié claire", WHITE)]:
        txt(d, PANEL_X+26, y+2, label, f11, TEXT)
        box(d, (1861, y, 1892, y+24), swatch, LINE, 3)
        y += 28

    beat_y = y + 7
    for title, timecode in [
        ("2 · Fable HTML/CSS Window Card", "00:04.000"),
        ("3 · Fable CSS Wave Card 6×6", "00:08.000"),
    ]:
        box(d, (PANEL_X+13, beat_y, 1905, beat_y+29), "#23272c", LINE, 5)
        txt(d, PANEL_X+25, beat_y+7, "›  "+title, f11, TEXT)
        txt(d, 1811, beat_y+8, timecode, f10, MUTED)
        beat_y += 33
    box(d, (PANEL_X+13, 578, 1905, 603), "#23272c", LINE, 5)
    txt(d, PANEL_X+26, 584, "›  COMPOSANTS DÉCOMPOSABLES · 7", fb11, TEXT)
    box(d, (1911, 93, 1914, 604), "#30353b", None, 2)
    box(d, (1910, 132, 1915, 273), "#68727b", None, 2)
    im.save(OUT_PRIMARY)

def draw_components():
    im, d = base_image()
    box(d, (PANEL_X, PANEL_TOP, 1919, PANEL_BOTTOM), PANEL)
    draw_tabs(d)
    txt(d, PANEL_X+18, 99, "COMPOSANTS DÉCOMPOSABLES", fb11, MUTED)
    rows = [("Fond", "7"), ("Calque 01", "12 · repliée"), ("Calque 02", "11 · repliée"),
            ("Calque 03", "5 · repliée"), ("Calque 04", "2 · repliée"),
            ("Calque 05", "1 · repliée"), ("Calque 06", "1 · repliée")]
    y = 123
    for name, count in rows:
        box(d, (PANEL_X+12, y, 1906, y+43), "#22262b", LINE, 5)
        txt(d, PANEL_X+24, y+6, name, fb12, TEXT)
        txt(d, PANEL_X+24, y+24, count, f10, MUTED)
        x = 1650
        for label, width, color in [("Affiché", 55, CYAN), ("Cibler", 48, TEXT), ("Isoler", 47, TEXT), ("Retirer", 52, TEXT)]:
            box(d, (x, y+8, x+width, y+35), "#292e33", LINE, 4)
            txt(d, x+6, y+14, label, f10, color)
            x += width+5
        y += 46
    txt(d, PANEL_X+18, 451, "STRUCTURE", fb11, MUTED)
    box(d, (PANEL_X+13, 472, PANEL_X+133, 504), RAISED, LINE, 5)
    txt(d, PANEL_X+26, 481, "Décomposer", f11, TEXT)
    box(d, (PANEL_X+141, 472, PANEL_X+301, 504), RAISED, LINE, 5)
    txt(d, PANEL_X+152, 481, "Supprimer le template", f10, TEXT)
    txt(d, PANEL_X+18, 527, "SKILL LIÉ · fable-kinetic-tech", fb11, CYAN)
    box(d, (PANEL_X+13, 551, 1906, 579), "#23272c", LINE, 5)
    txt(d, PANEL_X+25, 558, "›  Référence visuelle", f11, TEXT)
    txt(d, PANEL_X+18, 588, "Réglage fin du calque sélectionné", f11, MUTED)
    box(d, (1911, 93, 1914, 604), "#30353b", None, 2)
    box(d, (1910, 281, 1915, 444), "#68727b", None, 2)
    im.save(OUT_COMPONENTS)

draw_primary()
draw_components()
print(OUT_PRIMARY)
print(OUT_COMPONENTS)
