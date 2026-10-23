from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
BASE = ROOT.parent / "studio-text-audio-2026-10-19"
WIDE_BASELINE = BASE / "baseline-live-1920x1028.png"
COMPACT_BASELINE = BASE / "post-cancellation" / "frame-review-980x780.png"
OUTPUTS = {
    (False, False): ROOT / "text-selected-1920x1028.png",
    (False, True): ROOT / "audio-selected-1920x1028.png",
    (True, False): ROOT / "text-selected-980x780.png",
    (True, True): ROOT / "audio-selected-980x780.png",
}

CANVAS = "#0E1416"
SURFACE = "#192325"
INNER = "#141E20"
EDGE = "#364546"
ACCENT = "#109C80"
ACCENT_FILL = "#1B4B40"
TEXT = "#E7EFEC"
MUTED = "#AFBFBC"
SUBTLE = "#82928F"
BLUE = "#274254"
PURPLE = "#352D47"
ORANGE = "#C97A32"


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


def label(draw: ImageDraw.ImageDraw, xy, value: str, size=13, color=TEXT, bold=False) -> None:
    draw.text(xy, value, font=font(size, bold), fill=color)


def centered(draw: ImageDraw.ImageDraw, rect, value: str, face, color: str) -> None:
    x0, y0, x1, y1 = rect
    box = draw.textbbox((0, 0), value, font=face)
    draw.text(
        (x0 + (x1 - x0 - (box[2] - box[0])) / 2, y0 + (y1 - y0 - (box[3] - box[1])) / 2 - box[1]),
        value,
        font=face,
        fill=color,
    )


def panel(draw: ImageDraw.ImageDraw, rect, fill=SURFACE, outline=EDGE, radius=9, width=1) -> None:
    draw.rounded_rectangle(rect, radius=radius, fill=fill, outline=outline, width=width)


def button(draw: ImageDraw.ImageDraw, rect, value: str, active=False, small=False) -> None:
    fill = "#1B3833" if active else "#202B2D"
    outline = ACCENT if active else EDGE
    color = "#B9F0DF" if active else MUTED
    panel(draw, rect, fill=fill, outline=outline, radius=5)
    centered(draw, rect, value, font(12 if small else 13, True), color)


def badge(draw: ImageDraw.ImageDraw, x: int, y: int, value: str, color=ACCENT) -> None:
    box = draw.textbbox((0, 0), value, font=font(10, True))
    width = box[2] - box[0] + 18
    panel(draw, (x, y, x + width, y + 22), fill="#173A35", outline=color, radius=5)
    centered(draw, (x, y, x + width, y + 22), value, font(10, True), "#9EE3D0")


def nav(draw: ImageDraw.ImageDraw, compact: bool) -> None:
    y0, y1 = (198, 250) if compact else (164, 216)
    panel(draw, (8, y0, 1912 if not compact else 972, y1), fill="#161F21", outline=EDGE, radius=8)
    x0 = 24
    step = 176
    button_y = y0 + 8
    for index, value in enumerate(("Texte/Audio", "Frame sélectionnée", "Lecteur vidéo", "Timeline")):
        rect = (x0 + index * step, button_y, x0 + index * step + 166, button_y + 38)
        panel(
            draw,
            rect,
            fill=ACCENT_FILL if index == 0 else "#161F21",
            outline=ACCENT if index == 0 else "#161F21",
            radius=6,
        )
        centered(draw, rect, value, font(12, True), "#E0F8F0" if index == 0 else MUTED)


def draw_waveform(draw: ImageDraw.ImageDraw, bounds, color="#A699D5", bars=64) -> None:
    x0, y0, x1, y1 = bounds
    mid = (y0 + y1) / 2
    step = (x1 - x0) / bars
    for index in range(bars):
        phase = (index * 37 + 19) % 101
        height = 3 + (phase / 100) * (y1 - y0 - 6)
        if index % 9 in (0, 1):
            height *= 0.55
        x = x0 + index * step + 1
        draw.line((x, mid - height / 2, x, mid + height / 2), fill=color, width=max(1, int(step * 0.58)))


def draw_preview(image: Image.Image, rect, compact: bool) -> None:
    draw = ImageDraw.Draw(image)
    x0, y0, x1, y1 = rect
    panel(draw, rect, fill="#101719", outline=EDGE, radius=7)
    source = Image.open(WIDE_BASELINE).convert("RGB").crop((570, 340, 822, 788))
    max_w = 204 if not compact else 114
    max_h = (y1 - y0) - (76 if not compact else 64)
    source.thumbnail((max_w, max_h), Image.Resampling.LANCZOS)
    px = int((x0 + x1 - source.width) / 2)
    py = y0 + (20 if not compact else 18)
    image.paste(source, (px, py))
    draw = ImageDraw.Draw(image)
    draw.rectangle((px - 1, py - 1, px + source.width + 1, py + source.height + 1), outline="#617473", width=1)
    if not compact:
        draw.rectangle((px + 10, py + 40, px + source.width - 10, py + 101), outline=ACCENT, width=2)
    label(draw, (x0 + 18, y1 - 39), "▶", 15, "#B9F0DF", True)
    label(draw, (x0 + 47, y1 - 37), "00:00:02.500 / 00:00:05.300", 11, MUTED)


def scene_list(draw: ImageDraw.ImageDraw, rect, compact: bool) -> None:
    x0, y0, x1, y1 = rect
    panel(draw, rect, fill=SURFACE, outline=EDGE)
    label(draw, (x0 + 16, y0 + 14), "SCÈNES · 12", 11, "#73D9BE", True)
    label(draw, (x0 + 16, y0 + 34), "Storyboard · séquence de travail", 10, SUBTLE)
    rows = [
        ("01", "Le moment parfait", "00:00.000 — 00:05.300"),
        ("02", "Ce qui attend", "00:05.300 — 00:09.200"),
        ("03", "Réduire la montagne", "00:09.200 — 00:14.375"),
    ]
    row_h = 72 if not compact else 58
    y = y0 + 64
    for index, (number, title, timing) in enumerate(rows):
        row = (x0 + 10, y, x1 - 10, y + row_h)
        panel(
            draw,
            row,
            fill="#1E3934" if index == 0 else INNER,
            outline=ACCENT if index == 0 else EDGE,
            radius=6,
            width=1 if index == 0 else 1,
        )
        label(draw, (row[0] + 10, row[1] + 9), number, 10, ACCENT, True)
        label(draw, (row[0] + 38, row[1] + 8), title, 12 if not compact else 11, TEXT, True)
        label(draw, (row[0] + 38, row[1] + 31), timing, 9, MUTED)
        y += row_h + 7
    button(draw, (x0 + 10, y1 - 39, x1 - 10, y1 - 11), "+ Ajouter une scène", active=False, small=True)


def inspector(draw: ImageDraw.ImageDraw, rect, audio_selected: bool, compact: bool) -> None:
    x0, y0, x1, y1 = rect
    panel(draw, rect, fill=SURFACE, outline=EDGE)
    label(draw, (x0 + 18, y0 + 14), "INSPECTEUR", 11, "#73D9BE", True)
    selected = "A1 · VOIX OFF" if audio_selected else "T1 · TEXTE À L’ÉCRAN"
    badge(draw, x0 + 18, y0 + 34, selected, color="#8F83C1" if audio_selected else ACCENT)
    draw.line((x0 + 18, y0 + 63, x1 - 18, y0 + 63), fill=EDGE, width=1)

    if compact:
        if audio_selected:
            label(draw, (x0 + 18, y0 + 69), "SCRIPT ASSOCIÉ", 9, SUBTLE, True)
            panel(draw, (x0 + 18, y0 + 82, x1 - 18, y0 + 108), fill="#101719", outline=EDGE, radius=4)
            label(draw, (x0 + 28, y0 + 89), "Tu attends peut-être de te sentir prêt.", 10, TEXT)
            label(draw, (x0 + 18, y0 + 113), "SOURCE · VIVIENNE · 00:59.640", 8, MUTED, True)
            wave_rect = (x0 + 18, y0 + 127, x1 - 18, y0 + 150)
            panel(draw, wave_rect, fill="#171723", outline="#51486C", radius=4)
            draw_waveform(draw, (wave_rect[0] + 8, wave_rect[1] + 4, wave_rect[2] - 8, wave_rect[3] - 4), bars=60)
            label(draw, (x0 + 18, y0 + 155), "Début 00:00 · Fin 00:05 · Gain 100 %", 8, TEXT)
            button(draw, (x0 + 370, y0 + 149, x0 + 490, y0 + 175), "Remplacer", active=True, small=True)
            label(draw, (x0 + 500, y0 + 157), "Fondus : 0,0 s", 8, MUTED)
        else:
            label(draw, (x0 + 18, y0 + 69), "TEXTE DU TITRE", 9, SUBTLE, True)
            panel(draw, (x0 + 18, y0 + 84, x1 - 18, y0 + 120), fill="#101719", outline=ACCENT, radius=4)
            label(draw, (x0 + 29, y0 + 94), "LE MOMENT PARFAIT ?", 12, TEXT, True)
            label(draw, (x0 + 18, y0 + 126), "Début 00:00.000", 9, MUTED)
            label(draw, (x0 + 180, y0 + 126), "Fin 00:05.300", 9, MUTED)
            button(draw, (x0 + 18, y0 + 145, x0 + 156, y0 + 173), "Style · Impact", active=False, small=True)
            label(draw, (x0 + 170, y0 + 154), "Autres textes : sélectionner un clip T1", 9, MUTED)
        return

    if audio_selected:
        label(draw, (x0 + 18, y0 + 75), "SCRIPT ASSOCIÉ À LA VOIX", 10, SUBTLE, True)
        panel(draw, (x0 + 18, y0 + 92, x1 - 18, y0 + 132), fill=INNER, outline=EDGE, radius=5)
        label(draw, (x0 + 30, y0 + 104), "Tu attends peut-être de te sentir prêt.", 12, TEXT)
        panel(draw, (x0 + 18, y0 + 140, x1 - 18, y0 + 175), fill=INNER, outline=EDGE, radius=5)
        label(draw, (x0 + 30, y0 + 150), "Narration française · Vivienne · source approuvée · 00:59.640", 10, TEXT, True)
        wave_rect = (x0 + 20, y0 + 183, x1 - 20, y0 + 239)
        panel(draw, wave_rect, fill="#171723", outline="#51486C", radius=5)
        draw_waveform(draw, (wave_rect[0] + 10, wave_rect[1] + 9, wave_rect[2] - 10, wave_rect[3] - 9), bars=54 if compact else 100)
        label(draw, (x0 + 20, y0 + 247), "DÉBUT / FIN SOURCE", 9, SUBTLE, True)
        field_y = y0 + 263
        gap = 10
        field_w = (x1 - x0 - 48 - gap) / 2
        for idx, (title, value) in enumerate((("Début source", "00:00.000"), ("Fin source", "00:05.300"))):
            fx = x0 + 20 + idx * (field_w + gap)
            label(draw, (fx, field_y), title, 9, MUTED)
            panel(draw, (fx, field_y + 15, fx + field_w, field_y + 45), fill="#101719", outline=EDGE, radius=4)
            label(draw, (fx + 9, field_y + 23), value, 11, TEXT)
        next_y = field_y + 52
        label(draw, (x0 + 20, next_y), "GAIN", 9, MUTED, True)
        panel(draw, (x0 + 20, next_y + 16, x1 - 20, next_y + 39), fill="#101719", outline=EDGE, radius=4)
        draw.line((x0 + 30, next_y + 27, x0 + (x1 - x0) * 0.62, next_y + 27), fill=ACCENT, width=4)
        draw.ellipse((x0 + (x1 - x0) * 0.62 - 5, next_y + 21, x0 + (x1 - x0) * 0.62 + 5, next_y + 31), fill="#B9F0DF")
        label(draw, (x1 - 69, next_y + 1), "100 %", 10, TEXT)
        buttons_y = y1 - 42
        button(draw, (x0 + 20, buttons_y, x0 + 148, buttons_y + 27), "Remplacer audio", active=True, small=True)
        button(draw, (x0 + 158, buttons_y, x0 + 272, buttons_y + 27), "Détacher", active=False, small=True)
        label(draw, (x0 + 284, buttons_y + 8), "Fondus entrant / sortant : 0,0 s", 9, MUTED)
        return

    label(draw, (x0 + 18, y0 + 75), "TEXTE DU TITRE", 10, SUBTLE, True)
    panel(draw, (x0 + 18, y0 + 94, x1 - 18, y0 + 137), fill="#101719", outline=ACCENT, radius=5)
    label(draw, (x0 + 30, y0 + 106), "LE MOMENT PARFAIT ?", 15 if not compact else 13, TEXT, True)
    label(draw, (x0 + 18, y0 + 149), "SOUS-TITRE / LÉGENDE", 10, SUBTLE, True)
    panel(draw, (x0 + 18, y0 + 168, x1 - 18, y0 + 211), fill="#101719", outline=EDGE, radius=5)
    label(draw, (x0 + 30, y0 + 180), "Et si tu commençais avant de te sentir prêt ?", 11 if not compact else 10, TEXT)
    label(draw, (x0 + 18, y0 + 225), "DURÉE SUR LA SCÈNE", 9, MUTED, True)
    gap = 10
    field_w = (x1 - x0 - 48 - gap) / 2
    for idx, (title, value) in enumerate((("Début", "00:00.000"), ("Fin", "00:05.300"))):
        fx = x0 + 20 + idx * (field_w + gap)
        label(draw, (fx, y0 + 243), title, 9, MUTED)
        panel(draw, (fx, y0 + 258, fx + field_w, y0 + 288), fill="#101719", outline=EDGE, radius=4)
        label(draw, (fx + 9, y0 + 266), value, 11, TEXT)
    if not compact:
        label(draw, (x0 + 18, y0 + 301), "STYLE", 9, MUTED, True)
        button(draw, (x0 + 18, y0 + 318, x0 + 190, y0 + 349), "Titre principal · Impact", active=False, small=True)
        button(draw, (x0 + 200, y0 + 318, x0 + 322, y0 + 349), "Centrer", active=False, small=True)
        label(draw, (x0 + 18, y0 + 364), "Texte et durée liés au même clip de la Composition.", 10, MUTED)
        label(draw, (x0 + 18, y1 - 29), "Sélectionner un clip audio pour régler source, gain et fondus.", 9, SUBTLE)


def timeline(draw: ImageDraw.ImageDraw, rect, audio_selected: bool, compact: bool) -> None:
    x0, y0, x1, y1 = rect
    panel(draw, rect, fill=SURFACE, outline=EDGE)
    label(draw, (x0 + 16, y0 + 11), "TIMELINE DE LA COMPOSITION", 11, "#73D9BE", True)
    label(draw, (x0 + 207, y0 + 11), "00:00.000 — 00:05.300 · playhead partagé", 10, MUTED)
    if not compact:
        button(draw, (x1 - 375, y0 + 7, x1 - 299, y0 + 31), "Sélection", active=True, small=True)
        button(draw, (x1 - 292, y0 + 7, x1 - 235, y0 + 31), "Couper", active=False, small=True)
        button(draw, (x1 - 228, y0 + 7, x1 - 156, y0 + 31), "Annuler", active=False, small=True)
        button(draw, (x1 - 149, y0 + 7, x1 - 78, y0 + 31), "Rétablir", active=False, small=True)
        button(draw, (x1 - 72, y0 + 7, x1 - 12, y0 + 24), "100 %", active=False, small=True)
    ruler_y = y0 + 37 if not compact else y0 + 33
    header_w = 160 if not compact else 112
    timeline_left = x0 + header_w
    time_right = x1 - 12
    lane_top = ruler_y + 24
    track_h = (y1 - lane_top - 13) / 4
    duration = 5.3
    for tick in range(6):
        seconds = min(tick, 5.3)
        x = timeline_left + (seconds / duration) * (time_right - timeline_left)
        draw.line((x, ruler_y, x, y1 - 10), fill="#344447", width=1)
        label(draw, (x + 3, ruler_y + 2), f"00:{int(seconds):02d}" if tick < 5 else "00:05.300", 8 if compact else 9, MUTED)

    tracks = [("V1", "VISUEL"), ("T1", "TEXTE"), ("A1", "VOIX OFF"), ("A2", "EFFETS")]
    for index, (code, name) in enumerate(tracks):
        top = lane_top + index * track_h
        bottom = top + track_h - 1
        draw.rectangle((x0 + 1, top, x1 - 1, bottom), fill="#172124" if index % 2 == 0 else "#1B2628")
        label(draw, (x0 + 13, top + track_h * 0.33), code, 10 if not compact else 9, TEXT, True)
        label(draw, (x0 + 43, top + track_h * 0.33), name, 8 if compact else 9, MUTED, True)
        if index == 0:
            clip = (timeline_left + 3, top + 5, time_right - 2, bottom - 5)
            panel(draw, clip, fill=BLUE, outline="#537790", radius=4)
            label(draw, (clip[0] + 8, clip[1] + 6), "Visuel · scène 01", 10 if not compact else 8, TEXT, True)
        elif index == 1:
            clip = (timeline_left + 3, top + 5, time_right - 2, bottom - 5)
            panel(draw, clip, fill="#204A40", outline=ACCENT if not audio_selected else "#3A655C", radius=4, width=2 if not audio_selected else 1)
            label(draw, (clip[0] + 8, clip[1] + 6), "Titre · LE MOMENT PARFAIT ?", 10 if not compact else 8, TEXT, True)
        elif index == 2:
            clip = (timeline_left + 3, top + 5, time_right - 2, bottom - 5)
            panel(draw, clip, fill=PURPLE, outline="#8F83C1" if audio_selected else "#51486C", radius=4, width=2 if audio_selected else 1)
            wave_bounds = (clip[0] + 12, clip[1] + 4, clip[2] - 12, clip[3] - 4)
            draw_waveform(draw, wave_bounds, color="#C7B9EE", bars=100 if not compact else 52)
            label(draw, (clip[0] + 8, clip[1] + 5), "Voix · narration", 9 if not compact else 7, TEXT, True)
        else:
            marker_x = timeline_left + (0.28 / duration) * (time_right - timeline_left)
            draw.polygon(((marker_x, top + 4), (marker_x - 5, top + 12), (marker_x + 5, top + 12)), fill=ORANGE)
            label(draw, (marker_x + 8, top + 7), "PAPER · 00:00.280", 9 if not compact else 7, "#E3B176", True)
        draw.line((x0, bottom, x1, bottom), fill=EDGE, width=1)

    playhead_x = timeline_left + (2.5 / duration) * (time_right - timeline_left)
    draw.line((playhead_x, ruler_y, playhead_x, y1 - 10), fill=ACCENT, width=2)
    draw.ellipse((playhead_x - 4, ruler_y - 1, playhead_x + 4, ruler_y + 7), fill="#36C5A0")


def make_wide(audio_selected: bool) -> None:
    image = Image.open(WIDE_BASELINE).convert("RGB")
    draw = ImageDraw.Draw(image)
    nav(draw, compact=False)
    draw.rectangle((8, 224, 1912, 1018), fill=CANVAS)
    label(draw, (24, 235), "Texte/Audio · Composition de travail", 20, TEXT, True)
    label(draw, (24, 260), "Scène 01 · Le moment parfait · 00:00.000 — 00:05.300", 11, MUTED)
    badge(draw, 490, 239, "MAQUETTE · PISTES ILLUSTRATIVES")
    button(draw, (1575, 236, 1719, 266), "+ Ajouter texte", active=True)
    button(draw, (1728, 236, 1896, 266), "+ Piste audio", active=False)

    body = (24, 278, 1896, 696)
    left = (24, 278, 280, 696)
    preview = (292, 278, 1100, 696)
    right = (1112, 278, 1896, 696)
    scene_list(draw, left, compact=False)
    panel(draw, preview, fill=SURFACE, outline=EDGE)
    label(draw, (preview[0] + 18, preview[1] + 13), "APERÇU DE LA COMPOSITION", 11, "#73D9BE", True)
    label(draw, (preview[2] - 171, preview[1] + 14), "SCÈNE 01 · 00:02.500", 9, MUTED)
    draw_preview(image, (preview[0] + 18, preview[1] + 38, preview[2] - 18, preview[3] - 12), compact=False)
    inspector(draw, right, audio_selected=audio_selected, compact=False)
    timeline(draw, (24, 708, 1896, 1010), audio_selected=audio_selected, compact=False)
    image.save(OUTPUTS[(False, audio_selected)], optimize=True)


def make_compact(audio_selected: bool) -> None:
    image = Image.open(COMPACT_BASELINE).convert("RGB")
    draw = ImageDraw.Draw(image)
    # Keep the captured native shell, but replace its empty diagnostic project label
    # with the real project shown in the user-provided baseline.
    panel(draw, (171, 102, 431, 132), fill="#3A3A3A", outline="#3A3A3A", radius=4)
    label(draw, (183, 108), "Une minute pour commencer", 11, "#D1D7D5")
    nav(draw, compact=True)
    draw.rectangle((8, 258, 972, 778), fill=CANVAS)
    label(draw, (18, 262), "Texte/Audio · Scène 01", 16, TEXT, True)
    badge(draw, 510, 261, "MAQUETTE · PISTES ILLUSTRATIVES")
    panel(draw, (18, 288, 471, 317), fill="#171F21", outline=EDGE, radius=5)
    label(draw, (29, 296), "01 · Le moment parfait · 00:00–00:05.300  ▾", 10, TEXT)
    button(draw, (728, 289, 840, 316), "+ Texte", active=True, small=True)
    button(draw, (848, 289, 962, 316), "+ Audio", active=False, small=True)

    preview = (18, 327, 246, 512)
    inspector_rect = (258, 327, 962, 512)
    panel(draw, preview, fill=SURFACE, outline=EDGE)
    label(draw, (preview[0] + 12, preview[1] + 9), "APERÇU · 00:02.500", 9, "#73D9BE", True)
    draw_preview(image, (preview[0] + 10, preview[1] + 25, preview[2] - 10, preview[3] - 6), compact=True)
    inspector(draw, inspector_rect, audio_selected=audio_selected, compact=True)
    timeline(draw, (18, 522, 962, 770), audio_selected=audio_selected, compact=True)
    image.save(OUTPUTS[(True, audio_selected)], optimize=True)


if __name__ == "__main__":
    make_wide(audio_selected=False)
    make_wide(audio_selected=True)
    make_compact(audio_selected=False)
    make_compact(audio_selected=True)
