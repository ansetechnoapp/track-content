from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).parent
image = Image.open(root/'07-reference-texte-audio-compact.png').convert('RGB')
d = ImageDraw.Draw(image)
font='C:/Windows/Fonts/segoeui.ttf'
bold='C:/Windows/Fonts/segoeuib.ttf'
def t(x,y,s,n=11,c='#dfe0e4',b=False): d.text((x,y),s,font=ImageFont.truetype(bold if b else font,n),fill=c)
def box(x,y,w,h,c='#1c1d22',line='#393a42'):
    d.rounded_rectangle((x,y,x+w,y+h),5,fill=c,outline=line)
def button(x,y,w,s,selected=False,disabled=False):
    box(x,y,w,27,'#12383c' if selected else '#26272e','#216269' if selected else '#393a42')
    t(x+7,y+6,s,11,'#777982' if disabled else ('#00d8df' if selected else '#e0e0e3'))

# Preserve the synthetic native shell and both navigation rows.
d.rectangle((271,121,968,158),fill='#151519')
t(272,126,'Texte & audio',12,'#b5b5bf')
t(370,126,'Visuels du script',12,'#00d8df')
d.line((370,146,508,146),fill='#00d8df',width=2)
d.rectangle((263,159,979,779),fill='#151519')
t(272,172,'Source : fixture · script r1',10,'#a7a8b0')
button(440,164,58,'Annuler'); button(505,164,58,'Rétablir'); button(570,164,79,'Enregistrer')
t(659,172,'Séparée · aucun envoi',10,'#a7a8b0')
button(800,164,168,'Envoyer la sélection…',disabled=True)
button(272,226,58,'Script'); button(337,226,68,'Aperçu',True); button(412,226,65,'Détail')
t(490,234,'Sélection conservée · candidat affiché',10,'#a7a8b0')
box(272,264,700,278)
t(282,277,'APERÇU DU CANDIDAT',11,'#00d8df',True)
t(758,277,'Droits à vérifier',10,'#e4c582')
box(284,299,676,143,'#111216','#353741')
t(555,348,'APERÇU FICTIF',15,'#7a8993',True)
t(518,375,'Vidéo A · fichier non chargé',11,'#a9b2bb')
t(284,452,'Intention : attirer le regard sur un détail.',11,'#b8bdc4')
button(284,487,70,'Lire',disabled=True); button(361,487,110,'Retenir ce plan'); button(478,487,100,'Candidats')
box(272,567,700,211)
t(283,581,'TIMELINE DES VISUELS',11,'#00d8df',True)
t(482,582,'Indépendante · temps à revoir',10,'#d7bd81')
d.rectangle((283,608,963,626),fill='#090a0d')
for x,s in [(405,'0 s'),(620,'2 s'),(835,'4 s')]:
    t(x,610,s,10,'#a8aab1'); d.line((x,627,x,768),fill='#30333b',width=1)
for y,s in [(631,'Passages'),(659,'Voix repère'),(687,'Visuels'),(715,'À explorer')]:
    d.rectangle((283,y,963,y+23),fill='#0c0d10'); t(290,y+4,s,10,'#c3c5cb')
box(674,632,161,21,'#304c42','#426c5c'); t(680,636,'Un détail change tout.',10)
box(405,660,538,21,'#2a3c45','#394d57'); t(411,664,'Prise 1 · référence locale',10)
box(674,688,215,21,'#315460','#58858e'); t(680,692,'Brouillon · Vidéo A',10)
box(843,716,109,21,'#4c422e','#77633e'); t(849,720,'À rechercher',10,'#efdaa8')
image.save(root/'08-proposition-reference-compact.png')
print('Proposition compacte synthétique générée.')
