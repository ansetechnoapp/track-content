from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
SCALE = 1.25
COLORS = {
    "background": "#f0ebe4",
    "plum": "#302235",
    "pill": "#45354b",
    "edge": "#66546d",
    "rail": "#f6f2ec",
    "text": "#f7f2f8",
    "label": "#d2c2d8",
    "muted": "#706572",
    "green": "#63c48d",
    "white_edge": "#e5dfe7",
}
FONT_DIR = Path("C:/Windows/Fonts")


def font(size: float, weight: str = "regular") -> ImageFont.FreeTypeFont:
    names = {
        "regular": "segoeui.ttf",
        "semibold": "seguisb.ttf",
        "bold": "segoeuib.ttf",
    }
    return ImageFont.truetype(str(FONT_DIR / names[weight]), round(size * SCALE))


def pt(value: float) -> int:
    return round(value * SCALE)


image = Image.new("RGB", (pt(800), pt(656)), COLORS["background"])
draw = ImageDraw.Draw(image)
draw.text((pt(26), pt(22)), "Navigateur Flow — barre adaptative", font=font(22, "bold"), fill=COLORS["plum"])
draw.text(
    (pt(26), pt(50)),
    "Maquette pré-code · titre du projet raccourci en premier · commandes conservées",
    font=font(12),
    fill=COLORS["muted"],
)


def rounded(rect, radius, fill, outline=None, width=1):
    draw.rounded_rectangle(
        tuple(pt(v) for v in rect),
        radius=pt(radius),
        fill=fill,
        outline=outline,
        width=pt(width),
    )


def text(x, y, value, size, color, weight="regular"):
    draw.text((pt(x), pt(y)), value, font=font(size, weight), fill=color)


def icon_button(x, y, kind, selected=False):
    rounded((x, y, x + 32, y + 32), 7, COLORS["rail"] if selected else COLORS["plum"], COLORS["white_edge"] if selected else COLORS["edge"])
    c = COLORS["plum"] if selected else COLORS["text"]
    w = pt(1.7)
    if kind == "media":
        draw.rounded_rectangle((pt(x + 8), pt(y + 8), pt(x + 24), pt(y + 23)), radius=pt(2), outline=c, width=w)
        draw.ellipse((pt(x + 11), pt(y + 11), pt(x + 15), pt(y + 15)), outline=c, width=w)
        draw.line([(pt(x + 9), pt(y + 21)), (pt(x + 14), pt(y + 16)), (pt(x + 17), pt(y + 19)), (pt(x + 20), pt(y + 15)), (pt(x + 23), pt(y + 21))], fill=c, width=w)
    elif kind == "download":
        draw.line([(pt(x + 16), pt(y + 8)), (pt(x + 16), pt(y + 19))], fill=c, width=w)
        draw.line([(pt(x + 12), pt(y + 15)), (pt(x + 16), pt(y + 19)), (pt(x + 20), pt(y + 15))], fill=c, width=w)
        draw.line([(pt(x + 10), pt(y + 22)), (pt(x + 22), pt(y + 22))], fill=c, width=w)
    elif kind == "bookmark":
        draw.line([(pt(x + 11), pt(y + 8)), (pt(x + 21), pt(y + 8)), (pt(x + 21), pt(y + 24)), (pt(x + 16), pt(y + 21)), (pt(x + 11), pt(y + 24)), (pt(x + 11), pt(y + 8))], fill=c, width=w)
    elif kind == "tabs":
        draw.rounded_rectangle((pt(x + 8), pt(y + 9), pt(x + 24), pt(y + 23)), radius=pt(2), outline=c, width=w)
        draw.line([(pt(x + 12), pt(y + 7)), (pt(x + 24), pt(y + 7)), (pt(x + 24), pt(y + 18))], fill=c, width=w)


def flow_pill(x, y):
    rounded((x, y, x + 66, y + 32), 8, COLORS["pill"], COLORS["edge"])
    draw.ellipse((pt(x + 10), pt(y + 12), pt(x + 18), pt(y + 20)), fill=COLORS["green"])
    text(x + 25, y + 8, "FLOW", 9, COLORS["text"], "bold")


def project_target(x, y, label_width, title):
    text(x, y, "PROJET CIBLE", 8, COLORS["label"], "bold")
    text(x, y + 17, title, 11, COLORS["text"], "semibold")
    button_x = x + label_width - 64
    rounded((button_x, y + 5, button_x + 64, y + 33), 6, COLORS["rail"], COLORS["edge"])
    text(button_x + 9, y + 12, "Médias", 10, COLORS["plum"], "bold")


def toolbar(panel_x, panel_y, width, height, title):
    rounded((panel_x, panel_y, panel_x + width, panel_y + height), 4, COLORS["plum"])
    content_x = panel_x + 20
    content_width = width - 40
    if height == 66:
        row_y = panel_y + 17
        flow_pill(content_x, row_y)
        target_x = content_x + 90
        target_width = content_width - 90 - 164 - 8
        project_target(target_x, panel_y + 10, target_width, title)
        action_x = panel_x + width - 20 - 164
        action_y = row_y
    else:
        row_y = panel_y + 8
        flow_pill(content_x, row_y)
        target_x = content_x + 90
        target_width = content_width - 90
        project_target(target_x, panel_y + 1, target_width, title)
        action_x = panel_x + width - 20 - 164
        action_y = panel_y + 56
    for index, kind in enumerate(("media", "download", "bookmark", "tabs")):
        icon_button(action_x + index * 44, action_y, kind, selected=kind == "bookmark")


text(26, 83, "Dock large · 512 px · les quatre commandes tiennent sur une rangée", 12, COLORS["plum"], "bold")
toolbar(26, 102, 512, 66, "Une minute pour…")

text(26, 191, "Dock étroit · 390 px · les commandes passent sous le projet", 12, COLORS["plum"], "bold")
toolbar(26, 210, 390, 96, "Une minute pour commencer")

text(26, 329, "Dock minimal · 320 px · Médias reste visible, le titre se raccourcit", 12, COLORS["plum"], "bold")
toolbar(26, 348, 320, 96, "Une minute…")

text(26, 474, "FLOW et le projet restent groupés; les commandes gardent leur taille de 32 px et leur ordre.", 11, COLORS["muted"])
text(26, 495, "Sur une rangée, le titre est tronqué avant le bouton Médias.", 11, COLORS["muted"])
text(26, 516, "La barre du Navigateur Desktop n’est pas une interface mobile; le long menu mobile reste une recommandation distincte.", 11, COLORS["muted"])

image.save(ROOT / "responsive-layout.png")
