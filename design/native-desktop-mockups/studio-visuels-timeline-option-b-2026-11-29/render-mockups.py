from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).parent

# Exact tokens from editing_studio_theme.rs
BG = (17, 20, 24)
PANEL = (24, 28, 34)
PANEL_RAISED = (31, 36, 44)
CANVAS = (15, 18, 22)
STRIP = (20, 24, 29)
SEPARATOR = (46, 54, 66)
GRID = (34, 40, 49)
ACCENT = (56, 189, 248)
TEXT = (232, 237, 244)
TEXT_MUTED = (148, 163, 184)
STATUS_SUCCESS = (52, 211, 153)
WARNING = (251, 191, 36)
CLIP_AUDIO_BODY = (30, 64, 78)
CLIP_TEXT_BODY = (44, 54, 72)

try:
    FONT_REG = ImageFont.truetype("segoeui.ttf", 13)
    FONT_SM = ImageFont.truetype("segoeui.ttf", 11)
    FONT_BOLD = ImageFont.truetype("segoeuib.ttf", 13)
    FONT_TITLE = ImageFont.truetype("segoeuib.ttf", 15)
except Exception:
    FONT_REG = ImageFont.load_default()
    FONT_SM = ImageFont.load_default()
    FONT_BOLD = ImageFont.load_default()
    FONT_TITLE = ImageFont.load_default()


def draw_shell(draw, w, h, active_tab="Chronologie 04", badge_text="Mode libre · 0.0 actifs/min · 0 image(s) fixe(s)", badge_color=TEXT_MUTED):
    draw.rectangle([0, 0, w, h], fill=BG)
    # Top bar
    draw.rectangle([0, 0, w, 34], fill=STRIP)
    draw.line([0, 34, w, 34], fill=SEPARATOR)
    draw.text((16, 9), "Track Content · L'énigme de Chevaline", fill=TEXT, font=FONT_BOLD)

    # Sidebar (180px)
    sb_w = 180
    draw.rectangle([0, 35, sb_w, h], fill=PANEL)
    draw.line([sb_w, 35, sb_w, h], fill=SEPARATOR)
    views = [
        "Montage vidéo", "Comparaison", "Timeline", "Texte", "Audio",
        "Visuels", "Rythme", "Code & Artefacts", "Frame sélectionnée", "Lecteur vidéo",
    ]
    y = 54
    draw.text((14, y), "VUES DU STUDIO", fill=TEXT_MUTED, font=FONT_SM)
    y += 22
    for v in views:
        if v == "Visuels":
            draw.rectangle([8, y - 3, sb_w - 8, y + 21], fill=PANEL_RAISED, outline=ACCENT)
            draw.text((16, y), v, fill=ACCENT, font=FONT_BOLD)
        else:
            draw.text((16, y), v, fill=TEXT_MUTED, font=FONT_REG)
        y += 26

    # Main area
    mx = sb_w + 12
    mw = w - mx - 12
    # Sub-tabs + quality badge
    draw.text((mx, 44), "Visuels", fill=ACCENT, font=FONT_BOLD)
    draw.text((mx + 60, 44), "Script & Passages", fill=TEXT_MUTED, font=FONT_REG)
    draw.text((mx + 185, 44), "Skills", fill=TEXT_MUTED, font=FONT_REG)
    draw.text((mx + 245, 45), badge_text, fill=badge_color, font=FONT_SM)

    # Top 3-column area (simplified faithful representation)
    top_y = 72
    tl_h = 340 if h >= 900 else 280
    top_h = h - top_y - tl_h - 16
    col1_w = int(mw * 0.35)
    col2_w = int(mw * 0.35)
    col3_w = mw - col1_w - col2_w - 16

    for cx, cw, title in [
        (mx, col1_w, "Galerie visuelle (Projet · 2 visuels partagés)"),
        (mx + col1_w + 8, col2_w, f"Lecteur · {active_tab}"),
        (mx + col1_w + col2_w + 16, col3_w, "Détails du visuel"),
    ]:
        draw.rectangle([cx, top_y, cx + cw, top_y + top_h], fill=PANEL, outline=SEPARATOR)
        draw.text((cx + 12, top_y + 10), title, fill=TEXT, font=FONT_BOLD)

    return mx, top_y + top_h + 10, mw, tl_h


def render_mockup(filename, w, h, expanded=False):
    img = Image.new("RGB", (w, h), BG)
    draw = ImageDraw.Draw(img)
    active_tab = "Chronologie 01" if expanded else "Chronologie 04"
    badge = (
        "Qualité OK · 4.2 actifs/min · 0 image(s) fixe(s)"
        if expanded
        else "Mode libre · 0.0 actifs/min · 0 image(s) fixe(s)"
    )
    badge_col = STATUS_SUCCESS if expanded else TEXT_MUTED
    tx, ty, tw, th = draw_shell(draw, w, h, active_tab=active_tab, badge_text=badge, badge_color=badge_col)

    # Timeline shell
    draw.rectangle([tx, ty, tx + tw, ty + th], fill=PANEL, outline=SEPARATOR)

    # Chronology tabs
    tabs = ["Chronologie 01", "Chronologie 02", "Chronologie 03", "Chronologie 04"]
    cx = tx + 10
    for t in tabs:
        is_act = t == active_tab
        tab_w = 118
        draw.rectangle(
            [cx, ty + 6, cx + tab_w, ty + 28],
            fill=PANEL_RAISED if is_act else STRIP,
            outline=ACCENT if is_act else SEPARATOR,
        )
        draw.text((cx + 10, ty + 10), t, fill=TEXT if is_act else TEXT_MUTED, font=FONT_SM)
        cx += tab_w + 6

    # Toolbar + Ruler
    tb_y = ty + 34
    draw.rectangle([tx + 6, tb_y, tx + tw - 6, tb_y + 26], fill=STRIP)
    draw.text((tx + 14, tb_y + 6), "+   ↺   ↻   ✂   🗑   🧲   🔍", fill=TEXT_MUTED, font=FONT_SM)

    hdr_w = 210
    ruler_y = tb_y + 30
    draw.rectangle([tx + 6, ruler_y, tx + tw - 6, ruler_y + 22], fill=CANVAS, outline=GRID)
    draw.text((tx + hdr_w + 12, ruler_y + 4), "00:00.000        00:04.000        00:08.000        00:12.000", fill=TEXT_MUTED, font=FONT_SM)

    y = ruler_y + 22
    if not expanded:
        # Collapsed preparation banner (24px)
        draw.rectangle([tx + 6, y, tx + hdr_w, y + 24], fill=PANEL_RAISED, outline=SEPARATOR)
        draw.rectangle([tx + 6, y, tx + 10, y + 24], fill=ACCENT)
        draw.text((tx + 16, y + 5), "▸ Préparation · 0/0 · Déplier", fill=TEXT, font=FONT_SM)
        draw.rectangle([tx + hdr_w, y, tx + tw - 6, y + 24], fill=PANEL_RAISED, outline=SEPARATOR)
        draw.text((tx + hdr_w + 14, y + 5), "Chronologie libre (aucun script ni audio imposé)", fill=TEXT_MUTED, font=FONT_SM)
        y += 24
    else:
        # Expanded preparation (Script / Real Audio Waveform / Visuels · Recherche)
        for label, sub, col, row_h in [
            ("Script / Passages", "· 54 passages · Doc Visuels", STATUS_SUCCESS, 38),
            ("Voix · Waveform", "· A1 · narration-v2-e.ao.mp3 (Réel)", WARNING, 34),
            ("Visuels · Recherche (V1)", "· 1 placé · Placements libres", ACCENT, 52),
        ]:
            draw.rectangle([tx + 6, y, tx + hdr_w, y + row_h], fill=PANEL, outline=SEPARATOR)
            draw.rectangle([tx + 6, y, tx + 10, y + row_h], fill=col)
            draw.text((tx + 16, y + 4), label, fill=TEXT, font=FONT_SM)
            draw.text((tx + 16, y + 19), sub, fill=TEXT_MUTED, font=FONT_SM)
            draw.rectangle([tx + hdr_w, y, tx + tw - 6, y + row_h], fill=PANEL_RAISED, outline=GRID)
            if "Waveform" in label:
                # Real clip block + varied peaks
                draw.rectangle([tx + hdr_w + 12, y + 4, tx + hdr_w + 460, y + row_h - 4], fill=CLIP_AUDIO_BODY, outline=WARNING)
                for px in range(tx + hdr_w + 18, tx + hdr_w + 454, 4):
                    amp = ((px * 13) % 11) + 2
                    mid = y + row_h // 2
                    draw.line([px, mid - amp, px, mid + amp], fill=STATUS_SUCCESS)
            elif "Recherche" in label:
                draw.rectangle([tx + hdr_w + 20, y + 8, tx + hdr_w + 220, y + row_h - 8], fill=CLIP_AUDIO_BODY, outline=ACCENT)
                draw.text((tx + hdr_w + 30, y + 18), "Placement libre (00:00–00:04)", fill=TEXT, font=FONT_SM)
            y += row_h

    # Montage banner
    draw.rectangle([tx + 6, y, tx + tw - 6, y + 20], fill=PANEL_RAISED, outline=SEPARATOR)
    draw.rectangle([tx + 6, y, tx + 10, y + 20], fill=STATUS_SUCCESS)
    draw.text((tx + 16, y + 3), f"Montage · {active_tab}", fill=TEXT, font=FONT_SM)
    y += 20

    # Real tracks
    for i in range(3):
        if y + 36 > ty + th - 6:
            break
        draw.rectangle([tx + 6, y, tx + hdr_w, y + 36], fill=CANVAS, outline=GRID)
        draw.text((tx + 18, y + 10), f"Piste {i + 1}", fill=TEXT, font=FONT_SM)
        draw.rectangle([tx + hdr_w, y, tx + tw - 6, y + 36], fill=CANVAS, outline=GRID)
        if i == 0 and not expanded:
            draw.text((tx + hdr_w + 16, y + 10), "Glisser un visuel de la galerie sur une piste", fill=TEXT_MUTED, font=FONT_SM)
        y += 36

    img.save(OUT / filename)


render_mockup("proposal-visuels-timeline-free-collapsed-1920x1028.png", 1920, 1028, expanded=False)
render_mockup("proposal-visuels-timeline-expanded-audio-1920x1028.png", 1920, 1028, expanded=True)
render_mockup("proposal-visuels-timeline-free-collapsed-1280x820.png", 1280, 820, expanded=False)
print("Mockups generated.")
