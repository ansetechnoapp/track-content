from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
BASELINE = ROOT / "baseline-egui.png"
CEF = ROOT / "baseline-cef.png"
OUT_WIDE = ROOT / "navigator-dock-wide-proposal.png"
OUT_COMPACT = ROOT / "navigator-dock-compact-proposal.png"

PLUM = "#302235"
PLUM_PILL = "#45354b"
PLUM_EDGE = "#66546d"
STONE = "#efebe4"
RAIL = "#f6f2ec"
TEXT = "#312735"
MUTED = "#756c76"
GREEN = "#66841e"
GREEN_PALE = "#e4edd4"
AMBER = "#fff4e6"
AMBER_TEXT = "#90531d"
LINE = "#d8d1ca"
WHITE = "#ffffff"


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    name = "segoeuib.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(Path("C:/Windows/Fonts") / name, size)


def draw_text(draw: ImageDraw.ImageDraw, xy, value: str, size=12, color=TEXT, bold=False):
    draw.text(xy, value, font=font(size, bold), fill=color)


def rounded(draw, box, radius, fill, outline=None, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def icon_button(draw, x, y, kind, enabled=True):
    color = "#f5edf7" if enabled else "#a99caf"
    rounded(draw, (x, y, x + 32, y + 32), 7, PLUM_PILL, PLUM_EDGE)
    cx, cy = x + 16, y + 16
    if kind == "select":
        draw.rounded_rectangle((x + 8, y + 9, x + 23, y + 22), radius=2, outline=color, width=1)
        draw.line((x + 10, y + 19, x + 14, y + 15, x + 18, y + 18, x + 22, y + 12), fill=color, width=1)
        draw.line((x + 22, y + 7, x + 22, y + 13), fill=color, width=2)
        draw.line((x + 19, y + 10, x + 25, y + 10), fill=color, width=2)
    elif kind == "import":
        draw.line((cx, y + 7, cx, y + 18), fill=color, width=2)
        draw.line((x + 11, y + 14, cx, y + 19, x + 21, y + 14), fill=color, width=2)
        draw.line((x + 9, y + 22, x + 23, y + 22), fill=color, width=2)
        draw.line((x + 9, y + 22, x + 9, y + 25, x + 23, y + 25, x + 23, y + 22), fill=color, width=2)
    elif kind == "bookmark":
        draw.line((x + 11, y + 7, x + 11, y + 25, x + 16, y + 21, x + 21, y + 25, x + 21, y + 7, x + 11, y + 7), fill=color, width=2)


def draw_browser_chrome(image: Image.Image, box, address: str):
    draw = ImageDraw.Draw(image)
    x0, y0, x1, y1 = box
    toolbar_h, bookmarks_h = 44, 28
    draw.rectangle((x0, y0, x1, y0 + toolbar_h), fill=WHITE)
    draw.line((x0, y0 + toolbar_h, x1, y0 + toolbar_h), fill="#dadce0", width=1)
    # Chromium back, forward, reload, and page settings controls.
    cx, cy = x0 + 18, y0 + 22
    draw.line((cx + 4, cy - 5, cx - 1, cy, cx + 4, cy + 5), fill="#5f6368", width=2)
    draw.line((cx - 1, cy, cx + 7, cy), fill="#5f6368", width=2)
    cx = x0 + 49
    draw.line((cx - 3, cy - 5, cx + 2, cy, cx - 3, cy + 5), fill="#aeb2b7", width=2)
    cx = x0 + 78
    draw.arc((cx - 7, cy - 7, cx + 7, cy + 7), 30, 315, fill="#5f6368", width=2)
    draw.polygon([(cx + 5, cy - 6), (cx + 7, cy - 1), (cx + 1, cy - 2)], fill="#5f6368")
    address_x0 = x0 + 104
    address_x1 = x1 - 88
    rounded(draw, (address_x0, y0 + 6, address_x1, y0 + 38), 16, "#edf2fa")
    draw.ellipse((address_x0 + 10, y0 + 15, address_x0 + 22, y0 + 27), outline="#5f6368", width=1)
    draw_text(draw, (address_x0 + 31, y0 + 13), address, 11, "#202124")
    # Star, profile, and menu remain part of the Chromium surface.
    sx = x1 - 67
    draw.line((sx, y0 + 15, sx + 4, y0 + 25, sx - 4, y0 + 19, sx + 5, y0 + 19, sx - 3, y0 + 25, sx, y0 + 15), fill="#5f6368", width=1)
    draw.ellipse((x1 - 40, y0 + 12, x1 - 24, y0 + 28), outline="#4285f4", width=1)
    draw.ellipse((x1 - 35, y0 + 16, x1 - 29, y0 + 22), fill="#4285f4")
    draw.arc((x1 - 37, y0 + 21, x1 - 27, y0 + 30), 180, 360, fill="#4285f4", width=1)
    for n in range(3):
        draw.ellipse((x1 - 8, y0 + 14 + n * 6, x1 - 5, y0 + 17 + n * 6), fill="#5f6368")

    by = y0 + toolbar_h
    draw.rectangle((x0, by, x1, by + bookmarks_h), fill=WHITE)
    draw.line((x0, by + bookmarks_h, x1, by + bookmarks_h), fill="#dadce0", width=1)
    for dx in (10, 16, 10, 16):
        pass
    gx, gy = x0 + 16, by + 14
    for row in range(2):
        for col in range(2):
            draw.rectangle((gx + col * 6, gy + row * 6, gx + col * 6 + 3, gy + row * 6 + 3), fill="#5f6368")
    draw.line((x0 + 42, by + 6, x0 + 42, by + 22), fill="#4285f4", width=2)
    rounded(draw, (x0 + 56, by + 4, x0 + 189, by + 24), 10, "#f1f3f4")
    draw.rectangle((x0 + 65, by + 10, x0 + 76, by + 19), outline="#5f6368", width=1)
    draw.line((x0 + 65, by + 12, x0 + 70, by + 16, x0 + 76, by + 12), fill="#5f6368", width=1)
    draw_text(draw, (x0 + 84, by + 7), "Track Content", 10, "#3c4043")
    return (x0, by + bookmarks_h, x1, y1)


def draw_sidebar(draw, box, compact=False):
    x0, y0, x1, y1 = box
    draw.rectangle(box, fill=RAIL)
    draw.line((x1 - 1, y0, x1 - 1, y1), fill=LINE, width=1)
    if compact:
        rounded(draw, (x0 + 8, y0 + 14, x1 - 8, y0 + 50), 9, GREEN)
        draw_text(draw, (x0 + 17, y0 + 22), "+", 18, WHITE, True)
        for i, active in enumerate((False, False, True)):
            y = y0 + 72 + i * 50
            fill = GREEN_PALE if active else RAIL
            rounded(draw, (x0 + 4, y, x1 - 4, y + 40), 9, fill)
            if active:
                draw.rounded_rectangle((x0 + 4, y + 7, x0 + 7, y + 33), radius=2, fill=GREEN)
            draw.ellipse((x0 + 12, y + 10, x0 + 32, y + 30), outline=GREEN if active else "#9ca6a6", width=2)
            draw.line((x0 + 22, y + 11, x0 + 22, y + 29), fill=GREEN if active else "#9ca6a6", width=1)
            draw.arc((x0 + 14, y + 14, x0 + 30, y + 26), 180, 360, fill=GREEN if active else "#9ca6a6", width=1)
        return

    # Navigation identity and session controls.
    rounded(draw, (x0 + 14, y0 + 14, x0 + 50, y0 + 50), 9, GREEN)
    draw.ellipse((x0 + 22, y0 + 22, x0 + 42, y0 + 42), outline=WHITE, width=2)
    draw.line((x0 + 32, y0 + 23, x0 + 32, y0 + 41), fill=WHITE, width=1)
    draw.arc((x0 + 24, y0 + 25, x0 + 40, y0 + 39), 180, 360, fill=WHITE, width=1)
    draw_text(draw, (x0 + 60, y0 + 14), "SOURCES", 8, MUTED)
    draw_text(draw, (x0 + 60, y0 + 29), "Navigateur intégré", 14, TEXT)
    draw.line((x0 + 14, y0 + 65, x1 - 14, y0 + 65), fill=LINE, width=1)

    draw_text(draw, (x0 + 14, y0 + 79), "SESSION", 8, MUTED)
    rounded(draw, (x0 + 14, y0 + 95, x1 - 14, y0 + 127), 6, WHITE, LINE)
    draw.ellipse((x0 + 24, y0 + 107, x0 + 32, y0 + 115), fill="#81bd69")
    draw_text(draw, (x0 + 40, y0 + 102), "Personnel", 11, TEXT)
    draw.polygon([(x1 - 30, y0 + 109), (x1 - 20, y0 + 109), (x1 - 25, y0 + 115)], fill="#5f6368")

    draw_text(draw, (x0 + 14, y0 + 145), "ONGLETS", 9, MUTED)
    rounded(draw, (x1 - 54, y0 + 137, x1 - 27, y0 + 164), 4, "#ebe6df")
    draw_text(draw, (x1 - 47, y0 + 144), "03", 8, MUTED)
    rounded(draw, (x1 - 24, y0 + 137, x1 - 4, y0 + 164), 4, "#ebe6df")
    draw_text(draw, (x1 - 19, y0 + 141), "+", 14, MUTED, True)
    draw.line((x0 + 14, y0 + 174, x1 - 14, y0 + 174), fill=LINE, width=1)

    rows = [("Favoris", False), ("Favoris", False), ("Forest...", True)]
    for index, (label, active) in enumerate(rows):
        y = y0 + 190 + index * 58
        fill = PLUM if active else RAIL
        rounded(draw, (x0 + 10, y, x1 - 12, y + 42), 7, fill)
        if active:
            draw.rounded_rectangle((x0 + 10, y + 7, x0 + 14, y + 35), radius=2, fill="#e67871")
        icon = "#f5edf7" if active else "#9ca6a6"
        draw.ellipse((x0 + 24, y + 10, x0 + 42, y + 28), outline=icon, width=2)
        draw.line((x0 + 33, y + 11, x0 + 33, y + 27), fill=icon, width=1)
        draw.arc((x0 + 26, y + 14, x0 + 40, y + 25), 180, 360, fill=icon, width=1)
        draw_text(draw, (x0 + 52, y + 13), label, 10, "#f4edf5" if active else MUTED, active)
        draw.ellipse((x0 + 39, y + 28, x0 + 49, y + 38), fill="#2a9d82")
        draw_text(draw, (x0 + 42, y + 29), "P", 6, WHITE, True)
        if active:
            rounded(draw, (x1 - 54, y + 9, x1 - 30, y + 33), 5, PLUM_PILL, PLUM_EDGE)
            draw_text(draw, (x1 - 49, y + 12), "···", 9, WHITE, True)
            rounded(draw, (x1 - 27, y + 9, x1 - 5, y + 33), 5, PLUM_PILL, PLUM_EDGE)
            draw_text(draw, (x1 - 22, y + 10), "×", 14, WHITE)


def draw_flow_toolbar(draw, box, project_title="Une minute pour commencer"):
    x0, y0, x1, y1 = box
    draw.rectangle(box, fill=PLUM)
    rounded(draw, (x0 + 20, y0 + 17, x0 + 86, y0 + 49), 8, PLUM_PILL, PLUM_EDGE)
    draw.ellipse((x0 + 30, y0 + 29, x0 + 38, y0 + 37), fill="#63c48d")
    draw_text(draw, (x0 + 46, y0 + 27), "FLOW", 9, "#f7f2f8")
    tx = x0 + 104
    draw_text(draw, (tx, y0 + 13), "PROJET CIBLE", 8, "#d2c2d8", True)
    draw_text(draw, (tx, y0 + 28), project_title, 12, "#f7f2f8", True)
    # Flow selection and import, followed by the CEF bookmark manager.
    button_x = x1 - 20 - 32
    for kind in ("bookmark", "import", "select"):
        icon_button(draw, button_x, y0 + 17, kind, enabled=False)
        button_x -= 44


def draw_warning_footer(image: Image.Image, box):
    draw = ImageDraw.Draw(image)
    x0, y0, x1, y1 = box
    draw.rectangle(box, fill=AMBER)
    draw.line((x0, y0, x1, y0), fill="#e8d5bc", width=1)
    badge_y = y0 + (y1 - y0) // 2
    draw.ellipse((x0 + 14, badge_y - 10, x0 + 34, badge_y + 10), fill="#f5e2c6")
    draw_text(draw, (x0 + 21, badge_y - 8), "!", 12, "#a56a2a", True)
    draw_text(draw, (x0 + 44, y0 + 5), "Aucune page HTTP/HTTPS disponible pour contrôler la sélection.", 9, AMBER_TEXT)
    draw_text(draw, (x0 + 44, y0 + 17), "Termine la connexion dans la page intégrée, retourne dans Flow, puis réessaie.", 9, AMBER_TEXT)
    draw_text(draw, (x0 + 44, y0 + 29), "Les données métier de ce projet ne sont pas importées dans Desktop.", 9, AMBER_TEXT)
    rounded(draw, (x1 - 83, y0 + 12, x1 - 14, y0 + 40), 6, WHITE, "#e5d4be")
    draw_text(draw, (x1 - 66, y0 + 19), "Fermer", 10, "#43414a")


def make_wide():
    image = Image.open(BASELINE).convert("RGB")
    cef = Image.open(CEF).convert("RGB")
    draw = ImageDraw.Draw(image)
    x0, x1 = 644, 1280
    body_top, footer_top = 86, 754
    draw.rectangle((x0, body_top, x1, 820), fill=STONE)
    rail_box = (x0, body_top, x0 + 220, footer_top)
    draw_sidebar(draw, rail_box)
    main_box = (x0 + 220, body_top, x1, footer_top)
    draw_flow_toolbar(draw, (main_box[0], main_box[1], main_box[2], main_box[1] + 66))
    chrome_box = (main_box[0], main_box[1] + 66, main_box[2], footer_top)
    page_box = draw_browser_chrome(image, chrome_box, "pexels.com/search/videos/forest/")
    page_top = page_box[1]
    page_width = page_box[2] - page_box[0]
    scale = page_width / cef.width
    page_height = int(cef.height * scale)
    cef = cef.resize((page_width, page_height), Image.Resampling.LANCZOS)
    image.paste(cef, (page_box[0], page_top))
    draw = ImageDraw.Draw(image)
    draw.rectangle((page_box[0], page_top + page_height, page_box[2], footer_top), fill=WHITE)
    draw_warning_footer(image, (x0, footer_top, x1, 820))
    image.save(OUT_WIDE)


def make_compact():
    width, height = 420, 780
    image = Image.new("RGB", (width, height), STONE)
    draw = ImageDraw.Draw(image)
    # The native shared-panel tab row remains owned by the desktop shell.
    draw.rectangle((0, 0, width, 44), fill="#f6f7f5")
    rounded(draw, (8, 4, 108, 39), 6, GREEN_PALE, GREEN)
    draw_text(draw, (18, 13), "Navigateur", 11, GREEN)
    rounded(draw, (76, 11, 99, 30), 3, "#e5e8e6", LINE)
    draw_text(draw, (82, 12), "×", 11, MUTED)
    draw_text(draw, (320, 8), "+", 16, MUTED)
    draw_text(draw, (361, 10), "□", 14, MUTED)
    draw_text(draw, (399, 8), "×", 17, MUTED)

    footer_h = 94
    footer_top = height - footer_h
    body_top = 44
    rail_box = (0, body_top, 44, footer_top)
    draw_sidebar(draw, rail_box, compact=True)
    main_box = (44, body_top, width, footer_top)
    draw_flow_toolbar(draw, (main_box[0], main_box[1], main_box[2], main_box[1] + 66), "Une minute pour…")
    chrome_box = (main_box[0], main_box[1] + 66, main_box[2], footer_top)
    page_box = draw_browser_chrome(image, chrome_box, "pexels.com/search/videos/forest/")
    cef = Image.open(CEF).convert("RGB")
    page_width = page_box[2] - page_box[0]
    scale = page_width / cef.width
    page_height = int(cef.height * scale)
    cef = cef.resize((page_width, page_height), Image.Resampling.LANCZOS)
    image.paste(cef, (page_box[0], page_box[1]))
    draw = ImageDraw.Draw(image)
    draw.rectangle((page_box[0], page_box[1] + page_height, page_box[2], footer_top), fill=WHITE)
    # In the narrow dock, the real error text remains available in the scrollable footer.
    draw.rectangle((0, footer_top, width, height), fill=AMBER)
    draw.line((0, footer_top, width, footer_top), fill="#e8d5bc", width=1)
    draw.ellipse((12, footer_top + 12, 32, footer_top + 32), fill="#f5e2c6")
    draw_text(draw, (19, footer_top + 14), "!", 12, "#a56a2a", True)
    draw_text(draw, (42, footer_top + 7), "Aucune page HTTP/HTTPS disponible pour", 8, AMBER_TEXT)
    draw_text(draw, (42, footer_top + 18), "contrôler la sélection. Termine la connexion", 8, AMBER_TEXT)
    draw_text(draw, (42, footer_top + 29), "dans la page intégrée, retourne dans Flow,", 8, AMBER_TEXT)
    draw_text(draw, (42, footer_top + 40), "puis réessaie. Les données métier du projet", 8, AMBER_TEXT)
    draw_text(draw, (42, footer_top + 51), "ne sont pas importées dans Desktop.", 8, AMBER_TEXT)
    rounded(draw, (width - 82, footer_top + 7, width - 12, footer_top + 31), 5, WHITE, "#e5d4be")
    draw_text(draw, (width - 65, footer_top + 12), "Fermer", 9, "#43414a")
    image.save(OUT_COMPACT)


if __name__ == "__main__":
    make_wide()
    make_compact()
