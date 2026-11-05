from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).parent
base = root / '08-proposition-reference-compact.png'
font = 'C:/Windows/Fonts/segoeui.ttf'
bold = 'C:/Windows/Fonts/segoeuib.ttf'

def painter():
    image = Image.open(base).convert('RGB')
    draw = ImageDraw.Draw(image)
    def text(x,y,s,size=11,color='#dfe0e4',weight=False):
        draw.text((x,y),s,font=ImageFont.truetype(bold if weight else font,size),fill=color)
    def box(x,y,w,h,fill='#1c1d22',outline='#393a42'):
        draw.rounded_rectangle((x,y,x+w,y+h),5,fill=fill,outline=outline)
    def button(x,y,w,label,active=False,disabled=False):
        box(x,y,w,27,'#12383c' if active else '#26272e','#216269' if active else '#393a42')
        text(x+7,y+6,label,11,'#73767e' if disabled else ('#00d8df' if active else '#e0e0e3'))
    return image,draw,text,box,button

image,d,t,box,btn=painter()
d.rectangle((270,223,975,543),fill='#151519')
d.rectangle((272,164,435,190),fill='#151519')
t(272,172,'Montage principal · C-07',9,'#a7a8b0')
d.rectangle((797,162,970,195),fill='#151519')
btn(800,164,168,'Envoyer la sélection…',disabled=True)
btn(272,226,58,'Script',True); btn(337,226,68,'Aperçu'); btn(412,226,65,'Détail')
t(490,234,'comp r18 · script r1 · p-04 · occurrence 1/1',10,'#a7a8b0')
box(272,264,700,278)
t(282,277,'SCRIPT SOURCE',11,'#00d8df',True); t(805,278,'Lecture seule',10,'#a7a8b0')
box(284,299,675,80,'#111216','#353741')
script_font=ImageFont.truetype(font,13)
prefix='La bouteille semble ordinaire. '
selected='Un détail change tout.'
suffix=' Regardez bien.'
prefix_width=d.textlength(prefix,font=script_font)
selected_width=d.textlength(selected,font=script_font)
selected_x=296+prefix_width
d.rounded_rectangle((selected_x-2,305,selected_x+selected_width+3,326),3,fill='#304c42',outline='#426c5c')
d.text((296,308),prefix,font=script_font,fill='#dfe0e4')
d.text((selected_x,308),selected,font=script_font,fill='#f1f4f4')
d.text((selected_x+selected_width,308),suffix,font=script_font,fill='#dfe0e4')
t(284,396,'PASSAGES',11,'#00d8df',True)
box(284,419,675,54,'#263a40','#47727a')
t(296,425,'À revoir · P-04 · occ. 1/1 · temps importé 2,50–4,00 s',10,'#e4c582',True)
t(296,444,'Un détail change tout.',12)
btn(284,493,190,'Ouvrir Texte & audio')
t(489,501,'La modification du script reste dans sa vue source.',10,'#a7a8b0')
image.save(root/'09-compact-script-source.png')

image,d,t,box,btn=painter()
d.rectangle((270,223,975,543),fill='#151519')
d.rectangle((797,162,970,195),fill='#151519')
btn(800,164,168,'Envoyer la sélection…',disabled=True)
btn(272,226,58,'Script'); btn(337,226,68,'Aperçu'); btn(412,226,65,'Détail',True)
t(490,234,'Vidéo A · candidate affichée',10,'#a7a8b0')
box(272,264,700,278)
t(282,277,'DÉTAIL DU CANDIDAT',11,'#00d8df',True)
box(284,299,675,53,'#44352d','#987459')
t(295,307,'Fichier introuvable',13,'#f0d19d',True)
t(295,328,'La fiche et la proposition restent enregistrées.',11,'#f0d19d')
t(284,368,'Vidéo A · gros plan',13,'#e4e7ea',True)
t(284,395,'Extrait : 00:12–00:14     ·     Droits : à vérifier',11,'#c8cbd0')
t(284,420,'Source : fichier fictif     ·     Aucun média retrouvé',11,'#a7a8b0')
btn(284,458,146,'Retrouver le fichier'); btn(439,458,145,'Choisir un autre média')
t(284,501,'L’envoi sera disponible après vérification du média.',10,'#a7a8b0')
image.save(root/'10-compact-media-introuvable.png')

image,d,t,box,btn=painter()
# The veil belongs to the Studio viewport. Keep the window chrome, project dock,
# and both navigation bars live and visible under the native overlay contract.
overlay=Image.new('RGBA',image.size,(0,0,0,0))
overlay_draw=ImageDraw.Draw(overlay)
overlay_draw.rectangle((263,159,979,779),fill=(0,0,0,145))
image=Image.alpha_composite(image.convert('RGBA'),overlay).convert('RGB')
d=ImageDraw.Draw(image)
def t(x,y,s,size=11,color='#dfe0e4',weight=False):
    d.text((x,y),s,font=ImageFont.truetype(bold if weight else font,size),fill=color)
def box(x,y,w,h,fill='#1c1d22',outline='#393a42'):
    d.rounded_rectangle((x,y,x+w,y+h),5,fill=fill,outline=outline)
def btn(x,y,w,label,active=False,disabled=False):
    box(x,y,w,27,'#12383c' if active else '#26272e','#216269' if active else '#393a42')
    t(x+7,y+6,label,11,'#73767e' if disabled else ('#00d8df' if active else '#e0e0e3'))
box(287,171,670,582,'#20242b','#697681')
t(305,186,'Préparer l’envoi vers le montage',17,weight=True)
t(305,211,'Copie indépendante · aucune modification avant confirmation',10,'#b8bdc4')
t(305,237,'ÉLÉMENT SOURCE',10,'#aeb6c0',True)
t(305,255,'Vidéo A · source disponible · SHA-256 connu · extrait 00:12–00:14',10)
t(305,274,'Droits à vérifier · usage non déclaré · transfert bloqué',10,'#e4c582')
t(305,301,'DESTINATION EXPLICITE',10,'#aeb6c0',True)
box(304,319,635,32,'#14171c','#47515d')
t(316,328,'Diagnostic natif  ›  Montage principal · cible r17',11)
t(305,362,'Piste Vidéo 1 · 25 i/s',10,'#c5c9ce')
t(305,385,'TEMPS ET ARRONDI',10,'#aeb6c0',True)
t(305,403,'Source 00:12–00:14  →  local 02,50–04,50  →  cible 02,52–04,52 s (+20 ms)',10)
t(305,433,'APERÇU DU CONFLIT · PISTE VIDÉO 1',10,'#aeb6c0',True)
box(304,451,635,72,'#111318','#343a44')
t(316,456,'0 s',9,'#a8aab1'); t(570,456,'2 s',9,'#a8aab1'); t(824,456,'4 s',9,'#a8aab1')
d.line((316,473,927,473),fill='#343a44',width=1)
t(316,480,'Existant',9,'#c3c5cb'); t(316,500,'Proposé',9,'#c3c5cb')
box(620,479,152,15,'#72533a','#9b7552'); t(626,481,'Clip C · 02,40–03,60',8,'#f2d4b4')
box(636,499,254,15,'#315460','#58858e'); t(642,501,'Vidéo A · 02,52–04,52',8,'#edf2f4')
box(304,531,635,51,'#44352d','#987459')
t(316,538,'Blocages : chevauchement sur la piste et usage non déclaré.',10,'#f0d19d',True)
t(316,557,'Choisir une piste ou un temps, déclarer l’usage, puis recalculer.',10,'#f0d19d')
btn(304,593,185,'Choisir une autre piste…')
btn(498,593,175,'Déplacer le temps…')
btn(682,593,193,'Documenter l’usage…')
t(304,635,'Le précontrôle r17 sera invalidé si la composition change.',10,'#b8bdc4')
t(304,655,'Aucune copie cible avant validation ; vérifier son SHA-256 au commit.',10,'#b8bdc4')
btn(692,708,105,'Annuler')
btn(806,708,133,'Appliquer',disabled=True)
image.save(root/'11-compact-transfert-conflit.png')
print('Trois états compacts synthétiques générés.')
