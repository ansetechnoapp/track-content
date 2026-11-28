"""Maquettes deterministes — Chassis unique de timeline pour toutes les vues du Studio.

Reproduit les jetons exacts de `editing_studio_theme.rs` pour 1920 x 1028 points egui
(DPI 100 %) et genere :
1. proposal-unified-timeline-chassis-anatomy.png (anatomie comparee du chassis unique)
2. proposal-texte-unified-1920x1028.png (vue Texte unifiee)
3. proposal-audio-unified-1920x1028.png (vue Audio unifiee)
4. proposal-visuels-unified-1920x1028.png (vue Visuels unifiee, sans PiP/Lire redondants)
5. comparison-before-after-3-views.png (comparaison directe avant/apres avec les 3 captures utilisateur)
"""

from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

OUT_DIR = Path(
    r"C:\Users\kevin\Allproject\track_content\design\native-desktop-mockups\studio-unified-timeline-chassis-2026-11-28"
)
USER_CAPTURES = Path(
    r"C:\Users\kevin\.gemini\antigravity\brain\f5c32b54-fc19-46d8-af42-fbafa55d2f68\.user_uploaded"
)

CAP_VISUELS = USER_CAPTURES / "media_1795844845400_ec9bc405.jpg"
CAP_AUDIO = USER_CAPTURES / "media_1795844861543_1947d7b4.jpg"
CAP_TEXTE = USER_CAPTURES / "media_1795844877906_8d462ef1.jpg"

APP_BG = (17, 19, 21)
SIDEBAR_BG = (20, 22, 24)
STRIP = (25, 28, 32)
PANEL = (27, 30, 34)
PANEL_HEADER = STRIP
PANEL_RAISED = (35, 39, 44)
CANVAS = (32, 36, 40)
PLAYER_BG = (0, 0, 0)
GUTTER = (32, 36, 40)
ROW_SELECTED = (20, 57, 61)
SEPARATOR = (54, 60, 67)
HOVER = (42, 47, 53)
INPUT_BG = (17, 19, 21)
ACCENT = (8, 194, 205)
ON_ACCENT = (6, 40, 43)
TEXT = (229, 233, 237)
TEXT_MUTED = (160, 169, 178)
TEXT_DISABLED = (115, 125, 134)
TEXT_ICON = (201, 201, 201)
GRID = (42, 47, 53)
PLAYHEAD_HANDLE = (255, 255, 255)
STATUS_SUCCESS = (133, 220, 170)
WARNING = (212, 165, 80)

CLIP_IMAGE_BODY = (58, 47, 77)
CLIP_IMAGE_HEAD = (155, 132, 214)
CLIP_TEXT_BODY = (33, 59, 49)
CLIP_TEXT_HEAD = (79, 191, 143)
CLIP_AUDIO_BODY = (38, 58, 72)
CLIP_AUDIO_HEAD = (91, 135, 168)

AUDIO_VOICE_ACCENT = (80, 200, 180)
AUDIO_MUSIC_ACCENT = (140, 120, 220)
AUDIO_EFFECT_ACCENT = (220, 160, 60)
AUDIO_VOICE_BODY = (31, 46, 43)
AUDIO_VOICE_WAVE = (110, 231, 210)

FONT_REG = "C:/Windows/Fonts/segoeui.ttf"
FONT_BOLD = "C:/Windows/Fonts/segoeuib.ttf"
FONT_MONO = "C:/Windows/Fonts/consola.ttf"

UNIFIED_HEADER_WIDTH = 220
CHRONOLOGY_BAR_HEIGHT = 28
TOOLBAR_HEIGHT = 32
RULER_HEIGHT = 24


def fnt(size, bold=False, mono=False):
    path = FONT_MONO if mono else (FONT_BOLD if bold else FONT_REG)
    return ImageFont.truetype(path, size)


def draw_chevron_down(draw, cx, cy, color):
    draw.polygon([(cx - 4, cy - 2), (cx + 4, cy - 2), (cx, cy + 3)], fill=color)


def draw_chevron_right(draw, cx, cy, color):
    draw.polygon([(cx - 2, cy - 4), (cx + 3, cy), (cx - 2, cy + 4)], fill=color)


def draw_pin_icon(draw, cx, cy, color):
    draw.line([(cx - 3, cy - 4), (cx + 3, cy - 4)], fill=color, width=1)
    draw.line([(cx - 2, cy - 3), (cx + 2, cy + 1)], fill=color, width=1)
    draw.line([(cx, cy), (cx - 2, cy + 4)], fill=color, width=1)


def draw_lock_icon(draw, cx, cy, color):
    draw.rectangle([cx - 4, cy - 1, cx + 4, cy + 5], outline=color, width=1)
    draw.arc([cx - 3, cy - 5, cx + 3, cy + 1], start=180, end=0, fill=color, width=1)


def draw_transport_icons(draw, cx, cy, color):
    # Prev
    draw.line([(cx - 48, cy - 4), (cx - 48, cy + 4)], fill=color, width=2)
    draw.polygon([(cx - 40, cy - 4), (cx - 40, cy + 4), (cx - 47, cy)], fill=color)
    # Play
    draw.polygon([(cx - 14, cy - 5), (cx - 14, cy + 5), (cx - 5, cy)], fill=color)
    # Next
    draw.polygon([(cx + 14, cy - 4), (cx + 14, cy + 4), (cx + 21, cy)], fill=color)
    draw.line([(cx + 22, cy - 4), (cx + 22, cy + 4)], fill=color, width=2)
    # Stop
    draw.rectangle([cx + 42, cy - 4, cx + 50, cy + 4], fill=color)


def draw_studio_shell(img, active_view_label, w=1920, h=1028):
    draw = ImageDraw.Draw(img)
    draw.rectangle([0, 0, w, h], fill=APP_BG)

    tb_h = 36
    draw.rectangle([0, 0, w, tb_h], fill=STRIP)
    draw.line([(0, tb_h), (w, tb_h)], fill=SEPARATOR, width=1)
    draw.text((14, tb_h // 2), "Menu", font=fnt(12), fill=TEXT_MUTED, anchor="lm")
    draw.rounded_rectangle([420, 5, 830, 31], radius=5, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.text(
        (434, tb_h // 2),
        "L'énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile",
        font=fnt(12, bold=True),
        fill=TEXT,
        anchor="lm",
    )
    draw_chevron_down(draw, 814, tb_h // 2, TEXT_MUTED)
    draw.text((1300, tb_h // 2), "● Copilote 17", font=fnt(11), fill=TEXT_MUTED, anchor="lm")
    draw.text((1410, tb_h // 2), "● Enregistré", font=fnt(11), fill=STATUS_SUCCESS, anchor="lm")
    draw.rounded_rectangle([1510, 5, 1656, 31], radius=5, fill=ACCENT)
    draw.text((1583, tb_h // 2), "Exporter la timeline", font=fnt(11, bold=True), fill=ON_ACCENT, anchor="mm")

    sb_w = 205
    draw.rectangle([0, tb_h + 1, sb_w, h], fill=SIDEBAR_BG)
    draw.line([(sb_w, tb_h + 1), (sb_w, h)], fill=SEPARATOR, width=1)

    draw.text((14, 54), "Track Content", font=fnt(13, bold=True), fill=TEXT, anchor="lm")
    draw.rounded_rectangle([12, 74, sb_w - 12, 102], radius=5, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.text((sb_w // 2, 88), "+ Nouveau projet / montage", font=fnt(11), fill=TEXT, anchor="mm")

    for idx in range(3):
        cx0 = 14 + idx * 61
        draw.rounded_rectangle([cx0, 112, cx0 + 54, 136], radius=5, fill=PANEL_RAISED, outline=SEPARATOR)

    draw.text((14, 158), "VUES DU STUDIO", font=fnt(10, bold=True), fill=TEXT_DISABLED, anchor="lm")
    views = [
        "Montage vidéo",
        "Comparaison",
        "Timeline",
        "Texte",
        "Audio",
        "Visuels",
        "Rythme",
        "Code & Artefacts",
        "Frame sélectionnée",
        "Lecteur vidéo",
    ]
    y = 180
    for v in views:
        is_active = v == active_view_label
        if is_active:
            draw.rounded_rectangle([8, y - 12, sb_w - 8, y + 12], radius=5, fill=ROW_SELECTED, outline=ACCENT)
        draw.text((28, y), v, font=fnt(12, bold=is_active), fill=TEXT if is_active else TEXT_MUTED, anchor="lm")
        y += 28

    draw_chevron_down(draw, 18, y + 16, TEXT_MUTED)
    draw.text((28, y + 16), "Projets", font=fnt(11, bold=True), fill=TEXT_MUTED, anchor="lm")
    draw.text((155, y + 16), "15 projets", font=fnt(10), fill=TEXT_DISABLED, anchor="lm")
    draw.rounded_rectangle([8, h - 38, sb_w - 8, h - 10], radius=5, fill=ROW_SELECTED, outline=ACCENT)
    draw.text((20, h - 24), "● 00000016 L'énigme de...", font=fnt(11, bold=True), fill=TEXT, anchor="lm")

    return (sb_w + 1, tb_h + 1, w, h)


def draw_top_workspace_placeholder(img, area, mode):
    x0, y0, x1, y1 = area
    draw = ImageDraw.Draw(img)
    pad = 8
    w = x1 - x0

    if mode == "texte":
        left_w = int(w * 0.31)
        right_w = int(w * 0.29)
        mid_w = w - left_w - right_w - 4 * pad
        r_left = (x0 + pad, y0 + pad, x0 + pad + left_w, y1 - pad)
        r_mid = (r_left[2] + pad, y0 + pad, r_left[2] + pad + mid_w, y1 - pad)
        r_right = (r_mid[2] + pad, y0 + pad, x1 - pad, y1 - pad)

        for r in (r_left, r_mid, r_right):
            draw.rounded_rectangle(r, radius=6, fill=PANEL, outline=SEPARATOR)

        tabs = ["Script", "Texte", "Sous-titres", "Skills", "Bibliothèque"]
        tx = r_left[0] + 12
        for i, t in enumerate(tabs):
            col = ACCENT if i == 0 else TEXT_MUTED
            draw.text((tx, r_left[1] + 18), t, font=fnt(12, bold=(i == 0)), fill=col, anchor="lm")
            if i == 0:
                tw = int(draw.textlength(t, font=fnt(12, bold=True)))
                draw.line([(tx, r_left[1] + 30), (tx + tw, r_left[1] + 30)], fill=ACCENT, width=2)
            tx += int(draw.textlength(t, font=fnt(12))) + 20
        draw.line([(r_left[0], r_left[1] + 34), (r_left[2], r_left[1] + 34)], fill=SEPARATOR)
        draw.rounded_rectangle([r_left[0] + 12, r_left[1] + 74, r_left[2] - 12, r_left[1] + 300], radius=5, fill=INPUT_BG, outline=SEPARATOR)
        draw.text((r_left[0] + 22, r_left[1] + 92), "5 septembre 2012. Haute-Savoie. Au bout de la route...", font=fnt(11), fill=TEXT, anchor="lm")
        draw.text((r_left[0] + 22, r_left[1] + 114), "forestière de la Combe d'Ire, au-dessus du lac d'Annecy...", font=fnt(11), fill=TEXT_MUTED, anchor="lm")
        draw.text((r_left[0] + 14, r_left[1] + 332), "Revue des repères temporels", font=fnt(12, bold=True), fill=TEXT, anchor="lm")
        draw.text((r_left[2] - 14, r_left[1] + 332), "52 repères", font=fnt(11), fill=ACCENT, anchor="rm")

        draw.text((r_mid[0] + 12, r_mid[1] + 18), "Lecteur · Chronologie 01", font=fnt(12), fill=TEXT_MUTED, anchor="lm")
        draw.rectangle([r_mid[0] + 12, r_mid[1] + 100, r_mid[2] - 12, r_mid[3] - 84], fill=PLAYER_BG)
        draw_transport_icons(draw, (r_mid[0] + r_mid[2]) // 2, r_mid[3] - 28, TEXT)
        draw.text((r_mid[0] + 14, r_mid[3] - 28), "00:00.000 / 15:42.969", font=fnt(11, mono=True), fill=ACCENT, anchor="lm")

        draw.text((r_right[0] + 12, r_right[1] + 18), "INSPECTEUR", font=fnt(12, bold=True), fill=TEXT_MUTED, anchor="lm")
        draw_chevron_down(draw, r_right[0] + 20, r_right[1] + 52, TEXT)
        draw.text((r_right[0] + 30, r_right[1] + 52), "Système créatif", font=fnt(12, bold=True), fill=TEXT, anchor="lm")
        draw.rounded_rectangle([r_right[0] + 18, r_right[1] + 72, r_right[0] + 170, r_right[1] + 98], radius=5, fill=PANEL_RAISED, outline=SEPARATOR)
        draw.text((r_right[0] + 94, r_right[1] + 85), "Actualiser les partitions", font=fnt(11), fill=TEXT, anchor="mm")

    elif mode == "audio":
        left_w = int(w * 0.31)
        right_w = int(w * 0.28)
        mid_w = w - left_w - right_w - 4 * pad
        r_left = (x0 + pad, y0 + pad, x0 + pad + left_w, y1 - pad)
        r_mid = (r_left[2] + pad, y0 + pad, r_left[2] + pad + mid_w, y1 - pad)
        r_right = (r_mid[2] + pad, y0 + pad, x1 - pad, y1 - pad)

        for r in (r_left, r_mid, r_right):
            draw.rounded_rectangle(r, radius=6, fill=PANEL, outline=SEPARATOR)

        tabs = ["Sources", "Audacity", "Repères", "Skills", "Bibliothèque", "Voix"]
        tx = r_left[0] + 12
        for i, t in enumerate(tabs):
            col = ACCENT if i == 0 else TEXT_MUTED
            draw.text((tx, r_left[1] + 18), t, font=fnt(12, bold=(i == 0)), fill=col, anchor="lm")
            if i == 0:
                tw = int(draw.textlength(t, font=fnt(12, bold=True)))
                draw.line([(tx, r_left[1] + 30), (tx + tw, r_left[1] + 30)], fill=ACCENT, width=2)
            tx += int(draw.textlength(t, font=fnt(12))) + 18
        draw.line([(r_left[0], r_left[1] + 34), (r_left[2], r_left[1] + 34)], fill=SEPARATOR)
        draw.rounded_rectangle([r_left[0] + 12, r_left[1] + 150, r_left[2] - 12, r_left[1] + 190], radius=5, fill=PANEL_RAISED, outline=SEPARATOR)
        draw.text((r_left[0] + 24, r_left[1] + 170), "Voix off · narration-v2-duo.mp3   943.0s · 0.0 dB", font=fnt(11), fill=STATUS_SUCCESS, anchor="lm")

        draw.text((r_mid[0] + 12, r_mid[1] + 18), "Lecteur · Chronologie 01", font=fnt(12), fill=TEXT_MUTED, anchor="lm")
        draw.rectangle([r_mid[0] + 12, r_mid[1] + 100, r_mid[2] - 12, r_mid[3] - 84], fill=PLAYER_BG)
        draw_transport_icons(draw, (r_mid[0] + r_mid[2]) // 2, r_mid[3] - 28, TEXT)
        draw.text((r_mid[0] + 14, r_mid[3] - 28), "00:00.000 / 15:42.969", font=fnt(11, mono=True), fill=ACCENT, anchor="lm")

        draw_chevron_down(draw, r_right[0] + 18, r_right[1] + 18, TEXT)
        draw.text((r_right[0] + 28, r_right[1] + 18), "Console & Mesures (Bus Audio)", font=fnt(12, bold=True), fill=TEXT, anchor="lm")
        for idx, ch in enumerate(["Voix", "Musique", "Effets", "Master"]):
            bx = r_right[0] + 24 + idx * 54
            draw.rectangle([bx, r_right[1] + 54, bx + 16, r_right[1] + 148], fill=INPUT_BG, outline=SEPARATOR)
            draw.rectangle([bx + 2, r_right[1] + 74, bx + 14, r_right[1] + 146], fill=ACCENT)
            draw.text((bx + 8, r_right[1] + 44), ch, font=fnt(10), fill=TEXT_MUTED, anchor="mm")
        draw.text((r_right[0] + 260, r_right[1] + 44), "MESURES & ÉCOUTE", font=fnt(10, bold=True), fill=TEXT_MUTED, anchor="lm")
        draw.text((r_right[0] + 260, r_right[1] + 140), "Cible  -14 LUFS", font=fnt(11), fill=TEXT, anchor="lm")

    elif mode == "visuels":
        right_w = 390
        r_left = (x0 + pad, y0 + pad, x1 - right_w - 2 * pad, y1 - pad)
        r_right = (r_left[2] + pad, y0 + pad, x1 - pad, y1 - pad)
        draw.rounded_rectangle(r_left, radius=6, fill=PANEL, outline=SEPARATOR)
        draw.rounded_rectangle(r_right, radius=6, fill=PANEL, outline=SEPARATOR)

        tabs = ["Visuels", "Script & Passages", "Skills"]
        tx = r_left[0] + 14
        for i, t in enumerate(tabs):
            col = ACCENT if i == 0 else TEXT_MUTED
            draw.text((tx, r_left[1] + 18), t, font=fnt(12, bold=(i == 0)), fill=col, anchor="lm")
            if i == 0:
                tw = int(draw.textlength(t, font=fnt(12, bold=True)))
                draw.line([(tx, r_left[1] + 30), (tx + tw, r_left[1] + 30)], fill=ACCENT, width=2)
            tx += int(draw.textlength(t, font=fnt(12))) + 24
        draw.line([(r_left[0], r_left[1] + 34), (r_left[2], r_left[1] + 34)], fill=SEPARATOR)
        draw.text((r_left[0] + 16, r_left[1] + 54), "Galerie visuelle  25 propositions", font=fnt(13, bold=True), fill=TEXT, anchor="lm")

        cw = (r_left[2] - r_left[0] - 48) // 2
        ch = 175
        cards = [
            "Parking du Martinet — photo actuelle (2026)",
            "Route de la Combe d'Ire — photo actuelle (2021)",
            "Lac d'Annecy — vue aérienne Pexels",
            "Cycliste générique en forêt — B-roll Pexels",
        ]
        for idx, title in enumerate(cards):
            col_i = idx % 2
            row_i = idx // 2
            cx0 = r_left[0] + 16 + col_i * (cw + 16)
            cy0 = r_left[1] + 80 + row_i * (ch + 14)
            draw.rounded_rectangle([cx0, cy0, cx0 + cw, cy0 + ch], radius=6, fill=(19, 44, 50) if idx != 2 else (45, 68, 82), outline=ACCENT if idx == 0 else SEPARATOR)
            draw.text((cx0 + 10, cy0 + ch - 18), title, font=fnt(11), fill=TEXT, anchor="lm")

        draw.text((r_right[0] + 12, r_right[1] + 18), "Chronologie 01   1920 × 1080   16:9", font=fnt(11), fill=TEXT_MUTED, anchor="lm")
        draw.rectangle([r_right[0] + 12, r_right[1] + 40, r_right[2] - 12, r_right[1] + 210], fill=PLAYER_BG)
        draw_transport_icons(draw, r_right[0] + 110, r_right[1] + 232, TEXT)
        draw.text((r_right[2] - 16, r_right[1] + 232), "00:00.000 / 15:42.969", font=fnt(11, mono=True), fill=ACCENT, anchor="rm")
        draw.line([(r_right[0] + 12, r_right[1] + 254), (r_right[2] - 12, r_right[1] + 254)], fill=SEPARATOR)
        draw.text((r_right[0] + 14, r_right[1] + 276), "Détails du visuel", font=fnt(13, bold=True), fill=TEXT, anchor="lm")
        draw.text((r_right[0] + 14, r_right[1] + 302), "Parking du Martinet — photo actuelle (2026)", font=fnt(11), fill=TEXT_MUTED, anchor="lm")
        draw.rounded_rectangle([r_right[0] + 14, r_right[1] + 328, r_right[2] - 14, r_right[1] + 356], radius=5, fill=ROW_SELECTED, outline=ACCENT)
        draw.text(((r_right[0] + r_right[2]) // 2, r_right[1] + 342), "Placer sur la timeline (Visuels - Recherche)", font=fnt(11, bold=True), fill=ACCENT, anchor="mm")


def draw_icon_glyph(draw, cx, cy, kind, color):
    if kind == "plus":
        draw.line([(cx - 5, cy), (cx + 5, cy)], fill=color, width=2)
        draw.line([(cx, cy - 5), (cx, cy + 5)], fill=color, width=2)
    elif kind == "pointer":
        draw.polygon([(cx - 4, cy - 6), (cx - 4, cy + 5), (cx - 1, cy + 2), (cx + 3, cy + 6), (cx + 5, cy + 5), (cx + 1, cy + 1), (cx + 5, cy + 1)], fill=color)
    elif kind == "undo":
        draw.arc([cx - 5, cy - 4, cx + 5, cy + 5], start=210, end=20, fill=color, width=2)
        draw.polygon([(cx - 6, cy - 2), (cx - 2, cy - 5), (cx - 2, cy)], fill=color)
    elif kind == "redo":
        draw.arc([cx - 5, cy - 4, cx + 5, cy + 5], start=160, end=330, fill=color, width=2)
        draw.polygon([(cx + 6, cy - 2), (cx + 2, cy - 5), (cx + 2, cy)], fill=color)
    elif kind == "split":
        draw.line([(cx, cy - 6), (cx, cy + 6)], fill=color, width=2)
        draw.rectangle([cx - 5, cy - 3, cx - 2, cy + 3], outline=color, width=1)
        draw.rectangle([cx + 2, cy - 3, cx + 5, cy + 3], outline=color, width=1)
    elif kind == "del_left":
        draw.line([(cx + 3, cy - 5), (cx + 3, cy + 5)], fill=color, width=2)
        draw.polygon([(cx - 5, cy), (cx + 1, cy - 4), (cx + 1, cy + 4)], fill=color)
    elif kind == "del_right":
        draw.line([(cx - 3, cy - 5), (cx - 3, cy + 5)], fill=color, width=2)
        draw.polygon([(cx + 5, cy), (cx - 1, cy - 4), (cx - 1, cy + 4)], fill=color)
    elif kind == "trash":
        draw.rectangle([cx - 4, cy - 3, cx + 4, cy + 5], outline=color, width=1)
        draw.line([(cx - 5, cy - 5), (cx + 5, cy - 5)], fill=color, width=1)
    elif kind == "marker":
        draw.polygon([(cx - 4, cy - 5), (cx + 4, cy - 5), (cx + 4, cy + 1), (cx, cy + 6), (cx - 4, cy + 1)], outline=color, width=1)
    elif kind == "ripple":
        draw.line([(cx - 5, cy), (cx + 5, cy)], fill=color, width=1)
        draw.polygon([(cx - 5, cy), (cx - 2, cy - 3), (cx - 2, cy + 3)], fill=color)
        draw.polygon([(cx + 5, cy), (cx + 2, cy - 3), (cx + 2, cy + 3)], fill=color)
    elif kind == "magnet":
        draw.arc([cx - 4, cy - 4, cx + 4, cy + 4], start=0, end=180, fill=color, width=2)
        draw.line([(cx - 4, cy), (cx - 4, cy - 4)], fill=color, width=2)
        draw.line([(cx + 4, cy), (cx + 4, cy - 4)], fill=color, width=2)
    elif kind == "link":
        draw.rounded_rectangle([cx - 6, cy - 2, cx, cy + 2], radius=2, outline=color, width=1)
        draw.rounded_rectangle([cx - 1, cy - 2, cx + 5, cy + 2], radius=2, outline=color, width=1)
    elif kind == "mic":
        draw.rounded_rectangle([cx - 2, cy - 6, cx + 2, cy + 1], radius=2, outline=color, width=1)
        draw.arc([cx - 4, cy - 2, cx + 4, cy + 4], start=0, end=180, fill=color, width=1)
    elif kind == "zoom_out":
        draw.ellipse([cx - 5, cy - 5, cx + 3, cy + 3], outline=color, width=1)
        draw.line([(cx - 3, cy - 1), (cx + 1, cy - 1)], fill=color, width=1)
        draw.line([(cx + 2, cy + 2), (cx + 5, cy + 5)], fill=color, width=1)
    elif kind == "zoom_in":
        draw.ellipse([cx - 5, cy - 5, cx + 3, cy + 3], outline=color, width=1)
        draw.line([(cx - 3, cy - 1), (cx + 1, cy - 1)], fill=color, width=1)
        draw.line([(cx - 1, cy - 3), (cx - 1, cy + 1)], fill=color, width=1)
        draw.line([(cx + 2, cy + 2), (cx + 5, cy + 5)], fill=color, width=1)
    elif kind == "fit":
        draw.line([(cx - 5, cy - 5), (cx - 2, cy - 5)], fill=color, width=1)
        draw.line([(cx - 5, cy - 5), (cx - 5, cy - 2)], fill=color, width=1)
        draw.line([(cx + 5, cy - 5), (cx + 2, cy - 5)], fill=color, width=1)
        draw.line([(cx + 5, cy - 5), (cx + 5, cy - 2)], fill=color, width=1)
        draw.line([(cx - 5, cy + 5), (cx - 2, cy + 5)], fill=color, width=1)
        draw.line([(cx - 5, cy + 5), (cx - 5, cy + 2)], fill=color, width=1)
        draw.line([(cx + 5, cy + 5), (cx + 2, cy + 5)], fill=color, width=1)
        draw.line([(cx + 5, cy + 5), (cx + 5, cy + 2)], fill=color, width=1)


def draw_icon_btn(draw, x, cy, kind, active=False, disabled=False):
    fill = ACCENT if active else PANEL_RAISED
    outline = ACCENT if active else SEPARATOR
    fg = ON_ACCENT if active else (TEXT_DISABLED if disabled else TEXT_ICON)
    draw.rounded_rectangle([x, cy - 11, x + 22, cy + 11], radius=4, fill=fill, outline=outline)
    draw_icon_glyph(draw, x + 11, cy, kind, fg)
    return x + 25


def draw_track_state_icons(draw, x0, cy, show_eye=True, show_speaker=True):
    draw_lock_icon(draw, x0 + 32, cy, TEXT_ICON)
    if show_eye:
        draw.arc([x0 + 45, cy - 4, x0 + 57, cy + 4], start=0, end=360, fill=TEXT_ICON, width=1)
        draw.ellipse([x0 + 49, cy - 2, x0 + 53, cy + 2], fill=TEXT_ICON)
    if show_speaker:
        draw.polygon([(x0 + 66, cy - 2), (x0 + 69, cy - 2), (x0 + 73, cy - 5), (x0 + 73, cy + 5), (x0 + 69, cy + 2), (x0 + 66, cy + 2)], fill=TEXT_ICON)
    for dy in (-4, 0, 4):
        draw.ellipse([x0 + 88, cy + dy - 1, x0 + 90, cy + dy + 1], fill=TEXT_ICON)


def draw_unified_timeline_chassis(img, rect, lens, annotate=False):
    x0, y0, x1, y1 = rect
    draw = ImageDraw.Draw(img)

    draw.rectangle([x0, y0, x1, y1], fill=PANEL)
    draw.line([(x0, y0), (x1, y0)], fill=SEPARATOR, width=1)

    # 1. Barre d'onglets Chronologie (identique sur toutes les vues)
    draw.rectangle([x0, y0 + 1, x1, y0 + CHRONOLOGY_BAR_HEIGHT], fill=STRIP)
    draw.line([(x0, y0 + CHRONOLOGY_BAR_HEIGHT), (x1, y0 + CHRONOLOGY_BAR_HEIGHT)], fill=SEPARATOR, width=1)
    tabs = [("Chronologie 01", True), ("Chronologie 02", False), ("Chronologie 03", False)]
    tx = x0 + 6
    for label, active in tabs:
        tw = 136 if active else 108
        trect = [tx, y0 + 3, tx + tw, y0 + CHRONOLOGY_BAR_HEIGHT]
        if active:
            draw.rounded_rectangle(trect, radius=5, fill=PANEL_RAISED)
            draw_pin_icon(draw, tx + 13, y0 + 15, TEXT)
            draw.text((tx + 24, y0 + 15), label, font=fnt(11, bold=True), fill=TEXT, anchor="lm")
            for dy in (-3, 0, 3):
                draw.line([(tx + tw - 17, y0 + 15 + dy), (tx + tw - 9, y0 + 15 + dy)], fill=TEXT_MUTED, width=1)
        else:
            draw.text((tx + 12, y0 + 15), label, font=fnt(11), fill=TEXT_MUTED, anchor="lm")
        tx += tw + 6

    # 2. Barre d'outils unifiee (32 px)
    tb_top = y0 + CHRONOLOGY_BAR_HEIGHT + 4
    cy = tb_top + TOOLBAR_HEIGHT // 2
    x = x0 + 8

    x = draw_icon_btn(draw, x, cy, "plus")
    draw.line([(x + 2, cy - 9), (x + 2, cy + 9)], fill=SEPARATOR, width=1)
    x += 7
    x = draw_icon_btn(draw, x, cy, "pointer", active=True)
    draw.line([(x + 2, cy - 9), (x + 2, cy + 9)], fill=SEPARATOR, width=1)
    x += 7

    dis_vis = lens == "visuels"
    x = draw_icon_btn(draw, x, cy, "undo", disabled=False)
    x = draw_icon_btn(draw, x, cy, "redo", disabled=True)
    x = draw_icon_btn(draw, x, cy, "split", disabled=False)
    x = draw_icon_btn(draw, x, cy, "del_left", disabled=dis_vis)
    x = draw_icon_btn(draw, x, cy, "del_right", disabled=dis_vis)
    x = draw_icon_btn(draw, x, cy, "trash", disabled=False)
    x = draw_icon_btn(draw, x, cy, "marker", disabled=False)
    x = draw_icon_btn(draw, x, cy, "ripple", disabled=dis_vis)

    # Ilot contextuel metier
    draw.line([(x + 4, cy - 9), (x + 4, cy + 9)], fill=SEPARATOR, width=1)
    ix = x + 12
    if lens == "texte":
        pw = 90
        draw.rounded_rectangle([ix, cy - 11, ix + pw, cy + 11], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
        draw.text((ix + pw // 2, cy), "+ Passage", font=fnt(11, bold=True), fill=TEXT, anchor="mm")
        ix += pw + 10
        draw.text((ix, cy), 'Passage · "5 septembre 2012..."', font=fnt(11), fill=ACCENT, anchor="lm")
        ix += 188
        draw.text((ix, cy), "×", font=fnt(13, bold=True), fill=TEXT_MUTED, anchor="mm")
    elif lens == "audio":
        draw.text((ix, cy), "00:00.000", font=fnt(12, mono=True), fill=ACCENT, anchor="lm")
        ix += 68
        draw.text((ix, cy), "/ 15:42.969", font=fnt(12, mono=True), fill=TEXT_MUTED, anchor="lm")
        ix += 86
        draw.rounded_rectangle([ix, cy - 10, ix + 48, cy + 10], radius=9, fill=PANEL_RAISED, outline=SEPARATOR)
        draw.text((ix + 24, cy), "Mono", font=fnt(11), fill=TEXT, anchor="mm")
        ix += 56
        draw.rounded_rectangle([ix, cy - 10, ix + 118, cy + 10], radius=4, fill=INPUT_BG, outline=SEPARATOR)
        draw.ellipse([ix + 7, cy - 3, ix + 13, cy + 3], fill=TEXT_DISABLED)
        draw.text((ix + 18, cy), "hors lecture", font=fnt(10, mono=True), fill=TEXT_MUTED, anchor="lm")
    elif lens == "visuels":
        draw.rounded_rectangle([ix, cy - 10, ix + 166, cy + 10], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
        draw.text((ix + 83, cy), "0 plan validé éligible", font=fnt(11), fill=TEXT_MUTED, anchor="mm")

    # Bloc droit fixe (identique partout)
    rx = x1 - 8
    rx -= 22
    draw_icon_btn(draw, rx, cy, "fit")
    rx -= 26
    draw_icon_btn(draw, rx, cy, "zoom_in")
    rx -= 94
    draw.rounded_rectangle([rx + 4, cy - 2, rx + 88, cy + 2], radius=2, fill=INPUT_BG)
    draw.ellipse([rx + 26, cy - 6, rx + 38, cy + 6], fill=PANEL_RAISED, outline=TEXT_MUTED)
    rx -= 25
    draw_icon_btn(draw, rx, cy, "zoom_out")
    draw.line([(rx - 5, cy - 9), (rx - 5, cy + 9)], fill=SEPARATOR, width=1)
    rx -= 34
    draw_icon_btn(draw, rx, cy, "mic", disabled=(lens == "visuels"))
    rx -= 26
    draw_icon_btn(draw, rx, cy, "link", disabled=(lens in ("visuels", "audio")))
    rx -= 26
    draw_icon_btn(draw, rx, cy, "magnet", active=True)

    # 3. Regle temporelle unifiee (MM:SS.mmm) + colonne gauche unifiee (220 px)
    ruler_top = tb_top + TOOLBAR_HEIGHT + 4
    header_right = x0 + UNIFIED_HEADER_WIDTH

    draw.rectangle([x0, ruler_top, header_right, ruler_top + RULER_HEIGHT], fill=CANVAS)
    draw.line([(header_right, ruler_top), (header_right, y1)], fill=SEPARATOR, width=1)

    draw.rectangle([header_right + 1, ruler_top, x1, ruler_top + RULER_HEIGHT], fill=CANVAS)
    draw.line([(x0, ruler_top + RULER_HEIGHT), (x1, ruler_top + RULER_HEIGHT)], fill=GRID, width=1)

    canvas_w = x1 - header_right - 72
    ticks = 14
    step_px = canvas_w / ticks
    for i in range(ticks + 1):
        tx = int(header_right + 6 + i * step_px)
        draw.line([(tx, ruler_top), (tx, ruler_top + 8)], fill=TEXT_DISABLED, width=1)
        draw.line([(tx, ruler_top + RULER_HEIGHT), (tx, y1 - 4)], fill=GRID, width=1)
        draw.text((tx + 4, ruler_top + 4), f"{i:02d}:00.000", font=fnt(10, mono=True), fill=TEXT_MUTED, anchor="lt")

    # 4. Pistes et clips selon la lentille (calcules sur la hauteur disponible)
    rows_top = ruler_top + RULER_HEIGHT + 1
    avail_rows_h = max(120, y1 - rows_top - 4)

    if lens == "texte":
        tracks = [
            ("Piste 5", "AUDIO · narration-v2-duo.mp3", False, True),
            ("Titres & indices", "clips", True, False),
            ("V_Fond", "sparse", True, False),
            ("V_Indice", "sparse", True, False),
            ("V_Questions", "sparse", True, False),
            ("V_Options", "sparse", True, False),
        ]
        rh = min(36, avail_rows_h // len(tracks))
        cy_row = rows_top
        for idx, (name, mode_c, eye, spk) in enumerate(tracks):
            r_fill = ROW_SELECTED if idx == 1 else CANVAS
            draw.rectangle([x0, cy_row, header_right - 1, cy_row + rh], fill=r_fill)
            draw.rectangle([header_right + 1, cy_row, x1, cy_row + rh], fill=r_fill)
            draw.line([(x0, cy_row + rh), (x1, cy_row + rh)], fill=GRID, width=1)
            draw_track_state_icons(draw, x0 + 4, cy_row + rh // 2, show_eye=eye, show_speaker=spk)
            draw.text((x0 + 104, cy_row + rh // 2), name, font=fnt(11), fill=TEXT, anchor="lm")

            if mode_c.startswith("AUDIO"):
                draw.rounded_rectangle([header_right + 6, cy_row + 3, x1 - 12, cy_row + rh - 3], radius=4, fill=CLIP_AUDIO_BODY, outline=CLIP_AUDIO_HEAD)
                draw.rectangle([header_right + 6, cy_row + 3, header_right + 180, cy_row + 6], fill=CLIP_AUDIO_HEAD)
                draw.text((header_right + 14, cy_row + rh // 2), mode_c, font=fnt(10), fill=TEXT, anchor="lm")
            elif mode_c == "clips":
                for off in (80, 140, 260, 320, 410, 470, 560, 620, 710, 800, 920, 1020, 1140, 1260):
                    cx0 = header_right + off
                    if cx0 + 26 < x1 - 10:
                        draw.rounded_rectangle([cx0, cy_row + 4, cx0 + 24, cy_row + rh - 4], radius=4, fill=CLIP_TEXT_BODY, outline=CLIP_TEXT_HEAD)
                        draw.rectangle([cx0, cy_row + 4, cx0 + 24, cy_row + 7], fill=CLIP_TEXT_HEAD)
                        draw.text((cx0 + 5, cy_row + rh // 2 + 1), "T", font=fnt(10, bold=True), fill=TEXT, anchor="lm")
            else:
                cx0 = header_right + 340
                draw.rounded_rectangle([cx0, cy_row + 4, cx0 + 18, cy_row + rh - 4], radius=4, fill=CLIP_TEXT_BODY, outline=CLIP_TEXT_HEAD)
                draw.rectangle([cx0, cy_row + 4, cx0 + 18, cy_row + 7], fill=CLIP_TEXT_HEAD)
                draw.text((cx0 + 4, cy_row + rh // 2 + 1), "T", font=fnt(9, bold=True), fill=TEXT, anchor="lm")
            cy_row += rh

    elif lens == "audio":
        fr_h = 26
        draw.rectangle([x0, rows_top, header_right - 1, rows_top + fr_h], fill=PANEL_HEADER)
        draw.rectangle([header_right + 1, rows_top, x1, rows_top + fr_h], fill=GUTTER)
        draw.text((x0 + 12, rows_top + fr_h // 2), "V1 · Frames", font=fnt(11, bold=True), fill=ACCENT, anchor="lm")
        for f_i in range(4):
            fx = header_right + 12 + f_i * 220
            if fx + 190 < x1 - 10:
                draw.rounded_rectangle([fx, rows_top + 3, fx + 190, rows_top + fr_h - 3], radius=3, fill=CLIP_IMAGE_BODY, outline=CLIP_IMAGE_HEAD)
                draw.text((fx + 8, rows_top + fr_h // 2), f"F{f_i + 1:02d}", font=fnt(10), fill=TEXT, anchor="lm")
        draw.line([(x0, rows_top + fr_h), (x1, rows_top + fr_h)], fill=GRID, width=1)

        rem = max(120, avail_rows_h - fr_h - 2)
        base_sum = 28 + 56 + 48 + 46
        scale_r = min(1.0, rem / base_sum)
        audio_rows = [
            ("Passages (repère) · 52", int(28 * scale_r), CLIP_TEXT_HEAD, None),
            ("Voix · 1", int(56 * scale_r), AUDIO_VOICE_ACCENT, "voice"),
            ("Musique · 0", int(48 * scale_r), AUDIO_MUSIC_ACCENT, "music"),
            ("Effets sonores · 0", int(46 * scale_r), AUDIO_EFFECT_ACCENT, "effect"),
        ]
        cy_row = rows_top + fr_h + 1
        for label, rh, acc, kind in audio_rows:
            draw.rectangle([x0, cy_row, header_right - 1, cy_row + rh], fill=PANEL)
            draw.rectangle([x0, cy_row, x0 + 4, cy_row + rh], fill=acc)
            draw.rectangle([header_right + 1, cy_row, x1, cy_row + rh], fill=CANVAS)
            draw.line([(x0, cy_row + rh), (x1, cy_row + rh)], fill=GRID, width=1)

            draw.text((x0 + 12, cy_row + 12), label, font=fnt(11, bold=True), fill=TEXT, anchor="lm")
            if kind is not None:
                for bi, btxt in enumerate(("M", "S")):
                    bx = x0 + 146 + bi * 20
                    draw.rounded_rectangle([bx, cy_row + 4, bx + 18, cy_row + 20], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
                    draw.text((bx + 9, cy_row + 12), btxt, font=fnt(10, bold=True), fill=TEXT_MUTED, anchor="mm")
                bx = x0 + 186
                draw.rounded_rectangle([bx, cy_row + 4, bx + 18, cy_row + 20], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
                draw_lock_icon(draw, bx + 9, cy_row + 12, TEXT_MUTED)
                draw.rectangle([x0 + 212, cy_row + 5, x0 + 216, cy_row + rh - 5], fill=INPUT_BG)

            if kind == "voice":
                if rh >= 46:
                    draw.rounded_rectangle([x0 + 12, cy_row + 26, x0 + 76, cy_row + 44], radius=8, fill=INPUT_BG, outline=SEPARATOR)
                    draw.text((x0 + 44, cy_row + 35), "-120 dB", font=fnt(10, mono=True), fill=TEXT_MUTED, anchor="mm")
                    draw.rounded_rectangle([x0 + 82, cy_row + 26, x0 + 132, cy_row + 44], radius=8, fill=PANEL_RAISED, outline=SEPARATOR)
                    draw.text((x0 + 107, cy_row + 35), "+ Voix", font=fnt(10), fill=TEXT, anchor="mm")

                draw.rounded_rectangle([header_right + 6, cy_row + 3, x1 - 12, cy_row + rh - 3], radius=4, fill=AUDIO_VOICE_BODY, outline=AUDIO_VOICE_ACCENT)
                draw.text((header_right + 14, cy_row + 12), "narration-v2-duo.mp3", font=fnt(10, bold=True), fill=TEXT, anchor="lm")
                mid_y = cy_row + rh // 2 + 5
                max_amp = max(4, (rh - 22) // 2)
                for wx in range(header_right + 14, x1 - 24, 5):
                    amp = 3 + ((wx * 13) % max_amp)
                    draw.line([(wx, mid_y - amp), (wx, mid_y + amp)], fill=AUDIO_VOICE_WAVE, width=2)
            elif kind in ("music", "effect") and rh >= 42:
                draw.rounded_rectangle([x0 + 12, cy_row + 24, x0 + 132, cy_row + 40], radius=8, fill=PANEL_RAISED, outline=SEPARATOR)
                draw.text((x0 + 72, cy_row + 32), "S'efface sous Voix", font=fnt(10), fill=TEXT_MUTED, anchor="mm")
            elif kind is None:
                draw.rounded_rectangle([header_right + 12, cy_row + 3, header_right + 280, cy_row + rh - 3], radius=4, fill=CLIP_TEXT_BODY, outline=CLIP_TEXT_HEAD)
                draw.text((header_right + 20, cy_row + rh // 2), "5 septembre 2012. Haute-Sa...", font=fnt(10), fill=TEXT, anchor="lm")
            cy_row += rh

    elif lens == "visuels":
        scale_r = min(1.0, avail_rows_h / 194.0)
        vis_rows = [
            ("Script / Passages", "0 passages · Synchro mot", int(52 * scale_r), STATUS_SUCCESS, "script"),
            ("Voix · Waveform", "A1 · Repère des silences", int(52 * scale_r), WARNING, "wave"),
            ("Visuels (V1)", "0 placés · 0 à illustrer", int(86 * scale_r), ACCENT, "vis"),
        ]
        cy_row = rows_top
        for label, sub, rh, acc, kind in vis_rows:
            draw.rectangle([x0, cy_row, header_right - 1, cy_row + rh], fill=PANEL)
            draw.rectangle([x0, cy_row, x0 + 4, cy_row + rh], fill=acc)
            draw.rectangle([header_right + 1, cy_row, x1, cy_row + rh], fill=CANVAS)
            draw.line([(x0, cy_row + rh), (x1, cy_row + rh)], fill=GRID, width=1)
            draw.text((x0 + 12, cy_row + 16), label, font=fnt(11, bold=True), fill=TEXT, anchor="lm")
            draw.text((x0 + 12, cy_row + 34), f"· {sub}", font=fnt(10), fill=TEXT_MUTED, anchor="lm")
            if kind == "vis":
                if rh >= 70:
                    draw.text((x0 + 12, cy_row + 54), "Glisser média depuis galerie", font=fnt(10), fill=ACCENT, anchor="lm")
                draw.text(((header_right + x1) // 2, cy_row + rh // 2), "Déposez un visuel validé ou utilisez « Placer sur la timeline »", font=fnt(11), fill=TEXT_DISABLED, anchor="mm")
            elif kind == "wave":
                draw.rounded_rectangle([header_right + 6, cy_row + 5, x1 - 12, cy_row + rh - 5], radius=4, fill=CLIP_AUDIO_BODY, outline=CLIP_AUDIO_HEAD)
                mid_y = cy_row + rh // 2
                max_amp = max(4, (rh - 18) // 2)
                for wx in range(header_right + 14, x1 - 24, 5):
                    amp = 3 + ((wx * 17) % max_amp)
                    draw.line([(wx, mid_y - amp), (wx, mid_y + amp)], fill=AUDIO_VOICE_WAVE, width=2)
            cy_row += rh

    # Poignee + ligne Playhead unifiee
    px = header_right + 6
    draw.polygon([(px - 5, ruler_top + 2), (px + 5, ruler_top + 2), (px + 5, ruler_top + 10), (px, ruler_top + 16), (px - 5, ruler_top + 10)], fill=PLAYHEAD_HANDLE)
    draw.line([(px, ruler_top + 16), (px, y1 - 4)], fill=PLAYHEAD_HANDLE, width=1)

    if annotate:
        draw.rectangle([x0 + 2, y0 + 2, x1 - 2, y0 + CHRONOLOGY_BAR_HEIGHT], outline=ACCENT, width=2)
        draw.rectangle([x0 + 2, ruler_top, header_right, y1 - 4], outline=WARNING, width=2)


def render_full_view(filename, sidebar_label, mode, lens):
    img = Image.new("RGB", (1920, 1028), APP_BG)
    cx0, cy0, cx1, cy1 = draw_studio_shell(img, sidebar_label)
    timeline_h = 316
    draw_top_workspace_placeholder(img, (cx0, cy0, cx1, cy1 - timeline_h), mode)
    draw_unified_timeline_chassis(img, (cx0, cy1 - timeline_h, cx1, cy1), lens)
    out = OUT_DIR / filename
    img.save(out)
    print("Saved", out)


def render_anatomy_diagram():
    w, h = 1600, 1060
    img = Image.new("RGB", (w, h), APP_BG)
    draw = ImageDraw.Draw(img)
    draw.text((28, 28), "Option A — Châssis unique + lentille métier (contrats visuels partagés sur les 9 vues)", font=fnt(18, bold=True), fill=TEXT, anchor="lm")
    draw.text((28, 54), "Zone fixe identique partout (onglets Chronologie, barre outils/zoom, règle MM:SS.mmm, colonne gauche 220 px, tête de lecture) + pistes filtrées par vue", font=fnt(12), fill=TEXT_MUTED, anchor="lm")

    bands = [
        ("1. Lentille TEXTE — pistes narration + texte filtrées, îlot [+ Passage]", "texte", 86, 396),
        ("2. Lentille AUDIO — V1·Frames + Passages + Voix/Musique/Effets (M/S/Ducking), îlot [Timecode + Mono]", "audio", 418, 728),
        ("3. Lentille VISUELS — Script/Passages + Voix + Visuels (V1), îlot [Transfert], sans PiP/Lire redondants", "visuels", 750, 1036),
    ]
    for title, lens, y0, y1 in bands:
        draw.text((28, y0), title, font=fnt(13, bold=True), fill=ACCENT, anchor="lm")
        draw_unified_timeline_chassis(img, (28, y0 + 18, w - 28, y1), lens, annotate=(lens == "texte"))

    out = OUT_DIR / "proposal-unified-timeline-chassis-anatomy.png"
    img.save(out)
    print("Saved", out)


def render_before_after_comparison():
    w, h = 1920, 1080
    img = Image.new("RGB", (w, h), APP_BG)
    draw = ImageDraw.Draw(img)
    draw.text((28, 26), "Comparaison Avant (captures utilisateur) vs Après (Option A — Châssis unique)", font=fnt(18, bold=True), fill=TEXT, anchor="lm")
    draw.text((28, 52), "À gauche : les 3 timelines hétérogènes actuelles  |  À droite : le même châssis unifié avec uniquement les pistes et îlots métier propres à chaque vue", font=fnt(12), fill=TEXT_MUTED, anchor="lm")

    col_w = 910
    left_x = 24
    right_x = 980
    rows = [
        ("TEXTE — Avant : titre TIMELINE, règle 0s/60s, menu déroulant, pilules", "TEXTE — Après : onglets Chronologie, îlot + Passage, règle 00:00.000, clips nets", CAP_TEXTE, "texte", 84),
        ("AUDIO — Avant : barre spécifique, règle 00:00, en-tête 224 px isolé", "AUDIO — Après : même châssis, îlot Mono/LUFS, en-têtes 220 px avec M/S/Ducking", CAP_AUDIO, "audio", 414),
        ("VISUELS — Avant : timecode SMPTE, Lire + PiP dupliqués, PISTES DE SYNCHRO", "VISUELS — Après : même châssis, îlot transfert, sans Lire/PiP redondants", CAP_VISUELS, "visuels", 744),
    ]
    for lbl_l, lbl_r, cap_path, lens, y0 in rows:
        draw.text((left_x, y0), lbl_l, font=fnt(12, bold=True), fill=WARNING, anchor="lm")
        draw.text((right_x, y0), lbl_r, font=fnt(12, bold=True), fill=ACCENT, anchor="lm")

        cap = Image.open(cap_path).convert("RGB")
        crop = cap.crop((106, 374, 1020, 545)).resize((col_w, 275), Image.Resampling.LANCZOS)
        img.paste(crop, (left_x, y0 + 18))
        draw.rectangle([left_x, y0 + 18, left_x + col_w, y0 + 18 + 275], outline=SEPARATOR, width=1)

        tmp = Image.new("RGB", (1420, 316), PANEL)
        draw_unified_timeline_chassis(tmp, (0, 0, 1420, 316), lens)
        tmp_resized = tmp.resize((col_w, 275), Image.Resampling.LANCZOS)
        img.paste(tmp_resized, (right_x, y0 + 18))
        draw.rectangle([right_x, y0 + 18, right_x + col_w, y0 + 18 + 275], outline=ACCENT, width=1)

    out = OUT_DIR / "comparison-before-after-3-views.png"
    img.save(out)
    print("Saved", out)


def main():
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    render_anatomy_diagram()
    render_full_view("proposal-texte-unified-1920x1028.png", "Texte", "texte", "texte")
    render_full_view("proposal-audio-unified-1920x1028.png", "Audio", "audio", "audio")
    render_full_view("proposal-visuels-unified-1920x1028.png", "Visuels", "visuels", "visuels")
    render_before_after_comparison()


if __name__ == "__main__":
    main()
