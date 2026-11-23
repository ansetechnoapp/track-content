from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).parent
OUT = ROOT / "proposal"
OUT.mkdir(exist_ok=True)
W, H = 1280, 820
C = {"bg":"#111315","bar":"#191c20","panel":"#1b1e22","raised":"#23272c","raised2":"#2a2f35","line":"#363c43","text":"#e5e9ed","muted":"#a0a9b2","dim":"#737d86","cyan":"#08c2cd","cyan_dark":"#14393d","green":"#337f68","purple":"#695493","amber":"#d4a550","red":"#d37067","black":"#090a0b"}
FONT = "C:/Windows/Fonts/segoeui.ttf"
FONT_B = "C:/Windows/Fonts/seguisb.ttf"
def f(n=12,b=False): return ImageFont.truetype(FONT_B if b else FONT,n)
def canvas(): return Image.new("RGB", (W,H), C["bg"])
def rect(d,xy,fill,outline=None,r=0,w=1):
    if r: d.rounded_rectangle(xy,radius=r,fill=fill,outline=outline,width=w)
    else: d.rectangle(xy,fill=fill,outline=outline,width=w)
def line(d,xy,fill=None,w=1): d.line(xy,fill=fill or C["line"],width=w)
def txt(d,x,y,s,size=12,color=None,b=False): d.text((x,y),s,font=f(size,b),fill=color or C["text"])
def pill(d,x,y,s,active=False):
    box=d.textbbox((0,0),s,font=f(11)); ww=box[2]+20
    rect(d,(x,y,x+ww,y+24),C["cyan_dark"] if active else C["raised"],C["cyan"] if active else C["line"],r=6)
    txt(d,x+10,y+5,s,11,C["cyan"] if active else C["text"],active)
    return ww
def button(d,x,y,s,primary=False,width=None):
    ww=width or d.textbbox((0,0),s,font=f(11,True))[2]+22
    rect(d,(x,y,x+ww,y+28),C["cyan_dark"] if primary else C["raised"],C["cyan"] if primary else C["line"],r=5)
    txt(d,x+11,y+7,s,11,C["cyan"] if primary else C["text"],True)
    return ww
def icon_button(d,x,y,kind,size=26):
    box(d,x,y,size,25,C["raised"],C["line"],5)
    cx=x+size//2; cy=y+12; ic=C["text"]
    if kind=="plus": line(d,[(cx-4,cy),(cx+4,cy)],ic,2); line(d,[(cx,cy-4),(cx,cy+4)],ic,2)
    elif kind in ("undo","redo"):
        flip=-1 if kind=="undo" else 1
        line(d,[(cx+3*flip,cy-3),(cx-3*flip,cy-3),(cx-3*flip,cy+3),(cx+4*flip,cy+3)],ic,2)
        line(d,[(cx+3*flip,cy-6),(cx-1*flip,cy-3),(cx+3*flip,cy)],ic,2)
    elif kind=="split":
        d.ellipse((cx-7,cy-5,cx-2,cy),outline=ic,width=1); d.ellipse((cx-7,cy+2,cx-2,cy+7),outline=ic,width=1)
        line(d,[(cx-2,cy-3),(cx+6,cy+5)],ic,1); line(d,[(cx-2,cy+5),(cx+6,cy-5)],ic,1)
    elif kind in ("delete-left","delete-right"):
        line(d,[(cx-5,cy-6),(cx-5,cy+6)],ic,2); line(d,[(cx+5,cy-6),(cx+5,cy+6)],ic,2)
        line(d,[(cx-1,cy-4),(cx+3,cy)],ic,1); line(d,[(cx+3,cy),(cx-1,cy+4)],ic,1)
    elif kind=="trash":
        rect(d,(cx-5,cy-3,cx+5,cy+7),None,ic,r=1); line(d,[(cx-7,cy-5),(cx+7,cy-5)],ic,1); line(d,[(cx-2,cy-7),(cx+2,cy-7)],ic,1)
    elif kind=="marker":
        line(d,[(cx-4,cy+7),(cx-4,cy-7)],ic,1); d.polygon([(cx-3,cy-7),(cx+6,cy-5),(cx-3,cy-1)],fill=C["amber"])
    elif kind=="pointer": d.polygon([(cx-5,cy-7),(cx+5,cy+1),(cx,cy+2),(cx+2,cy+7),(cx-1,cy+8),(cx-3,cy+3),(cx-5,cy+6)],fill=ic)
    elif kind=="magnet":
        line(d,[(cx-5,cy-6),(cx-5,cy+3),(cx-3,cy+6),(cx+3,cy+6),(cx+5,cy+3),(cx+5,cy-6)],ic,2)
        line(d,[(cx-5,cy-3),(cx-1,cy-3)],C["cyan"],2); line(d,[(cx+1,cy-3),(cx+5,cy-3)],C["cyan"],2)
    elif kind=="snap":
        line(d,[(cx,cy-7),(cx,cy+7)],C["cyan"],1); rect(d,(cx-5,cy-3,cx+5,cy+3),None,ic,r=1)
    elif kind=="link":
        d.ellipse((cx-8,cy-5,cx+1,cy+4),outline=ic,width=1); d.ellipse((cx-1,cy-4,cx+8,cy+5),outline=ic,width=1)
    elif kind=="play": d.polygon([(cx-3,cy-6),(cx+6,cy),(cx-3,cy+6)],fill=C["cyan"])
    elif kind=="stop": rect(d,(cx-4,cy-4,cx+4,cy+4),ic,r=1)
    elif kind in ("prev","next"):
        flip=-1 if kind=="prev" else 1
        line(d,[(cx-5*flip,cy-6),(cx-5*flip,cy+6)],ic,1)
        d.polygon([(cx+4*flip,cy),(cx-3*flip,cy-5),(cx-3*flip,cy+5)],fill=ic)
    elif kind=="fullscreen":
        for dx,dy in [(-1,-1),(1,-1),(-1,1),(1,1)]:
            ox=cx+dx*4; oy=cy+dy*4
            line(d,[(ox-dx*2,oy),(ox,oy),(ox,oy-dy*2)],ic,1)
    return size
def label(d,x,y,s): txt(d,x,y,s.upper(),9,C["muted"],True)
def box(d,x,y,w,h,fill=None,stroke=None,r=6): rect(d,(x,y,x+w,y+h),fill or C["panel"],stroke or C["line"],r=r)

VIEWS=["Montage vidéo","Timeline","Texte","Audio","Visuels","Rythme","Frame sélectionnée","Lecteur vidéo"]
def shell(page):
    im=canvas(); d=ImageDraw.Draw(im)
    rect(d,(0,0,W,34),C["bar"])
    rect(d,(14,8,30,25),C["cyan_dark"],C["cyan"],r=3); txt(d,38,9,"Track Content",12,C["text"],True)
    for i,s in enumerate(["Fichier","Modifier","Affichage","Aide"]): txt(d,180+i*62,9,s,11,C["muted"])
    txt(d,850,10,"Diagnostic natif — fixture synthétique",11,C["text"],True)
    txt(d,1160,9,"—     □     ×",13,C["muted"])
    # Studio navigation and current project context
    rect(d,(0,34,206,820),C["bar"]); line(d,[(205,34),(205,H)])
    txt(d,16,47,"VUES DU STUDIO",9,C["dim"],True)
    y=68
    for name in VIEWS:
        active=name==page
        if active:
            rect(d,(8,y,198,y+34),C["cyan_dark"],C["cyan"],r=5)
            rect(d,(8,y,11,y+34),C["cyan"])
        txt(d,22,y+9,name,11,C["cyan"] if active else C["text"],active)
        y+=37
    line(d,[(14,372),(192,372)])
    button(d,14,386,"+  Nouveau projet / montage",False,178)
    line(d,[(13,430),(17,434),(13,438)],C["muted"],1); txt(d,22,429,"PROJETS",9,C["muted"],True); txt(d,160,429,"15",10,C["dim"])
    txt(d,17,463,"Bibliothèque",10,C["muted"]); txt(d,17,493,"Scripts agents",10,C["muted"])
    # Page title and shared project/status bar
    rect(d,(206,34,W,74),C["bar"]); line(d,[(206,73),(W,73)])
    txt(d,226,45,page,17,C["text"],True)
    txt(d,675,48,"Diagnostic natif — fixture synthétique",10,C["muted"])
    rect(d,(1008,43,1065,64),C["raised"],C["line"],r=10); txt(d,1015,48,"Copilote",9,C["text"])
    status="Montage en erreur" if page in ("Timeline","Texte","Audio") else ("Aucun montage" if page in ("Visuels","Frame sélectionnée","Lecteur vidéo") else "Enregistré")
    status_color=C["red"] if status=="Montage en erreur" else (C["dim"] if status=="Aucun montage" else C["cyan"])
    rect(d,(1072,43,1174,64),C["raised"],C["line"],r=10); txt(d,1079,48,status,8,status_color)
    enabled=page in ("Montage vidéo","Timeline","Rythme")
    rect(d,(1170,41,1273,66),C["cyan"] if enabled else C["raised"],C["cyan"] if enabled else C["line"],r=5)
    txt(d,1175,48,"Exporter la timeline",8,C["black"] if enabled else C["dim"],True)
    return im,d

def panel_title(d,x,y,title,sub=None):
    txt(d,x,y,title,13,C["text"],True)
    if sub: txt(d,x,y+21,sub,10,C["muted"])
def timeline(d,x,y,w,h,expanded=False,selected=True,rhythm_controls=False):
    rect(d,(x,y,x+w,y+h),C["panel"]); line(d,[(x,y),(x+w,y)])
    txt(d,x+14,y+10,"TIMELINE",10,C["muted"],True)
    for i,kind in enumerate(["plus","pointer","undo","redo","split","delete-left","delete-right","trash","marker","magnet","snap","link"]): icon_button(d,x+104+i*31,y+7,kind)
    txt(d,x+w-146,y+13,"−    ━━━●━━    +",10,C["muted"])
    if rhythm_controls: txt(d,x+w-295,y+13,"A/B   Sélection de passages",9,C["cyan"])
    ruler_y=y+42; label_x=x+12; tracks_x=x+150
    for i,s in enumerate(["00:00","00:02","00:04","00:06","00:08","00:10","00:12"]): txt(d,tracks_x+i*125,ruler_y,s,9,C["dim"])
    line(d,[(tracks_x,ruler_y+18),(x+w-12,ruler_y+18)],C["line"])
    tracks=[("Plans",C["cyan_dark"]),("Habillage",C["green"]),("Audio","#263c4a")]
    if expanded: tracks=[("Plans",C["cyan_dark"]),("Habillage",C["green"]),("Audio","#263c4a"),("Voix","#27473e"),("Musique",C["purple"])]
    available=h-(ruler_y-y)-36
    row_h=max(34,min(56,int(available/len(tracks))))
    for i,(name,col) in enumerate(tracks):
        yy=ruler_y+22+i*row_h
        line(d,[(x,yy),(x+w,yy)],C["line"])
        txt(d,label_x,yy+10,name,10,C["muted"])
        rect(d,(x+64,yy+row_h//2-5,x+72,yy+row_h//2+4),None,C["muted"],r=1)
        d.arc((x+65,yy+row_h//2-10,x+71,yy+row_h//2),180,360,fill=C["muted"],width=1)
        d.ellipse((x+80,yy+row_h//2-4,x+91,yy+row_h//2+4),outline=C["muted"],width=1)
        if name in ("Plans","Audio","Voix","Musique"):
            d.polygon([(x+101,yy+row_h//2-4),(x+105,yy+row_h//2-4),(x+110,yy+row_h//2-8),(x+110,yy+row_h//2+8),(x+105,yy+row_h//2+4),(x+101,yy+row_h//2+4)],fill=C["muted"])
        if i==0:
            rect(d,(tracks_x,yy+4,tracks_x+255,yy+row_h-5),"#21343a",C["cyan"] if selected else C["line"],r=4)
            txt(d,tracks_x+8,yy+10,"VIDÉO · Plan vidéo.mp4",9,C["text"])
            rect(d,(tracks_x+260,yy+4,tracks_x+492,yy+row_h-5),"#352e45",C["purple"],r=4)
            txt(d,tracks_x+268,yy+10,"IMAGE · Visuel photo.png",9,C["text"])
        elif i==1:
            rect(d,(tracks_x,yy+4,tracks_x+202,yy+row_h-5),"#1d3a31",C["green"],r=4)
            txt(d,tracks_x+8,yy+10,"TEXTE · Titre de la séquence",9,C["text"])
        elif i==2:
            rect(d,(tracks_x+625,yy+4,tracks_x+880,yy+row_h-5),"#233946",C["line"],r=4)
            txt(d,tracks_x+633,yy+10,"AUDIO · Ambiance.wav",9,C["text"])
        else:
            rect(d,(tracks_x+130,yy+4,tracks_x+390,yy+row_h-5),"#27473e" if name=="Voix" else "#352e45",C["line"],r=4)
    play_x=tracks_x+640
    line(d,[(play_x,ruler_y+2),(play_x,ruler_y+22+row_h*len(tracks))],C["cyan"],2)
    rect(d,(play_x-5,ruler_y-2,play_x+5,ruler_y+8),C["cyan"])

def chips(d,x,y,items,active=0):
    xx=x
    for i,s in enumerate(items): xx+=pill(d,xx,y,s,i==active)+6

def render_montage():
    im,d=shell("Montage vidéo"); x=206; y=108; end=540
    chips(d,220,80,["Séquences","Médias","Texte","Skills","Effects","Quiz","Template","Bibliothèque"],1)
    txt(d,1005,87,"Aperçu",10,C["muted"])
    # left media bank
    rect(d,(x,y,486,end),C["panel"]); panel_title(d,x+16,y+14,"Médias","Sources du projet · 3")
    chips(d,x+14,y+47,["Pixabay","Pexels","B-roll","Images"],0)
    box(d,x+14,y+80,164,28,C["bg"]); txt(d,x+25,y+87,"mots-clés du plan",9,C["dim"]); button(d,x+184,y+80,"Rechercher",False,82)
    button(d,x+14,y+118,"+ Importer",False,108); txt(d,x+16,y+160,"SOURCES DU PROJET",9,C["muted"],True)
    for i,(name,kind) in enumerate([("Plan vidéo.mp4","VIDÉO · 4.000 s"),("Visuel photo.png","IMAGE · 1280 × 720 px")]):
        yy=y+181+i*104; box(d,x+14,yy,252,94,C["raised"],C["amber"],5)
        rect(d,(x+24,yy+12,x+82,yy+70),C["bg"],C["line"],r=4); txt(d,x+34,yy+34,"MÉDIA",9,C["muted"])
        txt(d,x+94,yy+13,name,11,C["text"],True); txt(d,x+94,yy+33,kind,9,C["muted"]); txt(d,x+94,yy+49,"FICHIER INTROUVABLE",9,C["red"],True)
        button(d,x+94,yy+64,"Choisir un autre fichier…",False,142); txt(d,x+240,yy+73,"Retirer",9,C["red"])
    # viewer
    rect(d,(486,y,1000,end),C["bg"]); panel_title(d,504,y+14,"Aperçu du montage","1920 × 1080     16:9     Ajuster")
    box(d,504,y+58,478,298,C["black"],C["line"],5); txt(d,520,y+72,"Préparation…",10,C["muted"])
    txt(d,508,y+371,"00:09.000 / 00:16.000",10,C["cyan"]); icon_button(d,698,y+361,"play",34); icon_button(d,739,y+361,"stop",34)
    # inspector
    rect(d,(1000,y,W,end),C["panel"]); panel_title(d,1016,y+14,"Inspecteur","Texte · Animation")
    label(d,1016,y+49,"Texte à l’écran"); box(d,1016,y+72,250,58,C["bg"]); txt(d,1026,y+80,"Titre de la séquence",11)
    for i,(a,b) in enumerate([("Début","0.00 s"),("Durée","4.00 s"),("Taille","48 px"),("Couleur","Blanc")]):
        txt(d,1017,y+145+i*34,a,10,C["muted"]); pill(d,1092,y+140+i*34,b)
    txt(d,1017,y+286,"Alignement",10,C["muted"]); chips(d,1085,y+281,["Gauche","Centre","Droite"],1)
    txt(d,1017,y+326,"Position",10,C["muted"]); pill(d,1085,y+321,"50.0 % X"); pill(d,1165,y+321,"50.0 % Y")
    timeline(d,206,540,1074,280,selected=True)
    return im

def render_timeline():
    im,d=shell("Timeline"); y=74; end=433
    rect(d,(206,y,510,end),C["panel"]); panel_title(d,222,y+14,"Médias","Médias de la composition")
    button(d,222,y+48,"Importer",False,92); txt(d,222,y+88,"Plan vidéo.mp4",11,C["text"],True); txt(d,222,y+108,"VIDÉO · 4.000 s · fichier introuvable",9,C["red"])
    line(d,[(222,y+131),(494,y+131)]); txt(d,222,y+145,"Visuel photo.png",11,C["text"],True); txt(d,222,y+166,"IMAGE · 1280 × 720 px",9,C["muted"]); txt(d,222,y+184,"FICHIER INTROUVABLE",9,C["red"],True)
    button(d,222,y+205,"Vectoriser (SVG)",False,132); button(d,222,y+244,"+ Importer",False,100)
    rect(d,(510,y,1000,end),C["bg"]); panel_title(d,528,y+14,"Aperçu","Préparation…")
    box(d,528,y+52,456,246,C["black"],C["line"],5); txt(d,545,y+66,"Préparation…",10,C["muted"])
    txt(d,528,y+314,"00:09.000 / 00:16.000",10,C["cyan"]); icon_button(d,746,y+305,"play",34); icon_button(d,787,y+305,"stop",34)
    rect(d,(1000,y,W,end),C["panel"]); panel_title(d,1016,y+14,"Inspecteur","Texte · Animation")
    label(d,1016,y+50,"Texte à l’écran"); box(d,1016,y+72,250,53,C["bg"]); txt(d,1025,y+80,"Titre de la séquence",10)
    for i,(a,b) in enumerate([("Début","0.00 s"),("Durée","4.00 s"),("Taille","48 px")]): txt(d,1016,y+145+i*33,a,10,C["muted"]); pill(d,1084,y+139+i*33,b)
    txt(d,1016,y+251,"Alignement",10,C["muted"]); chips(d,1084,y+246,["Gauche","Centre","Droite"],1)
    timeline(d,206,433,1074,387,expanded=True)
    return im

def render_text():
    im,d=shell("Texte"); y=74; end=529
    rect(d,(206,y,718,end),C["panel"]); chips(d,220,y+13,["Script","Skills","Bibliothèque"],0)
    txt(d,220,y+48,"Synchronisation automatique · 3 clips texte et 0 narration audio",10,C["muted"])
    label(d,220,y+78,"Script"); box(d,220,y+98,482,112,C["bg"])
    txt(d,231,y+110,"La sphère rouge est posée sur le bouchon. Le panache blanc",11)
    txt(d,231,y+130,"s’épaissit autour du goulot. La mousse orange déborde.",11)
    txt(d,231,y+150,"Regardez bien.",11); txt(d,231,y+175,"Un détail change tout.",11,C["cyan"],True)
    txt(d,220,y+220,"28 mots · 3 éléments",9,C["muted"]); line(d,[(220,y+241),(704,y+241)])
    panel_title(d,220,y+256,"Revue des repères temporels","Cliquer sur un repère pour rejoindre son timecode.")
    for i,(time,s) in enumerate([("00.00–10.00 s","La sphère rouge est posée sur le bouchon."),("10.00–20.00 s","Le panache blanc s’épaissit autour du goulot."),("20.00–30.00 s","La mousse orange déborde.")]):
        yy=y+307+i*58; box(d,220,yy,482,48,C["raised"],C["amber"] if i==0 else C["line"],5); txt(d,230,yy+7,time,9,C["muted"]); txt(d,230,yy+24,s[:60],10)
    rect(d,(718,y,1000,end),C["black"]); panel_title(d,734,y+14,"Aperçu","1920 × 1080    16:9")
    box(d,734,y+57,250,218,C["black"],C["line"],5); txt(d,746,y+71,"Préparation…",9,C["muted"])
    txt(d,734,y+289,"00:03.000",10,C["cyan"]); icon_button(d,842,y+280,"play",34); icon_button(d,884,y+280,"stop",34)
    rect(d,(1000,y,W,end),C["panel"]); panel_title(d,1016,y+14,"Inspecteur","Système créatif")
    button(d,1016,y+54,"Actualiser les partitions",False,190); chips(d,1016,y+92,["Léger","Équilibré","Cinématique"],1)
    txt(d,1016,y+124,"450 px · jusqu’à 64 éléments motion actifs",9,C["muted"])
    for i,s in enumerate(["Direction et intention","Typographie et hiérarchie","Apparition, sortie et transitions","Cadres, badges et checklists","Texte 2D et profondeur typographique","Motion design et composants HyperFrames","Synchronisation voix, musique et effets"]):
        yy=y+154+i*38; line(d,[(1016,yy+29),(1266,yy+29)]); txt(d,1020,yy,s,10,C["text"])
    timeline(d,206,529,1074,291,expanded=True)
    return im

def render_audio():
    im,d=shell("Audio"); y=74; end=545
    rect(d,(206,y,600,end),C["panel"]); chips(d,220,y+13,["Sources","Audacity","Repères","Skills","Bibliothèque","Voix"],0)
    button(d,220,y+50,"Rendus de production · 0",False,180); button(d,411,y+50,"Actualiser",False,88)
    box(d,220,y+88,255,29,C["bg"]); txt(d,231,y+96,"Rechercher…",10,C["dim"]); pill(d,488,y+90,"Tri : Nom")
    chips(d,220,y+128,["Tout 3","Voix 3","Musique 0","Effets 0"],0)
    for i,s in enumerate(["Voix off narration-partition-1.wav","Voix off narration-partition-2.wav","Voix off narration.mp3"]):
        yy=y+169+i*66; box(d,220,yy,360,55,C["raised"],C["line"],5); rect(d,(230,yy+15,264,yy+39),"#334a3b",C["line"],r=3); txt(d,273,yy+10,s[:38],10); txt(d,273,yy+31,"29.4 s · 0.0 dB",9,C["muted"]); d.polygon([(542,yy+17),(549,yy+21),(542,yy+25)],fill=C["text"]); rect(d,(554,yy+17,560,yy+26),None,C["muted"],r=1)
    rect(d,(600,y,870,end),C["bg"]); panel_title(d,616,y+14,"Aperçu","1920 × 1080     Mixte")
    box(d,616,y+58,238,300,C["black"],C["line"],5); txt(d,629,y+73,"Préparation…",9,C["muted"])
    txt(d,616,y+374,"00:03.000 / 00:29.400",9,C["cyan"]); button(d,745,y+364,"▶",False,34)
    rect(d,(870,y,W,end),C["panel"]); panel_title(d,886,y+14,"Console & Mesures (Bus Audio)")
    for i,(name,col) in enumerate([("Voix",C["cyan"]),("Musique",C["purple"]),("Effets",C["amber"]),("Master",C["muted"]) ]):
        xx=886+i*93; box(d,xx,y+48,82,154,C["raised"],C["line"],5); txt(d,xx+8,y+58,name,10,col,True); txt(d,xx+8,y+80,"+0.0 dB",9,C["muted"]); rect(d,(xx+15,y+105,xx+27,y+170),C["cyan_dark"],C["cyan"],r=3); txt(d,xx+8,y+176,"M     S",9,C["muted"])
    label(d,886,y+221,"Mesures & écoute"); chips(d,886,y+244,["YouTube -14","Podcast -16","EBU R128 -23"],0)
    for i,s in enumerate(["Instantanée —","Court terme —","Intégrée —","Plage —","Crête vraie —"]): txt(d,886,y+284+i*30,s,10,C["muted"])
    timeline(d,206,545,1074,275,expanded=True)
    return im

def render_visuals():
    im,d=shell("Visuels"); y=74; end=541
    rect(d,(206,y,710,end),C["panel"]); chips(d,220,y+13,["Visuels","Script & Passages"],0); txt(d,472,y+20,"1 proposition · 1 placements · 0 à illustrer",10,C["muted"])
    panel_title(d,220,y+54,"Galerie visuelle","Tout 1       Agent 0       Mes médias 0")
    box(d,220,y+103,224,150,C["bg"],C["line"],5); txt(d,238,y+120,"Glisser un fichier",12,C["text"],True); txt(d,238,y+144,"ou coller une URL",10,C["muted"]); box(d,234,y+169,194,27,C["panel"]); txt(d,244,y+176,"https://…",10,C["dim"]); button(d,274,y+207,"Ajouter la référence",False,144)
    # Real current fixture includes one synthetic candidate. Keep the fixture label explicit.
    box(d,462,y+91,230,242,C["raised"],C["cyan"],5); rect(d,(472,y+101,682,y+226),"#252c34",C["line"],r=4)
    for bx in range(480,678,22): line(d,[(bx,y+218),(bx,y+150)],"#4a5361",8)
    rect(d,(632,y+115,665,y+148),C["amber"],r=18); txt(d,474,y+235,"Rue ancienne au lever du jour",10,C["text"],True); txt(d,474,y+255,"Origine inconnue · Non spécifié",9,C["muted"]); txt(d,474,y+273,"Image locale · Fixture synthétique",9,C["cyan"]); button(d,474,y+298,"Placer sur la timeline",False,204)
    rect(d,(710,y,960,end),C["black"]); panel_title(d,726,y+14,"Aperçu"); box(d,726,y+57,218,225,C["black"],C["line"],5); txt(d,742,y+157,"Ajoute une vidéo pour démarrer",10,C["muted"])
    rect(d,(960,y,W,end),C["panel"]); panel_title(d,976,y+14,"Détails du visuel","Image locale")
    txt(d,976,y+51,"Rue ancienne au lever du jour",10,C["text"],True); txt(d,976,y+73,"Référence à comparer avant de choisir un média local.",9,C["muted"])
    button(d,976,y+102,"Placer sur la timeline (Visuels · Recherche)",False,282)
    panel_title(d,976,y+155,"Inspecteur narratif","Plan validé"); txt(d,976,y+202,"Plan · 1.000–4.200 s · manuel",10,C["muted"]); button(d,976,y+231,"Réserver",False,82); txt(d,976,y+271,"Passage lié",10,C["muted"])
    timeline(d,206,541,1074,279,expanded=True,selected=False)
    return im

def render_rhythm():
    im,d=shell("Rythme"); y=74; end=540
    rect(d,(206,y,485,end),C["panel"]); label(d,222,y+14,"Rythme & dynamique")
    txt(d,222,y+33,"Rythme & dynamique · B-roll, teaser animé et séquenceur d’images",9,C["muted"])
    chips(d,222,y+60,["Habillage B-roll","Teaser / Récapitulatif"],0); pill(d,222,y+90,"Séquenceur d’images")
    box(d,222,y+126,247,144,C["raised"],C["line"],5); label(d,238,y+143,"Habillage B-roll"); txt(d,238,y+173,"Remplis une plage avec des plans",10); txt(d,238,y+192,"de couverture et prévisualise leur",10); txt(d,238,y+211,"répartition sur la timeline.",10); button(d,238,y+233,"Configurer l’habillage B-roll",True,213)
    rect(d,(485,y,1000,end),C["black"]); panel_title(d,501,y+14,"Aperçu","1920 × 1080     16:9     Ajuster")
    box(d,501,y+58,483,298,C["black"],C["line"],5); txt(d,515,y+72,"Préparation…",10,C["muted"]); txt(d,505,y+371,"00:09.000 / 00:16.000",10,C["cyan"]); button(d,702,y+361,"▶",False,34); button(d,743,y+361,"■",False,34)
    rect(d,(1000,y,W,end),C["panel"]); panel_title(d,1016,y+14,"Inspecteur","Texte · Animation"); button(d,1016,y+47,"Partager cette sélection",False,244)
    label(d,1016,y+91,"Texte à l’écran"); box(d,1016,y+113,250,57,C["bg"]); txt(d,1026,y+121,"Titre de la séquence",10)
    for i,(a,b) in enumerate([("Début","0.00 s"),("Durée","4.00 s"),("Taille","48 px")]): txt(d,1016,y+187+i*31,a,10,C["muted"]); pill(d,1090,y+181+i*31,b)
    timeline(d,206,540,1074,280,selected=True,rhythm_controls=True)
    return im

def render_frame():
    im,d=shell("Frame sélectionnée"); y=74; end=548
    rect(d,(206,y,882,end),C["panel"]); chips(d,224,y+16,["Planche de conception (12 frames)","Captures vidéo du projet"],0)
    panel_title(d,224,y+62,"Frames de conception","Diagnostic natif — fixture synthétique")
    txt(d,224,y+105,"La planche doit contenir au moins une scène. 0 frames",10,C["amber"])
    line(d,[(224,y+132),(864,y+132)]); txt(d,224,y+153,"Les scènes de la planche sont en préparation.",11,C["muted"])
    box(d,224,y+191,640,280,C["black"],C["line"],5); txt(d,396,y+315,"Aucune image de conception",13,C["text"],True); txt(d,353,y+340,"La planche apparaîtra ici quand l’agent aura présenté ses premières images.",10,C["muted"])
    rect(d,(882,y,W,end),C["panel"]); panel_title(d,900,y+14,"Commentaires","FACULTATIF")
    chips(d,900,y+47,["Corriger","Refaire","Remarque"],0); txt(d,900,y+84,"Ouvre une frame pour voir ses remarques.",10,C["muted"])
    label(d,900,y+116,"Nouvelle remarque · version ciblée"); chips(d,900,y+138,["Texte","Point","Zone"],0)
    box(d,900,y+171,350,79,C["bg"]); txt(d,910,y+180,"Décris précisément ce qui fonctionne ou ce qui doit changer…",9,C["dim"])
    txt(d,900,y+263,"Brouillon sauvegardé sur cet ordinateur",9,C["muted"]); button(d,900,y+296,"Publier",False,78)
    rect(d,(206,548,W,820),C["panel"]); line(d,[(206,548),(W,548)])
    txt(d,224,566,"Timeline de composition",10,C["muted"],True); txt(d,625,660,"Aucun montage actif dans ce projet",11,C["muted"])
    return im

def render_video():
    im,d=shell("Lecteur vidéo"); y=74; end=820
    rect(d,(206,y,938,end),C["panel"]); panel_title(d,224,y+18,"Lecteur vidéo","Indexation des images…")
    # visible synthetic diagnostic test pattern, exactly as the current fixture
    colors=["#ef2020","#27d33e","#f2e51d","#233ef1","#eb20de","#19d7df"]
    for i,col in enumerate(colors): rect(d,(224+i*116,y+60,340+i*116,y+410),col)
    txt(d,228,y+68,"00:00:00.000",12,"#111111",True)
    box(d,224,y+412,696,110,C["raised"],C["line"],5)
    for i,kind in enumerate(["play","prev","next","prev","next"]): icon_button(d,238+i*42,y+425,kind,34)
    button(d,454,y+424,"− 1 s",False,52); button(d,511,y+424,"+ 1 s",False,52)
    txt(d,238,y+475,"00:00.000    image 1",10,C["text"]); txt(d,625,y+475,"Volume",9,C["muted"]); line(d,[(676,y+481),(736,y+481)],C["line"],3); d.ellipse((704,y+476,714,y+486),fill=C["cyan"]); pill(d,744,y+462,"Son"); pill(d,788,y+462,"Cadre"); pill(d,848,y+462,"100 %")
    box(d,224,y+538,696,35,C["bg"]); txt(d,237,y+548,"00:00.000",10,C["text"]); button(d,322,y+542,"Aller",False,49); txt(d,386,y+549,"Maj + ←/→ : ± 1 seconde · C : commenter",9,C["muted"])
    rect(d,(938,y,W,end),C["panel"]); panel_title(d,956,y+18,"Commentaires","1")
    chips(d,956,y+51,["Tous","À corriger","En cours","À vérifier","Résolus"],0)
    box(d,956,y+92,307,98,C["raised"],C["line"],5); txt(d,970,y+104,"00:01.000 · image 25",10,C["cyan"]); txt(d,970,y+128,"Le sujet est trop proche du bord à cet instant.",10); button(d,1152,y+145,"À corriger",False,92)
    button(d,956,y+205,"Ajouter un commentaire · C",False,202); txt(d,956,y+253,"Demande groupée",10,C["text"],True); txt(d,956,y+277,"0 remarque(s) sélectionnée(s) pour cette version",9,C["muted"]); button(d,956,y+302,"Demander les corrections →",False,198)
    return im

RENDERERS={"montage-video":render_montage,"timeline":render_timeline,"texte":render_text,"audio":render_audio,"visuels":render_visuals,"rythme":render_rhythm,"frame-selectionnee":render_frame,"lecteur-video":render_video}
for name,render in RENDERERS.items():
    render().save(OUT/f"{name}.png")
print(f"Rendered {len(RENDERERS)} mockups to {OUT}")
