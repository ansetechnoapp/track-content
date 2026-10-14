from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parents[3]
BASELINE = ROOT / "design/native-desktop-mockups/sites-native-bookmarks-2026-10-13/post-build-2026-10-13/sites-bookmarks-dock.png"
OUT = Path(__file__).resolve().parent
FONT_DIR = Path("C:/Windows/Fonts")


def font(size: int, bold: bool = False):
    name = "segoeuib.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(str(FONT_DIR / name), size)


def draw_page_area(image: Image.Image, panel_left: int, panel_right: int, wide: bool):
    draw = ImageDraw.Draw(image)
    top, bottom = 472, 819
    bg = (237, 242, 232)
    border = (205, 217, 209)
    text = (82, 107, 110)
    green = (112, 148, 38)
    selected_bg = (235, 244, 218)
    draw.rectangle((panel_left, top, panel_right - 1, bottom), fill=bg, outline=border, width=1)

    if wide:
        rail_right = panel_left + 180
        draw.rectangle((panel_left + 1, top + 1, rail_right, bottom - 1), fill=(247, 249, 244))
        draw.line((rail_right, top, rail_right, bottom), fill=border, width=1)
        draw.text((panel_left + 14, top + 12), "Pages", font=font(14, True), fill=text)
        add_box = (rail_right - 38, top + 8, rail_right - 10, top + 36)
        draw.rounded_rectangle(add_box, radius=4, fill=(239, 243, 235), outline=border)
        draw.text((add_box[0] + 8, add_box[1] + 1), "+", font=font(21), fill=text)
        rows = [
            ("Favoris CEF", "F", True),
            ("Diagnostic local", "D", False),
            ("Page vierge", "+", False),
        ]
        y = top + 46
        for title, glyph, active in rows:
            row = (panel_left + 7, y, rail_right - 7, y + 42)
            draw.rounded_rectangle(
                row,
                radius=5,
                fill=selected_bg if active else (247, 249, 244),
                outline=green if active else border,
                width=1,
            )
            draw.ellipse((row[0] + 8, row[1] + 11, row[0] + 28, row[1] + 31), fill=(218, 231, 199))
            draw.text((row[0] + 14, row[1] + 10), glyph, font=font(12, True), fill=green)
            draw.text((row[0] + 34, row[1] + 11), title, font=font(12), fill=(54, 70, 68))
            draw.text((row[2] - 21, row[1] + 10), "×", font=font(15), fill=text)
            y += 48
        content_left = rail_right + 1
    else:
        rail_right = panel_left + 44
        draw.rectangle((panel_left + 1, top + 1, rail_right, bottom - 1), fill=(247, 249, 244))
        draw.line((rail_right, top, rail_right, bottom), fill=border, width=1)
        add_box = (panel_left + 8, top + 9, panel_left + 36, top + 37)
        draw.rounded_rectangle(add_box, radius=4, fill=(239, 243, 235), outline=border)
        draw.text((add_box[0] + 8, add_box[1] + 1), "+", font=font(21), fill=text)
        for y, glyph, active in [(top + 55, "F", True), (top + 99, "D", False), (top + 143, "·", False)]:
            box = (panel_left + 6, y, panel_left + 38, y + 34)
            draw.rounded_rectangle(
                box,
                radius=5,
                fill=selected_bg if active else (247, 249, 244),
                outline=green if active else border,
                width=1,
            )
            draw.text((box[0] + 12, box[1] + 5), glyph, font=font(15, True), fill=green if active else text)
        draw.rounded_rectangle((panel_left + 11, bottom - 38, panel_left + 33, bottom - 16), radius=3, outline=border)
        draw.text((panel_left + 16, bottom - 38), "⌄", font=font(14), fill=text)
        content_left = rail_right + 1

    # Synthetic local page placeholder: these pixels represent the proposed
    # page area, not a live CEF capture.
    right = panel_right - 1
    center_x = (content_left + right) // 2
    center_y = (top + bottom) // 2
    draw.rounded_rectangle(
        (content_left + 18, top + 18, right - 18, bottom - 18),
        radius=5,
        fill=(243, 247, 239),
        outline=(221, 229, 218),
    )
    title = "Page active · Favoris CEF"
    draw.text((center_x, center_y - 14), title, anchor="mm", font=font(14), fill=text)
    draw.text((center_x, center_y + 12), "La page sélectionnée occupe le viewport CEF.", anchor="mm", font=font(11), fill=text)


def main():
    baseline = Image.open(BASELINE).convert("RGB")

    compact = baseline.copy()
    draw_page_area(compact, 780, 1280, wide=False)
    compact.save(OUT / "browser-vertical-tabs-compact.png")

    # Widen the current right dock by 100 px while preserving the native shell
    # and existing control positions from the captured application.
    wide = Image.new("RGB", (1380, 820), (247, 249, 244))
    wide.paste(baseline.crop((0, 0, 1280, 820)), (0, 0))
    draw = ImageDraw.Draw(wide)
    draw.rectangle((1280, 0, 1379, 819), fill=(247, 249, 244))
    draw.line((1280, 40, 1280, 819), fill=(205, 217, 209), width=1)
    draw_page_area(wide, 780, 1380, wide=True)
    wide.save(OUT / "browser-vertical-tabs-wide.png")


if __name__ == "__main__":
    main()
