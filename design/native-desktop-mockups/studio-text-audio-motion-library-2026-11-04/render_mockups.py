"""Maquettes deterministes de la bibliotheque de mises en scene Texte & audio.

Les captures diagnostiques du 4 novembre servent de chrome source. Les ajouts
et l'image centrale sont dessines ici; la scene de demonstration est synthetique.
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).parent
CAPTURE_ROOT = ROOT.parent / "studio-timeline-height-fill-2026-11-04"
OUT = ROOT / "mockup"
OUT.mkdir(parents=True, exist_ok=True)

BG = "#131316"
PANEL = "#1B1B1F"
HEADER = "#222228"
RAISED = "#24242A"
CANVAS = "#0A0A0D"
SEPARATOR = "#2C2C34"
ACCENT = "#00C1CD"
ACCENT_DIM = "#0E4A50"
TEXT = "#E4E8E8"
MUTED = "#96969E"
ORANGE = "#F0A832"
GREEN = "#81C784"
BLUE = "#73A8E8"
PURPLE = "#B796EF"

FONT = "C:/Windows/Fonts/segoeui.ttf"
FONT_B = "C:/Windows/Fonts/segoeuib.ttf"
FONT_M = "C:/Windows/Fonts/consola.ttf"


def f(size=12, bold=False, mono=False):
    return ImageFont.truetype(FONT_M if mono else (FONT_B if bold else FONT), size)


def label(draw, xy, text, size=12, color=TEXT, bold=False, mono=False, anchor=None):
    draw.text(xy, text, font=f(size, bold, mono), fill=color, anchor=anchor)


def box(draw, xy, fill, outline=None, radius=5, width=1):
    draw.rounded_rectangle(xy, radius=radius, fill=fill, outline=outline, width=width)


def fit(draw, xy, text, size, max_width, color=TEXT, bold=False):
    value = text
    font = f(size, bold)
    while value and draw.textlength(value, font=font) > max_width:
        value = value[:-1]
    if value != text:
        value = value[:-1] + "…"
    draw.text(xy, value, font=font, fill=color)


def button(draw, rect, text, primary=False):
    x1, y1, x2, y2 = rect
    fill = ACCENT if primary else RAISED
    ink = "#06282B" if primary else TEXT
    box(draw, rect, fill, ACCENT if primary else SEPARATOR, 5)
    label(draw, ((x1 + x2) / 2, (y1 + y2) / 2), text, 10, ink, True, anchor="mm")


STYLES = [
    ("Mot cinétique 2D", "Un mot fort, révélé au rythme", "word"),
    ("Carte encadrée", "Cadre, titre et accent", "card"),
    ("Liste séquencée", "Révélation des lignes, une à une", "list"),
    ("Annotation liée au plan", "Relier un mot au sujet visible", "callout"),
    ("Titre en profondeur", "Profondeur du titre en 3D", "depth"),
]


def draw_thumb(draw, rect, kind, selected=False):
    x1, y1, x2, y2 = rect
    box(draw, rect, "#101216", ACCENT_DIM if selected else SEPARATOR, 4, 1)
    cx = (x1 + x2) // 2
    cy = (y1 + y2) // 2
    if kind == "word":
        label(draw, (cx, cy - 1), "MOT!", 13, TEXT, True, anchor="mm")
        draw.line((x1 + 12, y2 - 5, x2 - 10, y2 - 5), fill=ORANGE, width=2)
    elif kind == "card":
        box(draw, (x1 + 9, y1 + 5, x2 - 9, y2 - 5), "#202127", BLUE, 4)
        label(draw, (cx, cy), "TEXTE", 8, TEXT, True, anchor="mm")
    elif kind == "list":
        for index, color in enumerate([ACCENT, MUTED, MUTED]):
            yy = y1 + 8 + index * 9
            draw.ellipse((x1 + 10, yy, x1 + 15, yy + 5), fill=color)
            draw.rounded_rectangle((x1 + 21, yy + 1, x2 - 9, yy + 4), 2, fill=color)
    elif kind == "callout":
        draw.ellipse((x1 + 10, cy - 3, x1 + 16, cy + 3), outline=ORANGE, width=2)
        draw.line((x1 + 16, cy, x1 + 33, y1 + 7), fill=ORANGE, width=2)
        box(draw, (x1 + 31, y1 + 3, x2 - 7, y1 + 15), "#29292F", SEPARATOR, 4)
        draw.line((x1 + 21, y2 - 8, x2 - 8, y2 - 8), fill=TEXT, width=2)
    elif kind == "depth":
        label(draw, (cx + 2, cy + 2), "3D", 14, PURPLE, True, anchor="mm")
        label(draw, (cx, cy), "3D", 14, TEXT, True, anchor="mm")


def draw_tabs(draw, x, y, width, compact=False):
    label(draw, (x, y), "SCRIPT SOURCE", 10, MUTED, True)
    x2 = x + (87 if not compact else 92)
    label(draw, (x2, y), "Mises en scène", 10, ACCENT, True)
    x3 = x2 + (98 if not compact else 103)
    label(draw, (x3, y), "Bibliothèque", 10, MUTED)
    underline_y = y + 20
    draw.line((x2, underline_y, x2 + 84, underline_y), fill=ACCENT, width=2)
    draw.line((x, underline_y + 1, x + width, underline_y + 1), fill=SEPARATOR)


def draw_template_list(draw, x, y, width, row_h=42, selected_index=2):
    for index, (title, summary, kind) in enumerate(STYLES):
        top = y + index * (row_h + 3)
        selected = index == selected_index
        rect = (x, top, x + width, top + row_h)
        box(draw, rect, "#202027" if selected else PANEL,
            ACCENT if selected else SEPARATOR, 5, 2 if selected else 1)
        draw_thumb(draw, (x + 5, top + 5, x + 61, top + row_h - 5), kind, selected)
        fit(draw, (x + 69, top + 5), title, 11, width - 76, TEXT, True)
        fit(draw, (x + 69, top + 22), summary, 10, width - 77, MUTED)


def draw_selected_details(draw, rect, compact=False):
    x1, y1, x2, y2 = rect
    box(draw, rect, "#151519", SEPARATOR, 5)
    label(draw, (x1 + 10, y1 + 8), "LISTE SÉQUENCÉE", 9, ACCENT, True)
    label(draw, (x2 - 48, y1 + 8), "3 TEMPS", 8, MUTED, True)
    if compact:
        thumb = (x1 + 10, y1 + 26, x2 - 10, y1 + 96)
        box(draw, thumb, "#101216", SEPARATOR, 4)
        # Static synthetic keyframe: this is not a rendered animation.
        bx = (thumb[0] + thumb[2]) // 2
        label(draw, (bx, thumb[1] + 12), "Un détail", 12, TEXT, True, anchor="mt")
        label(draw, (bx, thumb[1] + 31), "change", 12, ACCENT, True, anchor="mt")
        label(draw, (bx, thumb[1] + 50), "tout.", 12, ORANGE, True, anchor="mt")
        label(draw, (thumb[0] + 8, thumb[3] - 10), "IMAGE SYNTHÉTIQUE · TEMPS 2/3", 7, "#D6C88F")
        label(draw, (x1 + 10, y1 + 102), "RÉVÉLATION · MOT CLÉ · SORTIE", 8, MUTED, True)
        fit(draw, (x1 + 10, y1 + 118), "À adapter au rythme du passage sélectionné.", 9, x2 - x1 - 20, MUTED)
    else:
        fit(draw, (x1 + 10, y1 + 28), "Révèle chaque ligne, puis accentue le mot clé.", 9, x2 - x1 - 20, TEXT)
        label(draw, (x1 + 10, y1 + 46), "Entrée décalée · maintien lisible · sortie groupée", 8, MUTED)
        # A compact beat strip explains the choreography rather than implying a live preview.
        for index, (name, color) in enumerate([
            ("01", ACCENT), ("02", BLUE), ("03", ORANGE)
        ]):
            bx = x1 + 10 + index * 56
            box(draw, (bx, y1 + 63, bx + 48, y1 + 78), "#202027", color, 4)
            label(draw, (bx + 24, y1 + 70), name, 8, color, True, anchor="mm")


def draw_sample_frame(draw, rect):
    x1, y1, x2, y2 = rect
    draw.rectangle(rect, fill="#0D1115")
    # Abstract background made from shapes; no production footage is represented.
    draw.rectangle((x1, y1, x2, y1 + 30), fill="#11171B")
    draw.line((x1 + 28, y2 - 31, x2 - 28, y2 - 31), fill="#28343A", width=1)
    card_w, card_h = int((x2 - x1) * 0.48), int((y2 - y1) * 0.58)
    cx, cy = (x1 + x2) // 2, (y1 + y2) // 2 + 2
    frame = (cx - card_w // 2, cy - card_h // 2, cx + card_w // 2, cy + card_h // 2)
    box(draw, frame, "#171C20", "#E5E2D7", 9, 2)
    draw.line((frame[0] + 20, frame[1] + 18, frame[0] + 20, frame[3] - 18), fill=ORANGE, width=4)
    label(draw, (cx + 5, frame[1] + 24), "Un détail", 22, TEXT, True, anchor="mt")
    label(draw, (cx + 5, frame[1] + 57), "change", 24, ACCENT, True, anchor="mt")
    label(draw, (cx + 5, frame[1] + 92), "tout.", 26, ORANGE, True, anchor="mt")
    label(draw, (x1 + 13, y1 + 9), "IMAGE TÉMOIN · TEMPS 2/3", 8, MUTED, True)
    label(draw, (x1 + 13, y2 - 20), "DÉMO SYNTHÉTIQUE · image fixe, mouvement non démontré", 8, "#D6C88F")


def render_wide():
    source = CAPTURE_ROOT / "postbuild-audit-final-text-audio-wide" / "editing-studio-text-audio.png"
    image = Image.open(source).convert("RGB")
    draw = ImageDraw.Draw(image)
    left = (272, 162, 600, 664)
    box(draw, left, PANEL, SEPARATOR, 8)
    draw_tabs(draw, left[0] + 12, left[1] + 12, left[2] - left[0] - 24)
    label(draw, (left[0] + 12, 208), "MODÈLES DE TEXTE ANIMÉ", 10, MUTED, True)
    label(draw, (left[2] - 57, 208), "5 modèles", 9, MUTED)
    box(draw, (left[0] + 10, 222, left[2] - 10, 247), "#16161A", SEPARATOR, 5)
    fit(draw, (left[0] + 20, 229), "Cible · « Un détail change tout. » · 2,5–4 s", 9, left[2] - left[0] - 40, TEXT)
    draw_template_list(draw, left[0] + 10, 253, left[2] - left[0] - 20, 42)
    draw_selected_details(draw, (left[0] + 10, 478, left[2] - 10, 614), compact=False)
    button(draw, (left[0] + 10, 622, left[0] + 159, 651), "Prévisualiser")
    button(draw, (left[0] + 166, 622, left[2] - 10, 651), "Appliquer au passage", True)

    # Replace only the black player content with a labeled static sample frame.
    draw_sample_frame(draw, (694, 217, 1400, 614))
    path = OUT / "proposal-wide-1920x1028.png"
    image.save(path)
    return path


def render_compact():
    source = CAPTURE_ROOT / "postbuild-audit-final-text-audio-compact" / "editing-studio-text-audio.png"
    image = Image.open(source).convert("RGB")
    draw = ImageDraw.Draw(image)

    # Script remains the active compact workbench panel; styles are a subview of it.
    draw.rectangle((272, 225, 972, 263), fill=BG)
    button(draw, (278, 230, 336, 253), "Script", True)
    button(draw, (342, 230, 403, 253), "Aperçu")
    button(draw, (409, 230, 493, 253), "Inspecteur")
    label(draw, (503, 236), "Choisir un panneau · partition toujours accessible", 8, MUTED)

    panel = (272, 264, 972, 550)
    box(draw, panel, PANEL, SEPARATOR, 8)
    draw_tabs(draw, panel[0] + 12, panel[1] + 10, panel[2] - panel[0] - 24, compact=True)
    label(draw, (panel[0] + 12, 291), "5 modèles · choisis selon le passage", 9, MUTED)
    label(draw, (panel[0] + 12, 307), "Cible · « Un détail change tout. » · 2,5–4 s", 9, TEXT, True)

    list_rect = (panel[0] + 10, 326, panel[0] + 343, 538)
    draw_template_list(draw, list_rect[0], list_rect[1], list_rect[2] - list_rect[0], 39)
    details = (panel[0] + 352, 305, panel[2] - 10, 538)
    draw_selected_details(draw, details, compact=True)
    button(draw, (details[0] + 10, 474, details[2] - 10, 499), "Prévisualiser")
    button(draw, (details[0] + 10, 505, details[2] - 10, 530), "Appliquer au passage", True)

    path = OUT / "proposal-compact-980x780.png"
    image.save(path)
    return path


if __name__ == "__main__":
    print(render_wide())
    print(render_compact())
