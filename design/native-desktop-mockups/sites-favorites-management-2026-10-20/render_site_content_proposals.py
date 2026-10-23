from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


HERE = Path(__file__).resolve().parent
SOURCE = HERE / "post-build-synthetic-routed" / "sites-favorites-1919x1018.png"


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    filename = "segoeuib.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(f"C:/Windows/Fonts/{filename}", size)


def centered_text(draw: ImageDraw.ImageDraw, box: tuple[int, int, int, int], text: str, size: int, color: tuple[int, int, int], bold: bool = False) -> None:
    selected_font = font(size, bold)
    bounds = draw.textbbox((0, 0), text, font=selected_font)
    x = box[0] + (box[2] - box[0] - (bounds[2] - bounds[0])) / 2
    y = box[1] + (box[3] - box[1] - (bounds[3] - bounds[1])) / 2 - bounds[1]
    draw.text((x, y), text, font=selected_font, fill=color)


def draw_button(draw: ImageDraw.ImageDraw, box: tuple[int, int, int, int], label: str, primary: bool = False) -> None:
    fill = (231, 239, 219) if primary else (238, 242, 238)
    outline = (190, 207, 173) if primary else (210, 220, 214)
    ink = (82, 112, 53) if primary else (86, 105, 106)
    draw.rounded_rectangle(box, radius=4, fill=fill, outline=outline, width=1)
    centered_text(draw, box, label, 11, ink, primary)


def draw_site_card(draw: ImageDraw.ImageDraw, state: str) -> None:
    ink = (86, 105, 106)
    muted = (119, 135, 134)
    border = (205, 218, 211)
    panel = (255, 255, 255)
    item_bg = (248, 250, 247)

    left, top, right = 84, 397, 993
    form_open = state == "form"
    setup_needed = state == "setup"
    bottom = 750 if form_open else (645 if setup_needed else 650)
    draw.rounded_rectangle((left, top, right, bottom), radius=11, fill=panel, outline=border, width=1)
    draw.text((100, top + 15), "Sites favoris", font=font(19), fill=ink)

    manage_box = (810, top + 12, 978, top + 43)
    add_box = (666, top + 12, 800, top + 43)
    draw_button(draw, manage_box, "Gérer les favoris")
    draw_button(draw, add_box, "Ajouter une URL", primary=True)

    status = (
        "Dossier absent · 5 favoris à reprendre depuis « Track Content »"
        if setup_needed
        else "5 sites synchronisés · Autres favoris → site content"
    )
    draw.text((100, top + 48), status, font=font(12), fill=muted)

    if setup_needed:
        setup_top = top + 82
        draw.rounded_rectangle((100, setup_top, 978, setup_top + 125), radius=7, fill=(250, 251, 249), outline=border, width=1)
        draw.text((116, setup_top + 17), "Autres favoris → site content", font=font(14, bold=True), fill=ink)
        draw.text((116, setup_top + 46), "Le dossier sera créé au premier ajout ou à l’ouverture du gestionnaire.", font=font(12), fill=muted)
        draw.text((116, setup_top + 68), "Les 5 favoris de « Track Content » seront conservés et déplacés dans ce dossier.", font=font(12), fill=muted)
        draw.text((100, bottom - 19), "Aucune URL n’est retirée du profil Chromium.", font=font(10), fill=muted)
        return

    if form_open:
        form_top = top + 74
        draw.rounded_rectangle((100, form_top, 978, form_top + 88), radius=7, fill=(250, 251, 249), outline=border, width=1)
        draw.text((112, form_top + 8), "Nom du site (facultatif)", font=font(10), fill=muted)
        draw.rounded_rectangle((112, form_top + 27, 392, form_top + 57), radius=4, fill=panel, outline=border, width=1)
        draw.text((121, form_top + 33), "Ex. Google Flow", font=font(12), fill=(155, 166, 162))

        draw.text((406, form_top + 8), "URL", font=font(10), fill=muted)
        draw.rounded_rectangle((406, form_top + 27, 800, form_top + 57), radius=4, fill=panel, outline=border, width=1)
        draw.text((415, form_top + 33), "https://exemple.com", font=font(12), fill=(155, 166, 162))

        draw_button(draw, (810, form_top + 27, 898, form_top + 57), "Enregistrer", primary=True)
        draw_button(draw, (906, form_top + 27, 966, form_top + 57), "Annuler")

    entries = [
        ("Meta AI", "meta.ai"),
        ("Google Flow", "flow.google.com"),
        ("Google Vids", "docs.google.com/videos"),
        ("Pexels", "pexels.com/videos"),
        ("Pixabay", "pixabay.com/fr"),
    ]
    start_y = top + (174 if form_open else 83)
    tile_w = 278
    tile_h = 70
    gap_x = 14
    gap_y = 10
    for index, (name, host) in enumerate(entries):
        row, column = divmod(index, 3)
        x = 100 + column * (tile_w + gap_x)
        y = start_y + row * (tile_h + gap_y)
        draw.rounded_rectangle((x, y, x + tile_w, y + tile_h), radius=7, fill=item_bg, outline=(220, 229, 222), width=1)
        draw.text((x + 12, y + 10), name, font=font(13), fill=ink)
        draw.text((x + 12, y + 36), host, font=font(10), fill=muted)
        draw_button(draw, (x + tile_w - 76, y + 40, x + tile_w - 12, y + 62), "Ouvrir")

    footer_y = bottom - 19
    draw.text((100, footer_y), "La liste suit le dossier Chromium « Autres favoris → site content ». ", font=font(10), fill=muted)


def main() -> None:
    if not SOURCE.is_file():
        raise SystemExit(f"Capture de référence introuvable : {SOURCE}")
    base = Image.open(SOURCE).convert("RGB")
    if base.size != (1919, 1018):
        raise SystemExit(f"Dimensions de capture inattendues : {base.size}")

    for state, name in (
        ("setup", "proposal-folder-setup.png"),
        ("list", "proposal-site-content.png"),
        ("form", "proposal-add-url.png"),
    ):
        image = base.copy()
        draw = ImageDraw.Draw(image)
        draw_site_card(draw, state)
        destination = HERE / name
        image.save(destination)
        print(destination)


if __name__ == "__main__":
    main()
