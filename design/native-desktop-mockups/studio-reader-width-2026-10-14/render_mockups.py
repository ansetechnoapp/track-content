from pathlib import Path

from PIL import Image, ImageDraw


HERE = Path(__file__).resolve().parent
BASELINE = HERE.parent / "studio-rebuild-2026-10-13" / "post-build-2026-10-13"
CARD = (25, 35, 37)
STAGE = (20, 29, 31)
STROKE = (54, 69, 70)


def draw_panel(image: Image.Image, bounds: tuple[int, int, int, int]) -> None:
    ImageDraw.Draw(image).rounded_rectangle(
        bounds, radius=7, fill=CARD, outline=STROKE, width=1
    )


def wide_mockup() -> None:
    image = Image.open(BASELINE / "video-final-v4-wide" / "editing-studio-video.png").convert("RGB")
    if image.size != (1600, 1000):
        raise ValueError(f"Unexpected wide baseline size: {image.size}")
    source = image.copy()

    draw_panel(image, (25, 840, 1046, 928))
    image.paste(source.crop((33, 846, 387, 875)), (33, 846))
    image.paste(source.crop((387, 846, 656, 875)), (769, 846))
    image.paste(source.crop((33, 897, 263, 924)), (33, 897))
    image.paste(source.crop((269, 897, 438, 924)), (846, 897))

    ImageDraw.Draw(image).rounded_rectangle(
        (25, 840, 1046, 928), radius=7, outline=STROKE, width=1
    )
    image.save(HERE / "controls-width-wide.png")


def compact_mockup() -> None:
    image = Image.open(BASELINE / "video-final-v4-compact" / "editing-studio-video.png").convert("RGB")
    if image.size != (980, 680):
        raise ValueError(f"Unexpected compact baseline size: {image.size}")
    source = image.copy()

    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle((25, 537, 531, 660), radius=7, fill=STAGE)
    draw_panel(image, (66, 537, 485, 660))

    # Reflow the existing rendered controls within the centered 16:9 width.
    image.paste(source.crop((34, 544, 384, 574)), (74, 544))
    image.paste(source.crop((385, 544, 522, 574)), (74, 577))
    image.paste(source.crop((34, 577, 166, 607)), (215, 577))
    image.paste(source.crop((33, 631, 263, 660)), (74, 631))
    image.paste(source.crop((269, 631, 438, 660)), (309, 631))

    ImageDraw.Draw(image).rounded_rectangle(
        (66, 537, 485, 660), radius=7, outline=STROKE, width=1
    )
    image.save(HERE / "controls-width-compact.png")


if __name__ == "__main__":
    wide_mockup()
    compact_mockup()
