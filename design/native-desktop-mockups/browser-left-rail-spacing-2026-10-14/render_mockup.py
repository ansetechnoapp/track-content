from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
BASELINE = ROOT / "baseline-user-annotated.png"
BACKGROUND = (245, 247, 239)
PANEL = (249, 250, 246)
TEXT = (50, 65, 70)
MUTED = (115, 129, 127)
LINE = (205, 215, 207)
GREEN = (75, 111, 28)
SELECTED = (227, 236, 207)
DISABLED = (235, 237, 232)


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    path = Path("C:/Windows/Fonts/segoeuib.ttf" if bold else "C:/Windows/Fonts/segoeui.ttf")
    return ImageFont.truetype(str(path), size)


def draw_globe(draw: ImageDraw.ImageDraw, x: int, y: int, size: int, color: tuple[int, int, int]) -> None:
    draw.ellipse((x, y, x + size, y + size), outline=color, width=2)
    draw.arc((x + size * 0.27, y, x + size * 0.73, y + size), 0, 360, fill=color, width=1)
    draw.line((x + 2, y + size / 2, x + size - 2, y + size / 2), fill=color, width=1)


def draw_bookmark(draw: ImageDraw.ImageDraw, x: int, y: int, color: tuple[int, int, int]) -> None:
    draw.line((x, y, x, y + 13, x + 5, y + 9, x + 10, y + 13, x + 10, y), fill=color, width=1)
    draw.line((x, y, x + 10, y), fill=color, width=1)


def rounded(draw: ImageDraw.ImageDraw, box, fill, outline=None, radius=6, width=1) -> None:
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def render_wide() -> None:
    source = Image.open(BASELINE).convert("RGB")
    width, height = source.size
    image = source.copy()
    draw = ImageDraw.Draw(image)

    # Replace the annotated native chrome while retaining the captured CEF page.
    draw.rectangle((0, 17, 180, 24), fill=(244, 244, 244))
    draw.rectangle((0, 22, width, 979), fill=BACKGROUND)
    draw.rectangle((0, 22, width, 111), fill=BACKGROUND)

    left_inset = 16
    rail_width = 176
    page_left = left_inset + rail_width
    right_inset = 16
    page_top = 112
    page_bottom = 964
    page_crop = source.crop((180, 117, width, 980)).resize(
        (width - page_left - right_inset, page_bottom - page_top),
        Image.Resampling.LANCZOS,
    )
    image.paste(page_crop, (page_left, page_top))

    # Header, with the expected first-profile state: no retry action.
    draw.rounded_rectangle((left_inset, 35, left_inset + 36, 71), radius=9, fill=GREEN)
    draw_globe(draw, left_inset + 11, 46, 14, (255, 255, 255))
    draw.text((left_inset + 48, 33), "SOURCES · NAVIGATION", font=font(9, True), fill=MUTED)
    draw.text((left_inset + 48, 48), "Navigateur intégré", font=font(18), fill=TEXT)

    rounded(draw, (222, 35, 277, 69), (238, 244, 234), LINE, 14)
    draw.ellipse((232, 48, 238, 54), fill=(34, 121, 67))
    draw.text((244, 43), "FLOW", font=font(10, True), fill=GREEN)
    rounded(draw, (286, 35, 552, 69), (255, 255, 253), LINE, 6)
    draw.text((298, 46), "PROJET CIBLE", font=font(8), fill=MUTED)
    draw.line((361, 41, 361, 63), fill=LINE, width=1)
    draw.text((373, 43), "Une minute pour commencer", font=font(12), fill=TEXT)

    rounded(draw, (1487, 38, 1615, 66), DISABLED, (222, 226, 220), 4)
    draw.text((1498, 45), "Sélectionner les médias", font=font(10), fill=(154, 161, 159))
    rounded(draw, (1622, 38, 1738, 66), DISABLED, (222, 226, 220), 4)
    draw.text((1633, 45), "Importer (0)", font=font(10), fill=(154, 161, 159))
    rounded(draw, (1756, 28, 1871, 68), (255, 255, 253), LINE, 6)
    draw_bookmark(draw, 1769, 42, TEXT)
    draw.text((1787, 42), "Favoris", font=font(12), fill=TEXT)
    rounded(draw, (1880, 28, 1912, 60), (238, 244, 234), (170, 190, 152), 4)
    draw_globe(draw, 1888, 36, 15, GREEN)

    # Titled rail with consistent 8 px horizontal and 10 px vertical padding.
    rail_top = page_top
    rail_bottom = page_bottom
    draw.rectangle((left_inset, rail_top, page_left, rail_bottom), fill=PANEL)
    draw.line((page_left, rail_top, page_left, rail_bottom), fill=LINE, width=1)
    draw.text((left_inset + 8, rail_top + 13), "ONGLETS", font=font(10, True), fill=MUTED)
    rounded(draw, (left_inset + 125, rail_top + 7, left_inset + 151, rail_top + 33), (239, 241, 237), LINE, 4)
    draw.text((left_inset + 133, rail_top + 8), "+", font=font(17), fill=TEXT)
    draw.text((left_inset + 154, rail_top + 13), "02", font=font(10), fill=MUTED)
    draw.line((left_inset + 8, rail_top + 40, page_left - 8, rail_top + 40), fill=LINE, width=1)

    for index, top in enumerate((rail_top + 49, rail_top + 108)):
        selected = index == 0
        row = (left_inset + 8, top, page_left - 8, top + 52)
        rounded(draw, row, SELECTED if selected else PANEL, None, 8)
        if selected:
            rounded(draw, (row[0], top + 10, row[0] + 3, top + 42), GREEN, None, 2)
        icon_x, icon_y = row[0] + 12, top + 13
        rounded(draw, (icon_x - 3, icon_y - 3, icon_x + 27, icon_y + 27), (240, 244, 234), None, 7)
        draw_globe(draw, icon_x + 4, icon_y + 4, 16, GREEN if selected else MUTED)
        draw.text((icon_x + 36, top + 10), "Google", font=font(12), fill=TEXT)
        draw.text((icon_x + 36, top + 29), "www.google.com", font=font(9), fill=MUTED)
        if selected:
            rounded(draw, (page_left - 34, top + 15, page_left - 10, top + 38), (241, 243, 239), LINE, 5)
            draw.text((page_left - 27, top + 15), "×", font=font(15), fill=TEXT)

    # Keep the existing bottom status banner from the same user capture.
    image.save(ROOT / "proposal-wide-normal.png")


def draw_rail_preview(draw: ImageDraw.ImageDraw, x: int, y: int, width: int, compact: bool) -> None:
    rail_fill = PANEL
    draw.rectangle((x, y, x + width, y + 410), fill=rail_fill)
    draw.line((x + width, y, x + width, y + 410), fill=LINE, width=1)
    if compact:
        rounded(draw, (x + 8, y + 10, x + 34, y + 36), (239, 241, 237), LINE, 4)
        draw.text((x + 16, y + 10), "+", font=font(17), fill=TEXT)
        for top, selected in ((y + 54, True), (y + 103, False)):
            rounded(draw, (x + 4, top, x + width - 4, top + 40), SELECTED if selected else PANEL, None, 7)
            draw_globe(draw, x + (width - 20) // 2, top + 10, 20, GREEN if selected else MUTED)
    else:
        draw.text((x + 8, y + 16), "ONGLETS", font=font(10, True), fill=MUTED)
        rounded(draw, (x + width - 53, y + 8, x + width - 27, y + 34), (239, 241, 237), LINE, 4)
        draw.text((x + width - 45, y + 8), "+", font=font(17), fill=TEXT)
        draw.text((x + width - 24, y + 15), "02", font=font(9), fill=MUTED)
        draw.line((x + 8, y + 42, x + width - 8, y + 42), fill=LINE, width=1)
        for top, selected in ((y + 51, True), (y + 110, False)):
            rounded(draw, (x + 8, top, x + width - 8, top + 52), SELECTED if selected else PANEL, None, 8)
            if selected:
                rounded(draw, (x + 8, top + 10, x + 11, top + 42), GREEN, None, 2)
            draw_globe(draw, x + 20, top + 16, 20, GREEN if selected else MUTED)
            draw.text((x + 49, top + 11), "Google", font=font(12), fill=TEXT)
            draw.text((x + 49, top + 30), "www.google.com", font=font(9), fill=MUTED)
            if selected:
                rounded(draw, (x + width - 34, top + 15, x + width - 10, top + 38), (241, 243, 239), LINE, 5)
                draw.text((x + width - 27, top + 15), "×", font=font(15), fill=TEXT)


def render_responsive_board() -> None:
    image = Image.new("RGB", (1180, 680), (248, 249, 246))
    draw = ImageDraw.Draw(image)
    draw.text((34, 26), "Navigateur · retrait du rail selon la largeur", font=font(22, True), fill=TEXT)
    draw.text((34, 59), "Les marges extérieures diminuent avec la fenêtre; le viewport CEF reçoit l’espace restant.", font=font(13), fill=MUTED)

    # Large viewport: 16 px page inset, titled rail, 8/10 px internal padding.
    rounded(draw, (34, 108, 646, 644), (255, 255, 253), LINE, 10)
    draw.text((54, 124), "Large · 1920 px", font=font(15, True), fill=TEXT)
    draw.text((54, 150), "Marge de page 16 × 12 px", font=font(11), fill=MUTED)
    rail_x, rail_y = 54, 183
    draw_rail_preview(draw, rail_x, rail_y, 184, False)
    draw.rectangle((rail_x + 184, rail_y, 620, rail_y + 410), fill=(255, 255, 255), outline=LINE, width=1)
    draw.text((54, 610), "Zone de page CEF laissée neutre dans cette comparaison.", font=font(10), fill=MUTED)

    # Narrow viewport: 6 px page inset; preserve 44 px icon rail.
    rounded(draw, (676, 108, 1146, 644), (255, 255, 253), LINE, 10)
    draw.text((696, 124), "Compact · 520 px", font=font(15, True), fill=TEXT)
    draw.text((696, 150), "Marge 6 × 6 px · rail 44 px", font=font(11), fill=MUTED)
    rail_x, rail_y = 696, 183
    draw_rail_preview(draw, rail_x, rail_y, 44, True)
    draw.rectangle((rail_x + 44, rail_y, 1120, rail_y + 410), fill=(255, 255, 255), outline=LINE, width=1)
    draw.text((696, 610), "Zone de page CEF laissée neutre dans cette comparaison.", font=font(10), fill=MUTED)
    image.save(ROOT / "responsive-rail-states.png")


if __name__ == "__main__":
    render_wide()
    render_responsive_board()
