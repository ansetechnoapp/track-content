from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


FOLDER = Path(__file__).resolve().parent
SOURCE = FOLDER / "baseline-user-capture-blue-frame.png"
OUTPUT = FOLDER / "navigator-compact-context-error-proposal.png"

BG = (245, 247, 239, 255)
INK = (53, 67, 64, 255)
MUTED = (112, 128, 119, 255)
GREEN = (91, 129, 29, 255)
GREEN_FILL = (235, 243, 222, 255)
PILL_STROKE = (207, 220, 199, 255)


def font(size: int, *, bold: bool = False) -> ImageFont.FreeTypeFont:
    name = "segoeuib.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(f"C:/Windows/Fonts/{name}", size)


def build_proposal() -> Image.Image:
    if not SOURCE.is_file():
        raise FileNotFoundError(f"Capture de référence introuvable : {SOURCE}")

    source = Image.open(SOURCE).convert("RGBA")
    if source.size != (1919, 1023):
        raise ValueError(f"Taille de capture inattendue : {source.size}")
    image = source.copy()
    draw = ImageDraw.Draw(image)

    # Clear the annotated Flow/project area and the permanent helper row.
    draw.rectangle((207, 56, 1420, 125), fill=BG)
    draw.rectangle((0, 127, 1420, 164), fill=BG)

    # Removing the helper line and reducing the Flow context row gives the
    # browser 27 px more height. Move its captured surface up and keep Google's
    # bottom-of-page links anchored to the same window edge.
    body = source.crop((0, 165, source.width, 990))
    image.paste(body, (0, 138))
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 963, 175, 989), fill=BG)
    draw.rectangle((176, 882, source.width - 1, 908), fill=(255, 255, 255, 255))
    draw.rectangle((176, 963, source.width - 1, 989), fill=(255, 255, 255, 255))
    image.paste(source.crop((176, 909, source.width, 990)), (176, 909))
    draw = ImageDraw.Draw(image)

    # Compact one-line Flow indicator.
    flow_pill = (216, 77, 272, 104)
    draw.rounded_rectangle(
        flow_pill,
        radius=13,
        fill=GREEN_FILL,
        outline=PILL_STROKE,
        width=1,
    )
    draw.ellipse((225, 87, 231, 93), fill=GREEN)
    draw.text((237, 84), "FLOW", font=font(9, bold=True), fill=GREEN)

    # The target label and exact project title share one restrained chip.
    target_pill = (280, 77, 620, 104)
    draw.rounded_rectangle(
        target_pill,
        radius=7,
        fill=(252, 253, 249, 255),
        outline=PILL_STROKE,
        width=1,
    )
    draw.text((291, 84), "PROJET CIBLE", font=font(8, bold=True), fill=MUTED)
    draw.line((366, 83, 366, 98), fill=PILL_STROKE, width=1)
    draw.text(
        (377, 82),
        "Une minute pour commencer",
        font=font(12, bold=True),
        fill=INK,
    )

    return image


def main() -> None:
    build_proposal().save(OUTPUT)
    print(f"Maquette enregistrée : {OUTPUT}")


if __name__ == "__main__":
    main()
