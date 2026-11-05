from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).parent
image = Image.open(root / '05-reference-texte-audio-diagnostic.png').convert('RGB')
draw = ImageDraw.Draw(image)
regular = 'C:/Windows/Fonts/segoeui.ttf'
bold = 'C:/Windows/Fonts/segoeuib.ttf'
def text(x,y,s,size=12,color='#dadbe0',weight=False):
    draw.text((x,y),s,font=ImageFont.truetype(bold if weight else regular,size),fill=color)
def box(x,y,w,h,fill='#1c1d22',outline='#393a42',radius=6):
    draw.rounded_rectangle((x,y,x+w,y+h),radius,fill=fill,outline=outline)
def btn(x,y,w,s,selected=False,disabled=False):
    box(x,y,w,27,'#12383c' if selected else '#26272e','#216269' if selected else '#393a42',4)
    text(x+7,y+6,s,11,'#777982' if disabled else ('#00d8df' if selected else '#dadbe0'))

# Keep the captured native shell and existing navigation; add the proposed sixth view.
draw.rectangle((936,83,1020,111),fill='#24252c')
text(938,87,'Texte & audio',13,'#b5b5bf')
text(1027,87,'Visuels du script',13,'#00d8df')
draw.line((1027,108,1166,108),fill='#00d8df',width=2)
draw.rectangle((263,121,1279,819),fill='#151519')
text(273,133,'Source : fixture · script r1',11,'#a7a8b0')
btn(454,125,65,'Annuler'); btn(526,125,65,'Rétablir'); btn(598,125,83,'Enregistrer')
text(694,133,'Timeline séparée · aucun envoi',10,'#aeb0b8')
btn(1103,124,165,'Envoyer la sélection…',disabled=True)

# Script panel, preview and candidate inspector replace only the new view's body.
box(272,161,207,362); text(283,179,'SCRIPT SOURCE',11,'#00d8df',True)
text(382,179,'Bibliothèque',11); draw.line((283,204,358,204),fill='#00d8df',width=2)
box(283,218,184,122,'#15161a','#33343a',4)
text(289,225,'La bouteille semble ordinaire.',11)
text(289,242,'Un détail change tout.',11)
text(289,259,'Regardez bien.',11)
text(283,356,'Passages',11,'#e1e1e6',True); text(360,356,'Référence',10,'#a7a8b0')
box(283,382,184,73,'#263a40','#47727a',4)
text(290,389,'À revoir · 2,50–4,00 s',10,'#ddc179',True)
text(290,408,'Un détail change tout.',11)
text(290,430,'Timing importé',10,'#a7a8b0')
text(283,470,'Lecture seule',10,'#b6b9c1')
text(283,487,'Modifier dans Texte & audio',10,'#b6b9c1')

box(490,161,491,362); text(501,178,'APERÇU DU CANDIDAT',11,'#00d8df',True)
box(502,207,467,205,'#111216','#353741',4)
text(638,290,'APERÇU FICTIF',16,'#7a8993',True)
text(609,319,'Vidéo candidate · gros plan',12,'#a9b2bb')
text(502,426,'Vidéo A · gros plan',14,'#e5e7e9',True)
text(502,451,'Intention : attirer le regard sur un détail.',11,'#b8bdc4')
btn(502,482,72,'Lire',disabled=True); btn(581,482,110,'Retenir ce plan'); btn(698,482,135,'Comparer les idées')

box(1000,161,271,362); text(1011,178,'CANDIDATS',11,'#00d8df',True)
box(1012,207,245,54,'#263a40','#47727a',4)
text(1020,215,'A · Vidéo gros plan',12,'#e4e7ea',True)
text(1020,236,'En examen · droits à vérifier',10,'#e4c582')
text(1018,276,'B · Image fixe',11); text(1018,309,'C · Conserver le plan actuel',11)
btn(1012,344,100,'Ajouter une idée'); btn(1119,344,138,'Rechercher des médias…')
text(1012,392,'DÉTAIL',11,'#00d8df',True)
text(1012,417,'Fichier fictif · non chargé',11)
text(1012,440,'Extrait : 00:12–00:14',11)
text(1012,463,'Droits : à vérifier',11,'#e4c582')

box(272,547,999,272); text(283,562,'TIMELINE DES VISUELS',11,'#00d8df',True)
text(487,563,'Indépendante · temps importés à revoir',10,'#d7bd81')
text(1150,563,'Curseur · 3,000 s',10,'#b0b1b8')
draw.rectangle((283,586,1263,608),fill='#090a0d')
for x,label in [(415,'0 s'),(693,'2 s'),(971,'4 s')]:
    text(x,590,label,10,'#a8aab1'); draw.line((x,609,x,793),fill='#30333b',width=1)
for y,label in [(613,'Passages'),(647,'Voix repère'),(681,'Visuels'),(715,'À explorer')]:
    draw.rectangle((283,y,1263,y+27),fill='#0c0d10'); text(291,y+5,label,10,'#c3c5cb')
box(762,614,209,24,'#304c42','#426c5c',3); text(770,619,'Un détail change tout.',10)
box(415,648,695,24,'#2a3c45','#394d57',3); text(423,653,'Prise 1 · référence locale',10)
box(762,682,277,24,'#315460','#58858e',3); text(770,687,'Brouillon · Vidéo A',10)
box(1045,716,200,24,'#4c422e','#77633e',3); text(1053,721,'À rechercher',10,'#efdaa8')
text(422,756,'Les placements ne modifient pas le montage.',10,'#a7a8b0')
image.save(root / '06-proposition-reference-1280.png')
print('Proposition synthétique générée.')
