from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


OUT = Path(__file__).with_name("navigateur-ecran-etendu.png")
W, H = 1919, 1026
BG = "#f4f7f0"
PANEL = "#f8faf6"
WHITE = "#ffffff"
TEXT = "#263238"
MUTED = "#879598"
LINE = "#d3ddd5"
GREEN = "#567d1d"
GREEN_DARK = "#4f7718"
GREEN_PALE = "#e6edd8"
EMPTY = "#edf2e9"
RED = "#c9362b"
FONT_DIR = Path(r"C:\Windows\Fonts")

image = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(image)
regular = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 14)
small = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 11)
tiny = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 9)
heading = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 22)
title = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 13)
strong = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 14)
strong_small = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 10)


def label(x, y, value, font=regular, fill=TEXT, anchor=None):
    d.text((x, y), value, font=font, fill=fill, anchor=anchor)


def rounded(box, fill, outline=LINE, radius=5, width=1):
    d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def line(points, fill=LINE, width=1):
    d.line(points, fill=fill, width=width)


def globe(cx, cy, r, color):
    d.ellipse((cx-r, cy-r, cx+r, cy+r), outline=color, width=2)
    d.ellipse((cx-r*0.45, cy-r, cx+r*0.45, cy+r), outline=color, width=1)
    line([(cx-r+1, cy), (cx+r-1, cy)], color)
    d.arc((cx-r, cy-r*0.45, cx+r, cy+r*0.45), 0, 180, fill=color, width=1)


def app_icon(kind, x, y, color):
    if kind == "home":
        line([(x, y+5), (x+6, y), (x+12, y+5)], color, 1)
        d.rectangle((x+2, y+5, x+10, y+12), outline=color, width=1)
        d.rectangle((x+5, y+8, x+7, y+12), outline=color, width=1)
    elif kind == "projects":
        line([(x, y+3), (x+5, y+3), (x+7, y+5), (x+13, y+5), (x+12, y+12), (x, y+12), (x, y+3)], color, 1)
    elif kind == "production":
        d.rectangle((x+1, y+4, x+12, y+12), outline=color, width=1)
        line([(x+1, y+4), (x+5, y), (x+12, y)], color, 1)
        line([(x+4, y+1), (x+8, y+4)], color, 1)
        line([(x+8, y+1), (x+12, y+4)], color, 1)
    elif kind == "browser":
        d.rounded_rectangle((x, y, x+13, y+12), radius=2, outline=color, width=1)
        line([(x+1, y+3), (x+12, y+3)], color, 1)
        globe(x+7, y+8, 2.5, color)


def bookmark_icon(x, y, color):
    line([(x, y), (x+8, y), (x+8, y+12), (x+4, y+9), (x, y+12), (x, y)], color, 1)


def external_link_icon(x, y, color):
    d.rectangle((x, y+3, x+9, y+12), outline=color, width=1)
    line([(x+4, y+8), (x+12, y)], color, 1)
    line([(x+8, y), (x+12, y), (x+12, y+4)], color, 1)


def reload_icon(x, y, color):
    d.arc((x+1, y+1, x+12, y+12), 35, 305, fill=color, width=1)
    line([(x+10, y+1), (x+12, y+1), (x+12, y+4)], color, 1)


def browser_icon(box, active=True):
    x0, y0, x1, y1 = box
    fill = GREEN_PALE if active else PANEL
    stroke = GREEN if active else MUTED
    rounded(box, fill, stroke if active else LINE, radius=5)
    d.rounded_rectangle((x0+9, y0+7, x1-9, y1-7), radius=2, outline=stroke, width=1)
    line([(x0+10, y0+13), (x1-10, y0+13)], stroke)
    globe((x0+x1)//2, y0+21, 4, stroke)


# Native Windows frame (the source capture is the 820 px application client area).
d.rectangle((0, 0, W, 30), fill="#f0f0f0")
rounded((9, 7, 25, 23), "#222b30", "#222b30", radius=3)
label(17, 15, "e", ImageFont.truetype(str(FONT_DIR / "segoeuib.ttf"), 12), "#ffffff", "mm")
label(34, 7, "Track Content Desktop", title, "#202124")
label(W-148, 7, "—", regular, "#444444")
d.rectangle((W-94, 6, W-78, 22), outline="#555555", width=1)
line([(W-35, 9), (W-23, 21)], "#444444")
line([(W-23, 9), (W-35, 21)], "#444444")
d.rectangle((0, 30, W, 70), fill="#f9fbf8")
line([(0, 69), (W, 69)])

# Existing menu row and application tabs.
menu_buttons = [(14, 8, "Fichier"), (81, 68, "Modifier"), (158, 78, "Affichage"), (243, 46, "Aide")]
for x, width, text in menu_buttons:
    rounded((x, 35, x+width, 65), "#f0f2ef")
    label(x+10, 42, text, small, "#4a5659")

# Open workspace tabs. Navigateur is the active screen tab.
tabs = [
    (312, 144, "home", "Accueil agents", False),
    (464, 142, "projects", "Projets", False),
    (612, 178, "production", "Nouvelle production", False),
    (796, 150, "browser", "Navigateur", True),
]
for x, width, icon, text, selected in tabs:
    fill = GREEN_PALE if selected else "#f9fbf8"
    outline = GREEN if selected else LINE
    rounded((x, 34, x+width, 66), fill, outline, radius=6)
    app_icon(icon, x+10, 42, GREEN if selected else "#53666a")
    label(x+31, 42, text, small, GREEN if selected else "#53666a")
    label(x+width-16, 41, "×", small, "#596669")

# Section picker and requested browser shortcut at the yellow-arrow location.
rounded((1304, 34, 1462, 64), GREEN_PALE, GREEN, radius=7)
label(1318, 41, "Navigateur", small, GREEN_DARK)
line([(1443, 45), (1448, 50), (1453, 45)], GREEN)
browser_icon((1718, 35, 1750, 65), True)
# The existing active-context action remains available in the shell.
rounded((1760, 35, 1792, 65), PANEL)
d.rectangle((1771, 40, 1781, 59), outline="#53666a", width=1)
d.ellipse((1775, 43, 1777, 45), fill="#53666a")
line([(1776, 48), (1776, 55)], "#53666a", 1)
# Dock controls keep their shell positions but are disabled in this screen.
rounded((1802, 35, 1834, 65), "#f3f5f2", "#e1e6e1")
d.rectangle((1809, 40, 1827, 59), outline="#b7c0bf", width=1)
line([(1822, 41), (1822, 58)], "#b7c0bf", 1)
rounded((1844, 35, 1876, 65), "#f3f5f2", "#e1e6e1")
d.rectangle((1851, 40, 1869, 59), outline="#b7c0bf", width=1)
line([(1852, 51), (1868, 51)], "#b7c0bf", 1)

# Browser integration header, using the existing browser panel labels/actions.
d.rectangle((0, 70, W, H), fill=BG)
rounded((23, 88, 61, 126), GREEN, GREEN, radius=19)
globe(42, 107, 9, WHITE)
label(75, 87, "Navigateur intégré", heading, TEXT)
label(75, 118, "Ouvre un favori ou saisis une adresse HTTP/HTTPS. Tous les domaines sont accessibles.", small, MUTED)
rounded((W-242, 91, W-127, 125), WHITE)
bookmark_icon(W-228, 101, "#445257")
label(W-214, 101, "Favoris", small, "#445257")
rounded((W-118, 91, W-23, 125), GREEN_DARK, GREEN_DARK)
external_link_icon(W-104, 100, WHITE)
label(W-88, 101, "Ouvrir", small, WHITE)

# Existing navigation actions and address field.
for x, symbol in [(22, "back"), (61, "forward"), (100, "reload")]:
    rounded((x, 148, x+32, 180), PANEL)
    if symbol == "back":
        line([(x+19, 157), (x+13, 164), (x+19, 171)], "#53666a", 2)
        line([(x+13, 164), (x+23, 164)], "#53666a", 2)
    elif symbol == "forward":
        line([(x+13, 157), (x+19, 164), (x+13, 171)], "#53666a", 2)
        line([(x+9, 164), (x+19, 164)], "#53666a", 2)
    else:
        reload_icon(x+9, 157, "#53666a")
rounded((22, 190, W-96, 221), WHITE)
label(34, 198, "Adresse Web ou chrome://bookmarks/", regular, "#a1acad")
rounded((W-87, 190, W-23, 221), PANEL)
label(W-74, 198, "Aller", small, "#445257")
label(23, 231, "État persistant des favoris CEF lu", tiny, MUTED)
label(23, 250, "WebView2 n’est pas encore initialisé.", tiny, MUTED)
label(23, 267, "Sélectionne un projet actif avant l’import des médias.", small, RED)
line([(23, 297), (W-23, 297)], LINE)

# Page rail and empty page state from the current build capture.
rail = (16, 314, 215, H-12)
d.rectangle(rail, fill=BG)
label(25, 325, "ONGLETS", tiny, MUTED)
rounded((172, 318, 199, 345), PANEL)
label(180, 323, "+", regular, "#53666a")
line([(24, 358), (207, 358)], LINE)
globe(112, 429, 11, GREEN)
label(112, 456, "Aucune page ouverte", small, MUTED, "mm")
label(112, 479, "Utilise + pour commencer", tiny, MUTED, "mm")
line([(215, 314), (215, H-12)], LINE)

viewport = (216, 314, W-1, H-1)
d.rectangle(viewport, fill=EMPTY)
cx, cy = (216 + W - 1) // 2, 638
d.ellipse((cx-42, cy-42, cx+42, cy+42), fill="#f3f6ee", outline=LINE, width=1)
globe(cx, cy, 11, GREEN)
label(cx, cy+55, "ESPACE CHROMIUM", tiny, "#9a6f17", "mm")
label(cx, cy+78, "Prêt à explorer", heading, "#687b7e", "mm")
label(cx, cy+108, "Ouvre un favori ou saisis une adresse HTTP/HTTPS.", small, MUTED, "mm")
label(cx, cy+128, "Tous les domaines sont accessibles.", small, MUTED, "mm")

image.save(OUT)
print(OUT)
