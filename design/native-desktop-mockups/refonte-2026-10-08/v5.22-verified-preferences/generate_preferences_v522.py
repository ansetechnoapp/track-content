from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


OUT = Path(__file__).parent / "native"
OUT.mkdir(parents=True, exist_ok=True)
W, H = 1600, 1000
BG = "#F3F6FA"
WHITE = "#FFFFFF"
NAVY = "#101A2E"
INK = "#17243A"
MUTED = "#637187"
SOFT = "#8C98A9"
LINE = "#D9E1EB"
BLUE = "#2563EB"
BLUE_LIGHT = "#E9F1FF"
GREEN = "#23805B"
GREEN_LIGHT = "#EAF6F0"

FONT_PATH = Path("C:/Windows/Fonts/segoeui.ttf")
FONT_BOLD_PATH = Path("C:/Windows/Fonts/segoeuib.ttf")


def font(size: int, bold: bool = False):
    path = FONT_BOLD_PATH if bold else FONT_PATH
    return ImageFont.truetype(str(path), size)


def rounded(draw, box, radius=12, fill=WHITE, outline=None, width=1):
    draw.rounded_rectangle(box, radius, fill=fill, outline=outline, width=width)


def label(draw, xy, value, size=15, color=INK, bold=False):
    draw.text(xy, value, font=font(size, bold), fill=color)


def line(draw, xy, fill=LINE, width=1):
    draw.line(xy, fill=fill, width=width)


def checkbox(draw, x, y, text, checked):
    rounded(draw, (x, y, x + 19, y + 19), 4,
            BLUE if checked else WHITE, BLUE if checked else "#AAB5C4", 1)
    if checked:
        draw.line((x + 4, y + 10, x + 8, y + 14, x + 15, y + 5), fill=WHITE, width=2)
    label(draw, (x + 31, y - 1), text, 15, INK)


def segmented(draw, x, y, labels, selected, widths, height=38):
    cursor = x
    for i, (text, width) in enumerate(zip(labels, widths)):
        active = i == selected
        rounded(draw, (cursor, y, cursor + width, y + height), 8,
                BLUE if active else "#F7F9FC", BLUE if active else LINE, 1)
        box = draw.textbbox((0, 0), text, font=font(14, active))
        tx = cursor + (width - (box[2] - box[0])) / 2
        ty = y + (height - (box[3] - box[1])) / 2 - box[1] - 1
        label(draw, (int(tx), int(ty)), text, 14, WHITE if active else INK, active)
        cursor += width + 7


def button(draw, x, y, text, width, primary=False):
    fill = BLUE if primary else WHITE
    outline = BLUE if primary else LINE
    color = WHITE if primary else INK
    rounded(draw, (x, y, x + width, y + 38), 8, fill, outline, 1)
    box = draw.textbbox((0, 0), text, font=font(14, primary))
    tx = x + (width - (box[2] - box[0])) / 2
    ty = y + (38 - (box[3] - box[1])) / 2 - box[1] - 1
    label(draw, (int(tx), int(ty)), text, 14, color, primary)


def icon(draw, kind, x, y, color):
    if kind == "home":
        draw.line((x + 1, y + 8, x + 10, y, x + 19, y + 8), fill=color, width=2)
        draw.rectangle((x + 4, y + 8, x + 16, y + 19), outline=color, width=2)
        draw.rectangle((x + 9, y + 12, x + 12, y + 19), fill=color)
    elif kind == "folder":
        rounded(draw, (x + 1, y + 4, x + 20, y + 18), 3, None, color, 2)
        draw.line((x + 2, y + 8, x + 9, y + 8), fill=color, width=2)
        draw.line((x + 3, y + 3, x + 9, y + 3, x + 11, y + 6), fill=color, width=2)
    elif kind == "import":
        draw.line((x + 10, y, x + 10, y + 13), fill=color, width=2)
        draw.line((x + 5, y + 8, x + 10, y + 13, x + 15, y + 8), fill=color, width=2)
        draw.line((x + 3, y + 16, x + 3, y + 19, x + 17, y + 19, x + 17, y + 16), fill=color, width=2)
    elif kind == "production":
        draw.rectangle((x + 2, y + 5, x + 19, y + 18), outline=color, width=2)
        draw.line((x + 2, y + 5, x + 7, y, x + 20, y), fill=color, width=2)
        for dx in (7, 13, 18):
            draw.line((x + dx, y + 1, x + dx - 4, y + 5), fill=color, width=1)
    elif kind == "history":
        draw.ellipse((x + 1, y + 1, x + 19, y + 19), outline=color, width=2)
        draw.line((x + 10, y + 4, x + 10, y + 10, x + 15, y + 13), fill=color, width=2)
    elif kind == "sites":
        draw.ellipse((x + 1, y + 1, x + 19, y + 19), outline=color, width=2)
        draw.ellipse((x + 6, y + 1, x + 14, y + 19), outline=color, width=1)
        draw.arc((x + 2, y + 5, x + 18, y + 15), 0, 180, fill=color, width=1)
        draw.arc((x + 2, y + 5, x + 18, y + 15), 180, 360, fill=color, width=1)
    elif kind == "settings":
        draw.ellipse((x + 3, y + 3, x + 17, y + 17), outline=color, width=2)
        draw.ellipse((x + 8, y + 8, x + 12, y + 12), fill=color)
        for ax, ay in ((10, 0), (10, 20), (0, 10), (20, 10), (3, 3), (17, 3), (3, 17), (17, 17)):
            draw.line((x + 10, y + 10, x + ax, y + ay), fill=color, width=1)
    elif kind == "modules":
        for dx, dy in ((0, 0), (9, 0), (0, 9), (9, 9)):
            rounded(draw, (x + dx, y + dy, x + dx + 6, y + dy + 6), 1, None, color, 1)


def dock_icon(draw, kind, x, y, color):
    draw.rounded_rectangle((x, y, x + 16, y + 14), radius=2, outline=color, width=1)
    if kind == "navigation":
        draw.line((x + 5, y + 1, x + 5, y + 13), fill=color, width=1)
        draw.line((x + 8, y + 4, x + 13, y + 4), fill=color, width=1)
        draw.line((x + 8, y + 7, x + 13, y + 7), fill=color, width=1)
        draw.line((x + 8, y + 10, x + 13, y + 10), fill=color, width=1)
    elif kind == "terminal":
        draw.line((x + 3, y + 4, x + 6, y + 7, x + 3, y + 10), fill=color, width=1)
        draw.line((x + 8, y + 10, x + 13, y + 10), fill=color, width=1)
    elif kind == "context":
        draw.ellipse((x + 6, y + 3, x + 10, y + 7), outline=color, width=1)
        draw.arc((x + 4, y + 7, x + 12, y + 13), 180, 360, fill=color, width=1)
    elif kind == "right-panel":
        draw.line((x + 10, y + 1, x + 10, y + 13), fill=color, width=1)


def create():
    im = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(im)

    # Native window frame and command chrome.
    d.rectangle((0, 0, W, 27), fill="#F1F3F6")
    rounded(d, (10, 5, 25, 20), 4, "#8FB7FF")
    label(d, (34, 4), "Track Content Desktop", 13, "#283246")
    label(d, (W - 111, 5), "—    □    ×", 13, "#303846")
    d.rectangle((0, 28, W, 83), fill=NAVY)
    rounded(d, (20, 40, 54, 72), 8, BLUE)
    label(d, (26, 47), "TC", 14, WHITE, True)
    label(d, (67, 36), "TRACK CONTENT", 13, WHITE, True)
    label(d, (67, 56), "ATELIER NATIF", 10, "#AAB8CF", True)
    line(d, (208, 40, 208, 71), "#31405A")
    for x, text in [(230, "Fichier"), (297, "Modifier"), (378, "Affichage"), (476, "Aide")]:
        label(d, (x, 48), text, 13, "#D9E2F0")
    rounded(d, (1000, 38, 1095, 74), 8, "#203B67")
    label(d, (1016, 49), "Atelier natif", 12, "#FFFFFF", True)
    label(d, (1109, 49), "Outils web", 12, "#D9E2F0")
    for x, kind in zip((1191, 1235, 1279, 1323), ("navigation", "terminal", "context", "right-panel")):
        rounded(d, (x, 39, x + 34, 73), 6, "#1E2B43", "#40506A")
        dock_icon(d, kind, x + 9, 49, "#B8C7DE")
    rounded(d, (1370, 39, 1469, 73), 8, "#1E2B43", "#40506A")
    label(d, (1384, 49), "Panneau bas", 11, "#D9E2F0")
    rounded(d, (1477, 39, 1580, 73), 8, "#1E2B43", "#40506A")
    label(d, (1490, 49), ">_ Terminal", 11, "#D9E2F0")

    # Current workspace tabs: one active settings tab, as in the current shell.
    d.rectangle((0, 84, W, 127), fill="#E8EDF4")
    rounded(d, (12, 89, 184, 121), 8, WHITE, LINE)
    label(d, (27, 97), "Paramètres", 13, INK, True)
    label(d, (164, 98), "×", 13, MUTED)
    label(d, (211, 98), "Projets", 13, MUTED)
    label(d, (367, 98), "×", 13, MUTED)
    label(d, (408, 98), "Nouvelle production", 13, MUTED)
    label(d, (596, 98), "×", 13, MUTED)

    # Single destination rail; the old persistent module column is absent.
    d.rectangle((0, 128, 76, H), fill=NAVY)
    rail_items = [("⌂", "Accueil"), ("▱", "Projets"), ("⇩", "Import"),
                  ("▣", "Production"), ("◷", "Opérations"), ("◎", "Sites"),
                  ("⚙", "Paramètres")]
    y = 151
    for _symbol, name in rail_items:
        active = name == "Paramètres"
        if active:
            rounded(d, (11, y - 5, 65, y + 42), 10, "#203B67")
            d.rounded_rectangle((11, y + 5, 15, y + 32), 2, fill=BLUE)
        icon(d, {"Accueil": "home", "Projets": "folder", "Import": "import",
                 "Production": "production", "Opérations": "history", "Sites": "sites",
                 "Paramètres": "settings"}[name], 27, y, "#FFFFFF" if active else "#AFC0D9")
        y += 64 if name != "Production" else 75
    line(d, (16, 590, 60, 590), "#33415A")
    rounded(d, (13, 610, 63, 660), 10, "#17233A", "#34425B")
    icon(d, "modules", 25, 619, "#AFC0D9")
    label(d, (20, 641), "MODULES", 8, "#AFC0D9", True)

    # Screen heading.
    left = 108
    label(d, (left, 165), "Paramètres et informations", 31, INK, True)
    label(d, (left, 208), "Préférences propres à ce profil Windows; le projet actif et les règles CapCut ne sont pas modifiés ici.", 15, MUTED)

    # Left: actual user-adjustable appearance and layout controls.
    rounded(d, (108, 261, 820, 883), 15, WHITE, LINE)
    label(d, (138, 287), "Thème de l’application", 21, INK, True)
    label(d, (138, 320), "Automatique suit le thème des applications défini dans Windows.", 13, MUTED)
    segmented(d, 138, 354, ["Clair", "Sombre", "Automatique"], 2, [86, 95, 128])
    rounded(d, (138, 405, 790, 441), 8, "#F3F7FE")
    label(d, (152, 414), "Thème Windows détecté : clair.", 13, MUTED)
    line(d, (138, 464, 790, 464))
    label(d, (138, 484), "Densité de l’interface", 21, INK, True)
    label(d, (138, 517), "Compact réduit l’espacement des contrôles. Standard conserve la présentation actuelle.", 13, MUTED)
    segmented(d, 138, 551, ["Standard", "Compact"], 0, [126, 112])
    line(d, (138, 609, 790, 609))
    label(d, (138, 629), "Disposition des panneaux", 21, INK, True)
    label(d, (138, 660), "Ces préférences sont propres à l’application. Masquer le terminal ne ferme pas sa session.", 13, MUTED)
    checkbox(d, 138, 699, "Bibliothèque de modules ouverte", False)
    checkbox(d, 440, 699, "Contexte inspecteur à droite", False)
    checkbox(d, 138, 734, "Panneau latéral droit visible", True)
    checkbox(d, 440, 734, "Panneau Terminal visible", False)
    label(d, (138, 783), "Position du terminal", 14, MUTED)
    segmented(d, 288, 773, ["En bas", "À droite"], 0, [94, 102], 36)
    button(d, 138, 819, "Réinitialiser la disposition", 220)

    # Right: context, local profile path and app version.
    rounded(d, (844, 261, 1553, 508), 15, WHITE, LINE)
    label(d, (875, 287), "Projet actif", 21, INK, True)
    rounded(d, (875, 354, 1522, 423), 10, "#F7F9FC", LINE)
    label(d, (895, 369), "Aucun projet sélectionné. Choisis un projet dans Projets.", 14, MUTED)
    # The last line is explanatory annotation for the mockup, not application copy.

    rounded(d, (844, 527, 1553, 741), 15, WHITE, LINE)
    label(d, (875, 552), "Dossier des données locales", 21, INK, True)
    label(d, (875, 625), r"C:\Users\kevin\AppData\Local\Temp\track-content-settings-v522-synthetic\LocalAppData\TrackContent\Desktop", 12, "#39485D")
    button(d, 875, 683, "Copier le chemin", 156)
    button(d, 1042, 683, "Ouvrir le dossier", 166)

    rounded(d, (844, 760, 1553, 861), 15, WHITE, LINE)
    label(d, (875, 782), "À propos", 18, INK, True)
    label(d, (875, 812), "Track Content Desktop · version 0.1.0", 14, MUTED)
    label(d, (875, 837), "Les projets et artefacts restent dans le dossier local après désinstallation.", 12, MUTED)

    im.save(OUT / "settings-current-state-redesigned.png", optimize=True)


if __name__ == "__main__":
    create()
