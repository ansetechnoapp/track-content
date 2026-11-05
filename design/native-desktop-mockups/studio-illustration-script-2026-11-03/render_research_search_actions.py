from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
REGULAR = "C:/Windows/Fonts/segoeui.ttf"
BASES = [
    (
        ROOT / "baseline-research-wide-2026-11-04/editing-studio-script-visuals-research.png",
        ROOT / "23-recherche-images-videos-large-proposition.png",
        378,
        406,
        56,
        800,
    ),
    (
        ROOT / "baseline-research-compact-2026-11-04/editing-studio-script-visuals-research.png",
        ROOT / "24-recherche-images-videos-compact-proposition.png",
        479,
        503,
        56,
        None,
    ),
]


def render(
    source: Path,
    destination: Path,
    query_field_y: int,
    insert_at: int,
    shift: int,
    old_actions_y: int | None,
):
    image = Image.open(source).convert("RGB")
    draw = ImageDraw.Draw(image)
    font = ImageFont.truetype(REGULAR, 11)
    small = ImageFont.truetype(REGULAR, 10)

    draw.rounded_rectangle(
        (285, query_field_y, 573, query_field_y + 23),
        radius=5,
        fill="#141519",
        outline="#393a42",
    )
    draw.text(
        (289, query_field_y + 5),
        "Requête (passage si vide)",
        font=font,
        fill="#7f8188",
    )

    # Keep the captured app frame and controls, moving only the existing content below
    # the query field to make room for the two proposed Sites actions.
    fill = image.getpixel((image.width - 22, insert_at + 10))
    content = image.crop((272, insert_at, image.width - 8, image.height))
    draw.rectangle((272, insert_at, image.width - 8, min(image.height, insert_at + shift)), fill=fill)
    image.paste(content, (272, insert_at + shift))
    draw = ImageDraw.Draw(image)

    def button(x: int, y: int, label: str, *, disabled: bool = False) -> int:
        width = int(draw.textbbox((0, 0), label, font=font)[2]) + 16
        draw.rounded_rectangle(
            (x, y, x + width, y + 28),
            radius=5,
            fill="#26272e",
            outline="#393a42",
        )
        color = "#777982" if disabled else "#e0e0e3"
        draw.text((x + 8, y + 7), label, font=font, fill=color)
        return width

    y = insert_at + 4
    x = 285
    x += button(x, y, "Préparer une recherche d’images dans Sites") + 8
    button(x, y, "Préparer une recherche vidéo dans Sites")
    draw.text(
        (285, y + 34),
        "Sites s’ouvre prérempli, sans lancer la recherche. Vérifie la source et les droits avant usage.",
        font=small,
        fill="#a7a8b0",
    )

    if old_actions_y is not None:
        # Search is now grouped with the query. Keep file import and idea/reference
        # creation at the existing lower action point.
        moved_y = old_actions_y + shift
        draw.rectangle((282, moved_y - 2, 900, moved_y + 32), fill=fill)
        x = 285
        x += button(x, moved_y, "Ajouter un fichier local") + 8
        button(x, moved_y, "Ajouter l’idée / référence", disabled=True)

    image.save(destination)


for source, destination, query_field_y, insert_at, shift, old_actions_y in BASES:
    render(source, destination, query_field_y, insert_at, shift, old_actions_y)
