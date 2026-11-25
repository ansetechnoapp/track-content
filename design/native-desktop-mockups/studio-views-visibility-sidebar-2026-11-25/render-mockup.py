"""Maquette deterministe de la ligne « VUES DU STUDIO » avec le controle de visibilite des vues.

Source des pixels : capture utilisateur du 25 novembre 2026 (fenetre 1919 x 1034, DPI 100 %,
point egui = pixel). Le script efface l'annotation jaune de la capture, puis peint le controle
propos avec les tokens reels du theme sombre (editing_studio_theme.rs) et le glyphe
shell_icons::Icon::StudioViews.
"""

from PIL import Image, ImageDraw, ImageFont

CAPTURE = r"C:\Users\kevin\.qoder\tmp\C--Users-kevin-Allproject-track-content\images\eeaccac6-5f4b-4d39-9caa-5928f469647f\ea84c41e-195a-46be-b7b3-20fa1b4c8d60.png"
OUT = r"C:\Users\kevin\Allproject\track_content\design\native-desktop-mockups\studio-views-visibility-sidebar-2026-11-25"

SIDEBAR_BG = (20, 22, 24)
TEXT_MUTED = (160, 169, 178)
TEXT_PRIMARY = (229, 233, 237)
HOVER_BG = (42, 47, 53)
SEPARATOR = (54, 60, 67)
PANEL = (27, 30, 34)
ACCENT = (8, 194, 205)
ANNOTATION = (255, 176, 32)

FONT = "C:/Windows/Fonts/segoeui.ttf"
FONT_BOLD = "C:/Windows/Fonts/segoeuib.ttf"

REGION = (0, 145, 205, 330)  # x0, y0, x1, y1 de la capture : en-tete + capsules
LABEL_LEFT = 11
LABEL_BASELINE_TOP = 165
ROW_TOP, ROW_BOTTOM = 161, 183  # ligne portee a 22 px
CONTROL_RIGHT = 194
CONTROL_W, CONTROL_H = 24, 22


def font(size, bold=False):
    return ImageFont.truetype(FONT_BOLD if bold else FONT, size)


def clear_annotation(img):
    """Retire l'annotation jaune de la capture, y compris ses pixels anti-aliasés."""
    px = img.load()
    x0, y0, x1, y1 = REGION
    for y in range(y0, y1):
        for x in range(x0, x1):
            r, g, b = px[x, y][:3]
            if r - b > 25 and r > 90 and 60 < g < 215:
                px[x, y] = SIDEBAR_BG
    return img


def studio_views_glyph(draw, rect, color, stroke):
    x, y, w, h = rect
    pts = lambda a, b: (x + a * w, y + b * h)
    draw.rectangle([pts(0.10, 0.14), pts(0.90, 0.86)], outline=color, width=stroke)
    draw.line([pts(0.10, 0.58), pts(0.90, 0.58)], fill=color, width=stroke)
    draw.line([pts(0.44, 0.14), pts(0.44, 0.58)], fill=color, width=stroke)
    draw.line([pts(0.18, 0.36), pts(0.36, 0.36)], fill=color, width=stroke)
    draw.polygon([pts(0.60, 0.28), pts(0.60, 0.44), pts(0.74, 0.36)], outline=color, width=stroke)
    draw.line([pts(0.18, 0.72), pts(0.48, 0.72)], fill=color, width=stroke)
    draw.line([pts(0.56, 0.72), pts(0.82, 0.72)], fill=color, width=stroke)


def control_rect():
    """Rect du controle dans les coordonnees du crop (origine y = REGION[1])."""
    return (CONTROL_RIGHT - CONTROL_W, ROW_TOP - REGION[1], CONTROL_RIGHT, ROW_BOTTOM - REGION[1])


def draw_control(img, state):
    """state: 'rest' | 'hover' | 'open'"""
    draw = ImageDraw.Draw(img)
    x0, y0, x1, y1 = control_rect()
    if state in ("hover", "open"):
        draw.rounded_rectangle([x0, y0, x1, y1], radius=4, fill=HOVER_BG)
    if state == "open":
        draw.rounded_rectangle([x0, y0, x1, y1], radius=4, outline=ACCENT, width=1)
    elif state == "hover":
        draw.rounded_rectangle([x0, y0, x1, y1], radius=4, outline=(34, 207, 218), width=1)
    color = TEXT_PRIMARY if state != "rest" else TEXT_MUTED
    icon = 15
    studio_views_glyph(draw, (x0 + (x1 - x0 - icon) / 2, y0 + (y1 - y0 - icon) / 2, icon, icon), color, 1)


def panel(img, scale):
    return img.resize((img.width * scale, img.height * scale), Image.NEAREST)


def build_row_mockup():
    base = clear_annotation(Image.open(CAPTURE).convert("RGB")).crop(REGION)

    a = base.copy()
    b = base.copy()
    draw_control(b, "rest")

    scale = 3
    pa, pb = panel(a, scale), panel(b, scale)
    gap = 60 * scale
    head = 22 * scale
    w = pa.width + pb.width + gap
    canvas = Image.new("RGB", (w, pa.height + head), (17, 19, 21))
    canvas.paste(pa, (0, head))
    canvas.paste(pb, (pa.width + gap, head))
    d = ImageDraw.Draw(canvas)
    d.text((0, 4 * scale), "A — état actuel", font=font(9 * scale), fill=TEXT_MUTED)
    d.text((pa.width + gap, 4 * scale), "B — proposition", font=font(9 * scale), fill=ACCENT)
    d.line([(pa.width + gap // 2, head), (pa.width + gap // 2, canvas.height)], fill=SEPARATOR)
    x0, y0, x1, y1 = control_rect()
    d.rectangle(
        [pa.width + gap + x0 * scale - 3 * scale, head + y0 * scale - 3 * scale,
         pa.width + gap + x1 * scale + 3 * scale, head + y1 * scale + 3 * scale],
        outline=(211, 112, 103), width=2,
    )
    canvas.save(f"{OUT}/proposal-views-row-3x.png")

    # vignette état survol
    c = base.copy()
    draw_control(c, "hover")
    panel(c, 6).save(f"{OUT}/proposal-views-row-hover-6x.png")
    e = base.copy()
    draw_control(e, "open")
    panel(e, 6).save(f"{OUT}/proposal-views-row-open-6x.png")


VIEW_ROWS = [
    ("Montage vidéo", "Automatique · contenu présent"),
    ("Comparaison", "Automatique · contenu présent"),
    ("Timeline", "Automatique · contenu présent"),
    ("Texte", "Automatique · contenu présent"),
    ("Audio", "Vide · disponible"),
    ("Visuels", "Automatique · contenu présent"),
    ("Rhythm", None),
    ("Code & Artefacts", "En attente de vérification · visible"),
    ("Frame sélectionnée", "Automatique · contenu présent"),
    ("Lecteur vidéo", "Vide · disponible"),
]
VIEW_ROWS[6] = ("Rythme", "Automatique · contenu présent")


def build_menu_mockup():
    region = (0, 145, 560, 780)
    base = clear_annotation(Image.open(CAPTURE).convert("RGB")).crop(region)
    draw_control(base, "open")
    draw = ImageDraw.Draw(base)

    # bouton a la meme position que dans la moquette A
    x0, y0, x1, y1 = control_rect()
    pop_x, pop_y = x0, y1 + 1  # RectAlign::BOTTOM_START
    pop_w, pad = 328, 8
    pop_h = pad + 20 + 9 + 1 + 10 * (26 + 15 + 5) + 30 + pad
    draw.rounded_rectangle(
        [pop_x, pop_y, pop_x + pop_w, pop_y + pop_h],
        radius=6, fill=PANEL, outline=SEPARATOR, width=1,
    )
    y = pop_y + pad
    draw.text((pop_x + pad, y), "Vues du Studio", font=font(15, bold=True), fill=TEXT_PRIMARY)
    draw.text((pop_x + pop_w - pad - 62, y + 3), "9 visibles", font=font(12), fill=TEXT_MUTED)
    y += 20
    draw.line([(pop_x + pad, y), (pop_x + pop_w - pad, y)], fill=SEPARATOR)
    y += 6
    for label, status in VIEW_ROWS:
        box = [pop_x + pad + 2, y + 5, pop_x + pad + 14, y + 17]
        draw.rounded_rectangle(box, radius=2, outline=ACCENT, width=1, fill=None)
        draw.text((box[2] + 6, y + 1), label, font=font(14), fill=TEXT_PRIMARY)
        if status:
            draw.text((box[2] + 6, y + 21), status, font=font(12), fill=TEXT_MUTED)
        y += 26 + (15 if status else 0) + 5
        if label != "Timeline":
            draw.line([(pop_x + pad, y - 3), (pop_x + pop_w - pad, y - 3)], fill=SEPARATOR)
    btn = [pop_x + pad, y + 2, pop_x + pad + 210, y + 26]
    draw.rounded_rectangle(btn, radius=5, outline=SEPARATOR, width=1, fill=(35, 39, 44))
    draw.text((btn[0] + 10, btn[1] + 5), "Rétablir les règles automatiques", font=font(13), fill=TEXT_MUTED)

    base.resize((base.width * 2, base.height * 2), Image.LANCZOS).save(
        f"{OUT}/proposal-views-menu-2x.png"
    )
    base.save(f"{OUT}/proposal-views-menu-1x.png")


if __name__ == "__main__":
    build_row_mockup()
    build_menu_mockup()
    print("ok")
