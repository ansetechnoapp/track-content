from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
BASELINE = ROOT / "baseline-user-capture.png"
OUTPUT = ROOT / "proposed-tools-titlebar-menus.png"


def main() -> None:
    image = Image.open(BASELINE).convert("RGB")
    draw = ImageDraw.Draw(image)

    # Rebuild the annotated blank titlebar strip and app mark while restoring
    # the exact separator and toolbar pixels from the capture.
    draw.rectangle((19, 0, 408, 43), fill=(31, 31, 31))
    draw.line((19, 44, 408, 44), fill=(210, 220, 215), width=1)
    draw.rectangle((19, 45, 408, 47), fill=(15, 23, 42))

    mark_font = ImageFont.truetype(r"C:\Windows\Fonts\segoeui.ttf", 14)
    draw.rounded_rectangle((9, 13, 27, 31), radius=3, fill=(20, 24, 30))
    draw.text((18, 22), "e", font=mark_font, fill=(255, 255, 255), anchor="mm")

    font = ImageFont.truetype(r"C:\Windows\Fonts\segoeui.ttf", 14)
    labels = ((52, "Fichier"), (117, "Modifier"), (192, "Affichage"), (274, "Aide"))
    color = (220, 220, 220)
    for x, label in labels:
        bounds = draw.textbbox((0, 0), label, font=font)
        text_height = bounds[3] - bounds[1]
        y = (44 - text_height) / 2 - bounds[1]
        draw.text((x, y), label, font=font, fill=color)

    image.save(OUTPUT, optimize=True)


if __name__ == "__main__":
    main()
