from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
import hashlib

ROOT = Path(r"C:\Users\kevin\Allproject\track_content")
BASELINE = Path(r"C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\8a77134b3f26ca9fbecd4cee5827af178c31a44efe7d9a99648d197114aecf8a.png")
OUT = ROOT / "design" / "native-desktop-mockups" / "studio-image-sequencer-2026-11-21"
W, H, BAND = 1280, 820, 26

C = {
    "app": "#141414", "strip": "#303030", "panel": "#262626",
    "raised": "#3B3B3B", "canvas": "#292929", "gutter": "#2A2A2A",
    "separator": "#404040", "hover": "#3A3A3A", "input": "#1C1C1C",
    "accent": "#00C1CD", "accent_hover": "#22CFDA",
    "text": "#E0E5E5", "muted": "#9C9C9C", "disabled": "#6E6E6E",
    "purple": "#A68BFA", "purple_dark": "#302744", "purple_mid": "#44375E",
    "amber": "#F1C06A", "green": "#67C99A",
}
REG = r"C:\Windows\Fonts\segoeui.ttf"
BOLD = r"C:\Windows\Fonts\segoeuib.ttf"
MONO = r"C:\Windows\Fonts\consola.ttf"

def F(size, bold=False, mono=False):
    return ImageFont.truetype(MONO if mono else (BOLD if bold else REG), size=size)

def txt(d, xy, s, size=11, color=None, bold=False, anchor="la", mono=False):
    d.text(xy, s, font=F(size, bold, mono), fill=color or C["text"], anchor=anchor)

def line(d, xy, fill=None, width=1):
    d.line(xy, fill=fill or C["separator"], width=width)

def rr(d, box, fill, outline=None, radius=4, width=1):
    d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=width)

def draw_layout_icon(d, x, y, kind, color):
    s = color
    def r(box, width=1):
        d.rectangle(box, outline=s, width=width)
    def l(coords, width=1):
        d.line(coords, fill=s, width=width)
    if kind == 0:  # full bleed
        r((x+1,y+1,x+18,y+13)); d.rectangle((x+4,y+4,x+15,y+10), fill=s)
    elif kind == 1:  # hero + details
        r((x+1,y+1,x+11,y+13)); r((x+13,y+1,x+19,y+6)); r((x+13,y+8,x+19,y+13))
    elif kind == 2:  # three tile collage
        r((x+1,y+1,x+9,y+13)); r((x+11,y+1,x+19,y+6)); r((x+11,y+8,x+19,y+13))
    elif kind == 3:  # split
        r((x+1,y+1,x+19,y+13)); l((x+10,y+2,x+10,y+12))
    elif kind == 4:  # filmstrip
        r((x+1,y+2,x+19,y+12)); l((x+5,y+2,x+5,y+12)); l((x+15,y+2,x+15,y+12))
        for xx in (2,17):
            for yy in (4,8): d.rectangle((x+xx,y+yy,x+xx+1,y+yy+1), fill=s)
    elif kind == 5:  # annotated card
        rr(d,(x+2,y+1,x+18,y+13),None,s,2,1); d.ellipse((x+7,y+4,x+11,y+8),outline=s,width=1); l((x+10,y+8,x+15,y+11))
    elif kind == 6:  # timeline axis
        r((x+1,y+1,x+19,y+10)); l((x+1,y+13,x+19,y+13)); l((x+5,y+11,x+5,y+15)); l((x+12,y+11,x+12,y+15))
    elif kind == 7:  # stats
        r((x+1,y+1,x+19,y+13)); txt(d,(x+10,y+7),"%",10,s,True,"mm")
    else:  # reveal
        r((x+1,y+1,x+19,y+13)); l((x+4,y+10,x+9,y+5)); l((x+9,y+5,x+14,y+10)); l((x+14,y+10,x+17,y+6))

LAYOUTS = [
    "Plein écran\nDynamique", "Hero + 2\ndétails", "Mosaïque 3\nvisuels",
    "Écran partagé\nA/B", "Bande\npellicule", "Carte\nannotée",
    "Chronologie", "Preuve\nchiffrée", "Révélation\nCTA"
]

def draw_card(d, x, y, w, h, idx, selected=False):
    outline = C["purple"] if selected else C["separator"]
    fill = "#352B4A" if selected else "#2D2D2D"
    rr(d,(x,y,x+w,y+h),fill,outline,4,2 if selected else 1)
    color = C["purple"] if selected else C["text"]
    draw_layout_icon(d,x+7,y+5,idx,color)
    t = LAYOUTS[idx].split("\n")
    if len(t) == 1:
        txt(d,(x+31,y+13),t[0],9,color,selected,"lm")
    else:
        txt(d,(x+31,y+7),t[0],9,color,selected,"la")
        txt(d,(x+31,y+19),t[1],9,color,selected,"la")

def section(d, y, title, summary="", expanded=False, end=1264):
    # Flat rows preserve the established panel's density; only the section body expands.
    d.rectangle((896,y,end,y+21),fill="#292929")
    txt(d,(900,y+10.5),title,11,C["text"],True,"lm")
    if summary:
        txt(d,(end-18,y+10.5),summary,9,C["muted"],False,"rm")
    cx=end-7; cy=y+10
    if expanded:
        line(d,((cx-3,cy-2),(cx,cy+2),(cx+3,cy-2)),C["text"],1)
    else:
        line(d,((cx-2,cy-3),(cx+2,cy),(cx-2,cy+3)),C["muted"],1)
    line(d,((896,y+21),(end,y+21)),C["separator"],1)

def button(d, box, label, primary=False, small=False):
    fill = "#26383A" if primary else "#333333"
    outline = C["accent"] if primary else "#4A4A4A"
    rr(d,box,fill,outline,4,1)
    x0,y0,x1,y1=box
    txt(d,((x0+x1)/2,(y0+y1)/2),label,9 if small else 10,C["accent"] if primary else C["text"],True,"mm")

def draw_panel_base(im):
    d=ImageDraw.Draw(im)
    d.rectangle((880,38,1279,378),fill=C["panel"])
    line(d,((880,38),(880,378)),C["separator"],1)
    d.rectangle((881,38,1279,76),fill=C["strip"])
    line(d,((881,76),(1279,76)),C["separator"],1)
    txt(d,(900,57),"Détails",11,C["text"],False,"lm")
    line(d,((900,74),(937,74)),C["accent"],2)
    # New inspector heading; clip metadata is scenario-only.
    # Small sequencer glyph
    rr(d,(898,84,916,101),None,C["purple"],3,1)
    line(d,((901,88),(913,88)),C["purple"],1)
    line(d,((901,92),(913,92)),C["purple"],1)
    line(d,((904,85),(904,100)),C["purple"],1)
    line(d,((909,85),(909,100)),C["purple"],1)
    txt(d,(923,85),"Séquenceur d’images",13,C["text"],True,"la")
    txt(d,(898,106),"12 images  ·  00:06.000  ·  Piste B-roll",10,C["muted"],False,"la")
    line(d,((896,121),(1264,121)),C["separator"],1)

def draw_layout_state(im):
    d=ImageDraw.Draw(im)
    draw_panel_base(im)
    section(d,124,"Mise en page","Mosaïque · 3",True)
    x0,y0=896,149
    gap=4
    w=(368-gap*2)//3
    h=34
    for idx in range(9):
        col,row=idx%3,idx//3
        draw_card(d,x0+col*(w+gap),y0+row*(h+4),w,h,idx,idx==2)
    button(d,(896,266,1264,287),"Décomposer en clips libres",False,True)
    section(d,290,"Rythme & synchronisation","Cadence fixe · 0,50 s",False)
    section(d,313,"Style, mouvement & couleurs","Push · Fondu doux",False)
    section(d,336,"Gestionnaire des slots & médias","12 emplacements",False)

def chip(d, box, label, active=False):
    rr(d,box,"#28383A" if active else "#303030",C["accent"] if active else "#4A4A4A",4,1)
    x0,y0,x1,y1=box
    txt(d,((x0+x1)/2,(y0+y1)/2),label,9,C["accent"] if active else C["text"],active,"mm")

def draw_slot_row(d,y,num,label,thumb_color):
    # The rows are diagnostic placeholders, not images from the project.
    x=896
    rr(d,(x,y,x+368,y+28),"#2D2D2D","#454545",3,1)
    for dx in (4,8):
        for dy in (8,14,20):
            d.ellipse((x+dx,y+dy,x+dx+2,y+dy+2),fill=C["muted"])
    rr(d,(x+16,y+2,x+50,y+26),thumb_color,"#5E5E5E",2,1)
    d.rectangle((x+19,y+5,x+47,y+23),outline="#A9A9A9",width=1)
    d.ellipse((x+35,y+8,x+40,y+13),fill="#D4D0E2")
    d.polygon([(x+20,y+22),(x+28,y+14),(x+33,y+19),(x+38,y+15),(x+46,y+22)],fill="#55505F")
    txt(d,(x+54,y+14),f"{num:02d}",9,C["muted"],False,"lm")
    rr(d,(x+72,y+2,x+178,y+26),C["input"],"#454545",3,1)
    txt(d,(x+78,y+14),label,10,C["text"],False,"lm")
    rr(d,(x+184,y+2,x+247,y+26),C["input"],"#454545",3,1)
    txt(d,(x+190,y+14),"Cover",9,C["text"],False,"lm")
    d.line((x+237,y+11,x+240,y+14,x+243,y+11),fill=C["muted"],width=1)
    rr(d,(x+253,y+2,x+313,y+26),"#333333","#4A4A4A",3,1)
    txt(d,(x+283,y+14),"Remplacer",8,C["text"],False,"mm")
    rr(d,(x+319,y+2,x+344,y+26),"#333333","#4A4A4A",3,1)
    txt(d,(x+331.5,y+14),"×",12,C["muted"],False,"mm")
    for dx in (0,4):
        for dy in (-4,0,4):
            d.ellipse((x+354+dx,y+dy+13,x+356+dx,y+dy+15),fill=C["muted"])

def draw_pacing_slots_state(im):
    d=ImageDraw.Draw(im)
    draw_panel_base(im)
    section(d,124,"Mise en page","Mosaïque · 3",False)
    section(d,146,"Rythme & synchronisation","",True)
    chip(d,(896,168,1078,186),"Cadence fixe",True)
    chip(d,(1084,168,1264,186),"Durée répartie",False)
    chip(d,(896,188,1078,206),"Voix off",False)
    chip(d,(1084,188,1264,206),"Marqueurs",False)
    txt(d,(898,210),"Cadence",9,C["muted"],False,"la")
    txt(d,(1262,210),"0,50 s",10,C["text"],True,"ra")
    line(d,((902,226),(1257,226)),"#5B5B5B",3)
    line(d,((902,226),(934,226)),C["accent"],3)
    d.ellipse((929,220,939,232),fill=C["accent"],outline=C["text"],width=1)
    txt(d,(898,238),"0,25 s",8,C["muted"],False,"la")
    txt(d,(1262,238),"3,00 s",8,C["muted"],False,"ra")
    section(d,250,"Style, mouvement & couleurs","Push · Fondu",False)
    section(d,272,"Gestionnaire des slots & médias","12 emplacements",True)
    button(d,(896,294,1055,316),"+ Ajouter des images",True,True)
    txt(d,(1064,305),"Ctrl+V pour coller",9,C["muted"],False,"lm")
    draw_slot_row(d,319,1,"Héros","#4B4660")
    draw_slot_row(d,349,2,"Détail 1","#455452")
    # Scroll cue: more slots continue in the same parent inspector scroll area.
    rr(d,(1268,319,1273,376),"#303030",None,2,1)
    rr(d,(1268,320,1273,339),"#777777",None,2,1)

def draw_voice_sync_state(im):
    d=ImageDraw.Draw(im)
    draw_panel_base(im)
    section(d,124,"Mise en page","Mosaïque · 3",False)
    section(d,146,"Rythme & synchronisation","",True)
    chip(d,(896,168,1078,186),"Cadence fixe",False)
    chip(d,(1084,168,1264,186),"Durée répartie",False)
    chip(d,(896,188,1078,206),"Voix off",True)
    chip(d,(1084,188,1264,206),"Marqueurs",False)
    button(d,(896,211,1082,235),"Aligner sur la narration",True,True)
    txt(d,(1090,223),"Pauses de la voix",9,C["muted"],False,"lm")
    section(d,242,"Style, mouvement & couleurs","Push · Fondu",False)
    section(d,264,"Gestionnaire des slots & médias","12 emplacements",True)
    button(d,(896,286,1055,308),"+ Ajouter des images",True,True)
    txt(d,(1064,297),"Ctrl+V pour coller",9,C["muted"],False,"lm")
    draw_slot_row(d,312,1,"Héros","#4B4660")
    draw_slot_row(d,342,2,"Détail 1","#455452")

def field(d,y,label,value,kind="menu"):
    txt(d,(900,y+12),label,10,C["muted"],False,"lm")
    box=(1000,y,1264,y+24)
    rr(d,box,C["input"],"#484848",4,1)
    if kind=="color":
        rr(d,(1006,y+5,1022,y+19),value,"#777777",3,1)
        txt(d,(1028,y+12),value.upper(),10,C["text"],False,"lm",True)
    else:
        txt(d,(1009,y+12),value,10,C["text"],False,"lm")
        d.line((1252,y+10,1255,y+13,1258,y+10),fill=C["muted"],width=1)

def draw_style_state(im):
    d=ImageDraw.Draw(im)
    draw_panel_base(im)
    section(d,124,"Mise en page","Mosaïque · 3",False)
    section(d,146,"Rythme & synchronisation","Cadence fixe · 0,50 s",False)
    section(d,168,"Style, mouvement & couleurs","",True)
    field(d,191,"Mouvement","Push")
    txt(d,(900,230),"Intensité",10,C["muted"],False,"lm")
    txt(d,(1264,230),"65 %",10,C["text"],True,"rm")
    line(d,((1000,230),(1255,230)),"#595959",3)
    line(d,((1000,230),(1165,230)),C["accent"],3)
    d.ellipse((1159,224,1171,236),fill=C["accent"],outline=C["text"],width=1)
    field(d,243,"Transition","Fondu doux")
    field(d,271,"Traitement","Contraste narratif")
    field(d,299,"Couleur d’accent","#EF476F","color")
    txt(d,(900,336),"Palettes",10,C["muted"],False,"lm")
    chip(d,(1000,325,1080,348),"Spectrum",True)
    chip(d,(1085,325,1156,348),"Aurora",False)
    chip(d,(1161,325,1264,348),"Midnight",False)
    section(d,352,"Gestionnaire des slots & médias","12 emplacements",False)

def draw_media_creation_state(im):
    d=ImageDraw.Draw(im)
    d.rectangle((0,78,437,377),fill=C["panel"])
    txt(d,(8,99),"SOURCES DU PROJET (12)",10,C["muted"],True,"lm")
    rr(d,(312,90,422,116),"#333333","#505050",4,1)
    txt(d,(367,103),"+ Importer",10,C["text"],False,"mm")
    line(d,((8,122),(422,122)),C["separator"],1)
    txt(d,(8,143),"12 images sélectionnées",9,C["text"],True,"lm")
    rr(d,(170,130,293,154),"#26383A",C["accent"],4,1)
    txt(d,(231.5,142),"Habiller en B-roll",9,C["accent"],True,"mm")
    rr(d,(298,130,428,154),"#302744",C["purple"],4,1)
    txt(d,(363,142),"Créer un Séquenceur d’images",8,C["text"],True,"mm")
    names=[("01 · Héros.png","IMAGE · 1920 × 1080 px","#4B4660"),("02 · Détail-1.png","IMAGE · 1280 × 720 px","#455452"),("03 · Preuve.png","IMAGE · 1600 × 900 px","#584D42")]
    for i,(name,detail,shade) in enumerate(names):
        y=164+i*67
        rr(d,(8,y,422,y+61),C["raised"],C["separator"],4,1)
        rr(d,(20,y+4,92,y+57),shade,"#515151",3,1)
        d.ellipse((68,y+12,78,y+22),fill="#D7D1E8")
        d.polygon([(24,y+52),(42,y+26),(55,y+41),(67,y+31),(88,y+52)],fill="#55505F")
        # Proposed per-image selection checkbox, drawn with geometry for reliable glyph coverage.
        rr(d,(14,y+4,31,y+21),C["accent"],"#E0E5E5",3,1)
        d.line((18,y+12,21,y+15,27,y+8),fill="#111111",width=2)
        txt(d,(105,y+24),name,10,C["text"],False,"lm")
        txt(d,(105,y+41),detail,9,C["muted"],False,"lm")
    # The popover is the proposed confirmation step for the selected image set.
    rr(d,(96,157,426,353),"#242424","#6F5B9D",5,1)
    txt(d,(108,171),"Créer un séquenceur d’images",11,C["text"],True,"lm")
    txt(d,(414,171),"×",12,C["muted"],False,"mm")
    line(d,((106,182),(416,182)),C["separator"],1)
    txt(d,(108,196),"Mise en page",9,C["muted"],True,"lm")
    chip(d,(108,202,258,225),"Plein écran",True)
    chip(d,(264,202,414,225),"Mosaïque 3",False)
    txt(d,(108,237),"Rythme",9,C["muted"],True,"lm")
    chip(d,(108,244,258,267),"Cadence fixe · 0,5 s",True)
    chip(d,(264,244,414,267),"Répartir sur la sélection",False)
    txt(d,(108,279),"12 images · 6,0 s · piste active · 00:00.000",9,C["muted"],False,"lm")
    line(d,((106,290),(416,290)),C["separator"],1)
    button(d,(236,307,300,335),"Annuler",False,True)
    button(d,(306,307,414,335),"Créer",True,True)
    rr(d,(429,165,434,360),"#303030",None,2,1)
    rr(d,(429,165,434,222),"#777777",None,2,1)

def draw_plus_menu_state(im):
    d=ImageDraw.Draw(im)
    # Existing + menu entries are retained; the new sequencer action is a proposed row.
    rr(d,(4,407,249,633),"#282828","#555555",5,1)
    rows=[("Image fixe…",False),("Séquenceur d’images",True),("Texte",False),("Vidéo…",False),("Audio",False)]
    y=413
    for label,active in rows:
        if active:
            rr(d,(9,y,244,y+28),"#342A49",C["purple"],4,1)
            # Filmstrip glyph
            rr(d,(17,y+7,31,y+21),None,C["purple"],2,1)
            for xx in (20,25,29):
                line(d,((xx,y+8),(xx,y+20)),C["purple"],1)
        txt(d,(40,y+14),label,10,C["text"],active,"lm")
        if label=="Audio":
            txt(d,(231,y+14),">",10,C["muted"],False,"mm")
        y+=29
    line(d,((13,y-1),(240,y-1)),C["separator"],1)
    y+=4
    txt(d,(18,y+12),"Teaser / Récapitulatif animé",9,C["text"],False,"lm")
    y+=28
    line(d,((13,y),(240,y)),C["separator"],1)
    y+=4
    txt(d,(18,y+12),"Ajouter une piste",10,C["text"],False,"lm")

def draw_empty_panel(im):
    d=ImageDraw.Draw(im)
    draw_panel_base(im)
    d.rectangle((881,77,1279,378),fill=C["panel"])
    # Repaint the proposed empty-sequencer header below the existing Détails tab.
    rr(d,(898,84,916,101),None,C["purple"],3,1)
    line(d,((901,88),(913,88)),C["purple"],1)
    line(d,((901,92),(913,92)),C["purple"],1)
    line(d,((904,85),(904,100)),C["purple"],1)
    line(d,((909,85),(909,100)),C["purple"],1)
    txt(d,(923,85),"Séquenceur d’images",13,C["text"],True,"la")
    txt(d,(898,106),"0 image · 00:01.000 proposé · Piste B-roll",9,C["muted"],False,"la")
    line(d,((896,121),(1264,121)),C["separator"],1)
    section(d,124,"Mise en page","Plein écran dynamique",False)
    section(d,146,"Rythme & synchronisation","Cadence fixe · 0,50 s",False)
    section(d,168,"Style, mouvement & couleurs","Push · Fondu doux",False)
    section(d,190,"Gestionnaire des slots & médias","0 images",True)
    txt(d,(900,220),"Aucune image dans ce séquenceur.",10,C["muted"],False,"la")
    button(d,(896,235,1264,261),"+ Ajouter des images",True,False)
    txt(d,(900,274),"Ctrl+V pour coller · Glisser depuis Médias",9,C["muted"],False,"la")
    txt(d,(900,293),"La durée de 1,0 s est une proposition à confirmer.",9,C["amber"],False,"la")

def draw_timeline(im,micro=False,empty=False):
    d=ImageDraw.Draw(im)
    # The lower timeline is synthetic context for the selected sequencer instance.
    d.rectangle((0,414,1279,819),fill=C["canvas"])
    d.rectangle((0,414,152,819),fill="#202020")
    line(d,((153,414),(153,819)),C["separator"],1)
    seconds=3.0 if empty else (9.0 if micro else 18.0)
    d.rectangle((1047,389,1133,403),fill=C["strip"])
    line(d,((1052,396),(1128,396)),"#777777",2)
    d.ellipse((1117,390,1129,402),fill="#C9C9C9",outline="#EEEEEE",width=1)
    d.rectangle((0,414,1279,440),fill="#252525")
    line(d,((0,439),(1279,439)),C["separator"],1)
    x0,x1=154,1272
    width=x1-x0
    ticks=[i/2 for i in range(7)] if empty else list(range(int(seconds)+1))
    for sec in ticks:
        x=x0+int(width*sec/seconds)
        major=empty or micro or int(sec)%3==0
        line(d,((x,432 if major else 436),(x,440)),C["text"] if major else "#727272",1)
        if major:
            if empty:
                label=f"00:0{int(sec)}.{int((sec%1)*10)}"
            else:
                label=f"00:{int(sec):02d}"
            txt(d,(x+3,423),label,9,"#A9A9A9",False,"la",True)
    labels=["Piste 5","B-roll pa.","Titres &","Piste 4","Piste 5","template","V_Fond","V_Indice","V_Quest","V_Option","Piste 5"]
    row_top=441
    row_heights=[29,(68 if micro else 47)]+[29]*(len(labels)-2)
    row_positions=[]
    y=row_top
    for idx,(label,row_h) in enumerate(zip(labels,row_heights)):
        row_positions.append((y,row_h))
        d.rectangle((0,y,1279,y+row_h-1),fill="#292929" if idx%2==0 else "#2B2B2B")
        d.rectangle((0,y,152,y+row_h-1),fill="#202020")
        line(d,((0,y+row_h-1),(1279,y+row_h-1)),"#3B3B3B",1)
        for yy in (y+8,y+12,y+16):
            line(d,((10,yy),(18,yy)),"#A3A3A3",1)
        rr(d,(29,y+8,37,y+17),None,"#777777",1,1)
        txt(d,(45,y+14),label,9,"#AFAFAF",False,"lm")
        y+=row_h
    grid_end=min(y,806)
    for sec in ticks:
        if empty or micro or int(sec)%3==0:
            x=x0+int(width*sec/seconds)
            line(d,((x,440),(x,grid_end)),"#393939",1)
    audio_y=row_positions[0][0]
    d.rectangle((x0,audio_y+5,x1,audio_y+24),fill="#34383A",outline="#51585A",width=1)
    txt(d,(x0+6,audio_y+15),"AUDIO · narration-v2-duo.mp3",9,"#C4C7C7",False,"lm")
    seq_y,seq_h=row_positions[1]
    seq_w=int(width*(1.0 if empty else 6.0)/seconds)
    if empty:
        d.rectangle((x0,seq_y+2,x0+seq_w,seq_y+seq_h-2),fill="#29252F",outline=C["purple"],width=2)
        txt(d,(x0+8,seq_y+seq_h/2),"Séquenceur vide · 1,0 s proposé",9,C["text"],True,"lm")
        rr(d,(x0+seq_w-22,seq_y+11,x0+seq_w-8,seq_y+25),"#44375E",C["purple"],3,1)
        line(d,((x0+seq_w-18,seq_y+18),(x0+seq_w-12,seq_y+18)),C["purple"],1)
        line(d,((x0+seq_w-15,seq_y+15),(x0+seq_w-15,seq_y+21)),C["purple"],1)
    elif micro:
        d.rectangle((x0,seq_y+2,x0+seq_w,seq_y+seq_h-2),fill=C["purple_dark"],outline=C["purple"],width=2)
        txt(d,(x0+7,seq_y+10),"Séquenceur · MICRO · 12 slots",9,C["text"],True,"lm")
        txt(d,(x0+seq_w-39,seq_y+10),"Replier",8,C["text"],True,"mm")
        d.line((x0+seq_w-17,seq_y+7,x0+seq_w-14,seq_y+10,x0+seq_w-11,seq_y+7),fill=C["text"],width=1)
        cell_y=seq_y+20
        cell_h=seq_h-23
        gap=1
        cell_w=(seq_w-8-gap*11)//12
        labels_slots=["Héros","Détail 1","Preuve","CTA"]+[f"Image {i:02d}" for i in range(5,13)]
        tones=["#65577F","#52655F","#74614F","#53627B","#6A5361","#4E6B75"]
        for i in range(12):
            bx=x0+4+i*(cell_w+gap)
            d.rectangle((bx,cell_y,bx+cell_w,cell_y+cell_h),fill="#322B40",outline="#74649B",width=1)
            txt(d,(bx+3,cell_y+3),f"{i+1:02d}",7,"#D5CCEC",True,"la")
            thumb_y=cell_y+14
            rr(d,(bx+4,thumb_y,bx+cell_w-4,thumb_y+17),tones[i%len(tones)],"#9684C1",2,1)
            d.ellipse((bx+cell_w-13,thumb_y+3,bx+cell_w-9,thumb_y+7),fill="#D7D1E8")
            d.polygon([(bx+6,thumb_y+15),(bx+13,thumb_y+8),(bx+19,thumb_y+14),(bx+24,thumb_y+10),(bx+cell_w-5,thumb_y+15)],fill="#524967")
            txt(d,(bx+cell_w/2,cell_y+cell_h-5),labels_slots[i],7,"#E0E5E5",False,"mm")
            if i>0:
                hx=bx
                line(d,((hx,cell_y+2),(hx,cell_y+cell_h-2)),C["purple"],2)
                d.ellipse((hx-3,cell_y+cell_h/2-3,hx+3,cell_y+cell_h/2+3),fill=C["purple"],outline="#EFEAFF",width=1)
    else:
        d.rectangle((x0,seq_y+2,x0+seq_w,seq_y+seq_h-2),fill=C["purple_dark"],outline=C["purple"],width=2)
        txt(d,(x0+7,seq_y+9),"Séquenceur · 12 images · 6 s",9,C["text"],True,"lm")
        bx=x0+seq_w-72
        rr(d,(bx,seq_y+4,bx+64,seq_y+17),"#44375E","#7965A6",3,1)
        txt(d,(bx+29,seq_y+10.5),"Déplier",8,C["text"],True,"mm")
        d.line((bx+54,seq_y+8,bx+57,seq_y+11,bx+60,seq_y+8),fill=C["text"],width=1)
        cell_left=x0+4
        cell_y=seq_y+21
        cell_h=seq_h-25
        cell_gap=2
        cell_w=(seq_w-9-cell_gap*11)//12
        tones=["#65577F","#52655F","#74614F","#53627B","#6A5361","#4E6B75"]
        for i in range(12):
            bx=cell_left+i*(cell_w+cell_gap)
            rr(d,(bx,cell_y,bx+cell_w,cell_y+cell_h),tones[i%len(tones)],"#B8A7E8",2,1)
            d.ellipse((bx+cell_w-8,cell_y+3,bx+cell_w-5,cell_y+6),fill="#D7D1E8")
            d.polygon([(bx+2,cell_y+cell_h-2),(bx+cell_w//3,cell_y+5),(bx+cell_w//2,cell_y+cell_h-4),(bx+2*cell_w//3,cell_y+8),(bx+cell_w-2,cell_y+cell_h-2)],fill="#524967")
    line(d,((x0,414),(x0,789)),C["accent"],2)
    d.polygon([(x0-4,414),(x0+4,414),(x0,420)],fill=C["accent"])
    d.rectangle((0,seq_y,2,seq_y+seq_h-1),fill=C["purple"])
    rr(d,(1274,443,1278,786),"#303030",None,2,1)
    rr(d,(1274,443,1278,553),"#666666",None,2,1)

def compose(name,state):
    im=Image.open(BASELINE).convert("RGB")
    if im.size != (W,H):
        raise ValueError(f"Expected {W}x{H} baseline, got {im.size}")
    if state in ("layout","pacing-slots","style","micro","voice-sync"):
        draw_panel_base_fn={"layout":draw_layout_state,"pacing-slots":draw_pacing_slots_state,"style":draw_style_state,"micro":draw_pacing_slots_state,"voice-sync":draw_voice_sync_state}[state]
        draw_panel_base_fn(im)
        draw_timeline(im,micro=(state=="micro"))
    elif state=="media":
        draw_media_creation_state(im)
    elif state=="plus-menu":
        draw_plus_menu_state(im)
    elif state=="empty":
        draw_empty_panel(im)
        draw_timeline(im,empty=True)
    canvas=Image.new("RGB",(W,H+BAND),"#151719")
    canvas.paste(im,(0,BAND))
    d=ImageDraw.Draw(canvas)
    txt(d,(14,13),"CONCEPT PRÉ-CODE  ·  INSPECTEUR SÉQUENCEUR D’IMAGES",12,"#E6E7E7",True,"lm")
    txt(d,(1265,13),"SCÉNARIO SYNTHÉTIQUE  ·  BUILD NON CORRÉLÉ",9,C["amber"],True,"rm")
    path=OUT/name
    canvas.save(path,format="PNG",optimize=False,compress_level=9)
    digest=hashlib.sha256(path.read_bytes()).hexdigest()
    print(f"{path.name}  {canvas.size[0]}x{canvas.size[1]}  sha256={digest}")

if __name__=="__main__":
    print("baseline_sha256="+hashlib.sha256(BASELINE.read_bytes()).hexdigest())
    compose("maquette-mise-en-page.png","layout")
    compose("maquette-rythme-slots.png","pacing-slots")
    compose("maquette-style.png","style")
    compose("maquette-sequenceur-micro.png","micro")
    compose("maquette-entree-medias.png","media")
    compose("maquette-menu-plus.png","plus-menu")
    compose("maquette-sequenceur-vide.png","empty")
    compose("maquette-rythme-voix.png","voice-sync")
