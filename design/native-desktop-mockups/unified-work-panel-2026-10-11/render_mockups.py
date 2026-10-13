from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
W, H = 1920, 1034
COLORS = {
    "window": "#101718",
    "panel": "#172022",
    "panel2": "#131b1d",
    "border": "#35484c",
    "muted": "#93a1a3",
    "text": "#e5eeee",
    "green": "#c4ed69",
    "blue": "#4b95ff",
    "terminal": "#020617",
    "red": "#ff8089",
}
FONT = Path("C:/Windows/Fonts/segoeui.ttf")
FONT_BOLD = Path("C:/Windows/Fonts/segoeuib.ttf")


def font(size, bold=False):
    return ImageFont.truetype(str(FONT_BOLD if bold else FONT), size)


def rect(draw, box, fill, outline=None, radius=8, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def label(draw, xy, text, size=14, color=None, bold=False, anchor=None):
    draw.text(xy, text, font=font(size, bold), fill=color or COLORS["text"], anchor=anchor)


def button(draw, box, text, active=False, size=13):
    rect(draw, box, "#222e31" if active else COLORS["panel"], COLORS["green"] if active else COLORS["border"], 6)
    label(draw, ((box[0] + box[2]) / 2, (box[1] + box[3]) / 2), text, size, COLORS["green"] if active else COLORS["text"], anchor="mm")


def shell(image, d, panel_position):
    d.rectangle((0, 0, W, H), fill=COLORS["window"])
    d.rectangle((0, 0, W, 24), fill="#edf0f1")
    rect(d, (11, 6, 22, 18), "#162022", "#162022", 2)
    label(d, (30, 12), "Track Content Desktop", 12, "#172022", anchor="lm")
    label(d, (W - 35, 12), "—     □     ×", 13, "#263033", anchor="rm")
    d.rectangle((0, 24, W, 63), fill="#1b2426")
    for x, text in [(16, "Fichier"), (82, "Modifier"), (159, "Affichage"), (258, "Aide")]:
        label(d, (x, 43), text, 13, "#d2dddd", anchor="lm")
    rect(d, (311, 29, 495, 57), "#263437", COLORS["green"], 7)
    label(d, (326, 43), "Accueil agents", 13, COLORS["green"], anchor="lm")
    label(d, (510, 43), "Dossiers", 13, COLORS["muted"], anchor="lm")
    label(d, (642, 43), "Nouvelle production", 13, COLORS["muted"], anchor="lm")
    button(d, (1350, 29, 1460, 57), "Atelier natif", True)
    label(d, (1480, 43), "Outils web", 13, COLORS["muted"], anchor="lm")
    d.ellipse((1617, 36, 1630, 49), outline=COLORS["muted"], width=2)
    button(d, (1668, 29, 1769, 57), "Panneau", True)
    button(d, (1778, 29, 1898, 57), "Terminal")

    rail_bottom = H if panel_position == "bottom" else H
    d.rectangle((0, 63, 75, rail_bottom), fill="#11191b")
    d.line((75, 63, 75, rail_bottom), fill=COLORS["border"])
    for cy, icon, active in [(100, "library", False), (177, "home", True), (239, "folder", False), (299, "import", False), (358, "production", False), (420, "history", False), (481, "tools", False), (560, "settings", False)]:
        if active:
            rect(d, (14, cy - 22, 62, cy + 22), "#243333", COLORS["green"], 9)
        color = COLORS["green"] if active else "#9eacad"
        if icon == "home":
            d.line((28, cy - 1, 38, cy - 10, 48, cy - 1), fill=color, width=2)
            d.rectangle((31, cy - 1, 45, cy + 9), outline=color, width=2)
            d.rectangle((36, cy + 3, 40, cy + 9), fill=color)
        elif icon in ("library", "folder"):
            d.rectangle((29, cy - 7, 47, cy + 7), outline=color, width=2)
            d.line((29, cy - 3, 47, cy - 3), fill=color, width=2)
            if icon == "folder":
                d.line((29, cy - 7, 36, cy - 7, 39, cy - 4, 47, cy - 4), fill=color, width=2)
        elif icon == "import":
            d.line((38, cy - 10, 38, cy + 3), fill=color, width=2)
            d.line((33, cy - 1, 38, cy + 4, 43, cy - 1), fill=color, width=2)
            d.line((30, cy + 7, 46, cy + 7), fill=color, width=2)
        elif icon == "production":
            d.rectangle((30, cy - 8, 46, cy + 8), outline=color, width=2)
            d.line((34, cy - 4, 34, cy + 4), fill=color, width=2)
            d.line((42, cy - 4, 42, cy + 4), fill=color, width=2)
        elif icon == "history":
            d.ellipse((29, cy - 9, 47, cy + 9), outline=color, width=2)
            d.line((38, cy - 5, 38, cy), fill=color, width=2)
            d.line((38, cy, 43, cy + 3), fill=color, width=2)
        elif icon == "tools":
            d.rectangle((29, cy - 7, 47, cy + 6), outline=color, width=2)
            d.line((29, cy - 2, 47, cy - 2), fill=color, width=2)
            d.line((34, cy - 10, 34, cy - 6), fill=color, width=2)
            d.line((42, cy - 10, 42, cy - 6), fill=color, width=2)
        else:
            d.ellipse((31, cy - 8, 45, cy + 8), outline=color, width=2)
            d.ellipse((35, cy - 4, 41, cy + 4), outline=color, width=2)


def home_page(d, right_edge):
    x0, width = 100, right_edge - 100
    label(d, (x0, 97), "Espace de production des agents", 27, COLORS["text"])
    label(d, (x0, 130), "Prépare les plans, garde le contexte projet visible et retrouve chaque module de production.", 14, COLORS["muted"])
    rect(d, (x0, 165, right_edge - 24, 271), COLORS["panel"], COLORS["border"], 12)
    d.rounded_rectangle((x0, 165, x0 + 5, 271), radius=3, fill=COLORS["green"])
    label(d, (x0 + 18, 184), "PROJET ACTIF", 11, COLORS["green"])
    label(d, (x0 + 18, 214), "La discipline bat la motivation", 19)
    label(d, (x0 + 18, 245), "projectId · projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952   draftId CapCut · DED06DD1-9616-4AC0-AB0B-E3DF4A78D84", 10, "#7e8c8f")

    x = x0
    for text, width_button in [("Projets", 93), ("Voir les exécutions", 154), ("Consulter les ressources Stickman", 234), ("Actualiser le suivi", 143)]:
        button(d, (x, 291, x + width_button, 329), text, size=12)
        x += width_button + 10

    counts = [("PLANS RÉCENTS", "0", "liés au projet actif"), ("EXÉCUTIONS", "5", "historique de scripts"), ("ACTIVES", "0", "en cours"), ("À REPRENDRE", "4", "erreurs non résolues")]
    columns = 4 if width > 1120 else 2
    gap = 12
    tile_w = (width - gap * (columns - 1) - 24) / columns
    for index, (title, count, detail) in enumerate(counts):
        row, col = divmod(index, columns)
        y = 350 + row * 89
        x = x0 + col * (tile_w + gap)
        rect(d, (x, y, x + tile_w, y + 76), COLORS["panel"], COLORS["border"], 11)
        label(d, (x + 16, y + 18), title, 10, "#748184")
        label(d, (x + 16, y + 53), count, 25)
        label(d, (x + 57, y + 52), detail, 11, COLORS["muted"])

    card_y = 450 if columns == 4 else 530
    card_gap = 14
    card_w = (width - 24 - card_gap) / 2
    cards = [("PLANIFICATION", "Plan et tâches", "Aucun plan enregistré pour ce projet."), ("À REPRENDRE · 4", "Échecs et validations à reprendre", "hyperframes · failed · Rendre la composition HyperFrames a échoué avec le code 1.")]
    for i, (eyebrow, title, detail) in enumerate(cards):
        x = x0 + i * (card_w + card_gap)
        rect(d, (x, card_y, x + card_w, card_y + 170), COLORS["panel"], COLORS["border"], 12)
        label(d, (x + 17, card_y + 22), eyebrow, 10, COLORS["green"] if i == 0 else COLORS["red"])
        label(d, (x + 17, card_y + 53), title, 18)
        d.line((x + 17, card_y + 77, x + card_w - 17, card_y + 77), fill=COLORS["border"])
        label(d, (x + 17, card_y + 108), detail[:90], 12, COLORS["muted"])
        if i == 0:
            label(d, (x + 17, card_y + 133), "Les tâches apparaîtront ici après la création d’un plan.", 10, "#9aa8a9")
        else:
            label(d, (x + 17, card_y + 137), "Consulter tous les résultats ›", 12)


def panel_header(d, box, orientation):
    left, top, right, bottom = box
    width = right - left
    d.rectangle(box, fill=COLORS["panel2"])
    d.rectangle((left, top, right, top + 3), fill=COLORS["green"])
    d.line((left, top, right, top), fill=COLORS["border"], width=2)
    label(d, (left + 14, top + 25), "PANNEAU", 11, COLORS["muted"], bold=True, anchor="lm")
    position_label = "Position : En bas" if orientation == "bottom" else "Position : À droite"
    button(d, (right - 306, top + 10, right - 170, top + 41), position_label, size=11)
    button(d, (right - 162, top + 10, right - 76, top + 41), "Agrandir", size=11)
    button(d, (right - 68, top + 10, right - 32, top + 41), "+")
    button(d, (right - 25, top + 10, right - 4, top + 41), "×")
    d.line((left, top + 53, right, top + 53), fill=COLORS["border"])
    tabs = ["Terminal", "Journal", "Ports", "Sortie", "Navigateur", "Aperçu vidéo", "Média"]
    x = left + 14
    visible_right = right - (210 if orientation == "right" else 265)
    for index, tab in enumerate(tabs):
        tw = {"Terminal": 83, "Journal": 77, "Ports": 67, "Sortie": 76, "Navigateur": 101, "Aperçu vidéo": 127, "Média": 64}[tab]
        if x + tw > visible_right:
            break
        button(d, (x, top + 62, x + tw, top + 97), tab, index == 0, 12)
        x += tw + 5
    if orientation == "right":
        track = (left + 14, top + 99, visible_right, top + 102)
        rect(d, track, "#2a383b", None, 2)
        thumb_width = max(44, int((track[2] - track[0]) * 0.56))
        rect(d, (track[0], track[1], track[0] + thumb_width, track[3]), "#91a0a2", None, 2)
    d.line((left, top + 105, right, top + 105), fill=COLORS["border"])


def sessions_and_terminal(d, left, top, right, bottom, compact):
    width, height = right - left, bottom - top
    if compact:
        d.rectangle((left, top, right, bottom), fill=COLORS["terminal"])
        label(d, (left + 16, top + 22), "Terminal 1  ×", 12, COLORS["muted"])
        button(d, (left + 112, top + 6, left + 228, top + 37), "Terminal 2  ×", True, 11)
        button(d, (left + 236, top + 6, left + 270, top + 37), "+", size=12)
        label(d, (left + 15, top + 67), "PS C:\\Users\\kevin\\Allproject\\track_content>", 13, "#dbeafe")
    else:
        sidebar_w = min(310, max(245, int(width * 0.19)))
        split = right - sidebar_w
        d.rectangle((left, top, split, bottom), fill=COLORS["terminal"])
        d.rectangle((split, top, right, bottom), fill=COLORS["window"])
        d.line((split, top, split, bottom), fill=COLORS["border"])
        button(d, (left + 13, top + 11, left + 131, top + 43), "Terminal 2  ×", True, 11)
        button(d, (left + 138, top + 11, left + 174, top + 43), "+", size=12)
        label(d, (left + 14, top + 69), "PS C:\\Users\\kevin\\Allproject\\track_content>", 13, "#dbeafe")
        label(d, (split + 15, top + 20), "SESSIONS", 10, COLORS["muted"], bold=True)
        rect(d, (split + 10, top + 38, right - 12, top + 91), COLORS["window"], COLORS["border"], 7)
        label(d, (split + 22, top + 55), "Terminal 1", 12, COLORS["muted"])
        label(d, (split + 22, top + 75), "Arrêté", 10, COLORS["muted"])
        rect(d, (split + 10, top + 101, right - 12, top + 157), "#243234", COLORS["green"], 7)
        label(d, (split + 22, top + 120), "Terminal 2", 12, COLORS["text"])
        label(d, (split + 22, top + 141), "En cours", 10, COLORS["green"])
        button(d, (split + 10, top + 169, right - 12, top + 207), "+  Nouveau terminal", size=11)


def render(orientation):
    image = Image.new("RGB", (W, H), COLORS["window"])
    d = ImageDraw.Draw(image)
    shell(image, d, orientation)
    if orientation == "bottom":
        panel = (76, 642, W, H)
        home_page(d, W)
        panel_header(d, panel, orientation)
        sessions_and_terminal(d, panel[0] + 11, panel[1] + 115, panel[2] - 12, H - 12, False)
    else:
        panel = (1328, 63, W, H)
        d.rectangle((76, 63, W, H), fill=COLORS["window"])
        home_page(d, panel[0] - 18)
        panel_header(d, panel, orientation)
        sessions_and_terminal(d, panel[0] + 12, panel[1] + 117, panel[2] - 12, H - 12, True)
    image.save(ROOT / f"proposed-{orientation}.png")


if __name__ == "__main__":
    render("bottom")
    render("right")
