from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).parent
OUT = ROOT / "proposal"
OUT.mkdir(exist_ok=True)
W, H = 1280, 820
C = {
    "bg": "#111315", "bar": "#191c20", "panel": "#1b1e22", "raised": "#23272c",
    "line": "#363c43", "text": "#e5e9ed", "muted": "#a0a9b2", "dim": "#737d86",
    "cyan": "#08c2cd", "cyan_dark": "#14393d", "black": "#090a0b",
}
FONT = "C:/Windows/Fonts/segoeui.ttf"
FONT_B = "C:/Windows/Fonts/seguisb.ttf"


def font(size=12, bold=False):
    return ImageFont.truetype(FONT_B if bold else FONT, size)


def rect(draw, xy, fill, outline=None, radius=0, width=1):
    if radius:
        draw.rounded_rectangle(xy, radius=radius, fill=fill, outline=outline, width=width)
    else:
        draw.rectangle(xy, fill=fill, outline=outline, width=width)


def line(draw, points, color=None, width=1):
    draw.line(points, fill=color or C["line"], width=width)


def text(draw, x, y, value, size=12, color=None, bold=False):
    draw.text((x, y), value, font=font(size, bold), fill=color or C["text"])


def button(draw, x, y, label, primary=False, width=None, height=28):
    measured = draw.textbbox((0, 0), label, font=font(11, True))[2]
    width = width or measured + 22
    fill = C["cyan_dark"] if primary else C["raised"]
    stroke = C["cyan"] if primary else C["line"]
    rect(draw, (x, y, x + width, y + height), fill, stroke, 5)
    text(draw, x + 10, y + (height - 14) // 2, label, 11, C["cyan"] if primary else C["text"], True)
    return width


def pill(draw, x, y, label, active=False, width=None):
    measured = draw.textbbox((0, 0), label, font=font(10, active))[2]
    width = width or measured + 20
    rect(draw, (x, y, x + width, y + 25), C["cyan_dark"] if active else C["raised"], C["cyan"] if active else C["line"], 6)
    text(draw, x + 9, y + 6, label, 10, C["cyan"] if active else C["text"], active)
    return width


def shell(title):
    image = Image.new("RGB", (W, H), C["bg"])
    draw = ImageDraw.Draw(image)
    rect(draw, (0, 0, W, 38), C["bar"])
    rect(draw, (10, 10, 24, 27), C["cyan_dark"], C["cyan"], 3)
    text(draw, 12, 12, "T", 9, C["cyan"], True)
    for x, label in [(51, "Fichier"), (116, "Modifier"), (192, "Affichage"), (279, "Aide")]:
        text(draw, x, 11, label, 11, C["muted"])
    rect(draw, (333, 5, 520, 33), C["raised"], C["line"], 10)
    text(draw, 348, 12, "▱  Diagnostic natif — fixture…", 10, C["text"], True)
    for x, label in [(620, "Copilote"), (715, "Enregistré")]:
        button(draw, x, 7, label, False, None, 24)
    rect(draw, (833, 7, 970, 31), C["raised"], C["line"], 5)
    text(draw, 841, 13, "Exporter la timeline", 10, C["dim"])
    text(draw, 1100, 10, "◎   ▤   +   ▢   —   □   ×", 11, C["muted"])
    rect(draw, (0, 38, W, 73), C["bar"])
    text(draw, 0, 46, title, 16, C["text"], True)
    rect(draw, (0, 73, W, 100), C["bg"])
    rect(draw, (1249, 75, 1277, 98), C["raised"], C["line"], 5)
    line(draw, [(1257, 86), (1269, 86)], C["text"], 1)
    line(draw, [(1263, 80), (1263, 92)], C["text"], 1)
    line(draw, [(0, 99), (W, 99)])
    return image, draw


def render_montage():
    image, draw = shell("Montage vidéo")
    # Four permanent work areas above the timeline.
    for x in (437, 884):
        line(draw, [(x, 100), (x, 516)], C["line"])
    # Media library
    rect(draw, (0, 100, 437, 516), C["panel"])
    for x, label, active in [(12, "Séquences", False), (80, "Médias", True), (145, "Texte", False), (210, "Skills", False), (268, "Effects", False), (326, "Quiz", False), (373, "Template", False)]:
        text(draw, x, 110, label, 10, C["cyan"] if active else C["muted"], active)
    if True:
        line(draw, [(78, 135), (143, 135)], C["cyan"], 2)
    text(draw, 15, 152, "MÉDIAS DU PROJET (0)", 9, C["muted"], True)
    rect(draw, (20, 185, 417, 486), C["raised"], C["line"], 8)
    rect(draw, (21, 186, 416, 487), None, C["cyan"], 8, 1)
    rect(draw, (201, 235, 237, 271), C["cyan_dark"], C["cyan"], 18)
    line(draw, [(210, 253), (228, 253)], C["cyan"], 2)
    line(draw, [(219, 244), (219, 262)], C["cyan"], 2)
    button(draw, 150, 290, "+ Importer", True, 138, 36)
    text(draw, 105, 338, "Prend en charge : vidéos, audios, photos", 11, C["muted"])
    text(draw, 119, 357, "ou glisse-dépose tes fichiers ici", 10, C["dim"])
    # Viewer
    rect(draw, (438, 100, 884, 516), C["panel"])
    text(draw, 453, 111, "Aperçu", 12, C["text"], True)
    pill(draw, 622, 106, "1920 × 1080", True, 86)
    pill(draw, 713, 106, "16:9", False, 54)
    pill(draw, 772, 106, "Ajuster", False, 70)
    rect(draw, (450, 145, 872, 467), C["black"], C["line"], 4)
    text(draw, 581, 295, "Ajoute un média pour commencer", 11, C["muted"])
    text(draw, 842, 493, "00:00.000", 10, C["cyan"])
    # Project details inspector and direct aspect-ratio selector
    rect(draw, (885, 100, W, 516), C["panel"])
    text(draw, 901, 111, "Inspecteur", 12, C["text"], True)
    pill(draw, 901, 139, "Détails", True, 73)
    line(draw, [(901, 172), (1264, 172)])
    text(draw, 901, 188, "SPÉCIFICATIONS", 9, C["muted"], True)
    text(draw, 901, 215, "Nom", 10, C["muted"])
    text(draw, 1045, 215, "Montage 1", 10, C["text"])
    text(draw, 901, 244, "Format & ratio", 10, C["muted"])
    button(draw, 901, 267, "16:9 Paysage", True, 164, 32)
    button(draw, 1074, 267, "9:16 Vertical", False, 164, 32)
    text(draw, 901, 313, "Résolution", 10, C["muted"])
    text(draw, 1045, 313, "1920 × 1080 px", 10, C["text"])
    text(draw, 901, 340, "Cadence", 10, C["muted"])
    text(draw, 1045, 340, "30 i/s", 10, C["text"])
    text(draw, 901, 384, "RESSOURCES & STRUCTURE", 9, C["muted"], True)
    text(draw, 901, 411, "Pistes configurées", 10, C["muted"])
    text(draw, 1045, 411, "1 piste", 10, C["text"])
    text(draw, 901, 438, "Éléments timeline", 10, C["muted"])
    text(draw, 1045, 438, "0 élément", 10, C["text"])
    # Empty timeline keeps its ruler, track controls and drop target.
    rect(draw, (0, 517, W, H), C["panel"])
    line(draw, [(0, 517), (W, 517)])
    text(draw, 14, 529, "TIMELINE", 10, C["muted"], True)
    for x in (43, 78, 112, 146, 180, 214):
        rect(draw, (x, 524, x + 28, 552), C["raised"], C["line"], 5)
    line(draw, [(51, 538), (63, 538)], C["text"], 2)
    line(draw, [(57, 532), (57, 544)], C["text"], 2)
    draw.polygon([(86, 530), (96, 540), (91, 540), (94, 547), (90, 549), (87, 542), (84, 545)], fill=C["cyan"])
    line(draw, [(121, 535), (116, 535), (116, 542), (124, 542)], C["text"], 1)
    line(draw, [(119, 532), (115, 535), (119, 538)], C["text"], 1)
    line(draw, [(154, 535), (159, 535), (159, 542), (151, 542)], C["text"], 1)
    line(draw, [(156, 532), (160, 535), (156, 538)], C["text"], 1)
    line(draw, [(187, 533), (207, 543)], C["text"], 1)
    line(draw, [(187, 543), (207, 533)], C["text"], 1)
    rect(draw, (189, 531, 203, 545), None, C["text"], 2)
    rect(draw, (224, 531, 234, 545), None, C["text"], 1)
    line(draw, [(222, 530), (236, 530)], C["text"], 1)
    line(draw, [(227, 528), (231, 528)], C["text"], 1)
    text(draw, 1052, 535, "−    ━━━●━━    +", 10, C["muted"])
    rect(draw, (0, 555, W, 599), C["bg"])
    text(draw, 152, 563, "00:00", 9, C["dim"])
    for i, label in enumerate(["00:02", "00:04", "00:06", "00:08", "00:10", "00:12", "00:14"]):
        x = 300 + i * 138
        if x < 1260:
            text(draw, x, 563, label, 9, C["dim"])
            line(draw, [(x, 584), (x, 778)], C["line"])
    line(draw, [(152, 588), (1267, 588)], C["line"])
    rect(draw, (0, 600, 151, 787), C["raised"])
    text(draw, 14, 626, "Piste 1", 11, C["text"], True)
    line(draw, [(17, 656), (25, 656)], C["muted"], 1)
    line(draw, [(17, 660), (25, 660)], C["muted"], 1)
    rect(draw, (38, 653, 46, 662), None, C["muted"], 1)
    draw.arc((39, 649, 45, 657), 180, 360, fill=C["muted"], width=1)
    draw.ellipse((54, 653, 64, 662), outline=C["muted"], width=1)
    draw.ellipse((57, 655, 61, 659), fill=C["muted"])
    draw.polygon([(73, 654), (77, 654), (82, 650), (82, 665), (77, 661), (73, 661)], fill=C["muted"])
    line(draw, [(151, 599), (151, 787)], C["line"])
    rect(draw, (152, 600, 1268, 786), C["panel"])
    text(draw, 547, 676, "Glisser un média ici pour commencer", 12, C["muted"])
    # Ruler origin and playhead remain at zero.
    line(draw, [(153, 555), (153, 786)], C["cyan"], 1)
    rect(draw, (149, 551, 157, 560), C["cyan"])
    return image


def render_visuals(section="Visuels"):
    image, draw = shell("Visuels")
    # Workspace tabs and persistent import-from-montage action.
    pill(draw, 10, 77, "Visuels", section == "Visuels", 69)
    pill(draw, 85, 77, "Script & Passages", section == "Script & Passages", 132)
    button(draw, 1001, 75, "Importer depuis un montage…", False, 266, 28)
    text(draw, 230, 85, "0 propositions · 0 placements · 0 à illustrer", 10, C["muted"])
    # Upper workspace mirrors the existing gallery / preview / inspector split.
    rect(draw, (0, 110, 856, 522), C["panel"], C["line"], 6)
    rect(draw, (868, 110, W, 522), C["panel"], C["line"], 6)
    if section == "Visuels":
        text(draw, 16, 126, "Galerie visuelle", 13, C["text"], True)
        text(draw, 137, 130, "0 propositions", 10, C["muted"])
        pill(draw, 409, 121, "Tout 0", True)
        pill(draw, 470, 121, "Agent 0")
        pill(draw, 550, 121, "Mes médias 0")
        rect(draw, (660, 121, 842, 146), C["bg"], C["line"], 5)
        text(draw, 671, 127, "Rechercher…", 10, C["dim"])
        rect(draw, (18, 165, 284, 350), C["raised"], C["cyan"], 6)
        text(draw, 92, 184, "+", 24, C["cyan"])
        text(draw, 87, 220, "Glisser un fichier", 11, C["text"], True)
        text(draw, 87, 242, "ou coller une URL", 10, C["muted"])
        rect(draw, (38, 266, 264, 294), C["bg"], C["line"], 4)
        text(draw, 49, 274, "https://…", 10, C["dim"])
        button(draw, 74, 307, "Ajouter la référence", False, 158)
        text(draw, 303, 231, "Aucune proposition pour le moment", 12, C["muted"], True)
        text(draw, 321, 255, "Ajoute un passage de script ou un média à explorer.", 10, C["dim"])
        # Preview and narrative inspector remain present without a candidate.
        text(draw, 883, 126, "Aperçu", 12, C["text"], True)
        rect(draw, (883, 157, 1265, 365), C["black"], C["line"], 4)
        text(draw, 986, 252, "Ajoute une vidéo pour démarrer l’aperçu", 10, C["muted"])
        text(draw, 883, 381, "Inspecteur narratif", 12, C["text"], True)
        text(draw, 883, 411, "Sélectionne un visuel pour lire son passage,", 10, C["muted"])
        text(draw, 883, 430, "sa source et son rôle.", 10, C["muted"])
    else:
        text(draw, 16, 126, "Script et passages", 13, C["text"], True)
        text(draw, 19, 161, "Script de travail libre", 10, C["muted"])
        rect(draw, (18, 183, 838, 353), C["bg"], C["line"], 5)
        text(draw, 33, 197, "Colle ici le script à illustrer, ou modifie la copie locale…", 10, C["dim"])
        text(draw, 18, 369, "0 mots repérés", 10, C["muted"])
        button(draw, 18, 397, "Créer ce passage", False, 132)
        text(draw, 160, 405, "Ajoute un script pour créer des passages.", 10, C["muted"])
        line(draw, [(18, 442), (838, 442)])
        text(draw, 18, 458, "Passages", 12, C["text"], True)
        text(draw, 18, 488, "Aucun passage. Choisis un mot ou une plage de mots, puis crée un groupe.", 10, C["muted"])
        text(draw, 883, 126, "Inspecteur narratif", 12, C["text"], True)
        text(draw, 883, 160, "Aucun passage sélectionné", 10, C["muted"])
    # Visual timeline remains present and starts at zero.
    rect(draw, (0, 523, W, H), C["panel"])
    line(draw, [(0, 523), (W, 523)])
    text(draw, 14, 538, "00:00:00:00  /  00:00:00:00", 10, C["cyan"])
    button(draw, 191, 531, "▶ Lire", False, 69, 26)
    button(draw, 366, 531, "✂ Scinder", False, 75, 26)
    button(draw, 449, 531, "□ Aimant", False, 76, 26)
    text(draw, 931, 541, "0 plan validé éligible", 9, C["muted"])
    rect(draw, (0, 567, 219, 810), C["raised"])
    text(draw, 14, 579, "PISTES DE SYNCHRO", 9, C["muted"], True)
    for y, title, sub, color in [(602, "Script / Passages", "0 passage", C["cyan"]), (653, "Voix · Waveform", "Aucun repère", "#d4a550"), (704, "Visuels (V1)", "0 placés · 0 à illustrer", "#c18c50")]:
        rect(draw, (0, y, 219, y + 48), C["panel"])
        rect(draw, (0, y, 4, y + 48), color)
        text(draw, 13, y + 7, title, 10, C["text"], True)
        text(draw, 13, y + 27, sub, 9, C["muted"])
    rect(draw, (220, 567, W, 810), C["bg"])
    for x, label in [(220, "00:00"), (440, "00:04"), (660, "00:08"), (880, "00:12"), (1100, "00:16")]:
        text(draw, x + 6, 574, label, 9, C["dim"])
        line(draw, [(x, 594), (x, 808)], C["line"])
    text(draw, 554, 682, "Glisser un visuel ou créer un passage pour commencer", 10, C["muted"])
    line(draw, [(221, 592), (221, 809)], C["cyan"], 1)
    return image


renders = {
    "cockpit-montage-video-empty.png": render_montage(),
    "cockpit-visuels-empty.png": render_visuals("Visuels"),
    "cockpit-visuels-script.png": render_visuals("Script & Passages"),
}
for name, image in renders.items():
    image.save(OUT / name)
print(f"Rendered {len(renders)} cockpit mockups to {OUT}")
