from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
BASELINE = ROOT / "baseline-live-1920x1028.png"
WIDTH, HEIGHT = 1920, 1028

CANVAS = "#0E1416"
SURFACE = "#192325"
SURFACE_INNER = "#141E20"
BORDER = "#364546"
ACCENT = "#109C80"
ACCENT_FILL = "#1B4B40"
TEXT = "#E7EFEC"
MUTED = "#AFBFBC"
SUBTLE = "#82928F"


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    candidates = (
        [Path("C:/Windows/Fonts/segoeuib.ttf"), Path("C:/Windows/Fonts/arialbd.ttf")]
        if bold
        else [Path("C:/Windows/Fonts/segoeui.ttf"), Path("C:/Windows/Fonts/arial.ttf")]
    )
    for path in candidates:
        if path.exists():
            return ImageFont.truetype(str(path), size)
    return ImageFont.load_default()


def centered(draw: ImageDraw.ImageDraw, rect, text: str, face, color: str) -> None:
    x0, y0, x1, y1 = rect
    box = draw.textbbox((0, 0), text, font=face)
    draw.text(
        (x0 + (x1 - x0 - (box[2] - box[0])) / 2, y0 + (y1 - y0 - (box[3] - box[1])) / 2 - box[1]),
        text,
        font=face,
        fill=color,
    )


def nav_button(draw: ImageDraw.ImageDraw, x: int, label: str, active: bool) -> None:
    rect = (x, 172, x + 166, 210)
    draw.rounded_rectangle(
        rect,
        radius=6,
        fill=ACCENT_FILL if active else "#161F21",
        outline=ACCENT if active else "#161F21",
        width=1,
    )
    centered(draw, rect, label, font(13, bold=True), "#E0F8F0" if active else MUTED)


def redraw_navigation(image: Image.Image, selected: str) -> None:
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle((8, 164, 1912, 216), radius=8, fill="#161F21", outline=BORDER, width=1)
    states = [
        ("Texte/Audio", "text"),
        ("Frame sélectionnée", "frame"),
        ("Lecteur vidéo", "video"),
        ("Timeline", "timeline"),
    ]
    for index, (label, key) in enumerate(states):
        nav_button(draw, 24 + index * 176, label, selected == key)


def module_card(draw: ImageDraw.ImageDraw, rect, title: str, description: str, icon: str) -> None:
    x0, y0, x1, y1 = rect
    draw.rounded_rectangle(rect, radius=10, fill=SURFACE_INNER, outline=BORDER, width=1)
    draw.rounded_rectangle((x0 + 18, y0 + 20, x0 + 58, y0 + 60), radius=9, fill="#1C3934")
    centered(draw, (x0 + 18, y0 + 20, x0 + 58, y0 + 60), icon, font(19, bold=True), "#8ADBC4")
    draw.text((x0 + 76, y0 + 21), title, font=font(19, bold=True), fill=TEXT)
    draw.text((x0 + 76, y0 + 62), description, font=font(15), fill=MUTED)
    button = (x1 - 145, y0 + 20, x1 - 21, y0 + 60)
    draw.rounded_rectangle(button, radius=7, fill="#1B3833", outline=ACCENT, width=1)
    centered(draw, button, "Ouvrir", font(14, bold=True), "#B9F0DF")


def make_text_audio() -> None:
    image = Image.open(BASELINE).convert("RGB")
    redraw_navigation(image, "text")
    draw = ImageDraw.Draw(image)
    draw.rectangle((8, 224, 1912, 1018), fill=CANVAS)

    draw.text((32, 250), "Texte et audio du projet", font=font(23, bold=True), fill=TEXT)
    draw.text(
        (32, 285),
        "Ouvrez un module natif avec le projet actif.",
        font=font(15),
        fill=MUTED,
    )

    margin, gap = 24, 20
    panel_y0, panel_y1 = 332, 842
    panel_w = (WIDTH - margin * 2 - gap) // 2
    panels = [
        (margin, "TEXTE", "Paroles et transcription", "Analyser les paroles, relire les segments et préparer une séparation vérifiée.", "Aa", "Texte dynamique", "Créer du texte synchronisé, des cues et un SRT.", "T"),
        (margin + panel_w + gap, "AUDIO", "Nettoyage voix off", "Générer ou importer une voix, puis préparer ses variantes.", "VO", "Pipeline audio Audacity", "Lier un projet Audacity et valider ses variantes avant CapCut.", "A"),
    ]
    for x, heading, title_a, desc_a, icon_a, title_b, desc_b, icon_b in panels:
        x1 = x + panel_w
        draw.rounded_rectangle((x, panel_y0, x1, panel_y1), radius=10, fill=SURFACE, outline=BORDER, width=1)
        draw.text((x + 20, panel_y0 + 19), heading, font=font(12, bold=True), fill="#73D9BE")
        module_card(draw, (x + 16, panel_y0 + 56, x1 - 16, panel_y0 + 252), title_a, desc_a, icon_a)
        module_card(draw, (x + 16, panel_y0 + 268, x1 - 16, panel_y0 + 464), title_b, desc_b, icon_b)

    note = (24, 864, 1896, 922)
    draw.rounded_rectangle(note, radius=8, fill="#151F21", outline=BORDER, width=1)
    draw.rounded_rectangle((42, 880, 68, 906), radius=13, fill="#1C3934")
    centered(draw, (42, 880, 68, 906), "i", font(14, bold=True), "#8ADBC4")
    draw.text(
        (82, 882),
        "Les modules s’ouvrent dans leur espace natif avec le projet actif.",
        font=font(15),
        fill=MUTED,
    )
    image.save(ROOT / "text-audio-hub-1920x1028.png", optimize=True)


def make_frame_selected() -> None:
    image = Image.open(BASELINE).convert("RGB")
    redraw_navigation(image, "frame")
    draw = ImageDraw.Draw(image)

    # Recompose only the existing frame header's right control group.
    draw.rectangle((985, 245, 1371, 280), fill="#141E20")
    draw.text((992, 255), "1080 × 1920 · v2", font=font(11), fill=SUBTLE)
    button = (1096, 248, 1264, 277)
    draw.rounded_rectangle(button, radius=6, fill="#1B3833", outline=ACCENT, width=1)
    centered(draw, button, "Frames de conception", font(12, bold=True), "#B9F0DF")
    refresh = (1271, 248, 1365, 277)
    draw.rounded_rectangle(refresh, radius=5, fill="#263033", outline=BORDER, width=1)
    draw.arc((1278, 255, 1292, 269), start=35, end=325, fill=MUTED, width=1)
    draw.polygon(((1289, 254), (1294, 256), (1290, 260)), fill=MUTED)
    draw.text((1297, 257), "Actualiser", font=font(11), fill=MUTED)

    image.save(ROOT / "frame-selected-board-entry-1920x1028.png", optimize=True)


if __name__ == "__main__":
    make_text_audio()
    make_frame_selected()
