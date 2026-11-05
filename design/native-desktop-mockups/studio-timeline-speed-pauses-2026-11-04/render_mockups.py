from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
BASELINE = ROOT / "baseline" / "timeline-live.png"
COMPACT_BASELINE = ROOT / "baseline" / "timeline-compact-diagnostic.png"
OUT = ROOT / "mockup"
FONT_REGULAR = Path("C:/Windows/Fonts/segoeui.ttf")
FONT_BOLD = Path("C:/Windows/Fonts/seguisb.ttf")

BG = (27, 28, 33)
HEADER = (34, 35, 42)
CARD = (37, 38, 45)
TEXT = (224, 226, 232)
MUTED = (151, 154, 164)
ACCENT = (0, 213, 225)
ORANGE = (237, 125, 78)
GREEN = (71, 193, 148)
LINE = (62, 64, 74)


def font(size, bold=False):
    source = FONT_BOLD if bold else FONT_REGULAR
    return ImageFont.truetype(str(source), size)


def rounded(draw, box, fill, outline=None, radius=8, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def panel_base(image, selected_kind, selected_name):
    draw = ImageDraw.Draw(image, "RGBA")
    x0, y0, x1, y1 = 1460, 161, 1905, 625
    draw.rectangle((x0, y0, x1, y1), fill=BG)
    draw.rectangle((x0, y0, x1, 204), fill=HEADER)
    draw.line((x0, 204, x1, 204), fill=LINE, width=1)
    draw.text((x0 + 18, y0 + 12), "Inspecteur", font=font(16, True), fill=TEXT)
    draw.text((x0 + 18, y0 + 54), selected_kind.upper(), font=font(11, True), fill=ACCENT)
    draw.text((x0 + 18, y0 + 75), selected_name, font=font(15, True), fill=TEXT)
    draw.text((x0 + 18, y0 + 98), "Élément sélectionné dans la timeline", font=font(11), fill=MUTED)
    draw.line((x0 + 18, y0 + 124, x1 - 18, y0 + 124), fill=LINE, width=1)
    draw.text((x0 + 18, y0 + 137), "PROPOSITION · DONNÉES D’EXEMPLE", font=font(10, True), fill=ORANGE)
    return draw, (x0, y0, x1, y1)


def draw_speed():
    image = Image.open(BASELINE).convert("RGB")
    draw, panel = panel_base(image, "Vidéo", "Extrait Mirinda.mp4")
    x0, y0, x1, _ = panel
    top = y0 + 162

    rounded(draw, (x0 + 14, top, x1 - 14, top + 176), CARD, LINE)
    draw.text((x0 + 28, top + 14), "LECTURE VIDÉO", font=font(11, True), fill=ACCENT)
    draw.text((x0 + 28, top + 45), "Vitesse", font=font(13), fill=MUTED)
    rounded(draw, (x1 - 137, top + 36, x1 - 29, top + 68), (24, 25, 30), LINE, radius=5)
    draw.text((x1 - 112, top + 43), "1,00×", font=font(16, True), fill=TEXT)
    draw.text((x0 + 28, top + 81), "0,5×", font=font(12), fill=MUTED)
    rounded(draw, (x0 + 78, top + 75, x0 + 134, top + 103), (24, 83, 89), ACCENT, radius=5)
    draw.text((x0 + 93, top + 81), "1×", font=font(12, True), fill=ACCENT)
    draw.text((x0 + 150, top + 81), "1,5×", font=font(12), fill=MUTED)
    draw.text((x0 + 210, top + 81), "2×", font=font(12), fill=MUTED)
    draw.text((x0 + 28, top + 119), "Durée sur la timeline", font=font(12), fill=MUTED)
    draw.text((x1 - 130, top + 119), "31,8 s", font=font(13, True), fill=TEXT)
    draw.text((x0 + 28, top + 145), "Le son intégré suit la vitesse; la piste voix reste indépendante.", font=font(10), fill=MUTED)
    draw.text((x0 + 28, top + 160), "Préréglages immédiats · saisie validée à la sortie du champ", font=font(9), fill=MUTED)

    rounded(draw, (x0 + 14, top + 188, x1 - 14, top + 271), CARD, LINE)
    draw.text((x0 + 28, top + 200), "PAUSES DU CLIP", font=font(11, True), fill=ACCENT)
    draw.text((x0 + 28, top + 226), "Analyser le son de cette vidéo", font=font(12), fill=TEXT)
    rounded(draw, (x1 - 181, top + 239, x1 - 29, top + 266), (24, 25, 30), ACCENT, radius=5)
    draw.text((x1 - 166, top + 245), "Analyser les pauses", font=font(11, True), fill=ACCENT)
    image.save(OUT / "timeline-video-speed.png")


def draw_pause_review():
    image = Image.open(BASELINE).convert("RGB")
    draw, panel = panel_base(image, "Audio", "exp_mirinda.mp3")
    x0, y0, x1, _ = panel
    top = y0 + 146

    rounded(draw, (x0 + 14, top, x1 - 14, top + 47), CARD, LINE)
    draw.text((x0 + 28, top + 10), "RÉGLAGES", font=font(10, True), fill=ACCENT)
    draw.text((x0 + 28, top + 28), "−36 dB  ·  pause ≥ 0,60 s  ·  garder 0,12 s aux bords", font=font(10), fill=TEXT)

    rounded(draw, (x0 + 14, top + 56, x1 - 14, top + 252), CARD, LINE)
    draw.text((x0 + 28, top + 65), "REVUE DES PAUSES", font=font(11, True), fill=ACCENT)
    draw.text((x0 + 28, top + 86), "6 plages · 8,3 s à retirer · exemple synthétique", font=font(10, True), fill=TEXT)
    draw.text((x0 + 28, top + 103), "Tout cocher · Tout décocher", font=font(9, True), fill=ACCENT)
    draw.text((x0 + 196, top + 103), "Cliquer une plage pour l’écouter", font=font(9), fill=MUTED)
    rows = [
        ("✓", "00:04,20 – 00:05,32", "1,12 s"),
        ("✓", "00:11,30 – 00:12,00", "0,70 s"),
        ("✓", "00:25,50 – 00:27,10", "1,60 s"),
        ("✓", "00:34,10 – 00:35,30", "1,20 s"),
        ("✓", "00:48,80 – 00:50,50", "1,70 s"),
        ("✓", "01:08,00 – 01:10,00", "2,00 s"),
    ]
    for index, (mark, span, duration) in enumerate(rows):
        y = top + 124 + index * 18
        draw.text((x0 + 28, y), mark, font=font(13, True), fill=GREEN)
        draw.text((x0 + 50, y), span, font=font(10), fill=TEXT)
        draw.text((x1 - 91, y), duration, font=font(10), fill=MUTED)
    draw.text((x0 + 28, top + 259), "Le ripple recale ou coupe aussi les autres pistes à ces instants.", font=font(9), fill=ORANGE)
    rounded(draw, (x0 + 14, top + 280, x1 - 14, top + 312), (24, 25, 30), ACCENT, radius=5)
    draw.text((x0 + 127, top + 289), "Appliquer 6 coupes", font=font(12, True), fill=ACCENT)

    # Illustrative cut ranges over the selected audio waveform.
    waveform = (184, 893, 1904, 973)
    duration = 80.72
    candidates = [(4.2, 5.32), (11.3, 12.0), (25.5, 27.1), (34.1, 35.3), (48.8, 50.5), (68.0, 70.0)]
    for start, end in candidates:
        left = waveform[0] + int((start / duration) * (waveform[2] - waveform[0]))
        right = waveform[0] + int((end / duration) * (waveform[2] - waveform[0]))
        draw.rectangle((left, waveform[1], right, waveform[3]), fill=(237, 125, 78, 88), outline=ORANGE, width=2)
    image.save(OUT / "timeline-audio-pause-review.png")


def draw_analysis_cancelling():
    image = Image.open(BASELINE).convert("RGB")
    draw, panel = panel_base(image, "Audio", "exp_mirinda.mp3")
    x0, y0, x1, _ = panel
    top = y0 + 146
    rounded(draw, (x0 + 14, top, x1 - 14, top + 132), CARD, LINE)
    draw.text((x0 + 28, top + 14), "PAUSES DU CLIP", font=font(11, True), fill=ACCENT)
    draw.text((x0 + 28, top + 44), "Analyse locale en cours…", font=font(12, True), fill=TEXT)
    draw.text((x0 + 28, top + 69), "Vérification de la source et analyse du son", font=font(10), fill=MUTED)
    rounded(draw, (x1 - 126, top + 94, x1 - 28, top + 121), (24, 25, 30), LINE, radius=5)
    draw.text((x1 - 104, top + 100), "Annuler", font=font(11, True), fill=TEXT)
    draw.text((x0 + 28, top + 101), "Arrête FFmpeg et la vérification locale", font=font(9), fill=MUTED)
    image.save(OUT / "timeline-pause-analysis-cancelling.png")


def draw_full_clip_confirmation():
    image = Image.open(BASELINE).convert("RGB")
    draw, panel = panel_base(image, "Audio", "exp_mirinda.mp3")
    x0, y0, x1, _ = panel
    top = y0 + 146
    rounded(draw, (x0 + 14, top, x1 - 14, top + 160), CARD, LINE)
    draw.text((x0 + 28, top + 14), "REVUE DES PAUSES", font=font(11, True), fill=ACCENT)
    draw.text((x0 + 28, top + 40), "Les plages cochées retireraient tout le clip.", font=font(11, True), fill=ORANGE)
    draw.rectangle((x0 + 28, top + 67, x0 + 42, top + 81), outline=MUTED, width=1)
    draw.text((x0 + 52, top + 65), "Confirmer le retrait complet du clip", font=font(10), fill=TEXT)
    draw.text((x0 + 28, top + 97), "Les coupes ripple décalent les autres pistes.", font=font(9), fill=MUTED)
    rounded(draw, (x0 + 16, top + 122, x1 - 16, top + 152), (24, 25, 30), LINE, radius=5)
    draw.text((x0 + 124, top + 130), "Appliquer les coupes", font=font(11, True), fill=MUTED)
    draw.text((x0 + 28, top + 164), "Action indisponible avant confirmation", font=font(9), fill=ORANGE)
    image.save(OUT / "timeline-full-clip-confirmation.png")


def draw_compact_pause_review():
    image = Image.open(COMPACT_BASELINE).convert("RGB")
    draw = ImageDraw.Draw(image, "RGBA")
    x0, y0, x1, y1 = 276, 201, 968, 486
    draw.rectangle((x0, y0, x1, y1), fill=BG)
    draw.rectangle((x0, y0, x1, y0 + 38), fill=HEADER)
    draw.line((x0, y0 + 38, x1, y0 + 38), fill=LINE, width=1)
    draw.text((x0 + 16, y0 + 10), "Inspecteur · Audio · exp_mirinda.mp3", font=font(13, True), fill=TEXT)
    draw.text((x0 + 16, y0 + 49), "PAUSES DU CLIP", font=font(11, True), fill=ACCENT)
    draw.text((x0 + 16, y0 + 70), "−36 dB · minimum 0,60 s · bord 0,12 s", font=font(12), fill=MUTED)

    rounded(draw, (x0 + 16, y0 + 100, x1 - 28, y0 + 220), CARD, LINE)
    draw.text((x0 + 30, y0 + 112), "6 pauses détectées · 8,3 s à retirer", font=font(13, True), fill=TEXT)
    draw.text((x0 + 30, y0 + 134), "Tout cocher · Tout décocher", font=font(10, True), fill=ACCENT)
    draw.text((x0 + 30, y0 + 156), "▶ 00:04,20–00:05,32     1,12 s", font=font(11), fill=TEXT)
    draw.text((x0 + 30, y0 + 178), "▶ 00:11,30–00:12,00     0,70 s", font=font(11), fill=TEXT)
    draw.text((x0 + 30, y0 + 200), "+ 4 plages · défiler pour les revoir", font=font(10), fill=MUTED)
    draw.rectangle((x1 - 25, y0 + 107, x1 - 21, y0 + 214), fill=LINE)
    rounded(draw, (x1 - 26, y0 + 108, x1 - 20, y0 + 172), (129, 132, 144), radius=3)

    draw.text((x0 + 16, y0 + 231), "L’action apparaît après la liste complète.", font=font(10), fill=ORANGE)
    draw.text((x1 - 142, y0 + 11), "EXEMPLE", font=font(10, True), fill=ORANGE)
    image.save(OUT / "timeline-compact-pause-review.png")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    draw_speed()
    draw_pause_review()
    draw_compact_pause_review()
    draw_analysis_cancelling()
    draw_full_clip_confirmation()


if __name__ == "__main__":
    main()
