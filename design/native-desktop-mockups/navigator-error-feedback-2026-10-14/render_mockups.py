from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


SOURCE = Path(
    "C:/Users/kevin/AppData/Local/Temp/"
    "codex-clipboard-aeeca0a1-fecb-4d62-9f92-99dc425c9439.png"
)
OUT = Path(__file__).resolve().parent


def font(size: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", size)


def clean_annotations() -> Image.Image:
    image = Image.open(SOURCE).convert("RGBA")
    draw = ImageDraw.Draw(image)

    # Remove the hand-drawn red box and the warning it calls out.
    draw.rectangle((10, 217, 456, 262), fill=(255, 255, 255, 255))
    draw.line((6, 259, image.width - 12, 259), fill=(210, 220, 215, 255), width=1)

    # Remove the green annotation and both persistent Flow status lines.
    browser_header_bg = (245, 247, 239, 255)
    draw.rectangle((0, 314, 620, 368), fill=browser_header_bg)
    draw.line((6, 316, image.width - 12, 316), fill=(210, 220, 215, 255), width=1)

    # The screenshot's bottom edge is transparent; this is the native message slot.
    draw.rectangle((0, 1025, image.width - 1, image.height - 1), fill=browser_header_bg)
    return image


def save_clear_state(image: Image.Image) -> None:
    image.save(OUT / "navigator-no-message-proposal.png")


def save_error_state(image: Image.Image) -> None:
    draw = ImageDraw.Draw(image)
    font_body = font(12)
    font_close = font(11)

    right = image.width - 5
    left = right - 523
    top = image.height - 27
    bottom = image.height - 2
    draw.rounded_rectangle(
        (left, top, right, bottom),
        radius=5,
        fill=(255, 246, 242, 255),
        outline=(191, 73, 55, 255),
        width=1,
    )
    draw.rounded_rectangle(
        (left + 1, top + 1, left + 4, bottom - 1),
        radius=2,
        fill=(191, 73, 55, 255),
    )

    message = "Les données métier de ce projet ne sont pas importées dans Desktop."
    draw.text((left + 13, top + 5), message, font=font_body, fill=(130, 48, 35, 255))
    close_rect = (right - 50, top + 2, right - 4, bottom - 2)
    draw.rounded_rectangle(close_rect, radius=3, fill=(255, 232, 225, 255))
    close_box = draw.textbbox((0, 0), "Fermer", font=font_close)
    close_width = close_box[2] - close_box[0]
    close_height = close_box[3] - close_box[1]
    close_x = (close_rect[0] + close_rect[2] - close_width) / 2 - close_box[0]
    close_y = (close_rect[1] + close_rect[3] - close_height) / 2 - close_box[1] - 1
    draw.text((close_x, close_y), "Fermer", font=font_close, fill=(130, 48, 35, 255))
    image.save(OUT / "navigator-bottom-error-proposal.png")


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    if not SOURCE.is_file():
        raise FileNotFoundError(f"Capture utilisateur introuvable : {SOURCE}")
    clean = clean_annotations()
    save_clear_state(clean.copy())
    save_error_state(clean.copy())


if __name__ == "__main__":
    main()
