from pathlib import Path
import shutil

from PIL import Image, ImageDraw, ImageFont


HERE = Path(__file__).resolve().parent
SOURCE = Path(
    "C:/Users/kevin/AppData/Local/Temp/"
    "codex-clipboard-860d744b-7a5e-4248-8978-7c5338c166de.png"
)
BASELINE = HERE / "baseline-user-capture.png"
OUTPUT = HERE / "proposal.png"


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    filename = "segoeuib.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(f"C:/Windows/Fonts/{filename}", size)


def main() -> None:
    if not SOURCE.exists():
        raise SystemExit(f"Capture utilisateur introuvable : {SOURCE}")
    shutil.copy2(SOURCE, BASELINE)
    image = Image.open(SOURCE).convert("RGB")
    if image.size != (1919, 1018):
        raise SystemExit(f"Dimensions de capture inattendues : {image.size}")

    draw = ImageDraw.Draw(image)
    ink = (86, 105, 106)
    muted = (119, 135, 134)
    border = (205, 218, 211)
    panel = (255, 255, 255)
    item_bg = (248, 250, 247)
    accent = (82, 112, 53)
    accent_bg = (231, 239, 219)

    # Use the open space beneath Recherche de médias in the supplied capture.
    draw.rounded_rectangle((84, 344, 994, 642), radius=11, fill=panel, outline=border, width=1)
    draw.text((100, 359), "Sites favoris", font=font(19), fill=ink)
    draw.text((100, 391), "5 sites enregistrés dans le Navigateur", font=font(12), fill=muted)

    manage_box = (808, 356, 978, 387)
    draw.rounded_rectangle(manage_box, radius=5, fill=accent_bg, outline=(190, 207, 173), width=1)
    manage_text = "Gérer les favoris"
    manage_font = font(12, bold=True)
    tw = draw.textbbox((0, 0), manage_text, font=manage_font)[2]
    draw.text((manage_box[0] + (manage_box[2] - manage_box[0] - tw) / 2, 364), manage_text, font=manage_font, fill=accent)

    entries = [
        ("Meta AI", "meta.ai"),
        ("Google Flow", "flow.google.com"),
        ("Google Vids", "docs.google.com/videos"),
        ("Pexels", "pexels.com/videos"),
        ("Pixabay", "pixabay.com/fr"),
    ]
    left = 100
    top = 418
    tile_w = 278
    tile_h = 88
    gap_x = 14
    gap_y = 12
    for index, (name, host) in enumerate(entries):
        row, column = divmod(index, 3)
        x = left + column * (tile_w + gap_x)
        y = top + row * (tile_h + gap_y)
        draw.rounded_rectangle((x, y, x + tile_w, y + tile_h), radius=8, fill=item_bg, outline=(220, 229, 222), width=1)
        draw.text((x + 13, y + 12), name, font=font(14), fill=ink)
        draw.text((x + 13, y + 39), host, font=font(11), fill=muted)
        button = (x + tile_w - 76, y + 55, x + tile_w - 12, y + 77)
        draw.rounded_rectangle(button, radius=4, fill=(238, 242, 238), outline=(210, 220, 214), width=1)
        open_text = "Ouvrir"
        open_font = font(11)
        ow = draw.textbbox((0, 0), open_text, font=open_font)[2]
        draw.text((button[0] + (button[2] - button[0] - ow) / 2, button[1] + 3), open_text, font=open_font, fill=ink)

    draw.text(
        (100, 615),
        "Les favoris se modifient dans le gestionnaire Chromium.",
        font=font(10),
        fill=muted,
    )
    image.save(OUTPUT)
    print(f"Baseline : {BASELINE}")
    print(f"Proposition : {OUTPUT}")


if __name__ == "__main__":
    main()
