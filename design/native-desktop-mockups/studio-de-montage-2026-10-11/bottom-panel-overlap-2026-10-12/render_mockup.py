from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
OUT = ROOT / "studio-work-panel-no-overlap-1275x844.png"
W, H = 1275, 844

BG = "#11191b"
PANEL = "#151e20"
PANEL_LIGHT = "#1c292c"
BUTTON = "#353c3e"
BUTTON_HOVER = "#263337"
LINE = "#34464a"
TEXT = "#e5ecec"
MUTED = "#aab7b9"
WEAK = "#778487"
LIME = "#c8ff3c"
BLACK = "#080d0e"

FONT_DIR = Path("C:/Windows/Fonts")


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    name = "segoeuib.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(str(FONT_DIR / name), size)


image = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(image)


def text(x: int, y: int, value: str, size: int = 13, color: str = TEXT, bold: bool = False) -> None:
    d.text((x, y), value, font=font(size, bold), fill=color)


def line(x1: int, y1: int, x2: int, y2: int, color: str = LINE, width: int = 1) -> None:
    d.line((x1, y1, x2, y2), fill=color, width=width)


def box(x1: int, y1: int, x2: int, y2: int, fill: str, outline: str | None = None, radius: int = 0) -> None:
    d.rounded_rectangle((x1, y1, x2, y2), radius=radius, fill=fill, outline=outline, width=1)


def button(x: int, y: int, label: str, width: int | None = None, active: bool = False) -> int:
    measured = d.textbbox((0, 0), label, font=font(12))
    w = width or measured[2] + 18
    box(x, y, x + w, y + 27, BUTTON_HOVER if active else BUTTON, LIME if active else LINE, 3)
    text(x + 9, y + 5, label, 12, LIME if active else TEXT)
    return w


# Native title bar and the desktop navigation shown in the source capture.
box(0, 0, W, 24, "#f1f1f1")
box(8, 6, 20, 18, "#15191a", None, 2)
text(28, 4, "Track Content Desktop", 13, "#202426")
text(1158, 4, "−", 16, "#202426")
text(1207, 4, "□", 14, "#202426")
text(1250, 4, "×", 14, "#202426")

box(0, 25, W, 61, "#242b2d")
x = 14
for label, width in [("Fichier", 57), ("Modifier", 69), ("Affichage", 74), ("Aide", 48)]:
    button(x, 28, label, width)
    x += width + 9
line(300, 28, 300, 57, LINE)
d.line((324, 39, 330, 33, 336, 39), fill=MUTED, width=2)
d.line((326, 38, 326, 46, 334, 46, 334, 38), fill=MUTED, width=2)
text(357, 35, "Accueil agents", 13, MUTED)
text(474, 35, "x", 12, MUTED)
box(512, 35, 524, 44, BG, MUTED, 1)
line(512, 38, 524, 38, MUTED)
text(548, 35, "Projets", 13, MUTED)
text(615, 35, "x", 12, MUTED)
d.rectangle((662, 34, 674, 44), outline=MUTED, width=1)
d.line((664, 34, 668, 38), fill=MUTED, width=1)
d.line((669, 34, 673, 38), fill=MUTED, width=1)
text(693, 35, "Nouvelle production", 13, MUTED)
text(840, 35, "x", 12, MUTED)
box(875, 27, 1087, 59, "#283a2a", LIME, 5)
d.polygon([(891, 33), (891, 47), (901, 40)], fill=LIME)
text(914, 34, "Studio de montage", 13, LIME)
text(1062, 35, "x", 12, MUTED)
text(1103, 35, "Atelier natif", 12, MUTED)
text(1202, 35, "Outils web", 12, MUTED)

# Studio header and project controls.
text(8, 76, "Studio de montage", 20, TEXT)
text(8, 105, "Présentez un rendu, commentez des images précises et vérifiez les corrections.", 13, WEAK)
text(487, 72, "PROJET ACTIF", 9, MUTED)
box(487, 90, 805, 121, BUTTON, LINE, 3)
text(499, 98, "La discipline bat la motivation", 13, TEXT)
text(784, 96, "▼", 11, MUTED)
button(896, 89, "Masquer les rendus", 132)
button(1036, 89, "Actualiser", 76)
button(1122, 89, "Ajouter un rendu…", 149)
line(8, 139, 1267, 139)

# Review columns. Their content ends before the shared panel begins.
line(249, 151, 249, 652)
line(926, 151, 926, 652)
text(8, 158, "Rendus", 18, TEXT)
text(84, 160, "0", 13, MUTED)
line(8, 191, 228, 191)
text(8, 205, "Aucun rendu présenté pour ce projet.", 12, MUTED)
text(8, 238, "Un agent peut présenter une version avec la", 9, MUTED)
text(8, 250, "commande editing-studio present, ou vous pouvez", 9, MUTED)
text(8, 262, "ajouter un fichier local.", 9, MUTED)

text(262, 158, "Aucun rendu sélectionné", 18, TEXT)
box(262, 188, 905, 374, BLACK)
button(262, 387, "Lecture", 64)
button(335, 387, "Début", 57)
button(400, 387, "Fin", 38)
button(445, 387, "Image précédente", 126)
button(579, 387, "Image suivante", 107)
button(696, 387, "− 1 s", 46)
button(749, 387, "1 s", 53)
text(818, 394, "00:00.000 · image 1", 12, MUTED)
text(262, 424, "00:00.000 · image 1", 12, MUTED)
box(382, 420, 486, 447, "#0d1315", LINE, 2)
text(388, 425, "00:00.000", 12, TEXT)
button(496, 420, "Aller", 46)
text(262, 458, "Image précédente/suivante · Maj + flèche : −/+ 1 seconde · C : commenter", 9, MUTED)
box(262, 475, 905, 644, PANEL_LIGHT, LINE, 5)
text(274, 486, "Timeline de revue", 12, TEXT)
line(386, 480, 386, 502)
text(398, 486, "Rendu complet", 12, MUTED)
text(808, 486, "100 %", 11, MUTED)
button(854, 480, "−", 28)
button(889, 480, "□", 28)
box(273, 511, 894, 601, "#0d1517", None, 3)
text(508, 551, "La timeline sera disponible après le chargement de la version.", 10, WEAK)
text(274, 622, "Glissez la tête de lecture pour parcourir le rendu. Les marqueurs ouvrent les remarques.", 9, WEAK)

text(948, 158, "Commentaires", 18, TEXT)
text(1071, 160, "0", 13, MUTED)
for label, x0, width in [("Tous", 948, 47), ("À corriger", 1003, 76), ("En cours", 1088, 70), ("À vérifier", 1166, 79)]:
    button(x0, 188, label, width, active=(label == "Tous"))
text(958, 236, "Résolus", 12, TEXT)
line(948, 263, 1267, 263)
text(948, 279, "Ouvrez un rendu pour consulter ou rédiger", 12, MUTED)
text(948, 297, "des remarques.", 12, MUTED)
line(948, 338, 1267, 338)
text(948, 354, "Demande groupée", 13, TEXT, True)
text(948, 376, "0 remarque(s) sélectionnée(s) pour cette version", 9, MUTED)
box(948, 396, 1208, 424, BUTTON, LINE, 3)
text(961, 402, "Demander les corrections →", 11, WEAK)

# Bottom work panel starts below the full Studio review area. This is the
# intended fix: it remains available, while no reader pixels cross its edge.
box(0, 654, W, H, PANEL)
line(0, 654, W, 654)
box(1, 658, 72, 690, "#263c2c", LIME, 5)
text(17, 666, "Accueil", 13, LIME)
button(1142, 659, "+", 28)
button(1177, 659, "□", 28)
button(1212, 659, "×", 28)
line(0, 701, W, 701)
text(12, 722, "Votre espace de travail", 21, TEXT)
text(12, 752, "Accédez aux vues utiles et reprenez l’activité importante.", 12, WEAK)
text(12, 783, "VUES", 10, LIME, True)

def card(x: int, y: int, title: str, subtitle: str, width: int) -> None:
    box(x, y, x + width, y + 55, PANEL_LIGHT, LINE, 8)
    text(x + 12, y + 9, title, 13, TEXT)
    text(x + 12, y + 31, subtitle, 9, WEAK)
    text(x + width - 18, y + 20, "›", 17, LIME)


card(12, 801, "Navigateur", "Ouvrir le navigateur intégré", 624)
card(645, 801, "Terminal", "Accéder aux sessions PowerShell", 622)

image.save(OUT, optimize=True)
print(OUT)
