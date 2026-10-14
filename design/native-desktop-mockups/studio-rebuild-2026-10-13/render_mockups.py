from __future__ import annotations

from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
OUT = ROOT / "mockups"
FIXTURES = ROOT / "fixtures"
FONT_DIR = Path(r"C:\Windows\Fonts")

INK = "#0D1417"
SURFACE = "#141D21"
SURFACE_2 = "#1A262A"
SURFACE_3 = "#202E32"
EDGE = "#2D3E42"
TEXT = "#E8F0ED"
MUTED = "#9BAEAA"
FAINT = "#647773"
MINT = "#34D6AC"
MINT_DIM = "#173D35"
AMBER = "#F0B44A"
AMBER_DIM = "#3B3020"
BLUE = "#78B9FF"
BLUE_DIM = "#1E3444"
RED = "#F07869"
SHELL = "#E9EEEA"
SHELL_EDGE = "#D1DAD4"


def font(size: int, weight: str = "regular", mono: bool = False) -> ImageFont.FreeTypeFont:
    candidates = []
    if mono:
        candidates.extend(["CascadiaCode.ttf", "consola.ttf"])
    elif weight == "bold":
        candidates.extend(["segoeuib.ttf", "arialbd.ttf"])
    elif weight == "semibold":
        candidates.extend(["seguisb.ttf", "segoeuib.ttf"])
    candidates.extend(["segoeui.ttf", "arial.ttf"])
    for name in candidates:
        candidate = FONT_DIR / name
        if candidate.exists():
            return ImageFont.truetype(str(candidate), size)
    return ImageFont.load_default()


def rounded(draw: ImageDraw.ImageDraw, box, fill, outline=None, radius=8, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def label(draw, x, y, value, size=13, color=TEXT, weight="regular", mono=False, anchor=None):
    draw.text((x, y), value, font=font(size, weight, mono), fill=color, anchor=anchor)


def wrapped(draw, x, y, value, width, size=13, color=TEXT, line_gap=4, weight="regular"):
    f = font(size, weight)
    words = value.split()
    lines, current = [], ""
    for word in words:
        candidate = word if not current else f"{current} {word}"
        if draw.textlength(candidate, font=f) <= width or not current:
            current = candidate
        else:
            lines.append(current)
            current = word
    if current:
        lines.append(current)
    line_height = size + line_gap
    for index, line in enumerate(lines):
        draw.text((x, y + index * line_height), line, font=f, fill=color)
    return y + len(lines) * line_height


def rule(draw, x1, y1, x2, y2, color=EDGE, width=1):
    draw.line((x1, y1, x2, y2), fill=color, width=width)


def button(draw, box, text, active=False, disabled=False, primary=False, compact=False):
    x1, y1, x2, y2 = box
    h = y2 - y1
    if disabled:
        fill, border, ink = "#222C2F", "#344145", "#71817E"
    elif primary:
        fill, border, ink = MINT, MINT, INK
    elif active:
        fill, border, ink = MINT_DIM, "#24745F", MINT
    else:
        fill, border, ink = SURFACE_2, EDGE, TEXT
    rounded(draw, box, fill, border, radius=7)
    f = font(11 if compact else 12, "semibold" if active or primary else "regular")
    tw = draw.textlength(text, font=f)
    draw.text(((x1 + x2 - tw) / 2, y1 + max(3, (h - f.size) / 2 - 1)), text, font=f, fill=ink)


def chip(draw, x, y, text, color=MINT, fill=MINT_DIM, size=11, pad_x=9, h=24):
    f = font(size, "semibold")
    width = draw.textlength(text, font=f) + pad_x * 2
    rounded(draw, (x, y, x + width, y + h), fill, None, radius=h // 2)
    draw.text((x + pad_x, y + (h - f.size) / 2 - 1), text, font=f, fill=color)
    return width


def draw_shell(im: Image.Image):
    draw = ImageDraw.Draw(im)
    w, _ = im.size
    draw.rectangle((0, 0, w, 39), fill=SHELL)
    rule(draw, 0, 39, w, 39, SHELL_EDGE)
    x = 12
    for text in ("Fichier", "Modifier", "Affichage", "Aide"):
        tw = draw.textlength(text, font=font(11))
        rounded(draw, (x, 5, x + tw + 20, 30), "#F3F6F3", SHELL_EDGE, 5)
        label(draw, x + 10, 10, text, 11, "#4B5C57")
        x += int(tw + 28)
    x += 18
    for text, active in (("Projets", False), ("Atelier natif", False), ("Outils web", False), ("Studio de montage", True)):
        tw = draw.textlength(text, font=font(12, "semibold" if active else "regular"))
        width = int(tw + 32)
        if active:
            rounded(draw, (x, 4, x + width, 32), "#D9EFE8", "#9AC8B8", 7)
        label(draw, x + 15, 10, text, 12, "#008768" if active else "#687771", "semibold" if active else "regular")
        x += width + 9
    label(draw, w - 102, 10, "◉   ▣   ▤", 14, "#53645E", anchor="ra")


def draw_artwork(path: Path, variant: int, size=(960, 540)):
    w, h = size
    palettes = [
        ((13, 27, 39), (14, 24, 27), (35, 58, 68), (225, 160, 75)),
        ((18, 34, 35), (12, 24, 25), (31, 79, 69), (186, 207, 130)),
        ((34, 27, 42), (16, 21, 28), (88, 55, 78), (228, 173, 117)),
        ((18, 31, 39), (11, 21, 27), (39, 67, 79), (128, 194, 184)),
    ]
    top, bottom, ridge, sun = palettes[(variant - 1) % len(palettes)]
    im = Image.new("RGB", size)
    pix = im.load()
    for y in range(h):
        t = y / max(1, h - 1)
        row = tuple(int(top[i] * (1 - t) + bottom[i] * t) for i in range(3))
        for x in range(w):
            pix[x, y] = row
    d = ImageDraw.Draw(im)
    cx = int(w * (0.78 if variant % 2 else 0.72))
    cy = int(h * 0.23)
    r = int(h * 0.105)
    d.ellipse((cx-r, cy-r, cx+r, cy+r), fill=sun)
    d.polygon([(0, int(h*.70)), (int(w*.20), int(h*.58)), (int(w*.39), int(h*.70)), (int(w*.57), int(h*.59)), (w, int(h*.72)), (w, int(h*.82)), (0, int(h*.82))], fill=ridge)
    d.polygon([(0, int(h*.77)), (int(w*.23), int(h*.68)), (int(w*.46), int(h*.81)), (int(w*.66), int(h*.70)), (w, int(h*.79)), (w, h), (0, h)], fill=(10, 20, 24))
    # A restrained silhouette anchors the composition without implying a real person.
    sx, sy = int(w*.66), int(h*.58)
    black = (8, 16, 20)
    d.ellipse((sx-13, sy-74, sx+13, sy-48), fill=black)
    d.line((sx, sy-49, sx-8, sy+8), fill=black, width=15)
    d.line((sx-2, sy-35, sx-52, sy-7), fill=black, width=11)
    d.line((sx-3, sy-33, sx+42, sy-6), fill=black, width=11)
    d.line((sx-8, sy+5, sx-55, sy+52), fill=black, width=13)
    d.line((sx-8, sy+4, sx+42, sy+42), fill=black, width=13)
    titles = [
        ("LA DISCIPLINE", "PRÉCÈDE", "LA MOTIVATION"),
        ("LE CHOIX", "FAIT", "LA DIFFÉRENCE"),
        ("ON RÉPÈTE", "MÊME SANS", "ENVIE"),
        ("CONTINUER", "CHANGE", "TOUT"),
    ]
    lines = titles[(variant - 1) % len(titles)]
    title_font = font(int(h*.083), "bold")
    y = int(h*.26)
    for index, title in enumerate(lines):
        d.text((int(w*.075), y + index*int(h*.105)), title, font=title_font, fill=sun if index == 1 else "#F0F1EA")
    im.save(path)
    return im


def draw_header(draw, w, compact=False, project=True):
    draw.rectangle((0, 40, w, 112 if not compact else 125), fill="#11191C")
    label(draw, 18, 49, "STUDIO", 10, MINT, "bold")
    label(draw, 18, 64, "Studio de montage", 21 if not compact else 18, TEXT, "semibold")
    status = "Espace de travail · frame de conception" if project else "Espace de travail · aucun projet sélectionné"
    label(draw, 20, 91 if not compact else 91, status, 11, MUTED)
    project_x = 322 if w >= 1100 else 300
    label(draw, project_x, 48, "PROJET ACTIF", 9, MUTED, "semibold")
    project_text = "Diagnostic natif — fixture synthétique" if project else "Choisir un projet…"
    pw = min(370, w - project_x - 440)
    if pw < 210:
        pw = max(210, w - project_x - 20)
    rounded(draw, (project_x, 64, project_x + pw, 98), SURFACE_2, EDGE, 6)
    label(draw, project_x + 12, 75, project_text, 12, TEXT if project else MUTED)
    label(draw, project_x + pw - 18, 73, "▾", 14, MUTED, anchor="ma")
    right = w - 18
    button(draw, (right-158, 58, right, 91), "Importer des médias", disabled=True, compact=compact)
    button(draw, (right-325, 58, right-166, 91), "Exporter la timeline", disabled=True, compact=compact)
    chip(draw, right-475, 63, "Éditeur proposé", color=MINT, fill=MINT_DIM, size=10, h=25)


def draw_viewbar(draw, w, y, mode, board, compact=False, drawer=False):
    h = 48 if not compact else 55
    draw.rectangle((0, y, w, y+h), fill="#182226")
    rule(draw, 0, y, w, y, EDGE)
    button(draw, (14, y+8, 124, y+h-8), "Bibliothèque", active=drawer, compact=compact)
    x = 139
    label(draw, x, y+17, "APERÇU", 9, MUTED, "semibold")
    x += 58
    bw = 145 if not compact else 123
    button(draw, (x, y+7, x+bw, y+h-7), "Frame sélectionnée", active=(mode=="design"), compact=compact)
    x += bw + 4
    button(draw, (x, y+7, x+112, y+h-7), "Lecteur vidéo", active=(mode=="video"), compact=compact)
    x += 126
    rule(draw, x, y+10, x, y+h-10, EDGE)
    x += 12
    label(draw, x, y+17, "NAVIGATION", 9, MUTED, "semibold")
    x += 79
    button(draw, (x, y+7, x+150, y+h-7), "Frames de conception", active=board, compact=compact)
    x += 154
    button(draw, (x, y+7, x+84, y+h-7), "Timeline", active=not board, compact=compact)
    if w > 1300:
        label(draw, w-18, y+17, "ÉTAT SYNTHÉTIQUE · PLAN DE CONCEPTION", 9, FAINT, anchor="ra")
    return y+h


def draw_art_view(draw, art, box, label_text="STYLEFRAME · DONNÉES SYNTHÉTIQUES"):
    x1, y1, x2, y2 = box
    rounded(draw, box, "#080D0F", "#293A3E", 8)
    label(draw, x1+12, y1+10, label_text, 9, MUTED, "semibold")
    avail = (x2-x1-30, y2-y1-38)
    image = art.copy()
    image.thumbnail(avail, Image.Resampling.LANCZOS)
    px = x1 + (x2-x1-image.width)//2
    py = y1 + 26 + max(0, (avail[1]-image.height)//2)
    draw._image.paste(image, (px, py))


def panel(draw, box, title, count=None):
    rounded(draw, box, SURFACE, EDGE, 10)
    x1, y1, x2, _ = box
    label(draw, x1+16, y1+12, title, 17, TEXT, "semibold")
    if count is not None:
        chip(draw, x2-46, y1+10, str(count), color=MINT, fill=MINT_DIM, size=10, pad_x=9, h=23)
    rule(draw, x1+14, y1+42, x2-14, y1+42, EDGE)


def draw_comment_design(draw, box, compact=False):
    x1, y1, x2, y2 = box
    panel(draw, box, "Commentaires", 1)
    x = x1 + 14
    y = y1 + 53
    for text in ("Corriger", "Refaire", "Remarque"):
        width = 82 if text != "Remarque" else 90
        button(draw, (x, y, x+width, y+27), text, active=(text=="Corriger"), compact=compact)
        x += width + 5
    y += 36
    rounded(draw, (x1+14, y, x2-14, y+102), SURFACE_2, EDGE, 7)
    chip(draw, x1+26, y+10, "À vérifier", color=AMBER, fill=AMBER_DIM, size=10, h=22)
    label(draw, x1+27, y+41, "Le titre manque d’espace", 12, TEXT, "semibold")
    wrapped(draw, x1+27, y+60, "autour du sujet.", x2-x1-56, 12, MUTED)
    label(draw, x1+27, y+83, "Agent · marge augmentée de 8 %", 10, FAINT)
    y += 110
    button(draw, (x1+14, y, x2-14, y+30), "✓ Accepter la correction", primary=True, compact=compact)
    y += 35
    button(draw, (x1+14, y, x2-14, y+29), "Demander une nouvelle correction", compact=compact)
    y += 40
    label(draw, x1+16, y, "NOUVEAU RETOUR · VERSION CIBLÉE", 9, MUTED, "semibold")
    y += 20
    for text, width in (("Texte", 62), ("Point", 60), ("Zone", 58)):
        button(draw, (x1+14, y, x1+14+width, y+26), text, active=(text=="Texte"), compact=compact)
        x1 += width + 4
    # Restore the panel origin for remaining fields after compact row placement.
    panel_x = box[0]
    x1 = panel_x
    y += 34
    rounded(draw, (x1+14, y, x2-14, y+58), "#10191C", EDGE, 6)
    wrapped(draw, x1+25, y+9, "Décris précisément ce qui fonctionne ou ce qui doit changer…", x2-x1-52, 11, MUTED, 3)
    y += 66
    label(draw, x1+16, y+1, "Brouillon sauvegardé sur cet ordinateur", 9, FAINT)
    button(draw, (x2-154, y-5, x2-14, y+26), "Publier le retour", primary=True, compact=compact)


def draw_comment_video(draw, box, compact=False):
    x1, y1, x2, y2 = box
    panel(draw, box, "Commentaires", 1)
    x = x1+14
    y = y1+51
    labels = (("Tous", 48), ("À corriger", 80), ("En cours", 74), ("À vérifier", 78), ("Résolus", 68))
    for text, width in labels:
        if x+width > x2-12:
            x=x1+14
            y += 31
        button(draw, (x, y, x+width, y+26), text, active=(text=="À corriger"), compact=compact)
        x += width+3
    y += 36
    rounded(draw, (x1+14, y, x2-14, y+119), SURFACE_2, EDGE, 7)
    rounded(draw, (x1+25, y+12, x1+41, y+28), MINT_DIM, "#2D8B70", 4)
    label(draw, x1+53, y+11, "00:01.000 · image 25", 11, MINT, "semibold", mono=True)
    chip(draw, x2-111, y+9, "À corriger", color=AMBER, fill=AMBER_DIM, size=9, h=21)
    wrapped(draw, x1+25, y+42, "Le sujet est trop proche du bord à cet instant.", x2-x1-55, 12, TEXT, 4)
    label(draw, x1+25, y+75, "Preuve PNG exacte · enregistrée", 9, MUTED)
    bx = x1+25
    for text, width in (("Modifier", 76), ("Historique", 86), ("Retirer", 70)):
        button(draw, (bx, y+89, bx+width, y+112), text, compact=True)
        bx += width+5
    y += 128
    button(draw, (x1+14, y, x1+224, y+28), "Ajouter un commentaire · C", active=True, compact=compact)
    y += 36
    rule(draw, x1+14, y, x2-14, y, EDGE)
    y += 11
    label(draw, x1+16, y, "DEMANDE GROUPÉE", 9, MUTED, "semibold")
    label(draw, x1+16, y+19, "0 remarque(s) sélectionnée(s) pour cette version", 9, FAINT)
    button(draw, (x1+14, y+41, x1+226, y+69), "Demander les corrections", disabled=True, compact=True)


def draw_frame_card(draw, art, x, y, w, title, version, status, selected=False, compact=False):
    h = 72 if compact else 82
    rounded(draw, (x, y, x+w, y+h), SURFACE_2 if not selected else "#18372F", MINT if selected else EDGE, 6, 2 if selected else 1)
    thumb_w = 102 if not compact else 76
    thumb_h = h-10
    thumb = art.copy()
    thumb.thumbnail((thumb_w, thumb_h), Image.Resampling.LANCZOS)
    draw._image.paste(thumb, (x+5, y+5))
    tx = x+thumb_w+14
    label(draw, tx, y+8, title, 11 if compact else 12, TEXT, "semibold")
    label(draw, tx, y+28, version, 9, MUTED)
    color = AMBER if status=="À vérifier" else BLUE if status=="Remarque" else MINT if status=="Validée" else MUTED
    label(draw, tx, y+48, status, 9, color)


def draw_board(draw, im, box, arts, compact=False):
    x1,y1,x2,y2 = box
    rounded(draw, box, SURFACE, EDGE, 10)
    label(draw, x1+16, y1+12, "Frames de conception", 16 if not compact else 14, TEXT, "semibold")
    label(draw, x1+205, y1+16, "3 scènes · 4 images · planche r05", 10, MUTED)
    button(draw, (x2-300, y1+8, x2-14, y1+38), "Valider la planche et autoriser l’animation", disabled=True, compact=True)
    rule(draw, x1+14, y1+47, x2-14, y1+47, EDGE)
    chip(draw, x1+15, y1+55, "À vérifier", color=AMBER, fill=AMBER_DIM, size=9, h=20)
    label(draw, x1+103, y1+59, "1 correction(s) attendent une prise en charge ou une vérification.", 10, MUTED)
    row_y = y1+83
    gap = 7
    lane_label = 136 if not compact else 99
    row_h = min(83 if not compact else 72, max(58, (y2-row_y-12)//3-gap))
    scenes = [
        ("SCÈNE 01", "Ouverture", [(arts[0], "L’éveil", "v02 · v03", "À vérifier", True), (arts[1], "Plan serré", "v01", "Remarque", False)]),
        ("SCÈNE 02", "Le déclic", [(arts[2], "Le choix", "v01", "Proposition à vérifier", False)]),
        ("SCÈNE 03", "Rituel", [(arts[3], "Dernière répétition", "v01", "Validée", False)]),
    ]
    content_w = x2-x1-32-lane_label-12
    for idx, (kicker, scene, frames) in enumerate(scenes):
        y = row_y+idx*(row_h+gap)
        rounded(draw, (x1+12, y, x2-12, y+row_h), "#111A1D", "#25363A", 6)
        label(draw, x1+24, y+9, kicker, 8, MINT, "semibold")
        label(draw, x1+24, y+26, scene, 12 if not compact else 10, TEXT, "semibold")
        label(draw, x1+24, y+row_h-18, f"{len(frames)} image(s)", 8, MUTED)
        start_x = x1+12+lane_label
        frame_gap = 7
        n = len(frames)
        card_w = min(360 if not compact else 255, (content_w-frame_gap*(n-1))//n)
        if compact:
            card_w = min(245, card_w)
        for frame_idx, (art, title, version, status, selected) in enumerate(frames):
            draw_frame_card(draw, art, start_x+frame_idx*(card_w+frame_gap), y+5, card_w, title, version, status, selected, compact)
    if compact:
        label(draw, x2-16, y2-16, "Défilement horizontal →", 8, FAINT, anchor="ra")


def draw_timeline(draw, box, compact=False):
    x1,y1,x2,y2=box
    rounded(draw, box, "#10181B", "#314247", 10)
    label(draw, x1+16, y1+12, "Timeline", 16 if not compact else 14, TEXT, "semibold")
    label(draw, x1+96, y1+16, "Rendu sélectionné · lecture seule", 9, MUTED)
    x=x1+330 if not compact else x1+14
    y=y1+8 if not compact else y1+39
    for text, width, enabled in (("Annuler",63,False),("Rétablir",68,False),("Sélection",74,True),("Lame",52,False),("Aimant",65,False),("Lier",48,False),("+ Piste",66,False)):
        button(draw,(x,y,x+width,y+26),text,active=(text=="Sélection"),disabled=(not enabled),compact=True)
        x+=width+5
    label(draw,x2-18,y1+15,"Zoom 100 %     −     Ajuster",9,MUTED,anchor="ra")
    ruler_y=y1+(76 if not compact else 89)
    label_w=77 if not compact else 45
    timeline_left=x1+label_w
    rule(draw,timeline_left,ruler_y,x2-14,ruler_y,"#43565B")
    total_w=x2-14-timeline_left
    for i in range(9):
        x=timeline_left+int(total_w*i/8)
        rule(draw,x,ruler_y,x,ruler_y+14,"#405156")
        label(draw,x+4,ruler_y+3,f"00:{i*5:02d}",8,FAINT,mono=True)
    row_top=ruler_y+22
    row_h=max(33,min(48,(y2-row_top-12)//4))
    rows=[("V2","TITRES"),("V1","VIDÉO"),("A1","VOIX OFF"),("A2","MUSIQUE")]
    for i,(code,name) in enumerate(rows):
        y=row_top+i*row_h
        if y+row_h>y2-6: break
        draw.rectangle((x1+8,y,x2-8,y+row_h-1),fill="#172125" if i%2==0 else "#1A262A")
        label(draw,x1+14,y+7,code,9,TEXT,"semibold")
        label(draw,x1+(43 if not compact else 34),y+8,name,7,MUTED)
        if code=="V1":
            clip=(timeline_left+2,y+5,x2-16,y+row_h-5)
            rounded(draw,clip,"#254156","#4C7D96",5)
            label(draw,clip[0]+10,clip[1]+5,"Rendu · Version 1 · lecture seule",9,TEXT)
        if code=="A1":
            label(draw,timeline_left+10,y+8,"Sélectionnez un rendu pour afficher la piste audio.",8,FAINT)
    marker_x=timeline_left+int(total_w*.25)
    draw.polygon([(marker_x,ruler_y-5),(marker_x-5,ruler_y+3),(marker_x+5,ruler_y+3)],fill=AMBER)
    rule(draw,marker_x,row_top-2,marker_x,y2-14,MINT,2)
    label(draw,x1+14,y2-16,"Les marqueurs de commentaire restent liés à l’image.",8,FAINT)


def draw_studio_header(draw, w, compact=False, project=True):
    end = 130 if compact else 114
    draw.rectangle((0, 40, w, end), fill=INK)
    label(draw, 18, 47, "STUDIO", 9, MINT, "bold")
    label(draw, 18, 64, "Studio de montage", 19 if compact else 21, TEXT, "semibold")
    project_x = 250 if compact else 320
    label(draw, project_x, 47, "PROJET ACTIF", 9, MUTED, "semibold")
    project_w = 390 if compact else 410
    rounded(draw, (project_x, 63, project_x + project_w, 95), SURFACE_2, EDGE, 6)
    label(draw, project_x + 12, 72, "Diagnostic natif — fixture synthétique" if project else "Choisir un projet…", 11, TEXT if project else MUTED)
    label(draw, project_x + project_w - 15, 70, "⌄", 14, MUTED, anchor="ra")
    if compact:
        chip(draw, 18, 98, "Éditeur proposé", color=MINT, fill=MINT_DIM, size=9, h=25)
        button(draw, (184, 96, 348, 126), "Exporter la timeline", disabled=True, compact=True)
        button(draw, (356, 96, 520, 126), "Importer des médias", disabled=True, compact=True)
    else:
        button(draw, (w - 326, 60, w - 174, 93), "Exporter la timeline", disabled=True, compact=True)
        button(draw, (w - 164, 60, w - 18, 93), "Importer des médias", disabled=True, compact=True)
        chip(draw, w - 496, 64, "Éditeur proposé", color=MINT, fill=MINT_DIM, size=10, h=25)
    return end


def draw_studio_navigation(draw, w, y, mode, compact=False, drawer=False):
    h = 49
    draw.rectangle((0, y, w, y + h), fill=SURFACE)
    rule(draw, 0, y, w, y, EDGE)
    labels = [
        ("board", "Frames de conception", 177 if compact else 190),
        ("frame", "Frame sélectionnée", 163 if compact else 176),
        ("video", "Lecteur vidéo", 136 if compact else 147),
        ("timeline", "Timeline", 92 if compact else 102),
    ]
    x = 16
    for key, text, width in labels:
        button(draw, (x, y + 7, x + width, y + 42), text, active=(mode == key), compact=compact)
        x += width + 5
    rule(draw, x + 2, y + 10, x + 2, y + 39, EDGE)
    x += 14
    button(draw, (x, y + 7, x + 120, y + 42), "Bibliothèque", active=drawer, compact=compact)
    if w >= 1300:
        label(draw, w - 18, y + 18, "PLAN DE CONCEPTION · DONNÉES SYNTHÉTIQUES", 9, FAINT, anchor="ra")
    return y + h


def draw_large_frame_card(draw, art, box, title, meta, status, selected=False, compact=False):
    x1, y1, x2, y2 = (int(value) for value in box)
    border = MINT if selected else EDGE
    fill = "#183B32" if selected else SURFACE_2
    rounded(draw, box, fill, border, 8, 2 if selected else 1)
    pad = 8 if compact else 10
    image_w = int(min((x2 - x1) * (0.39 if not compact else 0.34), 222 if not compact else 122))
    image_h = int(min(y2 - y1 - pad * 2, image_w * 9 / 16))
    thumb = art.copy()
    thumb.thumbnail((image_w, image_h), Image.Resampling.LANCZOS)
    image_x = x1 + pad
    image_y = y1 + (y2 - y1 - thumb.height) // 2
    rounded(draw, (image_x, image_y, image_x + thumb.width, image_y + thumb.height), "#080D0F", None, 4)
    draw._image.paste(thumb, (image_x, image_y))
    text_x = image_x + image_w + 12
    label(draw, text_x, y1 + 15, title, 12 if compact else 14, TEXT, "semibold")
    label(draw, text_x, y1 + 36, meta, 9 if compact else 10, MUTED)
    label(draw, text_x, y1 + 56, status, 9, AMBER if "vérifier" in status.lower() else MINT)
    if selected:
        chip(draw, text_x, y2 - 28, "SÉLECTIONNÉE", color=MINT, fill=MINT_DIM, size=8, h=19)


def draw_storyboard_page(draw, im, arts, bounds, compact=False):
    x1, y1, x2, y2 = bounds
    header_h = 62 if compact else 72
    rounded(draw, (x1, y1, x2, y1 + header_h), SURFACE, EDGE, 9)
    label(draw, x1 + 16, y1 + 9, "PLANCHE DE CONCEPTION", 9, MINT, "semibold")
    label(draw, x1 + 16, y1 + 25, "3 scènes · 4 frames · planche r05", 14 if compact else 17, TEXT, "semibold")
    chip(draw, x1 + (270 if compact else 330), y1 + 20, "1 retour à vérifier", color=AMBER, fill=AMBER_DIM, size=9 if compact else 10, h=24)
    approve_w = 270 if compact else 310
    button(draw, (x2 - approve_w - 132, y1 + 16, x2 - approve_w - 18, y1 + 47), "Actualiser la planche", compact=True)
    button(draw, (x2 - approve_w - 12, y1 + 16, x2 - 12, y1 + 47), "Valider la planche et autoriser l’animation", disabled=True, compact=True)

    scene_data = [
        ("01", "Ouverture", "2 frames", [(arts[0], "L’éveil", "v02 → v03", "À vérifier", True), (arts[1], "Plan serré", "v01", "Remarque", False)]),
        ("02", "Le déclic", "1 frame", [(arts[2], "Le choix", "v01", "Proposition à vérifier", False)]),
        ("03", "Rituel", "1 frame", [(arts[3], "Dernière répétition", "v01", "Validée", False)]),
    ]
    gap = 8 if compact else 12
    rows_top = y1 + header_h + gap
    usable = y2 - rows_top
    row_h = (usable - gap * 2) / 3
    rail_w = 142 if compact else 208
    for row_index, (number, scene_title, count, frames) in enumerate(scene_data):
        ry = rows_top + row_index * (row_h + gap)
        rounded(draw, (x1, ry, x2, ry + row_h), "#131D20", EDGE, 8)
        label(draw, x1 + 14, ry + 14, f"SCÈNE {number}", 9, MINT, "semibold")
        label(draw, x1 + 14, ry + 36, scene_title, 16 if compact else 18, TEXT, "semibold")
        label(draw, x1 + 14, ry + 62, count, 10, MUTED)
        label(draw, x1 + 14, ry + 81, "Proposition à vérifier" if row_index < 2 else "Image validée", 9, FAINT)
        rule(draw, x1 + rail_w, ry + 12, x1 + rail_w, ry + row_h - 12, EDGE)
        cards_x = x1 + rail_w + 12
        cards_right = x2 - 12
        card_gap = 8
        card_w = min(500 if not compact else 365, (cards_right - cards_x - card_gap) / 2)
        card_h = row_h - 20
        for card_index, (art, title, meta, status, selected) in enumerate(frames):
            cx = cards_x + card_index * (card_w + card_gap)
            draw_large_frame_card(
                draw, art, (cx, ry + 10, cx + card_w, ry + 10 + card_h),
                title, meta, status, selected=selected, compact=compact,
            )


def draw_reader_page(draw, im, art, stage_box, compact=False, timeline=False):
    sx, sy, sx2, sy2 = stage_box
    rounded(draw, stage_box, SURFACE, EDGE, 10)
    label(draw, sx + 16, sy + 12, "RENDU · VERSION 1", 9, MUTED, "semibold")
    label(draw, sx2 - 16, sy + 13, "16:9 · lecture seule", 9, FAINT, anchor="ra")
    controls_h = 74 if timeline else 86
    image_limit = (380 if compact else 550) if not timeline else (230 if compact else 440)
    image_h = min(image_limit, sy2 - sy - controls_h - 56)
    image_w = int(image_h * 16 / 9)
    image_x = sx + (sx2 - sx - image_w) // 2
    image_y = sy + 37
    draw_art_view(draw, art, (image_x, image_y, image_x + image_w, image_y + image_h), "APERÇU · CONTENU SYNTHÉTIQUE")
    transport_y = sy2 - controls_h - 10
    rounded(draw, (sx + 12, transport_y, sx2 - 12, sy2 - 10), SURFACE_2, EDGE, 7)
    label(draw, sx + 24, transport_y + 11, "00:01.000", 15 if not compact else 12, TEXT, "semibold", mono=True)
    label(draw, sx + 124, transport_y + 15, "/ 00:03.000", 10, MUTED, mono=True)
    labels = [("|◀", 34), ("◀", 32), ("▶", 38), ("▶|", 34), ("−1 s", 45), ("+1 s", 45)]
    total = sum(width for _, width in labels) + 5 * (len(labels) - 1)
    cx = sx + (sx2 - sx - total) // 2
    for text, width in labels:
        button(draw, (cx, transport_y + 9, cx + width, transport_y + 35), text, active=(text == "▶"), compact=True)
        cx += width + 5
    label(draw, sx2 - 25, transport_y + 14, "Volume  ▰━━  Son", 9, MUTED, anchor="ra")


def draw_redesigned_timeline(draw, box):
    x1, y1, x2, y2 = box
    rounded(draw, box, "#111A1D", EDGE, 10)
    label(draw, x1 + 14, y1 + 10, "Timeline", 15, TEXT, "semibold")
    label(draw, x1 + 92, y1 + 14, "Rendu sélectionné · lecture seule", 9, MUTED)
    toolbar = [("Annuler", True), ("Rétablir", True), ("Sélection", False), ("Lame", True), ("Aimant", True), ("Lier", True), ("+ Piste", True)]
    tx = x1 + 328
    for text, disabled in toolbar:
        width = 64 if len(text) < 8 else 78
        button(draw, (tx, y1 + 8, tx + width, y1 + 34), text, active=(text == "Sélection"), disabled=disabled, compact=True)
        tx += width + 4
    label(draw, x2 - 130, y1 + 15, "Zoom 100 %   −   +   Ajuster", 9, MUTED, anchor="ra")
    top = y1 + 44
    ruler_h = 26
    left = x1 + 92
    rule(draw, left, top, x2 - 12, top, EDGE)
    for i, t in enumerate(("00:00", "00:05", "00:10", "00:15", "00:20", "00:25", "00:30")):
        xx = left + (x2 - 12 - left) * i / 6
        rule(draw, xx, top, xx, top + ruler_h, EDGE)
        label(draw, xx + 4, top + 5, t, 8, MUTED, mono=True)
    lane_h = max(28, (y2 - top - ruler_h - 14) / 4)
    names = [("V2", "TITRES"), ("V1", "VIDÉO"), ("A1", "VOIX OFF"), ("A2", "MUSIQUE")]
    for i, (code, name) in enumerate(names):
        ly = top + ruler_h + i * lane_h
        rounded(draw, (x1 + 8, ly + 1, x2 - 8, ly + lane_h - 1), SURFACE_2 if i % 2 == 0 else "#182326", None, 3)
        label(draw, x1 + 18, ly + lane_h / 2, code, 9, TEXT, "semibold", anchor="lm")
        label(draw, x1 + 48, ly + lane_h / 2, name, 8, MUTED, anchor="lm")
    clip_y = top + ruler_h + lane_h + 5
    rounded(draw, (left + 3, clip_y, x2 - 16, clip_y + lane_h - 10), "#233D4B", "#4C778C", 5)
    label(draw, left + 12, clip_y + 6, "Rendu · Version 1 · lecture seule", 9, TEXT)
    marker_x = left + (x2 - 12 - left) * 0.28
    draw.polygon([(marker_x, top - 5), (marker_x - 5, top + 4), (marker_x + 5, top + 4)], fill=AMBER)
    draw.line((marker_x, top + 5, marker_x, y2 - 10), fill=MINT, width=2)


def draw_library_drawer(im, draw, bounds, compact=False):
    x1, y1, x2, y2 = bounds
    overlay = Image.new("RGBA", im.size, (0, 0, 0, 106))
    im = Image.alpha_composite(im.convert("RGBA"), overlay).convert("RGB")
    draw = ImageDraw.Draw(im)
    draw._image = im
    dw = min(370 if not compact else 342, x2 - x1)
    dx = x2 - dw
    rounded(draw, (dx, y1 + 4, x2, y2 - 14), "#172226", "#486067", 11, 2)
    label(draw, dx + 16, y1 + 19, "Bibliothèque", 18, TEXT, "semibold")
    label(draw, x2 - 21, y1 + 20, "×", 20, MUTED, anchor="ra")
    tab_y = y1 + 52
    widths = (("Compositions", 110), ("Assets", 76), ("Rendus", 74))
    tx = dx + 13
    for text, width in widths:
        button(draw, (tx, tab_y, tx + width, tab_y + 29), text, active=(text == "Rendus"), compact=True)
        tx += width + 4
    rounded(draw, (dx + 14, tab_y + 40, x2 - 14, tab_y + 70), "#10181B", EDGE, 6)
    label(draw, dx + 24, tab_y + 49, "Rechercher dans le projet…", 10, FAINT)
    label(draw, dx + 15, tab_y + 85, "RENDUS", 9, MUTED, "semibold")
    button(draw, (x2 - 126, tab_y + 78, x2 - 14, tab_y + 105), "Actualiser", compact=True)
    button(draw, (dx + 14, tab_y + 116, x2 - 14, tab_y + 147), "＋ Ajouter un rendu…", active=True, compact=True)
    card_y = tab_y + 157
    rounded(draw, (dx + 14, card_y, x2 - 14, card_y + 133), "#1B292D", MINT, 7, 2)
    label(draw, dx + 26, card_y + 12, "Rendu de démonstration", 12, TEXT, "semibold")
    label(draw, dx + 26, card_y + 36, "1 version · 1 remarque ouverte", 9, MUTED)
    label(draw, dx + 26, card_y + 58, "Version 1 · À corriger", 10, AMBER)
    label(draw, dx + 26, card_y + 80, "00:03.000 · 640 × 360 · agent", 9, MUTED)
    button(draw, (dx + 25, card_y + 96, x2 - 25, card_y + 122), "Ouvrir", primary=True, compact=True)
    button(draw, (dx + 14, card_y + 143, x2 - 14, card_y + 172), "Enregistrer une copie…", compact=True)
    button(draw, (dx + 14, card_y + 179, x2 - 14, card_y + 208), "Voir les informations", compact=True)
    label(draw, dx + 16, y2 - 37, "Données synthétiques de maquette", 9, FAINT)
    return im


def render_screen(mode, size=(1600, 1000), drawer=False, project=True, output=None):
    w, h = size
    im = Image.new("RGB", size, INK)
    draw = ImageDraw.Draw(im)
    draw._image = im
    draw_shell(im)
    draw = ImageDraw.Draw(im)
    draw._image = im
    compact = w < 1100
    header_end = draw_studio_header(draw, w, compact, project)
    nav_end = draw_studio_navigation(draw, w, header_end + 2, mode, compact, drawer) if project else header_end
    if not project:
        y = nav_end + 24
        x = (w - 720) // 2
        rounded(draw, (x, y, x + 720, y + 270), SURFACE, EDGE, 12)
        chip(draw, x + 24, y + 23, "PROJET REQUIS", color=AMBER, fill=AMBER_DIM, size=9)
        label(draw, x + 24, y + 66, "Choisissez un projet existant", 23, TEXT, "semibold")
        wrapped(draw, x + 26, y + 108, "Le Studio reprend les projets du registre canonique.", 660, 13, MUTED)
        button(draw, (x + 24, y + 168, x + 205, y + 208), "Ouvrir les projets", primary=True)
    else:
        margin = 18
        top = nav_end + 12
        bottom = h - 14
        art_paths = [FIXTURES / f"styleframe-{index:02d}.png" for index in range(1, 5)]
        arts = [Image.open(path).convert("RGB") for path in art_paths]
        if mode == "board":
            draw_storyboard_page(draw, im, arts, (margin, top, w - margin, bottom), compact)
        elif mode == "frame":
            right_w = 410 if not compact else 326
            gap = 12
            main_w = w - margin * 2 - right_w - gap
            main_box = (margin, top, margin + main_w, bottom)
            comment_box = (margin + main_w + gap, top, w - margin, bottom)
            rounded(draw, main_box, SURFACE, EDGE, 10)
            sx, sy, sx2, sy2 = main_box
            label(draw, sx + 16, sy + 12, "SCÈNE 01 · OUVERTURE", 9, MINT, "semibold")
            label(draw, sx + 16, sy + 30, "L’éveil · v03", 18, TEXT, "semibold")
            label(draw, sx2 - 16, sy + 34, "1920 × 1080", 9, MUTED, anchor="ra")
            bx = sx2 - 340
            button(draw, (bx - 122, sy + 11, bx - 10, sy + 38), "Actualiser", compact=True)
            button(draw, (bx, sy + 11, bx + 78, sy + 38), "Comparer", active=True, compact=True)
            button(draw, (bx + 83, sy + 11, bx + 118, sy + 38), "−", compact=True)
            button(draw, (bx + 123, sy + 11, bx + 158, sy + 38), "＋", compact=True)
            button(draw, (bx + 163, sy + 11, bx + 238, sy + 38), "Ajuster", compact=True)
            image_y = sy + 55
            image_bottom = min(sy2 - 146, image_y + (470 if not compact else 238))
            image_w = min(main_w - 34, int((image_bottom - image_y) * 16 / 9))
            image_h = int(image_w * 9 / 16)
            ix = sx + (main_w - image_w) // 2
            draw_art_view(draw, arts[0], (ix, image_y, ix + image_w, image_y + image_h), "V03 · IMAGE DE CONCEPTION SYNTHÉTIQUE")
            info_y = image_y + image_h + 14
            rule(draw, sx + 16, info_y, sx2 - 16, info_y, EDGE)
            rows = [
                ("INTENTION", "Montrer l’effort comme un choix quotidien, avant l’élan."),
                ("CHOIX VISUELS", "Aube froide et accent chaud : discipline et espoir."),
                ("MOUVEMENT & RACCORD", "Le sujet démarre; raccord par match cut vers le rituel."),
            ]
            for i, (heading, body) in enumerate(rows):
                yy = info_y + 12 + i * 26
                label(draw, sx + 18, yy, heading, 8, MINT, "semibold")
                label(draw, sx + (165 if not compact else 128), yy - 1, body, 9 if compact else 10, TEXT)
            draw_comment_design(draw, comment_box, compact)
        else:
            timeline_mode = mode == "timeline"
            right_w = 405 if not compact else 326
            gap = 12
            upper_h = (h - top - (300 if timeline_mode else 18) - 28) if timeline_mode else bottom - top
            main_w = w - margin * 2 - right_w - gap
            stage_box = (margin, top, margin + main_w, top + upper_h)
            comment_box = (margin + main_w + gap, top, w - margin, top + upper_h)
            draw_reader_page(draw, im, arts[1], stage_box, compact, timeline_mode)
            draw_comment_video(draw, comment_box, compact)
            if timeline_mode:
                draw_redesigned_timeline(draw, (margin, top + upper_h + 10, w - margin, bottom))

        if drawer:
            drawer_bounds = (margin, nav_end + 2, w - margin, h)
            im = draw_library_drawer(im, draw, drawer_bounds, compact)
            draw = ImageDraw.Draw(im)
            draw._image = im

    # Amber is the mockup's provenance marker, not a product control.
    draw.rectangle((0, h - 5, w, h), fill=AMBER)
    if output:
        im.save(output)
    return im


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    FIXTURES.mkdir(parents=True, exist_ok=True)
    for index in range(1, 5):
        draw_artwork(FIXTURES / f"styleframe-{index:02d}.png", index)
    render_screen("board", (1600, 1000), output=OUT / "design-board-1600x1000.png")
    render_screen("frame", (1600, 1000), output=OUT / "frame-review-1600x1000.png")
    render_screen("video", (1600, 1000), output=OUT / "render-review-1600x1000.png")
    render_screen("timeline", (1600, 1000), output=OUT / "timeline-review-1600x1000.png")
    render_screen("board", (980, 680), output=OUT / "compact-design-board-980x680.png")
    render_screen("video", (1600, 1000), drawer=True, output=OUT / "library-drawer-1600x1000.png")
    render_screen("board", (1280, 820), project=False, output=OUT / "projectless-1280x820.png")
    print(f"Mockups: {OUT}")
    print(f"Fixtures synthétiques: {FIXTURES}")


if __name__ == "__main__":
    main()
