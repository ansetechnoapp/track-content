"""Maquette deterministe — suppression du bandeau superieur Audio et deplacement dans la toolbar timeline.

Reproduit les jetons exacts du theme sombre (editing_studio_theme.rs) pour la vue Audio
(1920 x 1028 points egui, DPI 100 %) afin de documenter :
1) la suppression de la bande superieure sous Windows (Chronologie 01, Annuler, Retablir),
2) le deplacement du selecteur Chronologie 01 dans la barre d'outils timeline Audio aux cotes
   des boutons Annuler / Retablir deja presents, ainsi que le retablissement de la zone centrale
   de zoom/densite.
"""

from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

OUT_DIR = Path(
    r"C:\Users\kevin\Allproject\track_content\design\native-desktop-mockups\audio-top-band-removal-2026-11-25"
)
BASELINE_CAPTURE = Path(
    r"C:\Users\kevin\.gemini\antigravity\brain\570b61b2-c740-461a-847e-6ec38568625c\.user_uploaded\media_1795583863465_2ba2f2a8.jpg"
)

APP_BG = (17, 19, 21)
STRIP = (25, 28, 32)
PANEL = (27, 30, 34)
PANEL_HEADER = STRIP
PANEL_RAISED = (35, 39, 44)
INPUT_BG = (17, 19, 21)
SEPARATOR = (54, 60, 67)
ACCENT = (8, 194, 205)
TEXT = (229, 233, 237)
TEXT_MUTED = (160, 169, 178)
TEXT_DISABLED = (115, 125, 134)
PLAYER_BG = (0, 0, 0)
SIDEBAR_BG = (20, 22, 24)
VOICE_ACCENT = (80, 200, 180)
MUSIC_ACCENT = (140, 120, 220)
EFFECT_ACCENT = (220, 160, 60)
PASSAGE_ACCENT = (79, 191, 143)
RED_HIGHLIGHT = (225, 65, 65)

FONT_REG = "C:/Windows/Fonts/segoeui.ttf"
FONT_BOLD = "C:/Windows/Fonts/segoeuib.ttf"
FONT_MONO = "C:/Windows/Fonts/consola.ttf"


def font(size, bold=False, mono=False):
    path = FONT_MONO if mono else (FONT_BOLD if bold else FONT_REG)
    return ImageFont.truetype(path, size)


def draw_icon_undo(draw, cx, cy, color):
    draw.arc([cx - 6, cy - 4, cx + 6, cy + 6], start=210, end=20, fill=color, width=2)
    draw.polygon([(cx - 7, cy - 2), (cx - 3, cy - 6), (cx - 2, cy - 1)], fill=color)


def draw_icon_redo(draw, cx, cy, color):
    draw.arc([cx - 6, cy - 4, cx + 6, cy + 6], start=160, end=330, fill=color, width=2)
    draw.polygon([(cx + 7, cy - 2), (cx + 3, cy - 6), (cx + 2, cy - 1)], fill=color)


def draw_icon_split(draw, cx, cy, color):
    draw.line([(cx - 5, cy - 5), (cx + 5, cy + 5)], fill=color, width=2)
    draw.line([(cx - 5, cy + 5), (cx + 5, cy - 5)], fill=color, width=2)


def draw_icon_magnet(draw, cx, cy, color):
    draw.arc([cx - 5, cy - 5, cx + 5, cy + 5], start=0, end=180, fill=color, width=2)
    draw.line([(cx - 5, cy), (cx - 5, cy - 5)], fill=color, width=2)
    draw.line([(cx + 5, cy), (cx + 5, cy - 5)], fill=color, width=2)


def draw_toolbar(img, x0, y0, width, include_chronology=True, include_zoom=True):
    draw = ImageDraw.Draw(img)
    h = 32
    draw.rectangle([x0, y0, x0 + width, y0 + h], fill=STRIP)
    draw.line([(x0, y0 + h), (x0 + width, y0 + h)], fill=SEPARATOR, width=1)

    cy = y0 + h // 2
    x = x0 + 8
    f_mono = font(12, mono=True)
    f_small = font(11)

    # Timecode
    t1 = "00:12.550"
    t2 = " / 15:42.969"
    draw.text((x, cy), t1, font=f_mono, fill=ACCENT, anchor="lm")
    x += int(draw.textlength(t1, font=f_mono))
    draw.text((x, cy), t2, font=f_mono, fill=TEXT_MUTED, anchor="lm")
    x += int(draw.textlength(t2, font=f_mono)) + 8

    # Separator
    draw.line([(x, cy - 9), (x, cy + 9)], fill=SEPARATOR, width=1)
    x += 10

    # Undo & Redo buttons
    for icon_fn in (draw_icon_undo, draw_icon_redo):
        draw.rounded_rectangle([x, cy - 11, x + 24, cy + 11], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
        icon_fn(draw, x + 12, cy, TEXT_DISABLED)
        x += 28

    if include_chronology:
        x += 2
        draw.line([(x, cy - 9), (x, cy + 9)], fill=SEPARATOR, width=1)
        x += 10
        cw = 114
        draw.rounded_rectangle([x, cy - 11, x + cw, cy + 11], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
        draw.text((x + 8, cy), "Chronologie 01", font=f_small, fill=TEXT, anchor="lm")
        # Dropdown triangle
        tx = x + cw - 12
        draw.polygon([(tx - 4, cy - 2), (tx + 4, cy - 2), (tx, cy + 3)], fill=TEXT_MUTED)
        x += cw + 8

    draw.line([(x, cy - 9), (x, cy + 9)], fill=SEPARATOR, width=1)
    x += 10

    # Split + Snap
    draw.rounded_rectangle([x, cy - 11, x + 24, cy + 11], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
    draw_icon_split(draw, x + 12, cy, TEXT_DISABLED)
    x += 28
    draw.rounded_rectangle([x, cy - 11, x + 24, cy + 11], radius=4, fill=ACCENT, outline=ACCENT)
    draw_icon_magnet(draw, x + 12, cy, (6, 40, 43))
    x += 34

    # Right zone
    rx = x0 + width - 8
    badge_w = 150
    draw.rounded_rectangle([rx - badge_w, cy - 11, rx, cy + 11], radius=3, fill=INPUT_BG, outline=SEPARATOR)
    draw.ellipse([rx - badge_w + 5, cy - 3, rx - badge_w + 11, cy + 3], fill=TEXT_DISABLED)
    draw.text((rx - badge_w + 15, cy), "hors lecture", font=font(10, mono=True), fill=TEXT_MUTED, anchor="lm")
    rx -= badge_w + 6

    mono_w = 46
    draw.rounded_rectangle([rx - mono_w, cy - 10, rx, cy + 10], radius=9, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.text((rx - mono_w // 2, cy), "Mono", font=f_small, fill=TEXT, anchor="mm")
    rx -= mono_w + 10

    # Center zone: zoom & density
    if include_zoom and rx - x >= 120:
        cx_cursor = x + 6
        draw.rounded_rectangle([cx_cursor, cy - 10, cx_cursor + 22, cy + 10], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
        draw.text((cx_cursor + 11, cy), "−", font=f_small, fill=TEXT_MUTED, anchor="mm")
        cx_cursor += 26
        if rx - cx_cursor >= 260:
            tw = 112
            draw.rounded_rectangle([cx_cursor + 6, cy - 1, cx_cursor + tw - 6, cy + 1], radius=1, fill=INPUT_BG)
            knob = cx_cursor + 6 + int((tw - 12) * 0.4)
            draw.ellipse([knob - 5, cy - 5, knob + 5, cy + 5], fill=ACCENT)
            cx_cursor += tw + 4
        draw.rounded_rectangle([cx_cursor, cy - 10, cx_cursor + 22, cy + 10], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
        draw.text((cx_cursor + 11, cy), "+", font=f_small, fill=TEXT_MUTED, anchor="mm")
        cx_cursor += 26
        draw.rounded_rectangle([cx_cursor, cy - 10, cx_cursor + 48, cy + 10], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
        draw.text((cx_cursor + 24, cy), "Ajuster", font=f_small, fill=TEXT_MUTED, anchor="mm")
        cx_cursor += 54
        draw.text((cx_cursor, cy), "100%", font=f_small, fill=TEXT_MUTED, anchor="lm")
        cx_cursor += 34
        draw.rounded_rectangle([cx_cursor, cy - 10, cx_cursor + 58, cy + 10], radius=4, fill=PANEL_RAISED, outline=SEPARATOR)
        draw.text((cx_cursor + 29, cy), "Standard", font=f_small, fill=TEXT_MUTED, anchor="mm")


def render_proposed_full():
    W, H = 1920, 1028
    img = Image.new("RGB", (W, H), APP_BG)
    draw = ImageDraw.Draw(img)

    # Titlebar (38 px)
    draw.rectangle([0, 0, W, 38], fill=(31, 31, 31))
    draw.line([(0, 38), (W, 38)], fill=SEPARATOR, width=1)
    draw.text((20, 19), "Menu", font=font(12), fill=TEXT, anchor="lm")
    draw.rounded_rectangle([540, 6, 860, 32], radius=6, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.text((700, 19), "L'énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile ▾", font=font(12), fill=TEXT, anchor="mm")
    draw.rounded_rectangle([1470, 6, 1620, 32], radius=6, fill=ACCENT)
    draw.text((1545, 19), "Exporter la timeline", font=font(11, bold=True), fill=(6, 40, 43), anchor="mm")

    # Sidebar (205 px)
    SB_W = 205
    draw.rectangle([0, 39, SB_W, H], fill=SIDEBAR_BG)
    draw.line([(SB_W, 39), (SB_W, H)], fill=SEPARATOR, width=1)
    draw.text((12, 54), "Track Content ▾", font=font(12, bold=True), fill=TEXT, anchor="lm")
    draw.rounded_rectangle([12, 74, SB_W - 12, 104], radius=6, fill=PANEL_RAISED, outline=SEPARATOR)
    draw.text((SB_W // 2, 89), "+ Nouveau projet / montage", font=font(11), fill=TEXT, anchor="mm")
    draw.text((12, 160), "VUES DU STUDIO", font=font(10, bold=True), fill=TEXT_MUTED, anchor="lm")
    views = ["Montage vidéo", "Comparaison", "Timeline", "Texte", "Audio", "Visuels", "Rythme", "Code & Artefacts", "Frame sélectionnée", "Lecteur vidéo"]
    for i, label in enumerate(views):
        y = 180 + i * 30
        if label == "Audio":
            draw.rounded_rectangle([8, y, SB_W - 8, y + 26], radius=5, fill=(40, 40, 48), outline=ACCENT)
            draw.rectangle([8, y + 4, 11, y + 22], fill=ACCENT)
        draw.text((24, y + 13), label, font=font(12, bold=(label == "Audio")), fill=TEXT if label == "Audio" else TEXT_MUTED, anchor="lm")

    # Content area starts immediately below titlebar at y = 39 (NO red-boxed top band!)
    cx0 = SB_W + 1
    cw = W - cx0
    body_top = 44
    tl_h = 300
    body_h = H - body_top - tl_h - 10
    w_left = int(cw * 0.30)
    w_mid = int(cw * 0.42)
    w_right = cw - w_left - w_mid

    # 3 upper panels flush at body_top
    for px0, pw, title in [
        (cx0 + 6, w_left - 12, "Sources   Audacity   Repères   Skills   Bibliothèque   Voix"),
        (cx0 + w_left + 6, w_mid - 12, "Lecteur · Chronologie 01   1920 × 1080   16:9   Ajuster"),
        (cx0 + w_left + w_mid + 6, w_right - 12, "Console & Mesures (Bus Audio)"),
    ]:
        draw.rounded_rectangle([px0, body_top, px0 + pw, body_top + body_h], radius=6, fill=PANEL, outline=SEPARATOR)
        draw.rectangle([px0 + 1, body_top + 1, px0 + pw - 1, body_top + 32], fill=PANEL_HEADER)
        draw.line([(px0, body_top + 32), (px0 + pw, body_top + 32)], fill=SEPARATOR)
        draw.text((px0 + 12, body_top + 16), title, font=font(11, bold=True), fill=TEXT, anchor="lm")

    # Player black viewport
    px_m = cx0 + w_left + 20
    pw_m = w_mid - 40
    draw.rectangle([px_m, body_top + 60, px_m + pw_m, body_top + body_h - 60], fill=PLAYER_BG)

    # Splitter
    sy = body_top + body_h + 4
    draw.line([(cx0, sy), (W, sy)], fill=SEPARATOR, width=1)
    draw.rounded_rectangle([cx0 + cw // 2 - 24, sy - 2, cx0 + cw // 2 + 24, sy + 2], radius=2, fill=TEXT_MUTED)

    # Timeline toolbar (includes Chronologie 01 ▾, Undo/Redo, zoom)
    ty = sy + 6
    draw_toolbar(img, cx0, ty, cw, include_chronology=True, include_zoom=True)

    # Ruler + Tracks
    ry = ty + 32
    draw.rectangle([cx0, ry, cx0 + 224, ry + 24], fill=PANEL_HEADER)
    draw.rectangle([cx0 + 224, ry, W, ry + 24], fill=PANEL_HEADER)
    for sec in range(0, 19):
        tx = cx0 + 224 + sec * 80
        if tx < W - 20:
            draw.line([(tx, ry + 16), (tx, ry + 24)], fill=TEXT_DISABLED)
            draw.text((tx + 4, ry + 4), f"00:{sec:02}", font=font(10), fill=TEXT_MUTED)

    rows = [
        ("V1 · Frames", 28, ACCENT),
        ("Passages (repère)", 32, PASSAGE_ACCENT),
        ("Voix", 64, VOICE_ACCENT),
        ("Musique", 54, MUSIC_ACCENT),
        ("Effets sonores", 46, EFFECT_ACCENT),
    ]
    cur_y = ry + 24
    for idx, (label, rh, accent) in enumerate(rows):
        fill = PANEL if idx % 2 == 0 else (32, 36, 40)
        draw.rectangle([cx0, cur_y, cx0 + 224, cur_y + rh], fill=PANEL)
        draw.rectangle([cx0, cur_y, cx0 + 3, cur_y + rh], fill=accent)
        draw.text((cx0 + 12, cur_y + rh // 2), label, font=font(11), fill=ACCENT if idx == 0 else TEXT, anchor="lm")
        draw.rectangle([cx0 + 224, cur_y, W, cur_y + rh], fill=fill)
        draw.line([(cx0, cur_y + rh), (W, cur_y + rh)], fill=SEPARATOR)
        cur_y += rh

    # Callout badge showing freed top area
    draw.rounded_rectangle([cx0 + 18, body_top + 42, cx0 + 490, body_top + 70], radius=5, fill=(23, 53, 58), outline=ACCENT)
    draw.text((cx0 + 28, body_top + 56), "Espace supérieur libéré (0 px sous Windows, aligné sur Montage vidéo & Texte)", font=font(11, bold=True), fill=ACCENT, anchor="lm")

    # Callout on timeline toolbar
    draw.rounded_rectangle([cx0 + 185, ty - 26, cx0 + 445, ty - 4], radius=4, fill=(23, 53, 58), outline=ACCENT)
    draw.text((cx0 + 195, ty - 15), "Annuler / Rétablir + Chronologie 01 ▾ dans la timeline", font=font(10, bold=True), fill=ACCENT, anchor="lm")

    out_full = OUT_DIR / "proposal-audio-top-band-removed-1920x1028.png"
    img.save(out_full)

    # Also build a zoomed Before/After comparison strip of the top band + timeline toolbar
    base = Image.open(BASELINE_CAPTURE).convert("RGB")
    bw, bh = base.size
    top_crop = base.crop((100, 18, bw, 90))
    tl_crop = base.crop((100, 365, bw, 435))

    # Proposed toolbar zoom crop at 2x
    prop_tl_crop = img.crop((cx0, ty - 30, cx0 + 1150, ty + 64))
    comp_w = max(top_crop.width, prop_tl_crop.width) + 40
    comp_h = 34 + top_crop.height + 34 + tl_crop.height + 34 + prop_tl_crop.height + 36
    comp = Image.new("RGB", (comp_w, comp_h), APP_BG)
    cd = ImageDraw.Draw(comp)
    y = 12
    cd.text((20, y), "A. État actuel (capture utilisateur) — bande supérieure redondante encadrée en rouge", font=font(13, bold=True), fill=TEXT)
    y += 24
    comp.paste(top_crop, (20, y))
    y += top_crop.height + 12
    cd.text((20, y), "B. État actuel — barre d'outils timeline Audio (Annuler/Rétablir déjà là, Chronologie absente, zoom masqué)", font=font(13, bold=True), fill=TEXT_MUTED)
    y += 24
    comp.paste(tl_crop, (20, y))
    y += tl_crop.height + 14
    cd.text((20, y), "C. Proposition — bande supérieure supprimée sous Windows ; Chronologie 01 ▾ et zoom actifs dans la barre timeline", font=font(13, bold=True), fill=ACCENT)
    y += 24
    comp.paste(prop_tl_crop, (20, y))

    out_comp = OUT_DIR / "comparison-before-after-audio-toolbar.png"
    comp.save(out_comp)
    print(f"Saved: {out_full}")
    print(f"Saved: {out_comp}")


if __name__ == "__main__":
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    render_proposed_full()
