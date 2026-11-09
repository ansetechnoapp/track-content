from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).parent
OUTPUT = ROOT / "mockup-video-captures-1920x1028.png"

# Baseline canvas size matching Track Content Desktop 1920x1028
W, H = 1920, 1028
image = Image.new("RGB", (W, H), "#131418")
draw = ImageDraw.Draw(image)

FONT_PATH = Path(r"C:\Windows\Fonts\segoeui.ttf")
FONT_BOLD_PATH = Path(r"C:\Windows\Fonts\segoeuib.ttf")

def font(size: int, bold: bool = False):
    path = FONT_BOLD_PATH if bold and FONT_BOLD_PATH.exists() else FONT_PATH
    try:
        return ImageFont.truetype(str(path), size)
    except OSError:
        return ImageFont.load_default()

# Theme palette
BG = "#131418"
PANEL = "#1a1b20"
PANEL_HEADER = "#212229"
RAISED = "#252730"
SELECTED = "#1a3a3d"
ACCENT = "#00c6d2"
ACCENT_MUTED = "#00838c"
ACCENT_BG = "#112f33"
TEXT = "#e1e2e6"
TEXT_MUTED = "#8c8e96"
LINE = "#2c2d36"
LINE_SUBTLE = "#23242b"
CARD_BG = "#16171d"
WARNING = "#d49b3d"

def text(x, y, value, size=11, color=TEXT, bold=False):
    draw.text((x, y), value, font=font(size, bold), fill=color)

def rounded(box, fill, outline=None, radius=6, width=1):
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)

def button(box, label, fill=RAISED, color=TEXT, outline=LINE, size=10, bold=True):
    rounded(box, fill, outline, 4)
    # calculate rough centering
    tw = len(label) * (size * 0.58)
    bx = box[0] + max(6.0, (box[2] - box[0] - tw) / 2)
    by = box[1] + max(2.0, (box[3] - box[1] - size) / 2) - 1
    text(bx, by, label, size, color, bold)

# 1. Top Windows custom titlebar (H=38)
draw.rectangle((0, 0, W, 38), fill="#101114")
draw.line((0, 38, W, 38), fill=LINE, width=1)
# App icon mark
rounded((12, 9, 32, 29), fill="#1d2026", outline=LINE, radius=4)
text(18, 11, "k", 13, ACCENT, True)
# Menus
for x, label in [(44, "Fichier"), (96, "Modifier"), (162, "Affichage"), (232, "Aide")]:
    text(x, 11, label, 11, TEXT_MUTED)

# Titlebar right controls (Minimize, Maximize, Close)
for i, x in enumerate([W - 135, W - 90, W - 45]):
    symbol = ["—", "□", "✕"][i]
    text(x + 14, 9, symbol, 13, TEXT_MUTED)

# 2. Studio unified navigation strip (Y=39 to 78)
draw.rectangle((0, 39, W, 78), fill="#16171d")
draw.line((0, 78, W, 78), fill=LINE, width=1)
text(24, 49, "Les mots prennent le rythme", 14, TEXT, True)
draw.line((240, 47, 240, 70), fill=LINE, width=1)

# Views
nav_items = [
    ("Montage vidéo", False),
    ("Frame sélectionnée", True),
    ("Timeline", False),
    ("Texte & audio", False),
    ("Visuels du script", False),
]
nx = 260
for label, active in nav_items:
    color = TEXT if active else TEXT_MUTED
    text(nx, 50, label, 12, color, active)
    tw = len(label) * 7.5
    if active:
        draw.line((nx, 76, nx + tw, 76), fill=ACCENT, width=2)
    nx += tw + 28

# Right toolbar status in header
button((W - 150, 46, W - 20, 72), "Exporter la timeline", fill=RAISED, color=TEXT, size=10)

# Layout geometry (below header, Y=86 to 1018)
# Left panel: Stage / Preview (X: 16 to 820)
# Middle panel: Captures grid (X: 830 to 1430)
# Right panel: Comments inspector (X: 1440 to 1904)
TOP_Y = 88
BOTTOM_Y = 1014
PANEL_H = BOTTOM_Y - TOP_Y

P1_L, P1_R = 16, 780
P2_L, P2_R = 790, 1420
P3_L, P3_R = 1430, 1904

# ==========================================
# LEFT PANEL: FRAME DE CONCEPTION / APERÇU
# ==========================================
rounded((P1_L, TOP_Y, P1_R, BOTTOM_Y), fill=PANEL, outline=LINE, radius=8)
# Panel header
text(P1_L + 18, TOP_Y + 16, "FRAME DE CONCEPTION · CAPTURE VIDÉO", 12, TEXT, True)
text(P1_L + 310, TOP_Y + 18, "00:14.000 · Frame #14", 10, ACCENT, True)
button((P1_R - 110, TOP_Y + 12, P1_R - 16, TOP_Y + 36), "⟳ Actualiser", fill=RAISED, color=TEXT, size=10)

# Transport / Tool controls row
CY = TOP_Y + 48
text(P1_L + 18, CY + 4, "APERÇU DE LA SÉQUENCE", 10, TEXT_MUTED, True)
draw.line((P1_L + 165, CY + 1, P1_R - 16, CY + 1), fill=LINE, width=1)

button((P1_L + 18, CY + 20, P1_L + 88, CY + 44), "‹ −1 img", fill=RAISED, color=TEXT, size=10)
button((P1_L + 94, CY + 20, P1_L + 164, CY + 44), "＋1 img ›", fill=RAISED, color=TEXT, size=10)
button((P1_L + 172, CY + 20, P1_L + 230, CY + 44), "Ajuster", fill=RAISED, color=TEXT, size=10)
button((P1_L + 236, CY + 20, P1_L + 266, CY + 44), "−", fill=RAISED, color=TEXT, size=10)
button((P1_L + 272, CY + 20, P1_L + 302, CY + 44), "＋", fill=RAISED, color=TEXT, size=10)
text(P1_L + 312, CY + 26, "100 %", 10, TEXT_MUTED)

# Video frame canvas viewport
VIEW_TOP = CY + 54
VIEW_H = 480
VIEW_BOTTOM = VIEW_TOP + VIEW_H
rounded((P1_L + 16, VIEW_TOP, P1_R - 16, VIEW_BOTTOM), fill="#0a0a0d", outline=LINE, radius=6)

# Draw simulated video frame inside canvas (sharp motion design scene at 00:14)
FX1, FY1 = P1_L + 48, VIEW_TOP + 20
FX2, FY2 = P1_R - 48, VIEW_BOTTOM - 20
rounded((FX1, FY1, FX2, FY2), fill="#1f232b", outline="#3d4452", radius=4)

# Scene visual elements (title card + kinetic typography mockup)
draw.rectangle((FX1 + 20, FY1 + 40, FX2 - 20, FY1 + 140), fill="#15171d")
draw.text((FX1 + 40, FY1 + 55), "LES MOTS PRENNENT LE RYTHME", font=font(20, True), fill="#ffffff")
draw.text((FX1 + 40, FY1 + 95), "SCÈNE 02 · TRANSITION TYPO & BEAT", font=font(12, False), fill=ACCENT)

# Geometric motion graphics shapes
draw.ellipse((FX1 + 380, FY1 + 180, FX1 + 520, FY1 + 320), fill="#2a1f3d", outline="#8e44ad", width=3)
draw.polygon([(FX1 + 120, FY1 + 220), (FX1 + 180, FY1 + 320), (FX1 + 60, FY1 + 320)], fill="#1a3b38", outline=ACCENT)
draw.rectangle((FX1 + 220, FY1 + 240, FX1 + 340, FY1 + 300), fill="#2e2718", outline=WARNING, width=2)
draw.text((FX1 + 235, FY1 + 260), "LOGO BANDEAU", font=font(11, True), fill=WARNING)

# Pin / Spatial Anchor point drawn on the canvas (pointed by user comment)
PIN_X, PIN_Y = FX1 + 340, FY1 + 270
draw.ellipse((PIN_X - 10, PIN_Y - 10, PIN_X + 10, PIN_Y + 10), fill="#003d42", outline=ACCENT, width=2)
draw.ellipse((PIN_X - 4, PIN_Y - 4, PIN_X + 4, PIN_Y + 4), fill=ACCENT)
text(PIN_X + 14, PIN_Y - 8, "Point #1 (Tronqué)", 10, ACCENT, True)

# Meta info beneath canvas
MY = VIEW_BOTTOM + 16
rounded((P1_L + 16, MY, P1_R - 16, BOTTOM_Y - 16), fill=RAISED, outline=LINE, radius=6)
text(P1_L + 30, MY + 14, "MÉTADONNÉES DE LA CAPTURE", 10, TEXT_MUTED, True)
text(P1_L + 30, MY + 34, "Fichier source : intro-concept-v1.mp4", 11, TEXT, True)
text(P1_L + 30, MY + 54, "Timecode : 00:14.000 · PTS : 14000000 · Frame index : 14 (30.00 fps)", 10, TEXT_MUTED)
text(P1_L + 30, MY + 74, "Algorithme : Échantillonnage intelligent FFmpeg (anti-flou + scènes)", 10, ACCENT)
text(P1_L + 30, MY + 94, "Cache éphémère : stocké dans cache/video-frames/ · Purgeable sans perte de commentaire", 10, TEXT_MUTED)

# ==========================================
# MIDDLE PANEL: SOURCE TABS + CAPTURES GRID
# ==========================================
rounded((P2_L, TOP_Y, P2_R, BOTTOM_Y), fill=PANEL, outline=LINE, radius=8)

# SOURCE SWITCHER (The key new control)
SW_Y = TOP_Y + 14
rounded((P2_L + 16, SW_Y, P2_R - 16, SW_Y + 36), fill=CARD_BG, outline=LINE, radius=6)
# Tab 1: Planche de conception
button((P2_L + 18, SW_Y + 2, P2_L + 250, SW_Y + 34), "Planche de conception (12 frames)", fill=CARD_BG, color=TEXT_MUTED, outline=None, size=10)
# Tab 2: Captures vidéo (active)
button((P2_L + 254, SW_Y + 2, P2_R - 18, SW_Y + 34), "● Captures vidéo du projet (Revue)", fill=SELECTED, color=ACCENT, outline=ACCENT_MUTED, size=11, bold=True)

# Configuration bar
CFG_Y = SW_Y + 46
text(P2_L + 18, CFG_Y + 4, "VIDÉO CIBLE DU PROJET", 10, TEXT_MUTED, True)
# Dropdown selector
rounded((P2_L + 18, CFG_Y + 20, P2_L + 320, CFG_Y + 48), fill=RAISED, outline=LINE, radius=4)
text(P2_L + 28, CFG_Y + 27, "intro-concept-v1.mp4 (Médias) ▾", 11, TEXT, True)

# Algorithm mode pills
rounded((P2_L + 330, CFG_Y + 20, P2_L + 470, CFG_Y + 48), fill=ACCENT_BG, outline=ACCENT, radius=4)
text(P2_L + 340, CFG_Y + 27, "● Intelligent (anti-flou)", 10, ACCENT, True)

rounded((P2_L + 476, CFG_Y + 20, P2_L + 566, CFG_Y + 48), fill=RAISED, outline=LINE, radius=4)
text(P2_L + 486, CFG_Y + 27, "○ 1 s fixe", 10, TEXT_MUTED)

# Action button: Extraire
button((P2_L + 18, CFG_Y + 56, P2_L + 180, CFG_Y + 84), "⟳ Extraire les frames", fill="#1b4d44", color="#b1f3e0", outline="#2f7a6d", size=10)

# Storage indicator & Purge button (Answers user's explicit storage request!)
rounded((P2_L + 190, CFG_Y + 56, P2_L + 360, CFG_Y + 84), fill=RAISED, outline=LINE, radius=4)
text(P2_L + 202, CFG_Y + 64, "Stockage : 84 frames · 5,8 Mo", 10, TEXT_MUTED)

button((P2_R - 220, CFG_Y + 56, P2_R - 16, CFG_Y + 84), "🧹 Vider les captures (5,8 Mo)", fill="#3a1c1d", color="#ff9b9b", outline="#6e3032", size=10)

draw.line((P2_L + 16, CFG_Y + 94, P2_R - 16, CFG_Y + 94), fill=LINE, width=1)

# Frame grid header
GRID_TOP = CFG_Y + 104
text(P2_L + 18, GRID_TOP, "FRAMES EXTRAITES · 84 IMAGES (1/SEC)", 10, TEXT_MUTED, True)
text(P2_R - 180, GRID_TOP, "Cliquez pour commenter", 10, ACCENT)

# Grid cards
CARD_COLS = 3
CARD_W = (P2_R - P2_L - 32 - 16) // CARD_COLS
CARD_H = 120
GY = GRID_TOP + 18

frame_samples = [
    ("00:00 · Frame #0", False, False),
    ("00:01 · Frame #1", False, False),
    ("00:02 · Frame #2", False, False),
    ("00:03 · Frame #3", False, False),
    ("00:04 · Frame #4", False, False),
    ("00:05 · Frame #5", False, False),
    ("00:06 · Frame #6", False, False),
    ("00:07 · Frame #7", False, False),
    ("00:08 · Frame #8", False, False),
    ("00:09 · Frame #9", False, False),
    ("00:10 · Frame #10", False, False),
    ("00:11 · Frame #11", False, False),
    ("00:12 · Frame #12", False, False),
    ("00:13 · Frame #13", False, False),
    ("00:14 · Frame #14", True, True),   # SELECTED & COMMENTED!
    ("00:15 · Frame #15", False, False),
    ("00:16 · Frame #16", False, False),
    ("00:17 · Frame #17", False, False),
]

for idx, (lbl, is_sel, has_comment) in enumerate(frame_samples):
    row = idx // CARD_COLS
    col = idx % CARD_COLS
    cx = P2_L + 16 + col * (CARD_W + 8)
    cy = GY + row * (CARD_H + 8)
    if cy + CARD_H > BOTTOM_Y - 20:
        break
    
    bg = SELECTED if is_sel else CARD_BG
    out = ACCENT if is_sel else LINE
    rounded((cx, cy, cx + CARD_W, cy + CARD_H), fill=bg, outline=out, radius=6, width=2 if is_sel else 1)
    
    # Thumbnail mock inside card
    TH_H = 74
    rounded((cx + 6, cy + 6, cx + CARD_W - 6, cy + 6 + TH_H), fill="#0d0e12", radius=4)
    # mini graphic inside thumb
    draw.rectangle((cx + 14, cy + 16, cx + CARD_W - 14, cy + 30), fill="#1f232b")
    draw.ellipse((cx + CARD_W // 2 - 12, cy + 36, cx + CARD_W // 2 + 12, cy + 60), fill="#2a1f3d")
    
    # Label and badges
    text(cx + 8, cy + 86, lbl, 10, ACCENT if is_sel else TEXT, is_sel)
    if has_comment:
        rounded((cx + CARD_W - 74, cy + 84, cx + CARD_W - 8, cy + 102), fill="#003d42", outline=ACCENT, radius=3)
        text(cx + CARD_W - 70, cy + 88, "1 remarque", 9, ACCENT, True)
    else:
        text(cx + CARD_W - 48, cy + 88, "Net", 9, TEXT_MUTED)

# ==========================================
# RIGHT PANEL: COMMENTAIRES INSPECTOR
# ==========================================
rounded((P3_L, TOP_Y, P3_R, BOTTOM_Y), fill=PANEL, outline=LINE, radius=8)

# Header
text(P3_L + 16, TOP_Y + 16, "Commentaires", 14, TEXT, True)
rounded((P3_L + 124, TOP_Y + 14, P3_L + 215, TOP_Y + 34), fill=ACCENT_BG, radius=4)
text(P3_L + 130, TOP_Y + 18, "CAPTURES VIDÉO", 9, ACCENT, True)

# Comment count bubble
rounded((P3_R - 44, TOP_Y + 12, P3_R - 16, TOP_Y + 34), fill="#003d42", radius=4)
text(P3_R - 33, TOP_Y + 15, "1", 11, ACCENT, True)

# Comment kinds: Corriger | Refaire | Remarque
CK_Y = TOP_Y + 48
rounded((P3_L + 16, CK_Y, P3_L + 100, CK_Y + 28), fill=SELECTED, outline=ACCENT, radius=4)
text(P3_L + 30, CK_Y + 7, "Corriger", 10, ACCENT, True)

rounded((P3_L + 106, CK_Y, P3_L + 180, CK_Y + 28), fill=RAISED, outline=LINE, radius=4)
text(P3_L + 124, CK_Y + 7, "Refaire", 10, TEXT_MUTED)

rounded((P3_L + 186, CK_Y, P3_L + 266, CK_Y + 28), fill=RAISED, outline=LINE, radius=4)
text(P3_L + 200, CK_Y + 7, "Remarque", 10, TEXT_MUTED)

# Notice box
NB_Y = CK_Y + 36
rounded((P3_L + 16, NB_Y, P3_R - 16, NB_Y + 44), fill=ACCENT_BG, outline=ACCENT_MUTED, radius=6)
text(P3_L + 26, NB_Y + 8, "Capture ancrée : 00:14.000 · Frame #14", 10, ACCENT, True)
text(P3_L + 26, NB_Y + 24, "La purge du cache conservera cette frame commentée.", 9, TEXT)

# Existing comment card
EC_Y = NB_Y + 54
rounded((P3_L + 16, EC_Y, P3_R - 16, EC_Y + 110), fill=CARD_BG, outline=ACCENT, radius=6)
rounded((P3_L + 24, EC_Y + 8, P3_L + 110, EC_Y + 26), fill="#2e2718", outline=WARNING, radius=3)
text(P3_L + 30, EC_Y + 11, "À CORRIGER", 9, WARNING, True)
text(P3_L + 120, EC_Y + 11, "Point (x=45%, y=52%)", 9, TEXT_MUTED)
text(P3_L + 24, EC_Y + 36, "« Le cadrage du logo est tronqué sur la droite", 10, TEXT)
text(P3_L + 24, EC_Y + 52, "au moment de la transition rapide. »", 10, TEXT)
text(P3_L + 24, EC_Y + 74, "Ancrage : intro-concept-v1.mp4 · 00:14.000", 9, TEXT_MUTED)
button((P3_R - 100, EC_Y + 80, P3_R - 24, EC_Y + 102), "Résoudre", fill=RAISED, color=TEXT, size=9)

draw.line((P3_L + 16, EC_Y + 122, P3_R - 16, EC_Y + 122), fill=LINE, width=1)

# New comment form
FORM_Y = EC_Y + 132
text(P3_L + 16, FORM_Y, "NOUVELLE REMARQUE · IMAGE SÉLECTIONNÉE", 10, TEXT_MUTED, True)
text(P3_L + 16, FORM_Y + 18, "intro-concept-v1.mp4 · 00:14.000 · Frame #14", 10, ACCENT)

# Target tool selector: Texte | Point | Zone
TOOL_Y = FORM_Y + 36
rounded((P3_L + 16, TOOL_Y, P3_L + 76, TOOL_Y + 26), fill=RAISED, outline=LINE, radius=4)
text(P3_L + 28, TOOL_Y + 6, "Texte", 10, TEXT_MUTED)

rounded((P3_L + 82, TOOL_Y, P3_L + 146, TOOL_Y + 26), fill=SELECTED, outline=ACCENT, radius=4)
text(P3_L + 94, TOOL_Y + 6, "● Point", 10, ACCENT, True)

rounded((P3_L + 152, TOOL_Y, P3_L + 214, TOOL_Y + 26), fill=RAISED, outline=LINE, radius=4)
text(P3_L + 168, TOOL_Y + 6, "Zone", 10, TEXT_MUTED)

text(P3_R - 120, TOOL_Y + 6, "Clique l'image", 10, TEXT_MUTED)

# Text edit area
TA_Y = TOOL_Y + 34
TA_H = 140
rounded((P3_L + 16, TA_Y, P3_R - 16, TA_Y + TA_H), fill="#101115", outline=LINE, radius=6)
text(P3_L + 26, TA_Y + 12, "Décris précisément ce qui fonctionne ou ce qui doit changer...", 10, TEXT_MUTED)

# Footer actions
FOOT_Y = TA_Y + TA_H + 12
text(P3_L + 16, FOOT_Y + 6, "Brouillon sauvegardé sur cet ordinateur", 9, TEXT_MUTED)
button((P3_R - 146, FOOT_Y, P3_R - 16, FOOT_Y + 32), "Publier le retour", fill=ACCENT_BG, color=ACCENT, outline=ACCENT, size=11, bold=True)

# Save image
image.save(OUTPUT)
print(f"Mockup successfully created: {OUTPUT} (size: {W}x{H})")
