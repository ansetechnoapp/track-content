from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
FONT_DIR = Path(r"C:\Windows\Fonts")


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    name = "segoeuib.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(str(FONT_DIR / name), size)


def rounded_button(draw: ImageDraw.ImageDraw, box: tuple[int, int, int, int], label: str, primary: bool) -> None:
    fill = (19, 113, 92) if primary else (44, 53, 54)
    outline = (16, 156, 128) if primary else (74, 87, 87)
    text_color = (237, 250, 246) if primary else (130, 143, 143)
    draw.rounded_rectangle(box, radius=6, fill=fill, outline=outline, width=1)
    text_box = draw.textbbox((0, 0), label, font=font(15, True))
    x = box[0] + (box[2] - box[0] - (text_box[2] - text_box[0])) // 2
    y = box[1] + (box[3] - box[1] - (text_box[3] - text_box[1])) // 2 - text_box[1]
    draw.text((x, y), label, font=font(15, True), fill=text_color)


def approved_board() -> None:
    source = Image.open(ROOT / "baseline-board-approved-egui.png").convert("RGB")
    width, height = source.size
    draw = ImageDraw.Draw(source)
    draw.rounded_rectangle((23, 334, 282, 363), radius=4, fill=(25, 35, 37))
    draw.text((32, 341), "Planche validée · révision 7", font=font(12, True), fill=(16, 196, 157))
    draw.rectangle((0, 113, 292, 160), fill=(14, 20, 22))
    draw.text((7, 134), "Planche r7 validée · étape suivante : Agents.", font=font(12), fill=(196, 211, 205))
    insert_top = 368
    insert_height = 74
    result = Image.new("RGB", (width, height), (14, 20, 22))
    result.paste(source.crop((0, 0, width, insert_top)), (0, 0))
    result.paste(source.crop((0, insert_top, width, height - insert_height)), (0, insert_top + insert_height))
    draw = ImageDraw.Draw(result)
    draw.rounded_rectangle((22, insert_top + 6, width - 22, insert_top + insert_height - 6), radius=8, fill=(21, 39, 38), outline=(16, 156, 128), width=1)
    draw.text((40, insert_top + 13), "ÉTAPE SUIVANTE", font=font(10, True), fill=(79, 205, 172))
    draw.text((40, insert_top + 29), "La planche r7 est validée.", font=font(17, True), fill=(232, 245, 240))
    draw.text((40, insert_top + 50), "Dans Agents, demande la préparation de l’animation. Le rendu ne démarre pas automatiquement.", font=font(13), fill=(177, 195, 189))
    rounded_button(draw, (width - 262, insert_top + 20, width - 40, insert_top + 54), "Ouvrir la conversation Agents", True)
    result.save(ROOT / "proposed-approved-board.png")


def frame_review() -> None:
    image = Image.open(ROOT / "baseline-frame-review-egui.png").convert("RGB")
    draw = ImageDraw.Draw(image)
    panel = (1404, 229, 1903, 704)
    draw.rounded_rectangle(panel, radius=9, fill=(25, 35, 37), outline=(54, 69, 70), width=1)

    draw.text((1418, 247), "Commentaires", font=font(18), fill=(208, 219, 216))
    draw.rounded_rectangle((1577, 249, 1690, 272), radius=11, fill=(24, 56, 48), outline=(16, 156, 128), width=1)
    draw.text((1592, 254), "FACULTATIF", font=font(10, True), fill=(91, 213, 178))
    draw.text((1877, 251), "0", font=font(13), fill=(16, 196, 157))

    for x, label, active in [(1418, "Corriger", True), (1496, "Refaire", False), (1564, "Remarque", False)]:
        if active:
            draw.rounded_rectangle((x, 284, x + 63, 312), radius=4, fill=(23, 69, 59), outline=(16, 156, 128), width=1)
        draw.text((x + 8, 291), label, font=font(12), fill=(16, 177, 143) if active else (165, 176, 173))

    draw.rounded_rectangle((1418, 325, 1888, 391), radius=6, fill=(20, 47, 43), outline=(45, 103, 88), width=1)
    draw.text((1431, 335), "Aucun retour n’est nécessaire pour continuer.", font=font(13, True), fill=(215, 241, 231))
    draw.text((1431, 357), "Laisse le champ vide, puis ouvre la conversation Agents.", font=font(11), fill=(165, 190, 181))

    draw.line((1418, 406, 1888, 406), fill=(54, 69, 70), width=1)
    draw.text((1418, 418), "NOUVELLE REMARQUE · VERSION CIBLÉE", font=font(9, True), fill=(147, 162, 159))
    draw.text((1418, 439), "v1 · Attendre le moment parfait · scène 1", font=font(9), fill=(145, 159, 156))
    for x, label, active in [(1418, "Texte", True), (1468, "Point", False), (1520, "Zone", False)]:
        if active:
            draw.rounded_rectangle((x, 458, x + 46, 486), radius=4, fill=(23, 69, 59), outline=(16, 156, 128), width=1)
        draw.text((x + 8, 465), label, font=font(12), fill=(16, 177, 143) if active else (165, 176, 173))
    draw.rounded_rectangle((1418, 495, 1888, 579), radius=4, fill=(10, 12, 13), outline=(50, 61, 62), width=1)
    draw.text((1427, 503), "Décris précisément ce qui fonctionne ou ce qui doit changer…", font=font(11), fill=(108, 119, 117))
    draw.text((1418, 590), "Brouillon sauvegardé sur cet ordinateur", font=font(9), fill=(132, 145, 142))
    rounded_button(draw, (1745, 584, 1888, 614), "Publier le retour", False)
    rounded_button(draw, (1418, 629, 1888, 669), "Ouvrir la conversation Agents", True)
    image.save(ROOT / "proposed-optional-feedback.png")


approved_board()
frame_review()
