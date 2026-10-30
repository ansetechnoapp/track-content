from PIL import Image, ImageDraw, ImageFont
from pathlib import Path

OUT = Path(__file__).parent
W, H = 1920, 1028
C = {"bg":"#17191a","shell":"#202223","panel":"#252829","panel2":"#1d2021","line":"#3a3f40","text":"#e4e8e8","muted":"#9aa2a3","dim":"#6f7879","accent":"#00c1cd","green":"#17876f","purple":"#7a64a5","blue":"#3d6882","orange":"#bf7955","red":"#d97966","white":"#ffffff"}
FONT = "C:/Windows/Fonts/segoeui.ttf"
FONT_B = "C:/Windows/Fonts/segoeuib.ttf"

def font(size, bold=False): return ImageFont.truetype(FONT_B if bold else FONT, size)
def rect(d, xy, fill, outline=None, radius=0, width=1):
    if radius: d.rounded_rectangle(xy, radius, fill=fill, outline=outline, width=width)
    else: d.rectangle(xy, fill=fill, outline=outline, width=width)
def txt(d, xy, value, size=14, color=None, bold=False): d.text(xy, value, font=font(size,bold), fill=color or C["text"])
def line(d, xy, fill=None, width=1): d.line(xy, fill=fill or C["line"], width=width)
def button(d, xy, label, active=False, primary=False, size=13):
    fill=C["accent"] if primary else ("#18393b" if active else "#303536")
    color="#06191a" if primary else (C["accent"] if active else C["text"])
    rect(d,xy,fill,outline=C["accent"] if active else "#434849",radius=5)
    box=d.textbbox((0,0),label,font=font(size)); w=box[2]-box[0]
    txt(d,(xy[0]+(xy[2]-xy[0]-w)//2,xy[1]+8),label,size,color)
def key_button(d, xy, active=False):
    rect(d,xy,"#18393b" if active else "#303536",outline=C["accent"] if active else "#434849",radius=5)
    x=(xy[0]+xy[2])//2; y=(xy[1]+xy[3])//2
    d.polygon([(x,y-6),(x+6,y),(x,y+6),(x-6,y)],fill=C["accent"] if active else C["muted"])
def base(title, selected):
    im=Image.new("RGB",(W,H),C["bg"]); d=ImageDraw.Draw(im)
    rect(d,(0,0,W,36),"#111313")
    txt(d,(17,8),"e",16,C["text"],True); txt(d,(64,8),"Fichier     Modifier     Affichage     Aide",14,C["muted"])
    rect(d,(0,36,W,78),"#f1f3f3"); txt(d,(18,49),"Espace · Studio de montage",13,"#586061",True)
    txt(d,(270,49),"Projets",13,"#586061"); txt(d,(409,49),"Studio de montage",14,"#455253",True)
    txt(d,(18,91),"PROPOSITION · scénario synthétique",14,C["muted"],True)
    tabs=[("Montage vidéo",300),("Frame sélectionnée",435),("Lecteur vidéo",585),("Timeline",740),("Texte & audio",830)]
    for name,x in tabs:
        col=C["accent"] if name==selected else C["muted"]
        txt(d,(x,91),name,14,col,name==selected)
        if name==selected: line(d,((x,119),(x+112,119)),C["accent"],3)
    rect(d,(0,126,W,172),C["panel2"]); txt(d,(20,141),title,18,C["text"],True)
    txt(d,(470,146),"Montage multi-assets",13,C["muted"])
    button(d,(1385,135,1535,165),"●  Synchronisé",True,size=12)
    txt(d,(1548,145),"Révision 1 · 2 vues",12,C["muted"])
    button(d,(1735,135,1905,165),"Enregistrer",size=13)
    return im,d

def montage():
    im,d=base("MONTAGE VIDÉO · séquence narrative","Montage vidéo")
    # top workbench: sequence browser, preview, clip inspector
    rect(d,(16,184,322,620),C["panel"],C["line"],7)
    txt(d,(34,200),"SÉQUENCE",12,C["accent"],True)
    button(d,(229,192,303,222),"Médias",size=11)
    txt(d,(34,226),"Montage principal",17,C["text"],True)
    button(d,(34,260,303,298),"Ajouter depuis Médias",primary=True)
    for i,(name,dur,col) in enumerate([("Plan vidéo.mp4","00:04",C["accent"]),("Visuel photo.png","00:04",C["purple"]),("Titre sur la même piste","00:04",C["green"]) ]):
        y=311+i*68; rect(d,(30,y,308,y+58),"#2b3031",outline=C["line"],radius=5)
        rect(d,(38,y+8,88,y+50),col,radius=3); txt(d,(100,y+9),f"{i+1:02d}  {name}",13,C["text"],True)
        txt(d,(100,y+33),f"Plan {i+1} · {dur} · glisser pour réordonner",11,C["muted"])
    txt(d,(38,530),"Audio lié · Ambiance.wav",12,C["muted"])
    rect(d,(338,184,1378,620),C["panel"],C["line"],7)
    txt(d,(359,200),"APERÇU DU MONTAGE",12,C["accent"],True); txt(d,(1160,200),"1920 × 1080",12,C["muted"])
    rect(d,(359,229,1356,550),"#202425",radius=5)
    rect(d,(692,256,1023,535),"#101414",radius=4)
    rect(d,(743,356,972,470),"#30383a",radius=6); txt(d,(783,400),"APERÇU",18,"#b8c2c2",True)
    button(d,(366,565,413,603),"Lire"); button(d,(420,565,467,603),"Stop")
    txt(d,(1055,578),"00:09.000 / 00:16.000",13,C["accent"])
    rect(d,(1394,184,1904,620),C["panel"],C["line"],7)
    txt(d,(1415,200),"PLAN SÉLECTIONNÉ",12,C["accent"],True)
    txt(d,(1415,232),"Titre sur la même piste",16,C["text"],True)
    txt(d,(1415,272),"Position dans la séquence",12,C["muted"]); button(d,(1415,293,1585,329),"00:08.000")
    txt(d,(1415,345),"Durée",12,C["muted"]); button(d,(1415,366,1585,402),"00:04.000")
    txt(d,(1415,417),"Raccord",12,C["muted"]); button(d,(1415,438,1650,474),"Coupe avec fermeture du vide",True,size=12)
    line(d,((1415,491),(1880,491)))
    txt(d,(1415,508),"Les plans suivants suivent la coupe",12,C["muted"])
    txt(d,(1415,534),"Audio lié à la séquence · 1 piste",12,C["muted"])
    # distinct linear edit timeline
    rect(d,(16,636,1904,1010),C["panel2"],C["line"],6)
    txt(d,(33,650),"MONTAGE SÉQUENTIEL",13,C["text"],True)
    button(d,(288,643,334,677),"Split"); button(d,(342,643,418,677),"Couper")
    button(d,(426,643,535,677),"Mode ripple",True)
    txt(d,(553,653),"Les plans se recalent automatiquement après une coupe",12,C["muted"])
    for t in range(17):
        x=365+t*88; txt(d,(x,689),f"{t:02d}s",10,C["dim"]); line(d,((x,710),(x,993)),"#303536",1)
    names=[("VIDÉO · Plan vidéo.mp4",0,4,C["accent"]),("IMAGE · Visuel photo.png",4,4,C["purple"]),("TEXTE · Titre sur la même piste",8,4,C["green"]),("AUDIO · Ambiance.wav",12,4,C["blue"])]
    ys=[736,736,736,856]
    for idx,(label,start,dur,col) in enumerate(names):
        y=ys[idx]
        if idx == 0: txt(d,(34,y+14),"Séquence",12,C["muted"])
        if idx == 3: txt(d,(34,y+14),"Audio lié",12,C["muted"])
        x0=365+start*88; x1=x0+dur*88; rect(d,(x0,y,x1,y+46),"#30393a",col,5,2); rect(d,(x0,y,x1,y+7),col,radius=3)
        txt(d,(x0+12,y+15),label,12,C["text"],True)
    line(d,((365+9*88,704),(365+9*88,974)),C["white"],2)
    rect(d,(365+9*88-6,699,365+9*88+6,711),C["white"],radius=3)
    txt(d,(1680,974),"Glisser un plan · couper · réordonner",11,C["muted"])
    return im

def timeline():
    im,d=base("TIMELINE · composition et animation","Timeline")
    # compact preview and composition inspector
    rect(d,(16,184,1198,548),C["panel"],C["line"],7)
    txt(d,(34,201),"COMPOSITION · aperçu des calques",12,C["accent"],True)
    rect(d,(390,225,829,515),"#101414",radius=4); rect(d,(500,296,720,440),"#30383a",radius=6)
    txt(d,(538,353),"CALQUE SÉLECTIONNÉ",13,"#c1cccc",True)
    rect(d,(496,292,724,444),None,C["accent"],1)
    for x,y in [(496,292),(724,292),(496,444),(724,444)]: rect(d,(x-5,y-5,x+5,y+5),C["white"],radius=2)
    txt(d,(35,239),"Aperçu composite",13,C["muted"]); txt(d,(35,270),"Calque 3 · Titre sur la même piste",15,C["text"],True)
    button(d,(34,315,223,351),"Masquer le calque")
    button(d,(34,359,223,395),"Verrouiller le calque")
    txt(d,(34,432),"Les calques restent libres",12,C["muted"])
    rect(d,(1214,184,1904,548),C["panel"],C["line"],7)
    txt(d,(1234,201),"ANIMATION · CALQUE 3",12,C["accent"],True)
    for i,(label,value,count) in enumerate([("Position X","50 %","3 clés"),("Position Y","50 %","Aucune clé"),("Échelle","100 %","Aucune clé"),("Rotation","0°","Aucune clé"),("Opacité","100 %","3 clés")]):
        y=235+i*48; txt(d,(1235,y+9),label,13,C["text"]); button(d,(1424,y,1530,y+34),value,size=12); key_button(d,(1540,y,1578,y+34),active=i==0); txt(d,(1590,y+9),count,11,C["muted"])
    line(d,((1235,483),(1880,483)))
    txt(d,(1235,499),"Interpolation",12,C["muted"]); button(d,(1360,491,1535,527),"Bézier cubique",True,size=12)
    # full width layer / property lanes
    rect(d,(16,564,1904,1010),C["panel2"],C["line"],6)
    txt(d,(33,579),"COMPOSITION MULTICALQUE",13,C["text"],True)
    button(d,(340,571,470,605),"Ajouter un calque",primary=True)
    button(d,(485,571,592,605),"Insérer",size=12)
    button(d,(610,571,760,605),"Accrochage désactivé",size=12)
    txt(d,(785,581),"Déplacer un clip sans décaler les autres calques",12,C["muted"])
    # ruler
    for t in range(17):
        x=365+t*88; txt(d,(x,620),f"{t:02d}s",10,C["dim"]); line(d,((x,642),(x,988)),"#303536",1)
    lanes=[("CALQUE 3 · Titre sur la même piste",665,C["green"],8,4),
           ("   Position X",700,C["accent"],8,4),
           ("   Opacité",733,C["purple"],8,4),
           ("CALQUE 2 · Visuel photo.png",775,C["purple"],4,4),
           ("CALQUE 1 · Plan vidéo.mp4",845,C["accent"],0,4),
           ("AUDIO · Ambiance.wav",920,C["blue"],12,4)]
    for label,y,col,start,dur in lanes:
        txt(d,(34,y+8),label,11,C["muted"] if label.startswith("   ") else C["text"],not label.startswith("   "))
        line(d,((348,y+25),(364,y+25)),col,2)
        x0=365+start*88; x1=x0+dur*88
        if label.startswith("   "):
            for f in range(start,start+dur+1,2):
                xx=365+f*88; d.polygon([(xx,y+5),(xx+6,y+11),(xx,y+17),(xx-6,y+11)],fill=col)
            line(d,((x0,y+24),(x1,y+8)),col,2)
        else:
            rect(d,(x0,y,x1,y+47),"#30393a",col,4,2); rect(d,(x0,y,x1,y+6),col,radius=3); txt(d,(x0+10,y+15),label.split("·")[-1].strip(),11,C["text"])
    x=365+9*88; line(d,((x,638),(x,976)),C["white"],2); rect(d,(x-6,633,x+6,645),C["white"],radius=3)
    txt(d,(1670,974),"Clés et courbes par propriété · temps absolu",11,C["muted"])
    return im

def add_project_dock(im):
    body=im.crop((0,78,W,H)).resize((W-263,H-78),Image.Resampling.LANCZOS)
    shell=Image.new("RGB",(W,H),C["bg"])
    shell.paste(im.crop((0,0,W,78)),(0,0)); shell.paste(body,(263,78))
    d=ImageDraw.Draw(shell); rect(d,(0,78,262,H),"#f1f3f3")
    txt(d,(15,100),"PROJETS",13,"#546061",True)
    rect(d,(14,142,248,181),"#ffffff",outline="#c9d0d1",radius=5)
    txt(d,(27,154),"Rechercher par titre…",12,"#788384")
    txt(d,(15,198),"PROJET ACTIF",10,"#7c8788",True)
    txt(d,(15,222),"Diagnostic natif",13,"#485354",True)
    rect(d,(14,256,248,302),"#e1e9e9",outline="#6c9664",radius=4)
    txt(d,(24,263),"gui-fixture-folder",10,"#586465")
    txt(d,(24,279),"Scénario synthétique",12,"#3e4b4c")
    return shell

for name, maker in [("proposal-montage-video.png",montage),("proposal-timeline.png",timeline)]:
    add_project_dock(maker()).save(OUT/name,optimize=True)
    print(OUT/name)
