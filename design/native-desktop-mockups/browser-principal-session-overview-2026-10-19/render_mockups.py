from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
BASE = Image.open(ROOT / "baseline-user.png").convert("RGB")
W, H = BASE.size
CAPTION_H = 32

BG = "#f4f0e9"
INK = "#514858"
MUTED = "#918996"
LINE = "#ddd6ce"
CORAL = "#ee7768"
GREEN = "#94bd60"
PLUM = "#302239"
PALE = "#f1eaf0"


def font(size: int, bold: bool = False):
    path = Path(r"C:\Windows\Fonts") / ("segoeuib.ttf" if bold else "segoeui.ttf")
    try:
        return ImageFont.truetype(str(path), size)
    except OSError:
        return ImageFont.load_default()


FONTS = {size: font(size) for size in (7, 9, 10, 11, 12, 13, 14, 17)}
FONTS.update({(size, "bold"): font(size, True) for size in (7, 9, 10, 11, 12, 13, 14, 17)})


def y(value: int) -> int:
    return value + CAPTION_H


def captioned_base() -> tuple[Image.Image, ImageDraw.ImageDraw]:
    canvas = Image.new("RGB", (W, H + CAPTION_H), "#241d27")
    canvas.paste(BASE, (0, CAPTION_H))
    draw = ImageDraw.Draw(canvas)
    draw.text((14, 9), "MAQUETTE PROPOSÉE · DONNÉES D’EXEMPLE SYNTHÉTIQUES", font=FONTS[11, "bold"], fill="#f2edf3")
    return canvas, draw


def label(draw: ImageDraw.ImageDraw, xy, value: str, size: int = 12, color=INK, bold: bool = False):
    draw.text(xy, value, font=FONTS[(size, "bold")] if bold else FONTS[size], fill=color)


def draw_base_rail(draw: ImageDraw.ImageDraw):
    draw.rectangle((0, y(102), 219, y(991)), fill=BG)
    draw.line((219, y(102), 219, y(991)), fill=LINE, width=1)
    label(draw, (11, y(124)), "SESSION", 9, MUTED, True)


def draw_selector(draw: ImageDraw.ImageDraw, value: str):
    box = (12, y(143), 207, y(177))
    draw.rounded_rectangle(box, radius=7, fill="#ffffff", outline=LINE, width=1)
    draw.ellipse((22, y(156), 30, y(164)), fill=GREEN)
    label(draw, (39, y(153)), value, 12)
    draw.polygon([(193, y(157)), (201, y(157)), (197, y(162))], fill=MUTED)


def draw_principal_menu_row(draw: ImageDraw.ImageDraw, top: int):
    draw.rounded_rectangle((17, y(top), 202, y(top + 28)), radius=6, fill="#ffffff")
    # A small stack icon distinguishes this virtual overview from a real profile.
    draw.rounded_rectangle((25, y(top + 8), 37, y(top + 19)), radius=2, fill="#ede7ef", outline="#9a8ca0")
    draw.rounded_rectangle((28, y(top + 6), 40, y(top + 17)), radius=2, fill="#ffffff", outline="#786980")
    label(draw, (47, y(top + 7)), "Principal", 12, INK, True)
    label(draw, (125, y(top + 8)), "Tous les onglets", 9, MUTED)


def draw_session_menu_row(draw: ImageDraw.ImageDraw, top: int, name: str, selected: bool = False):
    if selected:
        draw.rounded_rectangle((17, y(top), 202, y(top + 28)), radius=6, fill=PALE)
        draw.rounded_rectangle((18, y(top + 6), 21, y(top + 22)), radius=1, fill=CORAL)
        draw.ellipse((24, y(top + 10), 32, y(top + 18)), fill=GREEN)
    label(draw, (40 if selected else 25, y(top + 7)), name, 12)
    if selected:
        draw.rounded_rectangle((146, y(top + 3), 197, y(top + 25)), radius=5, fill="#fffefd", outline="#e0d6df")
        label(draw, (153, y(top + 7)), "Renommer", 9, INK)


def draw_session_menu(draw: ImageDraw.ImageDraw):
    menu = (12, y(180), 207, y(355))
    draw.rounded_rectangle(menu, radius=9, fill="#ffffff", outline=LINE, width=1)
    draw_principal_menu_row(draw, 184)
    draw.line((20, y(216), 199, y(216)), fill="#eee8e1", width=1)
    draw_session_menu_row(draw, 220, "Personnel")
    draw_session_menu_row(draw, 250, "Recherche B-roll", True)
    draw_session_menu_row(draw, 280, "test")
    draw.line((20, y(313), 199, y(313)), fill="#eee8e1", width=1)
    draw.rounded_rectangle((18, y(320), 201, y(349)), radius=6, fill="#f8f4f7")
    label(draw, (28, y(328)), "+ Nouvelle session", 10, PLUM, True)


def draw_compass(draw: ImageDraw.ImageDraw, cx: int, cy: int, selected: bool):
    icon_fill = "#49394f" if selected else "#e9e3dc"
    icon_ink = "#eadfed" if selected else "#827989"
    draw.rounded_rectangle((cx - 16, cy - 16, cx + 16, cy + 16), radius=7, fill=icon_fill)
    draw.ellipse((cx - 8, cy - 8, cx + 8, cy + 8), outline=icon_ink, width=2)
    draw.line((cx - 8, cy, cx + 8, cy), fill=icon_ink, width=1)
    draw.line((cx, cy - 8, cx, cy + 8), fill=icon_ink, width=1)
    draw.line((cx - 5, cy + 5, cx + 5, cy - 5), fill=icon_ink, width=2)


def draw_tab(draw: ImageDraw.ImageDraw, top: int, title: str, session_initial: str, selected: bool = False):
    bottom = top + 38
    row_fill = PLUM if selected else BG
    text_color = "#ffffff" if selected else INK
    draw.rounded_rectangle((12, y(top), 207, y(bottom)), radius=7, fill=row_fill)
    if selected:
        draw.rounded_rectangle((13, y(top + 9), 16, y(bottom - 9)), radius=1, fill=CORAL)
    cx, cy = 34, y(top + 19)
    draw_compass(draw, cx, cy, selected)
    badge = "#498dd7" if session_initial == "R" else ("#816ed2" if session_initial == "P" else "#269c82")
    draw.ellipse((cx + 5, cy + 5, cx + 16, cy + 16), fill=badge)
    label(draw, (cx + 7, cy + 5), session_initial, 7, "#ffffff", True)
    label(draw, (58, y(top + 11)), title, 12, text_color)
    if selected:
        draw.rounded_rectangle((153, y(top + 8), 177, y(top + 31)), radius=5, fill="#57455f", outline="#887591")
        label(draw, (159, y(top + 9)), "···", 11, "#ffffff", True)
        draw.rounded_rectangle((181, y(top + 8), 202, y(top + 31)), radius=5, fill="#ffffff")
        label(draw, (188, y(top + 10)), "x", 13, PLUM, True)


def draw_tab_header(draw: ImageDraw.ImageDraw, top: int, count: int):
    label(draw, (11, y(top)), "ONGLETS", 9, MUTED, True)
    draw.rounded_rectangle((153, y(top - 6), 176, y(top + 20)), radius=9, fill="#e7e1da")
    label(draw, (159, y(top + 1)), f"{count:02}", 9, MUTED)
    draw.rounded_rectangle((181, y(top - 6), 207, y(top + 20)), radius=4, fill="#e5e0da", outline="#d6d0c9")
    label(draw, (189, y(top - 7)), "+", 17, INK)


def draw_folder_heading(draw: ImageDraw.ImageDraw, top: int, name: str, count: int):
    draw.polygon([(14, y(top + 8)), (21, y(top + 8)), (17.5, y(top + 13))], fill="#776b7e")
    suffix = "onglet" if count == 1 else "onglets"
    label(draw, (28, y(top + 5)), f"{name} · {count} {suffix}", 10, INK, True)


def make_session_choice():
    canvas, draw = captioned_base()
    draw_base_rail(draw)
    draw_selector(draw, "Recherche B-roll")
    draw_session_menu(draw)
    draw_tab_header(draw, 366, 10)
    names = ["Google", "Google", "Google", "Google", "Google", "Google", "Google", "Favoris", "Google", "Google"]
    for index, name in enumerate(names):
        draw_tab(draw, 391 + index * 39, name, "R", selected=index == 9)
    canvas.save(ROOT / "proposed-session-choice.png")


def make_principal_view():
    canvas, draw = captioned_base()
    draw_base_rail(draw)
    draw_selector(draw, "Principal")
    draw_tab_header(draw, 196, 7)

    groups = [
        ("Personnel", "P", ["Google", "Google"]),
        ("Recherche B-roll", "R", ["Google", "Favoris", "Google"]),
        ("test", "T", ["Google", "Google"]),
    ]
    top = 226
    selected_group, selected_tab = 1, 2
    row_index = 0
    for group_index, (name, initial, titles) in enumerate(groups):
        draw_folder_heading(draw, top, name, len(titles))
        top += 25
        for tab_index, title in enumerate(titles):
            draw_tab(draw, top, title, initial, selected=(group_index == selected_group and tab_index == selected_tab))
            top += 39
            row_index += 1
        top += 5
    canvas.save(ROOT / "proposed-principal-overview.png")


if __name__ == "__main__":
    make_session_choice()
    make_principal_view()
