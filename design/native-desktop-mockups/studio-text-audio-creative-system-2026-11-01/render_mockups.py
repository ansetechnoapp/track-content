# -*- coding: utf-8 -*-
"""Maquettes déterministes du Système créatif Texte & audio.

Le chrome du bureau provient des captures baseline. Les contrôles ajoutés sont
dessinés avec la palette de editing_studio_theme.rs. Le lecteur central montre
un dessin synthétique explicitement identifié comme tel.
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).parent
OUT = ROOT / "mockup"
OUT.mkdir(parents=True, exist_ok=True)

BG = "#131316"
STRIP = "#282830"
PANEL = "#1B1B1F"
HEADER = "#222228"
RAISED = "#24242A"
CANVAS = "#0A0A0D"
ROW = "#202026"
SEPARATOR = "#2C2C34"
ACCENT = "#00C1CD"
ACCENT_DIM = "#0E4A50"
TEXT = "#E4E8E8"
MUTED = "#96969E"
DISABLED = "#64646C"
ORANGE = "#F0A832"
GREEN = "#81C784"
BLUE = "#73A8E8"
PURPLE = "#B796EF"
WARNING = "#D0A964"

FONT = "C:/Windows/Fonts/segoeui.ttf"
FONT_B = "C:/Windows/Fonts/segoeuib.ttf"
FONT_M = "C:/Windows/Fonts/consola.ttf"


def f(size=13, bold=False, mono=False):
    path = FONT_M if mono else (FONT_B if bold else FONT)
    return ImageFont.truetype(path, size)


def box(draw, xy, fill, outline=None, radius=0, width=1):
    if radius:
        draw.rounded_rectangle(xy, radius=radius, fill=fill, outline=outline, width=width)
    else:
        draw.rectangle(xy, fill=fill, outline=outline, width=width)


def label(draw, xy, text, size=13, color=TEXT, bold=False, mono=False, anchor=None):
    draw.text(xy, text, font=f(size, bold, mono), fill=color, anchor=anchor)


def fit_text(draw, xy, text, size, color, max_width, bold=False, mono=False):
    text = str(text)
    original = text
    font = f(size, bold, mono)
    while text and draw.textlength(text + ("…" if text != original else ""), font=font) > max_width:
        text = text[:-1]
    if text != original:
        text += "…"
    elif draw.textlength(text, font=font) > max_width:
        text = text[:-1] + "…"
    draw.text(xy, text, font=font, fill=color)


def panel(draw, xy, title=None):
    box(draw, xy, PANEL, SEPARATOR, 8)
    if title:
        label(draw, (xy[0] + 12, xy[1] + 10), title.upper(), 11, ACCENT, bold=True)


def button(draw, x, y, w, h, text, active=False, primary=False, small=False):
    fill = ACCENT if primary else ("#18393B" if active else RAISED)
    ink = "#06282B" if primary else (ACCENT if active else TEXT)
    box(draw, (x, y, x + w, y + h), fill, ACCENT if active or primary else SEPARATOR, 5)
    size = 11 if small else 12
    width = draw.textlength(text, font=f(size, True))
    label(draw, (x + (w - width) / 2, y + (h - size) / 2 - 2), text, size, ink, bold=True)


def draw_synthetic_preview(draw, rect, engine="PixiJS / WebGL 2"):
    x1, y1, x2, y2 = rect
    box(draw, rect, "#171619", "#34343B", 4)
    # A simple, explicitly synthetic still: tabletop, vessel, orange ball and overlays.
    horizon = y1 + int((y2 - y1) * 0.64)
    draw.rectangle((x1 + 1, y1 + 1, x2 - 1, horizon), fill="#211E1C")
    draw.rectangle((x1 + 1, horizon, x2 - 1, y2 - 1), fill="#79552F")
    draw.line((x1 + 8, horizon, x2 - 8, horizon), fill="#A77C4B", width=2)
    cx = (x1 + x2) // 2
    cy = horizon + int((y2 - horizon) * 0.63)
    radius = max(13, min(24, (x2 - x1) // 26))
    draw.ellipse((cx - radius, cy - radius * 3, cx + radius, cy - radius), fill="#F04F42", outline="#F7B2A5", width=2)
    glass_w = max(52, radius * 4)
    glass_h = max(57, radius * 4)
    draw.polygon([(cx - glass_w // 2, cy), (cx + glass_w // 2, cy), (cx + glass_w // 3, cy + glass_h), (cx - glass_w // 3, cy + glass_h)], fill="#D9E5DF", outline="#E7F0EB")
    draw.line((cx - glass_w // 2, cy, cx + glass_w // 2, cy), fill="#F5F8F4", width=3)
    draw.line((cx - glass_w // 4, cy + 10, cx - glass_w // 5, cy + glass_h - 8), fill="#FFFFFF", width=2)
    label(draw, (cx, y1 + 17), "EXPÉRIENCE", 15, "#FFFFFF", bold=True, anchor="mt")
    label(draw, (cx, y1 + 37), "MIRINDA", 25, ORANGE, bold=True, anchor="mt")
    badge = (x1 + 13, y1 + 72, x2 - 13, y1 + 101)
    box(draw, badge, "#222228", "#E8758C", 12, 2)
    label(draw, ((x1 + x2) // 2, y1 + 79), "La réaction en temps réel", 11, TEXT, bold=True, anchor="mt")
    box(draw, (x1 + 12, y2 - 36, x2 - 12, y2 - 10), "#111215", "#F3BD4C", 7, 2)
    label(draw, ((x1 + x2) // 2, y2 - 31), "Le résultat est surprenant !", 11, TEXT, bold=True, anchor="mt")
    label(draw, (x1 + 9, y2 - 8), "DÉMO SYNTHÉTIQUE · sans média de production", 8, "#F4D58A")


def draw_toolbar(draw, left, right, y, compact=False):
    draw.rectangle((left, y, right, y + 34), fill=STRIP)
    box(draw, (left + 10, y + 5, left + 160, y + 29), "#1C1C22", SEPARATOR, 5)
    label(draw, (left + 18, y + 10), "Texte et audio — fixture", 11, TEXT)
    label(draw, (left + 175, y + 10), "Annuler", 11, MUTED)
    label(draw, (left + 228, y + 10), "Rétablir", 11, MUTED)
    label(draw, (left + 285, y + 10), "Enregistrer", 11, MUTED)
    label(draw, (left + 365, y + 10), "Enregistré", 10, MUTED)
    if not compact:
        button(draw, right - 140, y + 5, 128, 24, "Exporter la timeline", small=True)
    else:
        label(draw, (right - 120, y + 10), "Exporter la timeline", 10, MUTED)


def draw_left_panel(draw, rect, compact=False):
    x1, y1, x2, y2 = rect
    panel(draw, rect, "Script source")
    label(draw, (x1 + 14, y1 + 37), "La bouteille semble ordinaire.", 12)
    label(draw, (x1 + 14, y1 + 55), "Un détail change tout. Regardez bien.", 12)
    box(draw, (x1 + 12, y1 + 79, x2 - 12, y1 + 112), "#151519", SEPARATOR, 5)
    label(draw, (x1 + 22, y1 + 91), "Passages", 11, MUTED, bold=True)
    button(draw, x2 - 104, y1 + 85, 90, 23, "+ Passage", small=True)
    label(draw, (x1 + 16, y1 + 129), "À revoir · Un détail change tout.", 11, WARNING)
    label(draw, (x1 + 16, y1 + 151), "2,5–4 s · timing importé", 10, MUTED)
    box(draw, (x1 + 14, y1 + 174, x2 - 14, y1 + 205), "#29292F", None, 14)
    label(draw, (x1 + 26, y1 + 182), "détail · groupe fixture · 2,8–3,15 s", 10, TEXT)
    if not compact:
        draw.line((x1 + 12, y1 + 223, x2 - 12, y1 + 223), fill=SEPARATOR)
        label(draw, (x1 + 14, y1 + 238), "SCRIPT SOURCE", 9, ACCENT, bold=True)
        label(draw, (x1 + 105, y1 + 238), "Bibliothèque", 9, MUTED)
        label(draw, (x1 + 14, y1 + 263), "Sélection d’un mot : détail", 10, MUTED)


def draw_inspector(draw, rect, compact=False):
    x1, y1, x2, y2 = rect
    panel(draw, rect, "Inspecteur")
    names = ["Compréhension", "Texte & mouvement", "Système créatif", "Son", "Revue"]
    cy = y1 + 34
    for i, name in enumerate(names):
        active = name == "Système créatif"
        box(draw, (x1 + 8, cy, x2 - 8, cy + 27), "#202027" if active else PANEL, ACCENT_DIM if active else None, 4)
        label(draw, (x1 + 18, cy + 6), "v" if active else ">", 11, ACCENT if active else MUTED)
        label(draw, (x1 + 35, cy + 6), name, 11, TEXT if active else MUTED, bold=active)
        cy += 31
        if active:
            break
    # Cost profile is a single three-way choice, not three independent effects toggles.
    label(draw, (x1 + 14, cy + 1), "COÛT DE PRÉVISUALISATION", 9, MUTED, bold=True)
    cy += 18
    gap = 4
    bw = (x2 - x1 - 28 - 2 * gap) // 3
    button(draw, x1 + 14, cy, bw, 25, "Léger", small=True)
    button(draw, x1 + 14 + bw + gap, cy, bw, 25, "Équilibré", active=True, small=True)
    button(draw, x1 + 14 + 2 * (bw + gap), cy, bw, 25, "Cinématique", small=True)
    cy += 34
    groups = [
        ("Direction et intention", True),
        ("Typographie et hiérarchie", False),
        ("Apparition, sortie et transitions", False),
        ("Cadres, badges et checklists", False),
        ("Texte 2D et profondeur", False),
        ("Motion design et HyperFrames", False),
        ("Synchronisation voix, musique, effets", False),
    ]
    for title, opened in groups:
        if cy + 27 > y2 - 8:
            label(draw, (x2 - 27, y2 - 15), "⋮", 15, MUTED)
            break
        label(draw, (x1 + 16, cy + 4), "v" if opened else ">", 10, ACCENT if opened else MUTED)
        label(draw, (x1 + 33, cy + 4), title, 10, TEXT if opened else MUTED, bold=opened)
        cy += 24
        if opened:
            box(draw, (x1 + 31, cy - 1, x2 - 13, cy + 35), "#151519", SEPARATOR, 4)
            label(draw, (x1 + 40, cy + 5), "Révéler le détail puis guider le regard", 9, TEXT)
            label(draw, (x1 + 40, cy + 20), "Pack : Démonstration produit · modifiable", 8, MUTED)
            cy += 40


def draw_proposal_cards(draw, rect, compact=False):
    x1, y1, x2, y2 = rect
    panel(draw, rect)
    label(draw, (x1 + 14, y1 + 10), "PROPOSITIONS CRÉATIVES", 11, ACCENT, bold=True)
    label(draw, (x1 + 178, y1 + 11), "Lot actif · révision 12", 9, MUTED)
    button(draw, x2 - 93, y1 + 6, 80, 22, "Comparer", small=True)
    cards = [
        ("A", "Dynamique", "PixiJS", "Liste révélée au rythme de la voix", ACCENT),
        ("B", "Épurée", "PixiJS", "Un cadre léger isole le résultat", BLUE),
        ("C", "Cinématique", "HyperFrames", "Profondeur typographique mesurée", PURPLE),
    ]
    if compact:
        cy = y1 + 33
        for key, name, engine, intention, color in cards:
            box(draw, (x1 + 10, cy, x2 - 10, cy + 43), "#202027", color, 5)
            label(draw, (x1 + 20, cy + 6), key, 11, color, bold=True, mono=True)
            label(draw, (x1 + 42, cy + 5), f"{name} · {engine}", 10, TEXT, bold=True)
            fit_text(draw, (x1 + 42, cy + 22), intention, 9, MUTED, x2 - x1 - 60)
            label(draw, (x2 - 105, cy + 6), "Aperçu prêt · 8 s", 8, GREEN)
            cy += 46
    else:
        gap = 8
        cw = (x2 - x1 - 28 - gap * 2) // 3
        cy = y1 + 35
        for i, (key, name, engine, intention, color) in enumerate(cards):
            cx = x1 + 10 + i * (cw + gap)
            box(draw, (cx, cy, cx + cw, y2 - 9), "#202027", color if i == 0 else SEPARATOR, 6, 2 if i == 0 else 1)
            label(draw, (cx + 10, cy + 8), key, 12, color, bold=True, mono=True)
            label(draw, (cx + 34, cy + 8), name, 11, TEXT, bold=True)
            label(draw, (cx + cw - 80, cy + 9), engine, 8, color)
            fit_text(draw, (cx + 10, cy + 29), intention, 10, TEXT, cw - 20)
            label(draw, (cx + 10, y2 - 23), "Aperçu prêt · 8 s", 9, GREEN)


def draw_timeline(draw, rect, compact=False):
    x1, y1, x2, y2 = rect
    panel(draw, rect, "Partition temporelle")
    label(draw, (x2 - 102, y1 + 10), "Curseur · 3,000 s", 9, MUTED)
    top = y1 + 32
    left = x1 + 12
    label(draw, (left + 4, top), "0s", 9, MUTED)
    label(draw, (left + 272, top), "5s", 9, MUTED)
    label(draw, (left + 520, top), "10s", 9, MUTED)
    draw.line((left, top + 19, x2 - 12, top + 19), fill=SEPARATOR)
    rows = [
        ("Passages", "Un détail change tout.", PURPLE),
        ("La bouteille semble ordinaire", "", ACCENT_DIM),
        ("Sous-titres", "Regardez bien.", BLUE),
        ("Texte graphique", "Un détail change tout.", "#235950"),
        ("Motion design", "Checklist révélée", "#326A56"),
        ("Voix", "", "#53376B"),
        ("Musique", "", "#285A80"),
        ("Effets sonores", "", "#53376B"),
    ]
    row_h = 19 if compact else 22
    visible_rows = min(len(rows), max(0, (y2 - (top + 24) - 6) // row_h))
    for i, (name, content, color) in enumerate(rows[:visible_rows]):
        yy = top + 23 + i * row_h
        draw.rectangle((left, yy, x2 - 12, yy + row_h - 1), fill="#111115" if i % 2 == 0 else ROW)
        label(draw, (left + 7, yy + 3), name, 9, TEXT)
        bx = left + 210 + (i % 3) * 78
        if content:
            box(draw, (bx, yy + 2, min(x2 - 17, bx + 235), yy + row_h - 3), color, None, 5)
            fit_text(draw, (bx + 6, yy + 4), content, 8, TEXT, min(215, x2 - bx - 25))
    cursor_x = left + 355
    draw.line((cursor_x, top + 22, cursor_x, y2 - 8), fill="#F0F2F4", width=2)


def render_wide():
    image = Image.open(ROOT / "baseline/wide-1920x1028/editing-studio-text-audio.png").convert("RGB")
    draw = ImageDraw.Draw(image)
    left, right = 263, 1918
    draw_toolbar(draw, left, right, 121)
    draw.rectangle((left, 155, right, 1027), fill=BG)
    # Workbench: preserve the current three-panel task structure and shared preview.
    left_rect = (271, 162, 600, 666)
    center_rect = (617, 162, 1443, 666)
    inspector_rect = (1460, 162, 1918, 666)
    draw_left_panel(draw, left_rect)
    panel(draw, center_rect)
    label(draw, (center_rect[0] + 12, center_rect[1] + 10), "APERÇU DU MONTAGE", 11, TEXT, bold=True)
    label(draw, (center_rect[0] + 146, center_rect[1] + 10), "1080 × 1920", 9, ACCENT)
    label(draw, (center_rect[2] - 145, center_rect[1] + 10), "PixiJS · WebGL 2 · WebCodecs", 9, ACCENT)
    button(draw, center_rect[2] - 330, center_rect[1] + 5, 92, 23, "Variante A", active=True, small=True)
    button(draw, center_rect[2] - 225, center_rect[1] + 5, 72, 23, "Lecture", small=True)
    # Vertical synthetic composition preview with a clear synthetic label.
    preview_w = 286
    preview_h = 427
    px = (center_rect[0] + center_rect[2] - preview_w) // 2
    py = center_rect[1] + 43
    draw_synthetic_preview(draw, (px, py, px + preview_w, py + preview_h))
    draw.line((center_rect[0] + 170, center_rect[1] + 482, center_rect[2] - 26, center_rect[1] + 482), fill=SEPARATOR, width=5)
    label(draw, (center_rect[0] + 16, center_rect[1] + 478), ">", 12, TEXT, bold=True)
    label(draw, (center_rect[0] + 40, center_rect[1] + 478), "00:03.000 / 00:05.000", 9, ACCENT)
    draw_inspector(draw, inspector_rect)
    # Proposal row and the existing shared timeline share the lower workspace.
    draw_proposal_cards(draw, (271, 681, 1918, 811))
    draw_timeline(draw, (271, 822, 1918, 1018))
    path = OUT / "proposal-wide-1920x1028.png"
    image.save(path)
    return path


def render_compact():
    image = Image.open(ROOT / "baseline/compact-980x780/editing-studio-text-audio.png").convert("RGB")
    draw = ImageDraw.Draw(image)
    left, right = 263, 978
    # Current compact mode exposes Script / Inspecteur and keeps the workbench scrollable.
    draw_toolbar(draw, left, right, 157, compact=True)
    draw.rectangle((left, 193, right, 779), fill=BG)
    label(draw, (left + 10, 203), "Script", 10, MUTED)
    button(draw, left + 65, 198, 86, 23, "Inspecteur", active=True, small=True)
    label(draw, (left + 161, 205), "Un panneau à la fois · autres contenus en défilement", 8, MUTED)
    # Inspector content is visible first; all groups remain vertically reachable.
    panel(draw, (271, 232, 970, 456), "Système créatif")
    label(draw, (285, 269), "COÛT DE PRÉVISUALISATION", 9, MUTED, bold=True)
    button(draw, 285, 286, 115, 25, "Léger", small=True)
    button(draw, 405, 286, 143, 25, "Équilibré", active=True, small=True)
    button(draw, 553, 286, 130, 25, "Cinématique", small=True)
    groups = ["Direction et intention", "Typographie et hiérarchie", "Apparition et transitions", "Cadres, badges, checklists", "Texte 2D et profondeur", "Motion design / HyperFrames", "Synchronisation audio"]
    cy = 320
    for index, name in enumerate(groups):
        label(draw, (286, cy), "v" if index == 0 else ">", 10, ACCENT if index == 0 else MUTED)
        label(draw, (303, cy + 1), name, 10, TEXT if index == 0 else MUTED, bold=index == 0)
        if index == 0:
            label(draw, (520, cy + 1), "Révéler le détail, puis guider le regard", 8, MUTED)
        cy += 18
    draw_proposal_cards(draw, (271, 465, 970, 625), compact=True)
    draw_timeline(draw, (271, 632, 970, 779), compact=True)
    path = OUT / "proposal-compact-980x780.png"
    image.save(path)
    return path


if __name__ == "__main__":
    print(render_wide())
    print(render_compact())
