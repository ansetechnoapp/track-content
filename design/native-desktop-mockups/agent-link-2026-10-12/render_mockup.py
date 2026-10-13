"""Deterministic proposal from native UI tokens, without modifying the baseline."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent
FONT = Path('C:/Windows/Fonts/segoeui.ttf')
BG, CARD, BORDER, FG, MUTED, ACCENT = '#0f1719', '#172124', '#34474c', '#e6eeee', '#829094', '#cdf075'
def render(width, height, dock):
    image = Image.new('RGB', (width, height), BG)
    d = ImageDraw.Draw(image)
    def text(x,y,s,size=13,color=FG): d.text((x,y),s,font=ImageFont.truetype(str(FONT),size),fill=color)
    def box(rect,fill=CARD,radius=6): d.rounded_rectangle(rect,radius,fill=fill,outline=BORDER)
    d.rectangle((0,0,width,39),fill=CARD); d.line((0,39,width,39),fill=BORDER)
    for x,s in [(14,'Fichier'),(84,'Modifier'),(164,'Affichage'),(247,'Aide')]: text(x,8,s)
    box((314,2,496,36),'#293519'); text(350,8,'Accueil agents',color=ACCENT)
    text(548,8,'Projets'); text(870,8,'Atelier natif',color=ACCENT)
    d.line((75,40,75,height),fill=BORDER)
    for y,s in [(142,'⌂'),(202,'▣'),(264,'↓'),(325,'▤'),(386,'◷'),(526,'⚙'),(586,'◎')]: text(27,y,s,20)
    text(100,47,'Espace de production des agents',24)
    text(100,87,'Prépare les plans, garde le contexte projet visible et retrouve chaque module de production.',13,MUTED)
    box((100,120,295,161),'#647c3c'); text(119,131,'Créer un plan agent',12)
    main_right = 755 if dock=='right' else width-24
    box((100,188,main_right,273)); text(116,201,'PROJET REQUIS',10,ACCENT)
    text(116,222,'Aucun projet importé ou sélectionné.',17)
    text(116,251,'Sélectionne un projet pour associer les plans et les résultats à son projectId.',12,MUTED)
    for x,s in [(100,'Projets'),(178,'Voir les exécutions'),(337,'Consulter les ressources Stickman'),(623,'Actualiser le suivi')]:
        box((x,297,x+(70 if x==100 else 145 if x==178 else 274 if x==337 else 130),335)); text(x+9,308,s,12)
    if dock=='right': x,y,w,h=781,40,width-781,height-40
    else: x,y,w,h=76,415,width-76,height-415
    d.rectangle((x,y,x+w,y+h),fill=BG); d.line((x,y,x,y+h),fill=BORDER); d.line((x,y,x+w,y),fill=BORDER)
    box((x+3,y+4,x+72,y+36)); text(x+13,y+12,'Accueil',12)
    box((x+80,y+4,x+159,y+36),'#293519'); text(x+96,y+12,'Agents',12,ACCENT)
    text(x+w-133,y+10,'+     □     ×',14)
    text(x+14,y+59,'Conversation avec les agents',20)
    text(x+14,y+91,'Les agents locaux peuvent lire cette fenêtre et vous répondre.',12,MUTED)
    text(x+14,y+117,'Fenêtre accessible aux agents',11,ACCENT)
    box((x+14,y+151,x+w-14,y+240)); text(x+26,y+163,'Vous · exemple synthétique',11,MUTED)
    text(x+26,y+188,'Trouve des plans de coupe pour cette scène.',13)
    text(x+w-80,y+215,'Copier',11)
    if dock=='right':
        box((x+14,y+253,x+w-14,y+342)); text(x+26,y+265,'Agent local · exemple synthétique',11,ACCENT)
        text(x+26,y+290,'Je prépare la recherche et j’afficherai les résultats ici.',13)
        text(x+w-80,y+317,'Copier',11)
    composer_y=y+h-138
    text(x+14,composer_y,'Votre demande',12)
    box((x+14,composer_y+26,x+w-14,composer_y+87)); text(x+25,composer_y+36,'Décrivez ce que vous voulez faire…',12,MUTED)
    box((x+14,composer_y+97,x+95,composer_y+126),'#293519'); text(x+26,composer_y+103,'Envoyer',12,ACCENT)
    text(x+112,composer_y+104,'Un agent en écoute reçoit votre demande.',11,MUTED)
    image.save(ROOT/f'proposal-{dock}-{width}x{height}.png')

render(1280,820,'right')
render(1280,820,'bottom')
