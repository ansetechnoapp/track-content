#!/usr/bin/env python3
"""Create exact-label shell mockups from the user's current native screenshots."""
from html import escape
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parent
OUT = ROOT / "native"
W, H = 1920, 1080

C = {
    "window": "#080d18", "chrome": "#111a2a", "chrome2": "#0e1727",
    "surface": "#0b1322", "panel": "#101b2d", "panel2": "#142136",
    "line": "#2a3a53", "line2": "#34455f", "text": "#e7eef8",
    "muted": "#9aa9bd", "quiet": "#71829a", "blue": "#2f6feb",
    "blue2": "#1d4ed8", "bluewash": "#162b4c", "green": "#35a47a",
    "red": "#ff7878", "amber": "#e3a94e", "black": "#030817",
}

def e(value):
    return escape(str(value), quote=True)

def rect(x, y, w, h, fill, rx=0, stroke="none", sw=1):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"/>'

def path(d, stroke, sw=1, fill="none"):
    return f'<path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round"/>'

def text(x, y, value, size=14, fill=None, weight=400, family="Segoe UI, Arial, sans-serif"):
    fill = fill or C["text"]
    return f'<text x="{x}" y="{y}" font-family="{family}" font-size="{size}" font-weight="{weight}" fill="{fill}">{e(value)}</text>'

def svg(title):
    return [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">',
            f'<title>{e(title)}</title>', rect(0, 0, W, H, C["window"]),
            '<defs><filter id="soft" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="6" stdDeviation="9" flood-color="#000000" flood-opacity=".25"/></filter></defs>']

def line(x1, y, x2, color=None, sw=1):
    return path(f"M{x1} {y}H{x2}", color or C["line"], sw)

def vline(x, y1, y2, color=None, sw=1):
    return path(f"M{x} {y1}V{y2}", color or C["line"], sw)

def button(x, y, w, label, primary=False, icon=None, small=False):
    h = 34 if small else 40
    fill = C["blue"] if primary else C["panel2"]
    stroke = C["blue"] if primary else C["line2"]
    color = "#ffffff" if primary else C["text"]
    out = [rect(x, y, w, h, fill, 7, stroke)]
    if icon:
        out.append(text(x + 12, y + (22 if small else 26), icon, 14, color, 600))
        out.append(text(x + 34, y + (22 if small else 26), label, 11 if small else 13, color, 600 if primary else 500))
    else:
        out.append(text(x + 13, y + (22 if small else 26), label, 11 if small else 13, color, 600 if primary else 500))
    return "".join(out)

def chip(x, y, label, active=False, color=None):
    fill = C["bluewash"] if active else C["panel2"]
    stroke = C["blue"] if active else C["line"]
    ink = color or ("#bcd5ff" if active else C["muted"])
    w = max(64, 18 + len(label) * 7)
    return rect(x, y, w, 25, fill, 12, stroke) + text(x + 12, y + 17, label, 11, ink, 600)

def app_top(out, active_tab="Accueil agents", web_mode=False):
    out += [rect(0, 0, W, 28, "#e9edf2"), rect(8, 6, 15, 15, C["blue"], 3), text(30, 20, "Track Content Desktop", 12, "#152033", 500)]
    out += [rect(0, 28, W, 30, C["chrome"]), text(15, 48, "Fichier", 13), text(84, 48, "Modifier", 13), text(167, 48, "Affichage", 13), text(264, 48, "Aide", 13)]
    out += [button(1350, 31, 91, "Atelier natif", primary=not web_mode, small=True), button(1448, 31, 106, "Outils web", primary=web_mode, small=True)]
    out += [rect(1562, 31, 32, 26, C["panel2"], 4, C["line2"]), text(1571, 49, "▣", 13, C["blue"], 700)]
    out += [rect(1600, 31, 32, 26, C["panel2"], 4, C["line2"]), text(1609, 49, ">_", 11, C["blue"], 700)]
    out += [rect(1638, 31, 32, 26, C["panel2"], 4, C["line2"]), text(1648, 49, "▤", 12, C["blue"], 700)]
    out += [rect(1676, 31, 32, 26, C["panel2"], 4, C["line2"]), text(1686, 49, "◫", 12, C["blue"], 700)]
    out += [vline(1720, 34, 56), text(1743, 49, "Panneau bas", 12), button(1825, 31, 82, ">_ Terminal", primary=True, small=True)]
    out += [rect(0, 58, W, 44, C["chrome2"]), line(0, 101, W)]
    tabs = [("⌂", "Accueil agents"), ("▱", "Projets"), ("▧", "Nouvelle production")]
    x = 8
    for icon, label in tabs:
        active = label == active_tab
        width = 184 if label == "Accueil agents" else 172 if label == "Projets" else 214
        out.append(rect(x, 64, width, 32, C["bluewash"] if active else C["chrome"], 7, C["blue"] if active else C["line"]))
        out.append(text(x + 12, 85, icon, 13, C["blue"] if active else C["muted"], 600))
        out.append(text(x + 34, 85, label, 12, C["text" if active else "muted"], 600 if active else 400))
        out.append(text(x + width - 20, 85, "×", 13, C["muted"]))
        x += width + 7

def icon_button(out, x, y, symbol, selected=False):
    out.append(rect(x, y, 48, 46, C["bluewash"] if selected else "none", 10, C["blue"] if selected else "none"))
    ink = C["blue"] if selected else C["muted"]
    shapes = {
        "home": "M12 23 L24 13 L36 23 M16 21 V37 H32 V21 M21 37 V28 H27 V37",
        "folder": "M12 19 H21 L24 22 H36 V36 H12 Z M12 23 H36",
        "download": "M24 13 V31 M17 24 L24 31 L31 24 M14 35 V39 H34 V35",
        "production": "M13 18 H35 V36 H13 Z M13 23 H35 M17 18 L21 23 M25 18 L29 23 M33 18 L35 20",
        "history": "M24 14 A10 10 0 1 1 17 17 M14 16 V11 H19 M24 19 V25 L29 28",
        "tools": "M15 21 H33 V36 H15 Z M20 21 V17 H28 V21 M15 26 H33 M22 26 V29 H26 V26",
        "settings": "M24 14 A9 9 0 1 0 24.1 14 M24 20 A3 3 0 1 0 24.1 20 M24 11 V14 M24 34 V37 M11 24 H14 M34 24 H37 M15 15 L17 17 M31 31 L33 33 M33 15 L31 17 M17 31 L15 33",
    }
    out.append(f'<g transform="translate({x} {y})">{path(shapes[symbol], ink, 1.8)}</g>')

def nav_shell(out, selected="Accueil agents"):
    top = 102
    out += [rect(0, top, 76, H - top, C["chrome2"]), rect(76, top, 269, H - top, C["chrome"])]
    icons = [("home", "Accueil agents"), ("folder", "Projets"), ("download", "Importer les projets"), ("production", "Nouvelle production"), ("history", "Opérations et résultats"), ("tools", "Outils web")]
    for i, (icon, label) in enumerate(icons):
        y = 116 + i * 60
        icon_button(out, 14, y, icon, selected == label)
    line(12, 482, 64, C["line2"])
    icon_button(out, 14, 495, "settings", selected == "Paramètres")
    out += [text(96, 132, "TRACK CONTENT", 13, C["text"], 700), text(96, 153, "Desktop · production locale", 11, C["muted"]), line(94, 169, 327)]
    out += [text(96, 198, "MODULES · /TOOLS", 10, C["muted"], 600), rect(92, 211, 235, 34, C["surface"], 6, C["line2"]), text(105, 233, "⌕  Rechercher un module ou une ressource…", 11, C["quiet"]), text(96, 266, "18 module(s) · 2 ressource(s)", 10, C["muted"])]
    modules = [
        "Paroles et transcription", "Capture vidéo source", "Nettoyage voix off", "Pipeline audio Audacity",
        "Transitions CapCut", "Convertir les légendes CapCut", "Assembler Vidéo A + Vidéo B", "Motion",
        "Texte dynamique", "Quiz vidéo", "Animation des captures CapCut", "Variations visuelles",
        "Compilation rapide", "HyperFrames", "Vectoriser une illustration", "Scripts agents", "Dossiers et prompts",
        "Classification des médias",
    ]
    y = 298
    for label in modules:
        if y > 924:
            break
        if label == selected:
            out.append(rect(89, y - 19, 241, 31, C["bluewash"], 6, C["blue"]))
        out += [text(99, y, "ﬂ", 13, C["quiet"], 600), text(126, y, label, 12, C["text"] if label == selected else C["muted"], 550 if label == selected else 400)]
        y += 35
    out += [text(96, 936, "RESSOURCES STICKMAN", 10, C["muted"], 600), text(126, 961, "Stickman · test mouvement", 11, C["muted"]), text(126, 987, "Stickman · modèle de scène", 11, C["muted"]), line(94, 1020, 327), text(96, 1042, "Rust · egui · SQLite", 9, C["muted"]), text(96, 1061, "Projet actif · La discipline bat la motivation", 9, C["muted"])]
    vline(76, top, H)
    vline(345, top, H)

def top_panel_tabs(out, x, y, active="Terminal", width=600):
    out.append(rect(x, y, width, 42, C["chrome2"]))
    labels = ["Infos projet", "Terminal", "Navigateur"]
    pos = x + 12
    for label in labels:
        w = 98 if label == "Infos projet" else 92 if label == "Terminal" else 100
        active_now = label == active
        out.append(rect(pos, y + 5, w, 31, C["bluewash"] if active_now else "none", 5, C["blue"] if active_now else "none"))
        out.append(text(pos + 10, y + 25, label, 12, C["text"] if active_now else C["muted"], 600 if active_now else 400))
        pos += w + 6
    out.append(rect(x + width - 84, y + 7, 31, 27, C["panel2"], 4, C["line2"]))
    out.append(text(x + width - 75, y + 26, "+", 15, C["text"], 500))
    out.append(rect(x + width - 43, y + 7, 31, 27, C["panel2"], 4, C["line2"]))
    out.append(text(x + width - 35, y + 26, "⛶", 13, C["text"], 500))

def home_content(out, x=345, w=975, y=102, h=978):
    out.append(rect(x, y, w, h, C["surface"]))
    left = x + 28
    inner = w - 56
    out += [text(left, y + 42, "ESPACE DE TRAVAIL", 10, C["blue"], 700), text(left, y + 78, "Espace de production des agents", 28, C["text"], 600), text(left, y + 104, "Prépare les plans, garde le contexte projet visible et retrouve chaque module de production.", 13, C["muted"])]
    out += [rect(left, y + 128, inner, 140, C["panel"], 13, C["line2"]), text(left + 18, y + 153, "PROJET ACTIF", 10, C["blue"], 700), text(left + 18, y + 186, "La discipline bat la motivation", 21, C["text"], 600)]
    out += [text(left + 18, y + 211, "projectId · projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952", 11, C["muted"]), text(left + 18, y + 237, "draftId CapCut · DED06DD1-9616-4ac0-AB0B-E3DDF4A78D84", 11, C["muted"])]
    out.append(button(left + inner - 224, y + 150, 204, "Créer un plan agent", True, "□"))
    compact = w < 850
    if compact:
        out += [text(left, y + 295, "□  Projets", 12, C["text"]), text(left + 116, y + 295, "▶  Voir les exécutions", 12, C["text"]), text(left, y + 324, "▣  Consulter les ressources stickman", 12, C["text"]), text(left + 316, y + 324, "↻  Actualiser le suivi", 12, C["text"])]
    else:
        out += [text(left, y + 303, "□  Projets", 13, C["text"]), text(left + 106, y + 303, "▶  Voir les exécutions", 13, C["text"]), text(left + 298, y + 303, "▣  Consulter les ressources stickman", 13, C["text"]), text(left + 616, y + 303, "↻  Actualiser le suivi", 13, C["text"])]
    gap = 16
    board_y = y + (360 if compact else 345)
    left_w = 286 if compact else 316
    right_x = left + left_w + gap
    right_w = inner - left_w - gap
    board_h = 510 if compact else 500

    # A quiet plan canvas anchors the workspace; activity and failures form one
    # continuous review column instead of repeating the old equal-card grid.
    out += [rect(left, board_y, left_w, board_h, C["panel"], 13, C["line"]), text(left + 20, board_y + 31, "PLAN ET TÂCHES", 10, C["muted"], 700), line(left + 20, board_y + 47, left + left_w - 20, C["line"])]
    out += [rect(left + 102, board_y + 120, 78, 78, C["bluewash"], 39, C["line2"]), text(left + 128, board_y + 168, "□", 27, C["blue"], 500)]
    out += [text(left + 20, board_y + 242, "Aucun plan enregistré", 16, C["text"], 600), text(left + 20, board_y + 269, "pour ce projet.", 16, C["text"], 600), text(left + 20, board_y + 306, "Les tâches apparaîtront ici après", 11, C["muted"]), text(left + 20, board_y + 326, "la création d’un plan.", 11, C["muted"])]

    out += [rect(right_x, board_y, right_w, board_h, C["panel"], 13, C["line"]), text(right_x + 18, board_y + 31, "ACTIVITÉ DU PROJET", 10, C["muted"], 700), text(right_x + 18, board_y + 57, "5 exécution(s) de scripts · 0 active(s)", 10, C["muted"]), line(right_x + 18, board_y + 72, right_x + right_w - 18, C["line"])]
    rows = [("hyperframes.render", "completed"), ("hyperframes.render", "completed"), ("hyperframes.render", "failed")]
    ry = board_y + 101
    for run_name, status in rows:
        dot_color = C["green"] if status == "completed" else C["red"]
        out += [rect(right_x + 19, ry - 10, 8, 8, dot_color, 4), text(right_x + 39, ry, run_name + " · " + status, 12, C["text"]), rect(right_x + right_w - 84, ry - 18, 66, 25, C["chrome"], 5, C["line2"]), text(right_x + right_w - 74, ry - 1, "Détails", 11, C["text"], 500)]
        ry += 35
    out.append(text(right_x + 18, board_y + 204, "Aucun plan récent lié à ce projectId.", 9, C["muted"]))
    out += [line(right_x + 18, board_y + 222, right_x + right_w - 18, C["line"]), text(right_x + 18, board_y + 249, "ÉCHECS ET VALIDATIONS À REPRENDRE", 10, C["muted"], 700)]
    errors = [
        "hyperframes · failed · Rendre la composition HyperFrames a échoué avec le code 1.",
        "hyperframes · failed · Rendre la composition HyperFrames a échoué avec le code 1.",
        "hyperframes.render · Rendre la composition HyperFrames a échoué avec le code 1.",
        "hyperframes.render · Rendre la composition HyperFrames a échoué avec le code 1.",
    ]
    ey = board_y + (270 if compact else 278)
    for err in errors:
        if compact:
            head, tail = err.split(" · Rendre la composition ", 1)
            out.append(rect(right_x + 16, ey - 19, right_w - 32, 38, "#241927", 5, "#472936"))
            out.append(rect(right_x + 16, ey - 19, 3, 38, C["red"], 1))
            out.append(text(right_x + 27, ey - 2, head + " · Rendre la composition", 9, C["red"], 450))
            out.append(text(right_x + 27, ey + 12, tail, 9, C["red"], 450))
            ey += 40
        else:
            out.append(rect(right_x + 16, ey - 16, right_w - 32, 30, "#241927", 5, "#472936"))
            out.append(rect(right_x + 16, ey - 16, 3, 30, C["red"], 1))
            out.append(text(right_x + 27, ey + 4, err, 10, C["red"], 450))
            ey += 34
    out.append(button(right_x + 16, board_y + (462 if compact else 438), 205, "Consulter tous les résultats ›", False, small=True))

def terminal_right(out, x, y=102, w=600, popup=False):
    top_panel_tabs(out, x, y, "Terminal", w)
    out.append(rect(x, y + 42, w, H - y - 42, C["panel"]))
    out += [rect(x + 12, y + 54, 111, 31, C["bluewash"], 4, C["blue"]), text(x + 24, y + 75, "Terminal 1", 12), text(x + 112, y + 75, "×", 12, C["muted"])]
    out += [rect(x + 128, y + 54, 34, 31, C["panel2"], 4, C["line2"]), text(x + 140, y + 76, "+", 15)]
    out += [text(x + 16, y + 126, "TERMINAL", 12, C["text"], 600), text(x + 94, y + 126, "PowerShell · ConPTY actif", 9, C["muted"])]
    for i, sym in enumerate(["▤", "■", "◉"]):
        out.append(rect(x + w - 123 + i * 38, y + 105, 31, 28, C["panel2"], 4, C["line2"]))
        out.append(text(x + w - 114 + i * 38, y + 125, sym, 12, C["muted"], 600))
    out.append(rect(x + 1, y + 142, w - 2, H - y - 143, C["black"]))
    out += [text(x + 18, y + 171, "PS C:\\…\\track_content>", 13, C["text"], 400, "Cascadia Mono, Consolas, monospace"), rect(x + 247, y + 155, 2, 20, C["green"])]
    if popup:
        px, py = x + 178, y + 44
        out += [rect(px, py, 224, 142, C["chrome"], 8, C["line2"], 1.5), text(px + 14, py + 28, "Nouveau terminal", 12), line(px + 1, py + 42, px + 223), text(px + 14, py + 67, "Navigateur intégré", 12), line(px + 1, py + 81, px + 223), text(px + 14, py + 106, "Ouvrir une image ou une vidéo…", 12)]

def browser_right(out, x, y=102, w=840):
    top_panel_tabs(out, x, y, "Navigateur", w)
    out.append(rect(x, y + 42, w, H - y - 42, C["surface"]))
    out += [text(x + 17, y + 75, "Navigateur intégré", 18, C["text"], 600), text(x + 17, y + 97, "Ouvre un favori ou saisis une adresse HTTP/HTTPS. Tous les domaines sont accessibles.", 10, C["muted"])]
    out += [text(x + 17, y + 128, "Favoris", 12, C["text"]), rect(x + 72, y + 109, 100, 30, C["panel2"], 4, C["line2"]), text(x + 84, y + 129, "Meta AI  ▾", 12), button(x + 180, y + 109, 34, "☆", False, small=True), button(x + 222, y + 109, 76, "Gérer", False, small=True), button(x + 304, y + 109, 68, "Ouvrir", False, small=True)]
    for i, sym in enumerate(["◧", "▣", "↻"]):
        out.append(rect(x + 388 + i * 42, y + 109, 34, 30, C["panel2"], 4, C["line2"]))
        out.append(text(x + 398 + i * 42, y + 129, sym, 12, C["muted"], 600))
    out += [rect(x + 16, y + 151, w - 32, 28, C["black"], 3, C["line2"]), text(x + 24, y + 170, "https://exemple.com", 12, C["muted"], 400, "Cascadia Mono, Consolas, monospace"), text(x + 17, y + 199, "Navigation sur tous les domaines en HTTP ou HTTPS.", 9, C["muted"])]
    out.append(rect(x + 1, y + 220, w - 2, H - y - 221, C["panel2"]))
    out.append(text(x + w / 2 - 145, y + 560, "Choisis un favori ou saisis une adresse Web.", 14, C["muted"], 400))

def terminal_bottom(out, mode="terminal"):
    # A separate dock at the bottom, matching the real four-tab panel.
    x, y, w, h = 345, 631, 1197, 449
    out.append(rect(x, y, w, h, C["chrome2"], 0, C["line"], 1))
    for i, label in enumerate(["Terminal", "Journal", "Ports", "Sortie"]):
        active = (mode == "terminal" and label == "Terminal") or (mode == "ports" and label == "Ports")
        xx = x + 18 + i * 74
        out.append(text(xx, y + 24, label, 12, C["text"] if active else C["muted"], 600 if active else 400))
        if active:
            out.append(rect(xx, y + 31, len(label) * 7, 2, C["blue"]))
    out += [text(x + w - 28, y + 24, "×", 16, C["muted"]), line(x + 10, y + 45, x + w - 10)]
    if mode == "terminal":
        out += [text(x + 12, y + 77, "TERMINAL", 11, C["text"], 600), text(x + 90, y + 77, "PowerShell · session arrêtée", 9, C["muted"]), button(x + w - 313, y + 62, 34, "▤", False, small=True), button(x + w - 270, y + 62, 34, "▶", False, small=True)]
        out += [text(x + w - 226, y + 77, "SESSIONS", 9, C["muted"]), text(x + w - 22, y + 77, "+", 17, C["text"], 500)]
        out.append(rect(x + 10, y + 100, w - 260, h - 112, C["black"]))
        out.append(rect(x + w - 244, y + 100, 224, h - 112, C["chrome2"], 7, C["line"]))
        out += [rect(x + w - 230, y + 116, 192, 54, C["bluewash"], 6, C["blue"]), text(x + w - 208, y + 139, "▣  Terminal 1", 12, C["text"]), text(x + w - 208, y + 158, "    Arrêté", 10, C["muted"]), text(x + w - 26, y + 144, "×", 12, C["muted"])]
        out.append(rect(x + 18, y + 128, 2, 18, C["green"]))
    else:
        out += [text(x + 10, y + 77, "Ports locaux actifs", 13, C["text"], 600), button(x + 175, y + 58, 96, "Actualiser", False, small=True), button(x + 281, y + 58, 126, "Copier la liste", False, small=True), text(x + 422, y + 79, "Données dynamiques omises dans cette maquette", 10, C["muted"])]
        out += [text(x + 12, y + 117, "Protocole", 11, C["muted"], 600), text(x + 93, y + 117, "Adresse locale", 11, C["muted"], 600), text(x + 386, y + 117, "Port", 11, C["muted"], 600), text(x + 436, y + 117, "PID", 11, C["muted"], 600)]
        for i in range(7):
            ry = y + 132 + i * 37
            if i % 2 == 0:
                out.append(rect(x + 8, ry, 466, 33, C["panel2"], 4))
            out += [text(x + 14, ry + 22, "TCP", 12, C["text"]), text(x + 93, ry + 22, "—", 12, C["muted"], 400, "Cascadia Mono, Consolas, monospace"), text(x + 386, ry + 22, "—", 12, C["muted"], 400, "Cascadia Mono, Consolas, monospace"), text(x + 436, ry + 22, "—", 12, C["muted"], 400, "Cascadia Mono, Consolas, monospace")]

def render_home():
    out = svg("Accueil natif · projet actif · Terminal docké à droite · état issu de la capture utilisateur")
    app_top(out)
    nav_shell(out, "Accueil agents")
    home_content(out)
    terminal_right(out, 1320, 102, 600, popup=True)
    out.append('</svg>')
    return '\n'.join(out)

def render_browser_docked():
    out = svg("Accueil natif · Navigateur intégré docké à droite · état vide")
    app_top(out)
    nav_shell(out, "Accueil agents")
    home_content(out, w=735)
    browser_right(out, 1080, 102, 840)
    out.append('</svg>')
    return '\n'.join(out)

def render_browser_expanded():
    out = svg("Navigateur intégré agrandi · le rail et le catalogue restent visibles")
    app_top(out)
    nav_shell(out, "Accueil agents")
    x, y, w = 345, 102, 1575
    top_panel_tabs(out, x, y, "Navigateur", w)
    out.append(rect(x, y + 42, w, H - y - 42, C["surface"]))
    out += [text(x + 18, y + 74, "Navigateur intégré", 18, C["text"], 600), text(x + 18, y + 96, "Ouvre un favori ou saisis une adresse HTTP/HTTPS. Tous les domaines sont accessibles.", 10, C["muted"])]
    out += [text(x + 18, y + 128, "Favoris", 12), rect(x + 72, y + 109, 100, 30, C["panel2"], 4, C["line2"]), text(x + 84, y + 129, "Meta AI  ▾", 12), button(x + 180, y + 109, 34, "☆", False, small=True), button(x + 222, y + 109, 76, "Gérer", False, small=True), button(x + 304, y + 109, 68, "Ouvrir", False, small=True)]
    for i, sym in enumerate(["◧", "▣", "↻"]):
        out.append(rect(x + 388 + i * 42, y + 109, 34, 30, C["panel2"], 4, C["line2"]))
        out.append(text(x + 398 + i * 42, y + 129, sym, 12, C["muted"], 600))
    out += [rect(x + 18, y + 151, w - 36, 28, C["black"], 3, C["line2"]), text(x + 26, y + 170, "https://exemple.com", 12, C["muted"], 400, "Cascadia Mono, Consolas, monospace"), text(x + 18, y + 199, "Navigation sur tous les domaines en HTTP ou HTTPS.", 9, C["muted"])]
    out.append(rect(x + 1, y + 220, w - 2, H - y - 221, C["panel2"]))
    out.append(text(x + w / 2 - 145, y + 560, "Choisis un favori ou saisis une adresse Web.", 14, C["muted"]))
    out.append('</svg>')
    return '\n'.join(out)

def render_navigation_tooltip():
    out = svg("Rail natif · infobulle de destination Projets")
    app_top(out)
    nav_shell(out, "Accueil agents")
    out += [rect(62, 175, 96, 30, C["chrome"], 6, C["line2"], 1.2), text(75, 195, "Projets", 12, C["text"], 500)]
    home_content(out)
    terminal_right(out, 1320, 102, 600, popup=False)
    out.append('</svg>')
    return '\n'.join(out)

def render_production():
    out = svg("Nouvelle production · profil Explication de données · formulaire source")
    app_top(out, active_tab="Nouvelle production")
    nav_shell(out, "Nouvelle production")
    x, y, w = 345, 102, 1575
    out.append(rect(x, y, w, H - y, C["surface"]))
    left = x + 34
    out += [text(left, y + 43, "NOUVELLE PRODUCTION", 10, C["blue"], 700), text(left, y + 81, "Préparer une production", 30, C["text"], 600), text(left, y + 108, "Choisis un profil éditorial et ses règles de ressources avant de construire le plan.", 13, C["muted"])]

    # The form keeps the real profile → project → expected result → sources
    # sequence, but places the recipe's explanation in a persistent side sheet.
    body_y = y + 143
    form_w = 830
    info_x = left + form_w + 22
    info_w = w - (info_x - x) - 34
    out += [text(left, body_y, "01  Profil de production", 12, C["blue"], 700), rect(left, body_y + 14, form_w, 79, C["panel"], 11, C["line2"]), text(left + 18, body_y + 39, "Profil de production", 11, C["muted"], 500), rect(left + 18, body_y + 48, form_w - 36, 36, C["surface"], 6, C["line2"]), text(left + 30, body_y + 72, "Explication de données", 13, C["text"], 500), text(left + form_w - 38, body_y + 72, "▾", 13, C["muted"])]

    project_y = body_y + 122
    out += [text(left, project_y, "02  Projet et résultat attendu", 12, C["blue"], 700), rect(left, project_y + 14, form_w, 194, C["panel"], 11, C["line"])]
    out += [text(left + 18, project_y + 43, "Projet", 12, C["text"], 600), rect(left + 18, project_y + 55, form_w - 36, 37, C["surface"], 6, C["line2"]), text(left + 31, project_y + 79, "Titre du projet", 12, C["quiet"])]
    out += [text(left + 18, project_y + 124, "Résultat attendu", 12, C["text"], 600), rect(left + 18, project_y + 136, form_w - 36, 57, C["surface"], 6, C["line2"]), text(left + 31, project_y + 160, "Décris ce que le public doit apprendre,", 12, C["quiet"]), text(left + 31, project_y + 178, "comprendre ou voir.", 12, C["quiet"])]

    source_y = project_y + 231
    out += [text(left, source_y, "03  Sources nécessaires", 12, C["blue"], 700), rect(left, source_y + 14, form_w, 156, C["panel"], 11, C["line"])]
    out += [chip(left + 18, source_y + 28, "À fournir", active=True), text(left + 121, source_y + 46, "Fichier de données", 12, C["text"], 600), rect(left + 121, source_y + 58, form_w - 141, 38, C["surface"], 6, C["line2"]), text(left + 134, source_y + 83, "Chemin complet du fichier ou du dossier", 11, C["quiet"]), text(left + 121, source_y + 116, "Fichier local contenant les valeurs à expliquer.", 10, C["muted"])]
    out.append(button(left, source_y + 192, 264, "Construire et enregistrer le plan", True))

    out += [rect(info_x, body_y + 14, info_w, 540, C["panel"], 13, C["line"]), text(info_x + 22, body_y + 45, "APERÇU DU PROFIL", 10, C["muted"], 700), text(info_x + 22, body_y + 82, "Explication / décryptage / classement", 18, C["text"], 600), line(info_x + 22, body_y + 101, info_x + info_w - 22)]
    out += [text(info_x + 22, body_y + 133, "APPROCHE", 10, C["blue"], 700), text(info_x + 22, body_y + 159, "Données fournies + graphiques calculés", 13, C["text"]), text(info_x + 22, body_y + 180, "par script", 13, C["text"])]
    out += [text(info_x + 22, body_y + 228, "RÈGLE DES RESSOURCES", 10, C["blue"], 700), text(info_x + 22, body_y + 254, "Source(s) de départ à fournir par", 13, C["text"]), text(info_x + 22, body_y + 275, "l’utilisateur", 13, C["text"])]
    out += [line(info_x + 22, body_y + 300, info_x + info_w - 22), text(info_x + 22, body_y + 333, "RÉSUMÉ", 10, C["blue"], 700), text(info_x + 22, body_y + 361, "Explique une idée ou un phénomène avec", 13, C["muted"]), text(info_x + 22, body_y + 383, "des données fournies et des graphiques", 13, C["muted"]), text(info_x + 22, body_y + 405, "calculés par script.", 13, C["muted"])]
    out.append('</svg>')
    return '\n'.join(out)

def render_terminal_bottom(mode):
    out = svg("Panneau inférieur · " + ("Ports" if mode == "ports" else "Terminal"))
    app_top(out)
    nav_shell(out, "Accueil agents")
    home_content(out, w=1197, h=529)
    terminal_right(out, 1542, 102, 378)
    terminal_bottom(out, mode)
    out.append('</svg>')
    return '\n'.join(out)

def render_tools_offline():
    out = svg("Outils web · WebView locale indisponible · état de récupération")
    app_top(out, active_tab="", web_mode=True)
    # Tools mode has its own top bar and leaves the web view separate from the native rail.
    out += [rect(0, 102, W, 47, C["chrome2"]), rect(18, 111, 34, 30, C["blue"], 7), text(25, 132, "TC", 13, "#ffffff", 700), text(66, 121, "TRACK CONTENT", 12, C["text"], 600), text(66, 139, "ESPACE OUTILS WEB", 9, C["blue"], 600)]
    out += [text(1021, 132, "‹", 25, C["muted"]), text(1068, 132, "›", 25, C["muted"]), text(1110, 132, "↻", 21, C["muted"])]
    out += [button(1162, 109, 144, "□  Atelier natif", False, small=True), rect(1318, 109, 34, 32, C["bluewash"], 4, C["blue"]), text(1328, 131, "▣", 14, C["blue"], 700), button(1362, 109, 210, "Démarrer ou vérifier /tools", True, small=True), button(1581, 109, 148, "↓  Téléchargements", False, small=True), rect(1738, 109, 34, 32, C["panel2"], 4, C["line2"]), text(1747, 131, "▣", 14, C["blue"], 700), button(1780, 109, 102, "▣  Terminal", True, small=True), rect(1889, 109, 27, 32, C["panel2"], 4, C["line2"]), text(1897, 131, "⌃", 13, C["blue"], 700)]
    out.append(rect(0, 149, W, 29, C["chrome"]))
    out.append(text(15, 168, "CDP access : toujours activé. Récupère l’endpoint avec `browser cdp`.", 10, C["muted"]))
    out.append(rect(0, 178, 1500, 470, "#f7f9fc", 0, C["line"]))
    out += [rect(470, 298, 530, 228, "#ffffff", 14, "#dbe3ed"), rect(711, 322, 42, 42, "#e4efff", 21), text(726, 350, "↗", 17, C["blue"], 700), text(588, 392, "Votre espace de production web", 22, "#1e2d42", 600), text(554, 421, "Vérifiez le service local pour ouvrir /tools dans cette fenêtre.", 13, "#4d5f77")]
    out.append(rect(1500, 102, 420, 546, C["panel"]))
    top_panel_tabs(out, 1500, 102, "Terminal", 420)
    out += [rect(1512, 158, 111, 31, C["bluewash"], 4, C["blue"]), text(1524, 179, "Terminal 1", 12), text(1611, 179, "×", 12, C["muted"]), rect(1628, 158, 34, 31, C["panel2"], 4, C["line2"]), text(1640, 180, "+", 15), text(1516, 228, "TERMINAL", 11, C["text"], 600), text(1594, 228, "PowerShell · ConPTY actif", 9, C["muted"]), rect(1501, 244, 419, 404, C["black"]), text(1518, 274, "PS C:\\…\\track_content>", 13, C["text"], 400, "Cascadia Mono, Consolas, monospace")]
    out.append(rect(0, 648, 1500, H - 648, C["chrome2"]))
    out += [text(20, 675, "Terminal", 12, C["muted"]), text(98, 675, "Journal", 12, C["muted"]), text(171, 675, "Ports", 12, C["text"], 600), text(229, 675, "Sortie", 12, C["muted"]), rect(168, 683, 35, 2, C["blue"]), text(1470, 675, "×", 16, C["muted"]), line(10, 694, 1490)]
    out += [text(9, 719, "Ports locaux actifs", 12, C["text"], 600), button(123, 702, 95, "Actualiser", False, small=True), button(225, 702, 124, "Copier la liste", False, small=True), text(365, 723, "Adresses dynamiques omises", 10, C["muted"]), text(10, 755, "Protocole     Adresse locale                         Port           PID", 11, C["muted"], 600)]
    for i in range(5):
        yy = 768 + i * 42
        out.append(rect(7, yy, 456, 36, C["panel2"] if i % 2 == 0 else "none", 4))
        out.append(text(14, yy + 24, "TCP             —                                           —                —", 12, C["text"], 400, "Cascadia Mono, Consolas, monospace"))
    out.append('</svg>')
    return '\n'.join(out)

def save(name, body):
    svg_path = OUT / f"{name}.svg"
    png_path = OUT / f"{name}.png"
    svg_path.write_text(body, encoding="utf-8")
    magick = shutil.which("magick")
    if not magick:
        raise SystemExit("ImageMagick `magick` introuvable; les SVG ont été écrits mais les PNG manquent.")
    subprocess.run([magick, str(svg_path), str(png_path)], check=True)

def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, body in [
        ("home-active-terminal-right", render_home()),
        ("production-profile-data", render_production()),
        ("browser-docked-right", render_browser_docked()),
        ("browser-expanded", render_browser_expanded()),
        ("navigation-rail-tooltip", render_navigation_tooltip()),
        ("terminal-bottom-session", render_terminal_bottom("terminal")),
        ("terminal-bottom-ports", render_terminal_bottom("ports")),
        ("tools-service-offline", render_tools_offline()),
    ]:
        save(name, body)

if __name__ == "__main__":
    main()
