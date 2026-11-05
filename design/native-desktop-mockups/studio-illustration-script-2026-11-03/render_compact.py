from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

out = Path(__file__).parent
font = 'C:/Windows/Fonts/segoeui.ttf'
bold = 'C:/Windows/Fonts/segoeuib.ttf'

def render(empty=False):
    img = Image.new('RGB', (1280, 820), '#15161a')
    d = ImageDraw.Draw(img)
    def box(x0,y0,x1,y1,c,outline=None): d.rounded_rectangle((x0,y0,x1,y1),5,fill=c,outline=outline)
    def t(x,y,s,n=15,c='#e0e0e4',b=False): d.text((x,y),s,font=ImageFont.truetype(bold if b else font,n),fill=c)
    def btn(x,y,w,s,active=False):
        box(x,y,x+w,y+30,'#12383b' if active else '#24262d','#24565b' if active else '#41434d')
        t(x+9,y+6,s,13,'#05d5db' if active else '#e4e4e7')
    d.rectangle((0,0,1280,34),fill='#202020'); t(12,7,'Track Content     Fichier      Modifier      Affichage      Aide',14)
    t(1000,8,'CONCEPT FICTIF',13,'#edc57d',True)
    d.rectangle((0,35,1280,69),fill='#f0f2eb'); box(12,39,168,65,'#e3efc4','#90a941'); t(22,43,'Studio de montage',13,'#384437')
    box(178,39,308,65,'#eaede7','#c0c5bd'); t(187,43,'Accueil agents',13,'#4d5650')
    d.rectangle((0,69,920,138),fill='#24252c'); t(12,83,'Exemple de projet',14)
    for x,s in [(277,'Montage vidéo'),(390,'Timeline'),(463,'Texte & audio')]: t(x,84,s,13,'#b7b9c0')
    t(578,84,'Illustration du script',13,'#00d5dd',True); d.line((578,108,725,108),fill='#00d5dd',width=2)
    t(12,116,'Brouillon d’illustration · repères estimés',12,'#a7a9b1')
    if empty:
        t(755,116,'Envoi indisponible',13,'#8a8b91')
    else:
        btn(752,109,152,'Envoyer…',True)
    d.rectangle((921,69,1279,819),fill='#1c1e24'); t(944,95,'PANNEAU LATÉRAL',15,'#a7a9b1',True)
    t(944,126,'Zone réservée au dock existant',14,'#a7a9b1')
    t(944,155,'(contenu non représenté)',14,'#a7a9b1')
    if empty:
        box(12,151,907,514,'#1c1e23','#34363d')
        t(32,177,'Aucun script préparé',22,b=True)
        t(32,220,'Commencez par un brouillon ou associez le script',15)
        t(32,243,'d’une composition existante.',15)
        t(32,277,'Les placements d’illustration restent liés au projet.',14,'#acafb7')
        btn(32,318,215,'Créer un brouillon ici',True)
        btn(259,318,235,'Associer une composition')
        t(32,368,'La timeline ne contient encore aucun passage.',14,'#acafb7')
    else:
        btn(12,150,112,'Script',True); btn(132,150,112,'Aperçu'); btn(252,150,112,'Détail')
        t(385,157,'Panneaux proposés · sélection conservée',13,'#a7a9b1')
        box(12,190,907,514,'#1c1e23','#34363d')
        t(29,205,'SCRIPT SOURCE',15,b=True); t(715,206,'3 passages · estimés',13,'#c7a75d')
        box(28,242,890,309,'#293842','#416976')
        t(42,252,'01   00:00 – 00:03',13,'#6ed6dc',True); t(42,276,'Les marchés chutent.',17)
        t(42,325,'02   00:03 – 00:07',13,'#a7a9b1',True); t(42,350,'Certaines entreprises continuent d’investir.',16)
        t(42,398,'03   00:07 – 00:11',13,'#a7a9b1',True); t(42,423,'Elles préparent l’avenir.',16)
        btn(29,467,160,'Modifier les passages'); btn(199,467,175,'Voir les candidats')
    box(12,525,907,804,'#1c1e23','#34363d')
    t(27,540,'TIMELINE D’ILLUSTRATION',15,b=True); t(270,542,'Indépendante · temps estimés',13,'#c7a75d')
    btn(725,534,79,'Ajuster'); btn(814,534,76,'Zoom +')
    for x,s in [(180,'00:00'),(372,'00:03'),(564,'00:06'),(756,'00:09')]:
        t(x,582,s,12,'#a7a9b1'); d.line((x,603,x,776),fill='#333944',width=1)
    for y,s in [(618,'Voix repère'),(659,'Passages'),(700,'Visuels'),(741,'À explorer')]: t(27,y+8,s,13,'#b8bac3')
    if not empty:
        box(180,618,885,647,'#343f46'); t(190,624,'Prise 1 · référence locale',12)
        box(180,659,370,688,'#35495a'); t(190,665,'01 · Marchés',12)
        box(374,659,626,688,'#35495a'); t(384,665,'02 · Investir',12)
        box(630,659,884,688,'#35495a'); t(640,665,'03 · Avenir',12)
        box(180,700,370,729,'#416276','#6db8c6'); t(190,706,'Graphique · idée',12)
        box(374,700,626,729,'#385950'); t(384,706,'Vidéo · candidate',12)
        box(630,741,884,770,'#55482e'); t(640,747,'À rechercher',12,'#f1d99b')
    else:
        t(180,674,'Créez un brouillon ou associez une composition.',13,'#a7a9b1')
    img.save(out/('04-compact-sans-script.png' if empty else '03-compact-script.png'))

render()
render(True)
print('Deux états compacts conceptuels générés.')
