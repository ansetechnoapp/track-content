from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


OUT = Path(__file__).resolve().parent / "native" / "captures-control-desk.png"
W, H = 1920, 1030
FONT_DIR = Path("C:/Windows/Fonts")
REG = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 14)
SMALL = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 12)
TINY = ImageFont.truetype(str(FONT_DIR / "segoeui.ttf"), 10)
MED = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 16)
TITLE = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 27)
HEAD = ImageFont.truetype(str(FONT_DIR / "seguisb.ttf"), 19)

BG = "#101719"
SURFACE = "#171F22"
SURFACE_2 = "#202B2F"
SURFACE_3 = "#263438"
LINE = "#344448"
TEXT = "#ECF1EC"
MUTED = "#A5B3B4"
SUBTLE = "#758689"
ACCENT = "#C6ED72"
ACCENT_DARK = "#28371A"
BLACK = "#0A0E10"
DISABLED = "#526164"

im = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(im)


def rect(box, fill, outline=None, radius=0, width=1):
    d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)


def text(x, y, value, font=REG, fill=TEXT, anchor=None):
    d.text((x, y), value, font=font, fill=fill, anchor=anchor)


def line(x1, y1, x2, y2, fill=LINE, width=1):
    d.line((x1, y1, x2, y2), fill=fill, width=width)


def wrap(x, y, value, width, font=SMALL, fill=MUTED, leading=17):
    words, rows, row = value.split(), [], ""
    for word in words:
        trial = word if not row else row + " " + word
        if d.textbbox((0, 0), trial, font=font)[2] <= width:
            row = trial
        else:
            if row:
                rows.append(row)
            row = word
    if row:
        rows.append(row)
    for i, value in enumerate(rows):
        text(x, y + i * leading, value, font, fill)
    return y + len(rows) * leading


def card(x, y, w, h, fill=SURFACE):
    rect((x, y, x + w, y + h), fill, LINE, 14)


def button(x, y, w, label, enabled=True, primary=False, h=42):
    if not enabled:
        fill, stroke, fg = SURFACE_2, LINE, DISABLED
    elif primary:
        fill, stroke, fg = ACCENT, ACCENT, BLACK
    else:
        fill, stroke, fg = SURFACE_3, LINE, TEXT
    rect((x, y, x + w, y + h), fill, stroke, 8)
    text(x + w / 2, y + h / 2, label, MED if primary else SMALL, fg, "mm")


def shell_icon(cx, cy, kind, color=MUTED, s=1):
    if kind == "home":
        d.line((cx-9*s, cy-1*s, cx, cy-9*s, cx+9*s, cy-1*s), fill=color, width=2)
        d.rectangle((cx-7*s, cy-2*s, cx+7*s, cy+8*s), outline=color, width=2)
    elif kind == "folder":
        d.line((cx-9*s,cy-4*s,cx-2*s,cy-4*s,cx+1*s,cy-1*s,cx+9*s,cy-1*s), fill=color, width=2)
        d.rectangle((cx-9*s,cy-3*s,cx+9*s,cy+8*s), outline=color, width=2)
    elif kind == "download":
        d.line((cx,cy-9*s,cx,cy+4*s), fill=color, width=2)
        d.line((cx-5*s,cy,cx,cy+5*s,cx+5*s,cy), fill=color, width=2)
        d.line((cx-8*s,cy+8*s,cx+8*s,cy+8*s), fill=color, width=2)
    elif kind == "production":
        d.rectangle((cx-9*s,cy-7*s,cx+9*s,cy+8*s), outline=color, width=2)
        d.line((cx-9*s,cy-1*s,cx+9*s,cy-1*s), fill=color, width=2)
    elif kind == "history":
        d.ellipse((cx-8*s,cy-8*s,cx+8*s,cy+8*s), outline=color, width=2)
        d.line((cx,cy-4*s,cx,cy,cx+4*s,cy+2*s), fill=color, width=2)
    elif kind == "grid":
        for ox in (-5,3):
            for oy in (-5,3):
                d.rectangle((cx+ox*s,cy+oy*s,cx+(ox+4)*s,cy+(oy+4)*s), outline=color, width=2)
    elif kind == "settings":
        d.ellipse((cx-6*s,cy-6*s,cx+6*s,cy+6*s), outline=color, width=2)
        d.ellipse((cx-2*s,cy-2*s,cx+2*s,cy+2*s), fill=color)
        for dx,dy in ((0,-10),(0,10),(-10,0),(10,0),(-7,-7),(7,-7),(-7,7),(7,7)):
            d.line((cx+dx*.7*s,cy+dy*.7*s,cx+dx*s,cy+dy*s), fill=color, width=2)
    elif kind == "rightpanel":
        d.rectangle((cx-8*s,cy-7*s,cx+8*s,cy+7*s), outline=color, width=2)
        d.line((cx+2*s,cy-7*s,cx+2*s,cy+7*s), fill=color, width=2)
    elif kind == "context":
        d.ellipse((cx-8*s,cy-8*s,cx+8*s,cy+8*s), outline=color, width=2)
        d.line((cx,cy-2*s,cx,cy+5*s), fill=color, width=2)
        d.ellipse((cx-1*s,cy-5*s,cx+1*s,cy-3*s), fill=color)
    elif kind == "terminal":
        d.rectangle((cx-8*s,cy-7*s,cx+8*s,cy+7*s), outline=color, width=2)
        d.line((cx-5*s,cy-2*s,cx-2*s,cy,cx-5*s,cy+2*s), fill=color, width=2)
        d.line((cx,cy+3*s,cx+5*s,cy+3*s), fill=color, width=2)
    elif kind == "navigation":
        d.rectangle((cx-8*s,cy-7*s,cx+8*s,cy+7*s), outline=color, width=2)
        d.line((cx-3*s,cy-7*s,cx-3*s,cy+7*s), fill=color, width=2)
        d.line((cx,cy-3*s,cx+5*s,cy-3*s), fill=color, width=1)
        d.line((cx,cy+2*s,cx+5*s,cy+2*s), fill=color, width=1)


# Shared native chrome: existing menu, tabs and dock controls remain available.
rect((0,0,W,29), "#D6D8D8")
rect((13,6,27,20), ACCENT, None, 4)
text(36,6,"Track Content Desktop",REG,"#172023")
text(W-94,6,"—   □   ×",REG,"#172023")
rect((0,29,W,82),"#151D20")
for i,label in enumerate(("Fichier","Modifier","Affichage","Aide")):
    text(20+i*88,47,label,REG,TEXT,"lm")
line(354,29,354,82)
tabs=[(374,210,"Capture vidéo source",True),(594,139,"Projets",False),(743,223,"Nouvelle production",False)]
for x,w,label,selected in tabs:
    rect((x,38,x+w,73),SURFACE_2 if selected else SURFACE,ACCENT if selected else LINE,8)
    text(x+18,55,label,REG,TEXT if selected else MUTED,"lm")
    text(x+w-18,55,"×",SMALL,SUBTLE if not selected else MUTED,"mm")
line(982,29,982,82)
text(1002,47,"PROJET",TINY,SUBTLE)
text(1002,62,"Aucun projet actif",SMALL,TEXT)
line(1206,29,1206,82)
rect((1226,37,1360,73),ACCENT_DARK,None,18)
text(1293,55,"Atelier natif",SMALL,ACCENT,"mm")
text(1374,55,"Outils web",SMALL,MUTED,"lm")
for x,kind in ((1456,"rightpanel"),(1498,"context"),(1540,"terminal"),(1582,"navigation")):
    rect((x,36,x+34,74),SURFACE,LINE,6)
    shell_icon(x+17,55,kind,MUTED,.62)
line(1630,29,1630,82)
text(1646,55,"Panneau bas",SMALL,MUTED,"lm")
rect((1779,36,1910,74),SURFACE,LINE,7)
text(1844,55,">_ Terminal",SMALL,MUTED,"mm")

# Compact destination rail, with the library entry highlighted for this module.
rect((0,82,76,H),"#131C1F")
line(75,82,75,H)
for kind,cy in (("home",125),("folder",192),("download",258),("production",324),("history",390)):
    shell_icon(38,cy,kind,MUTED,.95)
shell_icon(38,456,"grid",MUTED,.95)
text(38,512,"MODULES",TINY,SUBTLE,"mm")
line(16,946,60,946)
shell_icon(38,976,"settings",MUTED,.9)

# Page header and source context.
lx,rx=112,1884
text(lx,105,"Captures vidéo",TITLE)
text(lx,145,"Crée des planches JPEG, une timeline et un brief éditorial depuis une vidéo du brouillon CapCut lié.",REG,MUTED)
button(rx-250,112,250,"Actualiser l’historique",enabled=True,h=38)
line(lx,178,rx,178)

card(lx,198,rx-lx,128)
text(lx+24,218,"CONTEXTE DU PROJET",SMALL,ACCENT)
text(lx+24,253,"projectId",TINY,SUBTLE)
text(lx+24,276,"aucun projet",MED,TEXT)
line(lx+346,237,lx+346,303)
text(lx+374,253,"draftId CapCut",TINY,SUBTLE)
text(lx+374,276,"aucune liaison",MED,TEXT)
button(rx-264,218,240,"Actualiser les vidéos CapCut",enabled=False,h=38)
text(lx+24,306,"La source est toujours résolue depuis le brouillon lié; aucun chemin de fichier n’est accepté.",TINY,MUTED)

# Wide configuration zone and a separate preflight/action column.
left_x,left_y,left_w,left_h=lx,350,1034,385
right_x,right_y,right_w,right_h=1170,350,714,385
card(left_x,left_y,left_w,left_h)
text(left_x+26,left_y+24,"SÉLECTION",TINY,ACCENT)
text(left_x+26,left_y+49,"Paramètres de capture",HEAD)
line(left_x+26,left_y+84,left_x+left_w-26,left_y+84)

text(left_x+26,left_y+112,"Mode",SMALL,MUTED)
rect((left_x+26,left_y+137,left_x+356,left_y+184),ACCENT_DARK,ACCENT,8)
text(left_x+191,left_y+160,"Intervalle régulier",SMALL,ACCENT,"mm")
rect((left_x+366,left_y+137,left_x+696,left_y+184),SURFACE_2,LINE,8)
text(left_x+531,left_y+160,"Changements de scène",SMALL,MUTED,"mm")

text(left_x+26,left_y+218,"Secondes entre les captures",SMALL,MUTED)
rect((left_x+26,left_y+244,left_x+312,left_y+298),BG,LINE,8)
text(left_x+48,left_y+271,"2.0",MED,TEXT,"lm")
text(left_x+364,left_y+218,"Captures par planche",SMALL,MUTED)
for i,label in enumerate(("4","6","9")):
    x=left_x+364+i*78
    selected=label=="6"
    rect((x,left_y+244,x+66,left_y+298),ACCENT_DARK if selected else SURFACE_2,ACCENT if selected else LINE,8)
    text(x+33,left_y+271,label,MED,ACCENT if selected else MUTED,"mm")
wrap(left_x+26,left_y+326,"Le précontrôle valide la vidéo CapCut sélectionnée, les paramètres et la commande allowlistée. Le moteur revérifie le fichier, le décodage et FFmpeg avant l’extraction; un bail de rendu partagé est réservé pour toute la tâche.",left_w-52,TINY,MUTED,15)

card(right_x,right_y,right_w,right_h)
text(right_x+26,right_y+24,"VALIDATION",TINY,ACCENT)
text(right_x+26,right_y+49,"Commandes de capture",HEAD)
line(right_x+26,right_y+84,right_x+right_w-26,right_y+84)
button(right_x+26,right_y+108,right_w-52,"Valider les paramètres",enabled=False,h=44)
rect((right_x+27,right_y+176,right_x+44,right_y+193),ACCENT,None,3)
d.line((right_x+31,right_y+184,right_x+35,right_y+188,right_x+42,right_y+179),fill=BLACK,width=2)
text(right_x+58,right_y+185,"Confirmer le rendu local",SMALL,TEXT,"lm")
button(right_x+26,right_y+217,right_w-52,"Démarrer les captures",enabled=False,primary=True,h=50)

# Utility tools and native actions remain visible as their own destinations.
tools_y=755
local_x,local_w=lx,850
native_x,native_w=986,898
card(local_x,tools_y,local_w,194)
text(local_x+24,tools_y+21,"OUTILS LOCAUX",TINY,ACCENT)
text(local_x+24,tools_y+45,"Contrôles vidéo disponibles",HEAD)
button(local_x+24,tools_y+94,360,"Vérifier les outils vidéo",enabled=True,h=40)
button(local_x+402,tools_y+94,420,"Ouvrir le préflight vidéo",enabled=True,h=40)

card(native_x,tools_y,native_w,194)
text(native_x+24,tools_y+21,"COMMANDE ALLOWLISTÉE",TINY,ACCENT)
text(native_x+24,tools_y+45,"Actions natives déjà raccordées",HEAD)
button(native_x+24,tools_y+94,native_w-48,"Contrôler les outils vidéo locaux",enabled=True,h=36)
button(native_x+24,tools_y+140,native_w-48,"Préflight montage vidéo",enabled=True,h=36)
text(lx,970,"Les commandes allowlistées apparaissent ici après sélection. Les modules sans commande enregistrée restent signalés comme non raccordés.",TINY,SUBTLE)

im.save(OUT,optimize=True)
print(OUT)
