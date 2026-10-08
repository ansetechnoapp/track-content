#!/usr/bin/env python3
"""Generate deterministic, source-grounded SVG design mockups for the 2026 redesign."""
from html import escape
from pathlib import Path

ROOT = Path(__file__).resolve().parent
NATIVE = ROOT / "native"
WEB = ROOT / "web"
W, H = 1440, 900

PAGES = [
    ("home", "Accueil agents", "Accueil et pilotage", ["Créer un plan agent", "Projets et import", "Voir les exécutions", "Consulter les ressources stickman", "Actualiser le suivi"]),
    ("projects", "Projets", "Identité et contexte", ["Créer un projet", "Vérifier le projet", "Confirmer la création", "Ouvrir le dossier", "Activer"]),
    ("import", "Importer les projets", "Import vérifiable", ["Fichier SQLite", "Prévisualiser", "Confirmer l’import dans Desktop", "Effacer l’aperçu", "Export JSON", "Confirmer l’import navigateur", "Copier le reçu JSON"]),
    ("production", "Nouvelle production", "Planification éditoriale", ["Profil de production", "Projet", "Résultat attendu", "Sources nécessaires", "Construire et enregistrer le plan"]),
    ("history", "Opérations et résultats", "Suivi des opérations", ["Rechercher", "Filtrer", "Consulter le résultat", "Copier", "Ouvrir le fichier"]),
    ("sites", "Sites et médias", "Recherche de ressources", ["Rechercher des médias", "Télécharger", "Favoris", "Actualiser"]),
    ("tools", "Outils web", "Surface intégrée /tools", ["Terminal", "Actualiser", "Recharger"]),
    ("tools-recovery", "Récupération de la vue /tools", "Reprise protégée", ["Annuler", "Recréer la vue"]),
    ("tools-terminal", "Terminal", "Session locale persistante", ["Terminal", "Journal", "Ports", "Sortie", "Actualiser", "Copier le journal", "Copier le chemin", "Ouvrir dans le Bloc-notes"]),
    ("settings", "Paramètres", "Préférences locales", ["Clair", "Sombre", "Automatique", "Standard", "Compact", "Navigation textuelle à gauche", "Contexte inspecteur à droite", "Panneau latéral droit visible", "Panneau Terminal visible", "Réinitialiser la disposition", "Copier l’identifiant", "Ouvrir le dossier"]),
    ("reference", "Ressource Stickman", "Ressources locales", ["Stickman · test mouvement", "Stickman · modèle de scène", "Ouvrir", "Exporter"]),
    ("stickman-mocap", "Stickman · test mouvement", "Lecture et export", ["Lire", "Pause", "Recommencer", "Exporter"]),
    ("stickman-template", "Stickman · modèle de scène", "Modèle de scène", ["Prévisualiser", "Copier le chemin", "Ouvrir le dossier"]),
]

# title, mission, controls, primary, result summary. Labels are from the web catalog and Rust tool catalog.
MODULES = [
    ("speech", "Paroles et transcription", "Analyse", ["Vidéo du brouillon lié", "Sensibilité", "Conserver les segments ambigus", "Fusionner les silences courts", "Importer un rapport JSON", "Bornes · texte · décision"], "Analyser les paroles", "Segments relus · rapport JSON · plan Markdown"),
    ("captures", "Capture vidéo source", "Analyse", ["Vidéo du brouillon lié", "Mode de repères", "Intervalle 0,1–300 s", "Densité 4 / 6 / 9 captures"], "Créer les planches", "Planches JPEG · timeline · brief éditorial"),
    ("voice", "Nettoyage voix off", "Audio", ["Importer une prise locale", "Cadence", "Hum auto / off / 50 / 60 Hz", "Déclipping", "Voix · langue · profil", "Texte d’audition ≤ 1 500 caractères"], "Précontrôler le nettoyage", "WAV · sous-titres · rapport de traitement"),
    ("audio", "Pipeline audio Audacity", "Audio", ["Projet Audacity", "Piste audio", "Projet Studio exact", "Variante approuvée", "Transcription"], "Précontrôler l’écriture CapCut", "Prise · variantes · rapports · manifeste"),
    ("capcut", "Transitions CapCut", "CapCut", ["Brouillon CapCut lié", "Séquence à auditer", "Transitions détectées", "Rapport d’audit"], "Précontrôler", "Audit · décision · opérations"),
    ("reuse", "Convertir les légendes CapCut", "CapCut", ["Brouillon lié", "Légendes source", "Texte standard", "Rapport et sauvegarde"], "Précontrôler la conversion", "Copie CapCut séparée · rapport JSON"),
    ("comparison", "Assembler Vidéo A + Vidéo B", "Montage préparatoire", ["Vidéo A", "Vidéo B", "Ordre", "Paramètres de sortie"], "Précontrôler l’assemblage", "Aperçu · MP4 · rapport"),
    ("motion", "Motion", "Animation", ["Recette Motion", "Format de sortie", "Texte et éléments", "Aperçu"], "Précontrôler le rendu", "Composition · aperçu · fichiers"),
    ("dynamic-text", "Texte dynamique", "Animation", ["Texte", "Segments synchronisés", "Style", "Durée et format"], "Prévisualiser", "Séquences texte · rendu"),
    ("quiz-video", "Quiz vidéo", "Animation", ["Question", "Réponses", "Réponse correcte", "Durée · animation"], "Prévisualiser le quiz", "Vidéo quiz · rapport"),
    ("frame-animation", "Animation des captures CapCut", "CapCut", ["Captures du brouillon", "Séquence", "Animation", "Destination CapCut"], "Précontrôler", "MP4 · insertion dans la copie CapCut"),
    ("visual-variation", "Variations visuelles", "Rendu", ["Médias sélectionnés", "Miroir horizontal", "Filtres MP4", "Destination"], "Précontrôler les variantes", "Variantes locales · rapport"),
    ("compilation", "Compilation rapide", "Montage préparatoire", ["Plans source", "Template réutilisable", "Ordre des plans", "Paramètres de sortie"], "Construire le plan", "Aperçu · compilation · opérations"),
    ("hyperframes", "HyperFrames", "Animation", ["Composition HTML locale", "Scène", "Média", "Vérification"], "Contrôler la composition", "Rapport · aperçu vidéo"),
    ("vectorize", "Vectoriser une illustration", "Illustration", ["Image source", "Réglages de vectorisation", "Groupes SVG", "Animation 5 s"], "Précontrôler la vectorisation", "SVG groupé · animation · MP4"),
    ("scripts", "Scripts agents", "Agents", ["Tâches", "Workflows", "Templates", "État d’exécution"], "Actualiser les tâches", "Runs locaux · journaux · résultats"),
    ("dossiers", "Dossiers et prompts", "Projets", ["Plan de production", "Tâches", "Prompts", "Notes"], "Enregistrer les notes", "Plan · prompts copiables · retours"),
    ("media", "Classification des médias", "Analyse", ["Médias du projet", "Origine", "Traitements", "Résumé calculé"], "Actualiser les médias", "Classification · provenance par média"),
    ("motion-hyperframes", "Motion HyperFrames", "Animation", ["Recette Motion", "Rendu HyperFrames local", "Format de sortie", "Aperçu"], "Précontrôler le rendu", "Composition · aperçu · fichiers"),
]

WEB_TOOLS = [
    ("speech", "Paroles et transcription", "Analyser la parole du brouillon"),
    ("captures", "Capture vidéo source", "Importer et documenter une source"),
    ("voice", "Nettoyage voix off", "Préparer une narration claire"),
    ("audio", "Pipeline audio Audacity", "Prises Audacity → variantes → CapCut"),
    ("capcut", "Transitions CapCut", "Auditer et appliquer les transitions"),
    ("reuse", "Convertir les légendes CapCut", "Créer une copie avec des textes standards"),
    ("comparison", "Assembler Vidéo A + Vidéo B", "Préparer un montage à partir de deux vidéos"),
    ("motion", "Motion", "Créer des séquences et overlays animés"),
    ("motion-hyperframes", "Motion HyperFrames", "Rendu HyperFrames local"),
    ("dynamic-text", "Texte dynamique", "Créer des textes synchronisés et animés"),
    ("quiz-video", "Quiz vidéo", "Créer un quiz spécifique et animé"),
    ("frame-animation", "Animation des captures CapCut", "Capturer les plans, créer un MP4 et l’insérer"),
    ("visual-variation", "Variations visuelles", "Miroir horizontal surveillé et filtres MP4"),
    ("compilation", "Compilation rapide", "Assembler plusieurs plans avec un template réutilisable"),
    ("hyperframes", "HyperFrames", "Créer et contrôler une composition HTML vidéo locale"),
    ("vectorize", "Vectoriser une illustration", "Image plate → SVG groupé → animation 5 s → MP4"),
    ("scripts", "Scripts agents", "Tâches, workflows et templates exécutés localement"),
    ("dossiers", "Dossiers et prompts", "Lire le plan, copier les prompts et noter tes retours"),
    ("media", "Classification des médias", "Origine par média, traitements et résumé calculé"),
]

def esc(s):
    return escape(str(s), quote=True)

def rect(x, y, w, h, fill, rx=0, stroke="none", sw=1):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"/>'

def txt(x, y, value, size=13, fill="#1E2823", weight=400, family="Segoe UI, Arial, sans-serif"):
    return f'<text x="{x}" y="{y}" font-family="{family}" font-size="{size}" font-weight="{weight}" fill="{fill}">{esc(value)}</text>'

def line(x1, y1, x2, y2, color="#DEE2D8", sw=1):
    return f'<path d="M{x1} {y1}H{x2}" fill="none" stroke="{color}" stroke-width="{sw}"/>'

def svg_start(title, surface="native"):
    bg = "#F3F2EC" if surface == "native" else "#F4F6F6"
    return [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">', rect(0,0,W,H,bg), '<defs><filter id="shadow" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="4" stdDeviation="7" flood-color="#23312A" flood-opacity=".08"/></filter></defs>', f'<title>{esc(title)}</title>']

def native_shell(title, eyebrow, selected="Accueil agents"):
    s = svg_start(title)
    rail_selected = {"Accueil agents":"Accueil agents","Projets":"Projets","Projets et import":"Projets","Paramètres":"Paramètres"}.get(selected)
    s += [rect(0,0,64,H,"#14211B"), rect(64,0,184,H,"#1D2A24"), rect(64,0,184,91,"#223129"), txt(78,32,"TRACK CONTENT",11,"#A5C6B1",700), txt(78,57,"ATELIER LOCAL",9,"#E9F0E9",600), line(74,76,238,"#405047")]
    rail = [("⌂","Accueil agents"),("▧","Projets"),("⚙","Paramètres")]
    for i,(icon,label) in enumerate(rail):
        y=139+i*72
        active=label==rail_selected
        if active:s.append(rect(4,y-28,56,58,"#2D4739",8))
        s += [txt(24,y-2,icon,18,"#D8E6DA" if active else "#A8B7AB",650),txt(8,y+17,label,8,"#E5F0E8" if active else "#AAB8AE",600 if active else 400)]
    s += [line(9,355,55,"#405047"),txt(18,380,"TC",10,"#A5C6B1",700),txt(31,365,"TRAVAIL",7,"#8FA79A",600)]
    work_links=[("▱","Projets et import"),("⇩","Importer les projets"),("▤","Nouvelle production"),("◷","Opérations et résultats"),("◎","Sites et médias"),("▣","Outils web")]
    work_active={"Projets":"Projets et import"}.get(selected,selected)
    for i,(icon,label) in enumerate(work_links):
        y=411+i*43;active=label==work_active
        s.append(f'<g role="button" aria-label="{esc(label)}"><title>{esc(label)}</title>')
        if active:s.append(rect(4,y-23,56,39,"#2D4739",7))
        s += [txt(24,y,icon,16,"#E2EEE4" if active else "#AAB9AE",650),txt(6,y+13,label,6,"#D8E7DA" if active else "#91A196",500)]
        s.append('</g>')
    s += [txt(74,111,"MODULES  ·  /TOOLS",8,"#8FA79A",700),rect(69,122,169,28,"#23312A",6,"#3D4C43"),txt(77,141,"⌕  Rechercher un module ou une ressource…",7,"#9EAEA4"),txt(74,165,"18 modules · 2 ressources",8,"#A5B1A9")]
    module_groups=[
        ("ANALYSER",["Capture vidéo source","Paroles et transcription","Classification des médias"]),
        ("AUDIO",["Nettoyage voix off","Pipeline audio Audacity"]),
        ("CAPCUT",["Transitions CapCut","Convertir les légendes CapCut","Animation des captures CapCut"]),
        ("ANIMATION ET RENDU",["Motion","Texte dynamique","Quiz vidéo","Variations visuelles","HyperFrames"]),
        ("ASSEMBLAGE ET ILLUSTRATION",["Assembler Vidéo A + Vidéo B","Compilation rapide","Vectoriser une illustration"]),
        ("AGENTS ET PROJETS",["Scripts agents","Dossiers et prompts"]),
    ]
    y=191
    for group,labels in module_groups:
        s.append(txt(74,y,group,7,"#8FA79A",700));y+=17
        for label in labels:
            if label==selected:s.append(rect(69,y-12,169,17,"#2D4739",4))
            s.append(txt(79,y,label,8,"#F1F4EF" if label==selected else "#C7D1CB",600 if label==selected else 400));y+=20
        y+=7
    s.append(txt(74,y,"RESSOURCES STICKMAN",7,"#8FA79A",700));y+=17
    for label in ["Stickman · test mouvement","Stickman · modèle de scène"]:
        if label==selected:s.append(rect(69,y-12,169,17,"#2D4739",4))
        s.append(txt(79,y,label,8,"#F1F4EF" if label==selected else "#C7D1CB",600 if label==selected else 400));y+=20
    s += [line(74,845,238,"#3D4C43"), txt(74,866,"Project ID  ·  aucun",8,"#A5B1A9")]
    # The menu and three shared workspace tabs remain in the native shell.
    s += [rect(248,0,1192,70,"#FCFCF9"), line(248,70,1440,"#E3E5DE"), txt(266,21,"Fichier    Modifier    Affichage    Aide",9,"#536057"),rect(481,5,96,25,"#E6EFE8",6,"#DDE4DC"),txt(491,22,"Atelier natif",9,"#2E4F3C",600),txt(587,22,"Outils web",9,"#637168",500),txt(669,22,"▣   ▤   ◫",12,"#536057",500),txt(755,22,"Panneau bas",8,"#536057"),txt(837,22,">_ Terminal",8,"#536057",600),rect(935,5,482,25,"#F2F4EF",7,"#E1E5DE"),txt(949,22,"Projet actif   ·   Aucun projet actif",9,"#4D5B52",500)]
    first_tab = selected if selected not in ("Projets","Nouvelle production") else "Accueil agents"
    tabs=[first_tab,"Projets","Nouvelle production"]
    for i,label in enumerate(tabs):
        x=267+i*163;active=selected==label
        s += [rect(x,34,156,30,"#E6EFE8" if active else "#F7F8F4",6,"#DDE4DC"),txt(x+11,53,label,9,"#2E4F3C" if active else "#637168",600 if active else 450),txt(x+140,53,"×",9,"#758178")]
    # Compact application canvas and persistent context inspector.
    # Canvas and inspector rail.
    s += [rect(262,78,838,798,"#FCFCF9",14,"#E5E6DE"), rect(1116,78,308,798,"#F9FAF6",14,"#E5E6DE")]
    s += [txt(288,112,eyebrow.upper(),10,"#66816D",700), txt(288,152,title,29,"#1B2821",650)]
    s += [rect(1290,94,104,24,"#EEF2EA",12), txt(1303,110,"MAQUETTE",9,"#59715F",700), txt(288,175,"État de démonstration · données synthétiques signalées",11,"#7D8980")]
    return s

def card(s, x,y,w,h, title, eyebrow=None, fill="#FFFFFF"):
    s.append(rect(x,y,w,h,fill,10,"#E5E8DF"))
    if eyebrow: s.append(txt(x+16,y+21,eyebrow.upper(),9,"#708878",700))
    s.append(txt(x+16,y+(45 if eyebrow else 28),title,14,"#26332B",600))

def field(s,x,y,w,label,value="",kind="input"):
    s.append(txt(x,y,label,11,"#65736A",600))
    h=47 if kind=="textarea" else 38
    s.append(rect(x,y+9,w,h,"#F8F9F5",7,"#DDE2D9"))
    if value: s.append(txt(x+12,y+33,value,11,"#88938B"))
    return y+h+22

def button(s,x,y,label,primary=False,w=None):
    w = w or max(112, 22+len(label)*7)
    fill="#244B38" if primary else "#FFFFFF"
    stroke="#244B38" if primary else "#DCE2D9"
    color="#FFFFFF" if primary else "#3D5044"
    s.extend([rect(x,y,w,38,fill,7,stroke),txt(x+14,y+24,label,11,color,650)])
    return w

def pill(s,x,y,label,active=False):
    w=max(74, len(label)*6+24)
    s.extend([rect(x,y,w,27,"#E4ECE5" if active else "#FFFFFF",13,"#DDE3DA"),txt(x+12,y+18,label,10,"#43564A" if active else "#69776E",600 if active else 450)])

def waveform(s,x,y,w,h,color="#6E9B7B"):
    mid=y+h/2
    s.append(rect(x,mid,w,1,"#DDE5DE"))
    for i in range(9):
        tx=x+i*(w/8)
        s.append(rect(tx,mid-5 if i%2==0 else mid-3,1,10 if i%2==0 else 6,"#C5D1C8"))

def blank_preview(s,x,y,w,h,label,detail):
    s.extend([rect(x,y,w,h,"#E8EDE7",10,"#DDE3DB"),txt(x+w/2-90,y+h/2-4,label,15,"#64756A",600),txt(x+w/2-110,y+h/2+21,detail,10,"#87938A")])

def module_action_bar(s, x, y, lead, primary):
    s += [txt(x,y+14,lead,11,"#78847C")]
    button(s,x,y+27,"Précontrôler",False,118)
    button(s,x+132,y+27,primary,True,max(145,len(primary)*7+26))

def inspector(s, title="Contexte"):
    s.extend([txt(1140,117,title,16,"#25332B",650),line(1140,132,1400,"#E1E4DC"),txt(1140,160,"PROJET ACTIF",9,"#748379",700),txt(1140,184,"Aucun projet actif",13,"#4B5A50",600),txt(1140,210,"projectId  ·  aucun",10,"#849087"),txt(1140,233,"draftId  ·  aucune liaison",10,"#849087"),line(1140,251,1400,"#E1E4DC"),txt(1140,278,"ÉTAT",9,"#748379",700),rect(1140,291,8,8,"#B88743",4),txt(1157,300,"En attente de contexte",11,"#59675D"),line(1140,321,1400,"#E1E4DC"),txt(1140,348,"RACCOURCIS",9,"#748379",700),txt(1140,375,"Ctrl + J   Terminal",11,"#59675D"),txt(1140,400,"Contexte local vérifiable",10,"#879289"),line(1140,424,1400,"#E1E4DC"),txt(1140,453,"ACTIVITÉ",9,"#748379",700),txt(1140,478,"Aucune activité récente",11,"#59675D"),txt(1140,501,"Les états réels apparaîtront ici.",10,"#879289")])

def render_native_page(page):
    key,title,eyebrow,actions = page
    s=native_shell(title,eyebrow,selected=title)
    inspector(s)
    if key=="home":
        s += [txt(288,222,"Un espace de production pour préparer, exécuter et retrouver le travail.",13,"#58665D")]
        card(s,288,247,786,157,"LE PROCHAIN PAS","VOTRE ESPACE")
        s += [txt(308,307,"Choisir un projet avant de lancer une opération.",17,"#1D2B23",600), txt(308,334,"Les résultats seront rattachés au projectId et consultables dans les opérations.",11,"#77837A")]
        button(s,308,348,"Projets et import",True,158); button(s,478,348,"Créer un plan agent",False,176)
        card(s,288,424,380,176,"PLANS ET TÂCHES","PILOTAGE AGENT")
        s += [txt(306,504,"Aucun plan de production",13,"#435248",600),txt(306,530,"Prépare un plan à partir d’un profil éditorial.",11,"#7A867D")];button(s,306,545,"Nouvelle production",False,160)
        card(s,684,424,390,176,"EXÉCUTIONS","ACTIVITÉ LOCALE")
        s += [txt(702,504,"Aucune exécution de script récente",13,"#435248",600),txt(702,530,"Les opérations et leurs résultats apparaîtront ici.",11,"#7A867D")];button(s,702,545,"Voir les exécutions",False,162)
        card(s,288,621,786,219,"VALIDATIONS À REPRENDRE","SUIVI")
        s += [txt(308,700,"Rien à reprendre",14,"#435248",600),txt(308,726,"Les validations bloquantes et les erreurs documentées seront regroupées dans cette vue.",11,"#7A867D"),rect(308,754,746,1,"#E5E8DF"),txt(308,788,"Sites et médias",12,"#435248",600),txt(308,810,"Rechercher et télécharger des ressources avec les services connectés.",11,"#7A867D")]
    elif key=="projects":
        s += [txt(288,217,"Le registre commun reste la source d’identité des projets.",12,"#65736A")]
        button(s,288,239,"＋  Créer un projet",True,178);field(s,482,239,355,"Rechercher un projet", "Titre ou projectId")
        card(s,288,323,786,178,"PROJETS ACTIFS","REGISTRE CANONIQUE")
        s += [txt(308,396,"Aucun projet actif dans le registre local.",14,"#46564B",600),txt(308,424,"La synchronisation avec Studio/D1 et CapCut doit être vérifiée avant d’annoncer une liaison.",11,"#7A867D")]
        card(s,288,520,786,198,"PROJETS ARCHIVÉS","CONSULTATION")
        s += [txt(308,591,"Aucun projet archivé.",13,"#46564B",600),txt(308,619,"Les archives restent distinctes des projets actifs.",11,"#7A867D")]
    elif key=="import":
        s += [txt(288,214,"Prévisualisez une source, vérifiez son empreinte puis confirmez l’import.",12,"#65736A")]
        card(s,288,238,786,242,"BASE D1","LECTURE SEULE AVANT CONFIRMATION")
        field(s,308,290,736,"Fichier SQLite · chemin vers la base locale Wrangler")
        button(s,308,381,"Prévisualiser",True,130)
        s += [txt(308,440,"L’aperçu montre projets, révisions, liaisons et conflits avant toute copie.",11,"#7A867D")]
        card(s,288,499,786,257,"EXPORT NAVIGATEUR","LOCALSTORAGE / INDEXEDDB")
        field(s,308,554,736,"Export JSON · track-content-browser-export-….json")
        button(s,308,645,"Prévisualiser",False,130)
        s += [txt(308,705,"L’archive source n’est pas supprimée; la confirmation revalide l’empreinte.",11,"#7A867D")]
    elif key=="production":
        s += [txt(288,213,"Le plan est préparé à partir d’un profil, d’un résultat attendu et de sources explicites.",12,"#65736A")]
        card(s,288,236,786,124,"PROFIL ÉDITORIAL","1  ·  CADRER")
        field(s,308,281,736,"Profil de production", "Choisir un profil du catalogue")
        card(s,288,373,786,136,"PROJET","2  ·  NOMMER")
        field(s,308,417,736,"Projet", "Titre du projet")
        card(s,288,525,786,133,"RÉSULTAT ATTENDU","3  ·  BRIEFER")
        field(s,308,569,736,"Résultat attendu", "Décris ce que le public doit apprendre, comprendre ou voir.","textarea")
        card(s,288,677,786,151,"SOURCES NÉCESSAIRES","4  ·  FOURNIR")
        s += [txt(308,743,"Les sources et leur caractère obligatoire dépendent du profil choisi.",11,"#7A867D")];button(s,838,780,"Construire et enregistrer le plan",True,214)
    elif key=="history":
        s += [txt(288,216,"Retrouver une opération puis ouvrir son reçu et les artefacts associés.",12,"#65736A")]
        field(s,288,239,448,"Rechercher dans les opérations", "Module, statut, projectId ou nom de fichier")
        button(s,754,248,"Filtres",False,104);button(s,872,248,"Actualiser",False,112)
        card(s,288,321,786,115,"FILTRES","PROJET · MODULE · STATUT · DATE")
        s += [txt(308,402,"Aucune opération à afficher pour ce contexte.",13,"#46564B",600)]
        card(s,288,457,786,246,"DÉTAIL DE L’OPÉRATION","REÇU ET RÉSULTAT")
        s += [txt(308,538,"Sélectionnez une opération dans la liste.",13,"#46564B",600),txt(308,565,"Le statut et les erreurs restent distincts des fichiers produits.",11,"#7A867D"),rect(308,597,746,1,"#E5E8DF"),txt(308,627,"Artefacts associés",11,"#748379",700),txt(308,656,"Aucun artefact sélectionné",11,"#879289")]
    elif key=="sites":
        # Embedded browser owns the dominant surface; controls remain alongside it.
        s += [txt(288,213,"Explorer des sites et trouver des médias pour le projet actif.",12,"#65736A")]
        s += [rect(288,239,500,586,"#FFFFFF",9,"#DDE3DB"),rect(288,239,500,42,"#EEF1EC",9),txt(306,265,"‹    ›      Actualiser",11,"#5E6D62"),rect(402,247,365,26,"#FFFFFF",6,"#DDE2D9"),txt(414,265,"Adresse du site",10,"#89938B"),txt(464,504,"Navigateur intégré",20,"#59685E",600),txt(407,535,"La page ouverte et son état apparaissent ici.",11,"#7D8980")]
        card(s,808,239,266,586,"SITES ET MÉDIAS","OUTILS DE RECHERCHE")
        field(s,824,292,234,"Fournisseur", "Pexels / Pixabay")
        field(s,824,365,234,"Rechercher des médias", "Saisir une requête")
        button(s,824,447,"Rechercher",True,120)
        s += [line(824,511,1058,"#E5E8DF"),txt(824,541,"RÉSULTATS",9,"#748379",700),txt(824,574,"Aucun résultat chargé",12,"#59675D"),txt(824,599,"Les résultats réels apparaîtront ici.",10,"#879289")]
        button(s,824,744,"Favoris",False,100)
    elif key=="tools":
        s += [txt(288,214,"Surface web intégrée · navigation dédiée, terminal persistant et état de chargement.",12,"#65736A")]
        s += [rect(288,240,786,585,"#FFFFFF",8,"#DDE2D9"),rect(288,240,786,46,"#EEF1EC",8),txt(308,269,"/tools",12,"#415347",600),txt(943,269,"Actualiser",11,"#59675D"),txt(509,485,"Outils web",22,"#3B4B40",600),txt(413,520,"La surface /tools est chargée dans cette zone.",12,"#7D8980")]
        s += [rect(288,785,786,30,"#E9EEE8",6),txt(304,805,"État de navigation : prêt · Terminal disponible via Ctrl + J",10,"#53645A")]
    elif key=="tools-recovery":
        s += [rect(288,225,786,550,"#EDF0EC",10,"#E0E5DE"),rect(391,379,580,157,"#FFFFFF",9,"#DEE4DC"),txt(416,420,"Réessayer le chargement de /tools ?",18,"#34463B",600),txt(416,450,"Le document /tools n’a pas confirmé la fin de son chargement.",11,"#64736A"),txt(416,470,"Recréer la vue conserve le profil Tools et les données persistées.",10,"#7A8780"),txt(416,489,"Les changements restés uniquement en mémoire peuvent être perdus.",10,"#7A8780")]
        button(s,416,499,"Annuler",False,86);button(s,513,499,"Recréer la vue",True,126)
    elif key=="tools-terminal":
        s += [txt(288,212,"Terminal local persistant · panneau ancré à droite ou en bas.",12,"#65736A"),rect(288,242,786,521,"#121A18",10),txt(308,279,"TERMINAL  ·  JOURNAL  ·  PORTS  ·  SORTIE",10,"#9DB4A4",700),txt(308,325,"C:\\workspace\\track_content>",12,"#8ED0A4",600),txt(308,354,"Aucune commande saisie",11,"#C4D0C7"),rect(308,710,746,30,"#1B2722",5,"#324138"),txt(322,730,"Saisir une commande…",10,"#84958B")]
        button(s,288,782,"Actualiser",False,102);button(s,403,782,"Copier le journal",False,144);button(s,559,782,"Ouvrir dans le Bloc-notes",False,196)
    elif key=="settings":
        s += [txt(288,214,"Réglages locaux de thème, densité et disposition des panneaux.",12,"#65736A")]
        card(s,288,238,786,117,"APPARENCE","THÈME DE L’APPLICATION")
        for i,label in enumerate(["Clair","Sombre","Automatique"]):
            x=308+i*158;s.append(rect(x,295,144,39,"#E7EEE7" if i==0 else "#FFFFFF",7,"#DDE2D9"));s.append(txt(x+18,320,label,11,"#43564A",600))
        card(s,288,373,786,101,"DENSITÉ","DENSITÉ DE L’INTERFACE")
        for i,label in enumerate(["Standard","Compact"]):
            x=308+i*165;s.append(rect(x,422,151,36,"#E7EEE7" if i==0 else "#FFFFFF",7,"#DDE2D9"));s.append(txt(x+17,445,label,11,"#43564A",600))
        card(s,288,492,786,301,"DISPOSITION","PANNEAUX ET TERMINAL")
        for i,label in enumerate(["Navigation textuelle à gauche","Contexte inspecteur à droite","Panneau latéral droit visible","Panneau Terminal visible"]):
            y=551+i*38;s += [rect(309,y-12,17,17,"#315640",4),txt(313,y,"✓",11,"#FFFFFF",700),txt(338,y,label,12,"#49574E")]
        s += [txt(308,723,"Position du terminal",11,"#65736A",600),txt(462,723,"En bas    À droite",11,"#43564A",600)];button(s,308,746,"Réinitialiser la disposition",False,197)
    elif key=="reference":
        s += [txt(288,215,"Ressources Stickman locales et parcours associés.",12,"#65736A")]
        for i,(name,detail) in enumerate([("Stickman · test mouvement","Importer, lire et exporter un test de mouvement."),("Stickman · modèle de scène","Consulter un modèle de scène et ses ressources locales.")]):
            y=247+i*188;card(s,288,y,786,165,"RESSOURCE 0"+str(i+1),"STICKMAN")
            s += [txt(308,y+77,name,17,"#27352C",600),txt(308,y+102,detail,11,"#7A867D")];button(s,308,y+117,"Ouvrir",False,104)
    elif key=="stickman-mocap":
        s += [txt(288,215,"Lire le mouvement puis exporter le résultat local.",12,"#65736A")]
        s += [rect(288,241,786,365,"#E8EBE4",10,"#DDE2D9"),txt(551,422,"Aperçu du mouvement",20,"#758177",600),txt(503,452,"Aucun média de démonstration inclus",11,"#879289")]
        button(s,308,626,"Lire",True,86);button(s,407,626,"Pause",False,93);button(s,514,626,"Recommencer",False,132);button(s,665,626,"Exporter",False,105)
        card(s,288,697,786,124,"EXPORT","CHEMIN LOCAL")
        s += [txt(308,777,"Le format et la destination suivent les réglages de la ressource.",11,"#7A867D")]
    elif key=="stickman-template":
        s += [txt(288,215,"Prévisualiser le modèle de scène et ses fichiers locaux.",12,"#65736A")]
        s += [rect(288,242,465,407,"#E8EBE4",10,"#DDE2D9"),txt(382,449,"Prévisualisation de scène",17,"#758177",600),txt(393,477,"Aucun aperçu de démonstration",11,"#879289")]
        card(s,776,242,298,407,"MODÈLE","RESSOURCE LOCALE")
        s += [txt(796,331,"Fichiers et métadonnées",13,"#46564B",600),txt(796,360,"Chargés à partir de la ressource sélectionnée.",11,"#7A867D")];button(s,796,554,"Copier le chemin",False,145);button(s,796,602,"Ouvrir le dossier",False,148)
    s.append('</svg>')
    bad = [(i, type(value).__name__, value) for i, value in enumerate(s) if not isinstance(value, str)]
    if bad:
        raise TypeError(f"Non-SVG value(s): {bad}")
    return '\n'.join(s)

def render_native_module(module):
    key,title,mission,controls,primary,result = module
    s=native_shell(title,"Module de production · "+mission,selected=title)
    inspector(s,"Contexte du module")
    s += [txt(288,211,"ESPACE DE TRAVAIL",9,"#66816D",700),txt(288,239,""+mission+"  ·  projet et draftId explicites",12,"#65736A")]

    if key == "speech":
        card(s,288,258,786,109,"SOURCE CAPCUT LIÉE","SÉLECTION EXPLICITE")
        s += [txt(308,327,"Vidéos du projet CapCut lié · 0",12,"#46564B",600),txt(694,327,"Aucune vidéo chargée",10,"#879289")]
        button(s,308,334,"Actualiser les vidéos CapCut liées",False,218)
        card(s,288,384,244,216,"RÉVISION","SEGMENTS")
        s += [txt(306,467,"Aucun segment à relire",12,"#536258",600),txt(306,493,"Importez une analyse JSON ou lancez une analyse locale.",10,"#879289")]
        card(s,548,384,526,216,"PAROLES ET TRANSCRIPTION","SENSIBILITÉ")
        pill(s,568,430,"Prudent");pill(s,650,430,"Normal",True);pill(s,728,430,"Agressif")
        for i,label in enumerate(["Conserver les segments ambigus","Fusionner les silences courts"]):
            y=483+i*34;s += [rect(570,y-11,15,15,"#315640",3),txt(574,y,"✓",10,"#FFFFFF",700),txt(596,y,label,11,"#536258")]
        card(s,288,619,786,211,"PRÉCONTRÔLE ET RÉSULTAT","ANALYSE LOCALE")
        s += [txt(308,696,"Aucun média sélectionné",13,"#536258",600),txt(308,722,"Le brouillon source reste vérifié et intact; l’écriture vise une copie séparée.",10,"#879289")]
        button(s,308,758,"Précontrôler l’analyse",False,166);button(s,488,758,"Préparer le lancement de l’analyse",True,228);button(s,728,758,"Importer une analyse JSON…",False,198)
    elif key == "captures":
        blank_preview(s,288,258,492,324,"Aperçu des captures","Aucune source vidéo sélectionnée")
        card(s,798,258,276,324,"CAPTURE VIDÉO SOURCE","RÉGLAGES")
        s += [txt(818,334,"Mode de repères",11,"#536258",600)];pill(s,818,349,"Réguliers",True);pill(s,907,349,"Changements de scène")
        field(s,818,406,228,"Intervalle (s)","0,1–300 · pas de 0,5")
        s += [txt(818,485,"Densité par planche",11,"#536258",600)];pill(s,818,500,"4",True);pill(s,896,500,"6");pill(s,974,500,"9")
        card(s,288,599,786,231,"PLANCHES ET BRIEF","RÉSULTAT DE L’EXTRACTION")
        s += [txt(308,680,"Aucune planche créée",13,"#536258",600),txt(308,707,"Les captures JPEG, la timeline et le brief éditorial seront liés au projet.",10,"#879289")]
        button(s,308,758,"Créer les planches",True,145);button(s,468,758,"Copier le brief et la timeline",False,212)
    elif key in ("voice","audio"):
        card(s,288,258,252,312,"SOURCE","PRÉPARER")
        if key=="voice":
            s += [txt(308,337,"Importer une prise locale",13,"#46564B",600),txt(308,366,"Nettoyage autonome ou narration après audition.",10,"#879289")]
            for i,label in enumerate(["Cadence normale / calme / rapide","Hum auto / off / 50 / 60 Hz","Déclipping"]):
                y=422+i*38;s += [txt(308,y,label,10,"#536258"),rect(308,y+8,210,22,"#F7F8F4",5,"#DEE3DA")]
        else:
            s += [txt(308,337,"Projet Audacity détecté",13,"#46564B",600),txt(308,366,"Piste sélectionnée et projet lié.",10,"#879289")]
            button(s,308,402,"Actualiser les projets et pistes",False,212)
            s += [txt(308,466,"Variante approuvée",11,"#536258",600),txt(308,488,"La décision reste séparée de la transcription.",10,"#879289")]
        card(s,556,258,518,312,"ÉCOUTE ET COMPARAISON","RÉSULTATS LOCAUX")
        blank_preview(s,576,309,478,108,"Aperçu audio","Aucune piste chargée")
        waveform(s,590,429,450,66)
        s += [txt(576,523,"Prévisualisation disponible après sélection de la source.",10,"#879289")]
        card(s,288,591,786,239,"RÉGLAGES ET VALIDATION","CONTRÔLE AVANT PUBLICATION")
        if key=="voice":
            s += [txt(308,670,"Voix · langue · profil",12,"#46564B",600),txt(308,697,"L’audition courte doit être confirmée avant la narration complète.",10,"#879289"),txt(308,729,"Import WAV · nettoyage · rapport",11,"#536258")]
            button(s,308,766,"Précontrôler Edge TTS",False,158);button(s,478,766,"Générer une audition",True,164)
        else:
            s += [txt(308,670,"Projet Studio exact · draftId CapCut actuellement lié",12,"#46564B",600),txt(308,697,"L’écriture dans CapCut exige une variante approuvée et une confirmation Desktop.",10,"#879289")]
            button(s,308,766,"Précontrôler la variante",False,175);button(s,496,766,"Écrire la variante approuvée dans CapCut",True,255)
    elif key in ("capcut","reuse","frame-animation"):
        s += [txt(288,264,"Le brouillon source reste intact. Toute écriture vise une copie vérifiée.",11,"#66756C")]
        card(s,288,292,374,249,"SOURCE","BROUILLON LIÉ")
        blank_preview(s,306,343,338,117,"Source CapCut","Sélectionnez un média du brouillon lié")
        s += [txt(306,484,"draftId  ·  aucune liaison",10,"#879289"),txt(306,509,"Aucune modification de la source",10,"#627269",600)]
        card(s,680,292,394,249,"COPIE DE TRAVAIL","DESTINATION CONTRÔLÉE")
        blank_preview(s,698,343,358,117,"Aperçu de la copie","Aucune copie créée")
        s += [txt(698,484,"Titre Studio exact requis",10,"#627269",600),txt(698,509,"Sauvegarde et empreinte vérifiées",10,"#879289")]
        card(s,288,562,786,268,"REVUE ET CONFIRMATION","ACTIONS DU MODULE")
        s += [txt(308,638,title,13,"#46564B",600),txt(308,665,result,11,"#758178"),txt(308,698,"La confirmation Desktop et le précontrôle précèdent toute écriture.",10,"#879289")]
        button(s,308,752,"Précontrôler",False,122);button(s,444,752,primary,True,max(148,len(primary)*7+25))
    elif key == "comparison":
        card(s,288,258,378,332,"VIDÉO A","SOURCE 1")
        blank_preview(s,306,312,342,190,"Aucune vidéo A sélectionnée","Choisir une source locale")
        field(s,306,520,342,"Vidéo A")
        card(s,684,258,390,332,"VIDÉO B","SOURCE 2")
        blank_preview(s,702,312,354,190,"Aucune vidéo B sélectionnée","Choisir une source locale")
        field(s,702,520,354,"Vidéo B")
        card(s,288,611,786,219,"ASSEMBLAGE","SORTIE ET PRÉCONTRÔLE")
        s += [txt(308,689,"Préparez les sources et l’ordre avant de construire le plan.",12,"#536258"),txt(308,716,"L’aperçu ne modifie aucun brouillon CapCut.",10,"#879289")]
        button(s,308,760,"Précontrôler",False,124);button(s,445,760,primary,True,190)
    elif key in ("motion","dynamic-text","quiz-video"):
        blank_preview(s,288,258,492,338,"Aperçu de la composition","Aucun rendu de démonstration")
        card(s,798,258,276,338,"STRUCTURE","ÉDITEUR DU MODULE")
        if key=="motion":
            s += [txt(818,335,"Séquences",11,"#536258",600),txt(818,370,"Aucune séquence sélectionnée",10,"#879289"),line(818,391,1054,"#E5E8DF"),txt(818,423,"Overlays",11,"#536258",600),txt(818,458,"Aucun overlay ajouté",10,"#879289")]
        elif key=="dynamic-text":
            field(s,818,321,236,"Texte synchronisé")
            s += [txt(818,401,"Segments",11,"#536258",600),txt(818,429,"Synchronisation à relire",10,"#879289"),line(818,451,1054,"#E5E8DF"),txt(818,480,"Style et animation",11,"#536258",600)]
        else:
            field(s,818,321,236,"Question")
            field(s,818,382,236,"Réponses")
            s += [txt(818,479,"Réponse correcte",11,"#536258",600),txt(818,507,"Durée et animation",10,"#879289")]
        card(s,288,617,786,213,"SORTIE ET PRÉCONTRÔLE","RENDU LOCAL")
        s += [txt(308,696,"Aucune sortie générée",13,"#536258",600),txt(308,723,result,10,"#879289")]
        button(s,308,766,"Précontrôler",False,120);button(s,444,766,primary,True,max(145,len(primary)*7+25))
    elif key in ("visual-variation","compilation"):
        card(s,288,258,786,115,"SOURCES","SÉLECTION ET ORDRE")
        for i,label in enumerate(controls[:4]):
            x=308+(i%2)*374;y=318+(i//2)*37;s += [txt(x,y,label,11,"#526157",550),rect(x,y+7,344,23,"#F8F9F5",5,"#DEE3DA"),txt(x+9,y+23,"Aucun média sélectionné",9,"#909A92")]
        card(s,288,390,786,207,"VARIANTES / PLANS","PRÉVISUALISATION")
        for i in range(3):
            x=308+i*244;blank_preview(s,x,445,222,112,"Aperçu "+str(i+1),"Pas encore généré")
        card(s,288,613,786,217,"PUBLICATION","PRÉCONTRÔLE AVANT RENDU")
        s += [txt(308,690,result,12,"#536258",550),txt(308,719,"Les médias source ne sont jamais remplacés.",10,"#879289")]
        button(s,308,766,"Précontrôler",False,120);button(s,444,766,primary,True,max(145,len(primary)*7+25))
    elif key in ("hyperframes","motion-hyperframes","vectorize"):
        card(s,288,258,488,348,"COMPOSITION","APERÇU LOCAL")
        blank_preview(s,308,309,448,233,"Aucun aperçu disponible","La composition ou l’illustration apparaîtra ici")
        card(s,794,258,280,348,"STRUCTURE","VÉRIFICATION")
        for i,label in enumerate(controls[:5]):
            y=329+i*47;s += [txt(814,y,label,10,"#526157",550),rect(814,y+8,238,24,"#F8F9F5",5,"#DEE3DA"),txt(824,y+25,"Non sélectionné",9,"#909A92")]
        card(s,288,626,786,204,"VALIDATION ET SORTIES","RENDU")
        s += [txt(308,703,"Aucun rendu sélectionné",13,"#536258",600),txt(308,729,result,10,"#879289")]
        button(s,308,766,"Précontrôler",False,120);button(s,444,766,primary,True,max(145,len(primary)*7+25))
    elif key == "scripts":
        card(s,288,258,264,556,"TÂCHES","WORKFLOWS")
        s += [txt(308,341,"Aucune tâche en cours",12,"#536258",600),txt(308,370,"Les tâches déclarées seront listées ici.",10,"#879289"),line(308,400,532,"#E5E8DF"),txt(308,428,"Templates",11,"#536258",600),txt(308,457,"Aucun template sélectionné",10,"#879289")]
        card(s,568,258,506,264,"DÉTAIL DE LA TÂCHE","ÉTAT ET ENTRÉES")
        s += [txt(588,340,"Sélectionnez une tâche pour consulter son plan.",12,"#536258"),txt(588,370,"Les commandes disponibles dépendent du catalogue déclaré.",10,"#879289")]
        card(s,568,542,506,272,"JOURNAL ET RÉSULTATS","EXÉCUTION LOCALE")
        s += [rect(588,604,466,156,"#F1F4F0",7,"#E0E5DE"),txt(606,635,"Aucune sortie de tâche",11,"#64736A",600),txt(606,663,"Le journal et les artefacts apparaîtront après exécution.",10,"#879289")]
        button(s,308,758,"Actualiser les tâches",True,171)
    elif key == "dossiers":
        card(s,288,258,232,554,"PLAN","TÂCHES")
        s += [txt(308,341,"Aucun plan sélectionné",12,"#536258",600),txt(308,371,"Choisissez un projet actif pour ouvrir les dossiers.",10,"#879289"),line(308,402,500,"#E5E8DF"),txt(308,431,"Prompts",11,"#536258",600),txt(308,459,"Les prompts du plan seront listés ici.",10,"#879289")]
        card(s,536,258,538,306,"PROMPT","CONTENU CONSULTABLE")
        s += [rect(556,321,498,174,"#F4F6F2",7,"#E0E5DE"),txt(574,351,"Sélectionnez un prompt pour en lire le contenu.",11,"#64736A"),txt(574,381,"La copie conserve le texte exact du plan.",10,"#879289")]
        button(s,556,510,"Copier le prompt",False,142)
        card(s,536,584,538,228,"NOTES","RETOUR LOCAL")
        s += [rect(556,648,498,92,"#FBFCF9",7,"#E0E5DE"),txt(574,678,"Notes liées au projet",11,"#64736A"),txt(574,707,"Aucune note enregistrée",10,"#879289")]
        button(s,556,758,"Enregistrer les notes",True,174)
    elif key == "media":
        s += [txt(288,260,"Classification calculée par média",13,"#526157",600),txt(288,284,"Les lignes et leurs preuves appartiennent au projet actif.",10,"#879289")]
        card(s,288,304,786,291,"MÉDIAS DU PROJET","ORIGINE · TRAITEMENTS · CLASSEMENT")
        s += [rect(308,353,746,32,"#EEF2EC",5),txt(320,374,"Média",10,"#526157",650),txt(570,374,"Origine",10,"#526157",650),txt(704,374,"Traitements",10,"#526157",650),txt(900,374,"Résumé",10,"#526157",650)]
        s += [rect(308,396,746,140,"#FBFCFA",5,"#E5E9E2"),txt(326,465,"Aucun média chargé",12,"#64736A",600),txt(326,493,"Actualisez le contexte du projet pour voir les preuves calculées.",10,"#879289")]
        card(s,288,615,786,198,"DÉTAIL DU MÉDIA","PROVENANCE")
        s += [txt(308,693,"Aucun média sélectionné",12,"#536258",600),txt(308,720,"La provenance et le résumé sont calculés à partir des traitements connus.",10,"#879289")]
        button(s,308,758,"Actualiser les médias",True,166)
    else:
        card(s,288,258,786,254,""+title.upper(),mission.upper())
        for i,label in enumerate(controls[:6]):
            col=i%2;row=i//2;x=308+col*374;y=317+row*53
            s += [txt(x,y,label,11,"#526157",550),rect(x,y+9,345,27,"#F8F9F5",5,"#DEE3DA"),txt(x+10,y+27,"Choisir ou préciser…",9,"#909A92")]
        card(s,288,534,786,296,"RÉSULTATS ET HISTORIQUE",""+title.upper())
        s += [txt(308,612,result,13,"#435248",600),txt(308,643,"Aucun résultat sélectionné",12,"#59675D"),txt(308,671,"Les opérations, erreurs et fichiers associés restent consultables.",11,"#7A867D")]
        module_action_bar(s,308,730,"Les contrôles bloquants restent visibles avant l’action.",primary)
    s.append('</svg>')
    return '\n'.join(s)

def web_shell(title, key, dashboard=False, ready=False):
    s=svg_start(title,"web")
    project_context = "Dossier vidéo actif · maquette" if dashboard and ready else "Projet actif   ·   Aucun projet actif"
    # Separate web identity and architecture: horizontal project header, mission bar, central pane.
    s += [rect(0,0,W,72,"#102B2C"),txt(32,31,"TRACK CONTENT",12,"#9ED8C4",700),txt(32,53,"ESPACE OUTILS   /   LOCAL",10,"#E5F2ED",600),rect(269,15,341,42,"#1C3B3B",8,"#375554"),txt(286,41,project_context,12,"#D8E7E1",500),txt(1115,42,"Opérations     Résultats     Santé",11,"#D8E7E1",500),rect(0,72,W,828,"#F4F6F6")]
    # left mission navigator
    s += [rect(0,72,246,828,"#E9EEEB"),txt(24,108,"MISSIONS",10,"#547067",700)]
    for i,item in enumerate(["Analyser","Préparer l’audio","Construire","Différencier","Assembler","Dossiers et automatisation","Contrôler CapCut"]):
        y=144+i*38
        if i==2 and not dashboard:s.append(rect(12,y-22,220,31,"#D9E8DF",7))
        s.append(txt(24,y,item,12,"#2E4940",600 if i==2 and not dashboard else 500))
    s += [line(20,434,226,"#D1DCD5"),txt(24,461,"OUTILS",10,"#547067",700),rect(14,476,218,34,"#F8FAF8",6,"#D5DFD8"),txt(28,498,"⌕  Rechercher un outil",11,"#819188")]
    # route-specific main page
    s += [rect(264,91,876,785,"#FFFFFF",14,"#E0E7E2"),rect(1154,91,266,785,"#FFFFFF",14,"#E0E7E2"),txt(292,124,"ESPACE OUTILS · LOCAL · 0 €",9,"#567D6E",700),txt(292,162,title,25,"#172E2C",650),txt(1230,122,"MAQUETTE",9,"#567D6E",700)]
    if dashboard:
        if ready:
            s += [txt(292,195,"Dossier actif · données de démonstration",12,"#6E7D76")]
            card(s,292,218,820,92,"DOSSIER VIDÉO ACTIF","CONTEXTE SYNTHÉTIQUE")
            s += [txt(312,279,"Résultats et décisions restent liés au projectId sélectionné.",11,"#77867E")]
            button(s,891,252,"Ouvrir les projets",False,184)
            button(s,292,327,"Analyser un nouveau rush",True,206)
            button(s,513,327,"Orchestrer avec des scripts",False,226)
            group_top=383
        else:
            s += [txt(292,195,"Commencez par choisir un dossier CapCut.",12,"#6E7D76")]
            card(s,292,218,820,95,"PREMIÈRE ÉTAPE","DOSSIER VIDÉO")
            s += [txt(312,278,"Créer ou lier un dossier",16,"#243D35",600),txt(312,300,"Le titre Studio et le titre CapCut doivent être identiques.",11,"#77867E")]
            button(s,886,254,"Créer ou lier un dossier  →",True,198)
            s += [txt(292,341,"01  Choisir une destination       02  Vérifier le titre exact       03  Ouvrir le bon outil",10,"#65786E",600)]
            group_top=373
        s += [txt(292,group_top-13,"Choisir une mission",14,"#263A32",600)]
        groups=[("Analyser",["Capture vidéo source","Paroles et transcription","Classification des médias"]),("Préparer l’audio",["Nettoyage voix off","Pipeline audio Audacity"]),("Construire",["Assembler Vidéo A + Vidéo B","Motion","Motion HyperFrames","Texte dynamique","Quiz vidéo","Animation des captures CapCut"]),("Différencier",["Variations visuelles"]),("Assembler",["Compilation rapide","HyperFrames","Vectoriser une illustration"]),("Dossiers et automatisation",["Dossiers et prompts","Scripts agents"]),("Contrôler CapCut",["Transitions CapCut","Convertir les légendes CapCut"])]
        for i,(gl,items) in enumerate(groups):
            col=i%2;row=i//2;x=292+col*412;y=group_top+row*104
            card(s,x,y,398,94,gl.upper(),"MISSION")
            for n,label in enumerate(items):
                c=n%2;r=n//2;tx=x+16+c*188;ty=y+58+r*17
                s.append(txt(tx,ty,label,9,"#52645A",500))
        s += [txt(1178,132,"DOSSIER ACTIF",9,"#698176",700),txt(1178,158,""+("Dossier vidéo actif" if ready else "Aucun dossier lié"),12,"#334C40",600),txt(1178,183,""+("Maquette · données synthétiques" if ready else "Titre Studio = titre CapCut"),10,"#7B8981"),line(1178,201,1396,"#E5EAE6"),txt(1178,229,"OPÉRATIONS",9,"#698176",700),txt(1178,255,""+("Aucune à reprendre" if ready else "Vérification disponible"),11,"#56675E"),line(1178,275,1396,"#E5EAE6"),txt(1178,302,"SANTÉ",9,"#698176",700),txt(1178,328,"État local consultable",11,"#56675E"),line(1178,348,1396,"#E5EAE6"),txt(1178,375,"RÉSULTATS",9,"#698176",700),txt(1178,401,"Aucun résultat sélectionné",11,"#56675E"),line(1178,421,1396,"#E5EAE6"),txt(1178,448,"STOCKAGE LOCAL",9,"#698176",700),txt(1178,474,"Données locales accessibles",10,"#56675E")]
        if ready:
            s += [txt(292,group_top+4*104-13,"Suivi du projet",14,"#263A32",600)]
            # Global web operations/results are genuine dashboard areas, represented as empty states.
            card(s,292,group_top+4*104,398,62,"Opérations","AUCUNE OPÉRATION À REPRENDRE")
            card(s,704,group_top+4*104,398,62,"Résultats","AUCUN RÉSULTAT SÉLECTIONNÉ")
    elif key in ("loading","recovery","terminal","operation","results"):
        if key=="loading":
            s += [rect(292,210,820,520,"#F8FAF8",12,"#E4EAE6"),txt(563,435,"Chargement de /tools",20,"#38564A",600),txt(487,467,"La surface locale se prépare dans cette fenêtre.",11,"#7B8982")]
            s += [rect(679,497,48,4,"#DCE6DF",2),rect(679,497,22,4,"#648B72",2)]
        elif key=="recovery":
            s += [rect(292,210,820,520,"#EEF1EE",10,"#E2E6E2"),rect(420,365,566,156,"#FFFFFF",9,"#DCE2DC"),txt(445,404,"Réessayer le chargement de /tools ?",17,"#34463B",600),txt(445,436,"Le document /tools n’a pas confirmé la fin de son chargement.",11,"#64736A"),txt(445,455,"Recréer la vue conserve le profil Tools et les données persistées.",10,"#7A8780")]
            button(s,445,475,"Annuler",False,86);button(s,542,475,"Recréer la vue",True,126)
        elif key=="terminal":
            s += [txt(292,205,"Terminal persistant",16,"#253B31",600),txt(292,230,"La session suit le dépôt détecté et garde ses sorties locales.",11,"#78857D"),rect(292,250,820,489,"#121A18",10),txt(316,285,"TERMINAL  ·  JOURNAL  ·  PORTS  ·  SORTIE",10,"#9DB4A4",700),txt(316,337,"C:\\workspace\\track_content>",12,"#8ED0A4",600),txt(316,373,"Session prête · aucune commande saisie",11,"#C4D0C7"),rect(312,700,780,28,"#1B2722",5,"#324138"),txt(324,719,"Saisir une commande…",10,"#84958B")]
            button(s,292,758,"Copier le journal",False,142);button(s,448,758,"Ouvrir dans le Bloc-notes",False,195)
        elif key=="operation":
            card(s,292,210,820,164,"OPÉRATION EN COURS","ÉTAT SYNTHÉTIQUE · SANS POURCENTAGE FICTIF")
            s += [txt(312,298,"Précontrôle du module · étape en cours",15,"#334A3D",600),txt(312,325,"Le statut et les sorties seront actualisés par l’opération réelle.",11,"#78857D")]
            card(s,292,398,820,260,"JOURNAL","SORTIE DE L’OPÉRATION")
            s += [rect(312,451,780,157,"#F3F6F3",7,"#E2E8E2"),txt(332,487,"Aucune ligne de journal fournie dans cette maquette.",11,"#6F7F75")]
        else:
            s += [txt(292,207,"Résultats du projet",17,"#253B31",600),txt(292,234,"Les reçus et artefacts suivent le projectId sélectionné.",11,"#78857D")]
            card(s,292,255,820,152,"FILTRES","PROJET · MODULE · STATUT · DATE")
            card(s,292,427,354,320,"OPÉRATIONS","LISTE DES RUNS")
            s += [txt(312,516,"Aucune opération dans ce filtre.",11,"#6F7F75")]
            card(s,664,427,448,320,"DÉTAIL DU RÉSULTAT","FICHIERS ET REÇU")
            s += [txt(684,516,"Sélectionnez une opération pour consulter ses artefacts.",11,"#6F7F75")]
    else:
        module=next((m for m in MODULES if m[0]==key),None)
        if module:
            mkey,mtitle,mission,controls,primary,result=module
            s += [txt(292,195,mission.upper()+"  ·  DOSSIER ACTIF REQUIS",9,"#688276",700),txt(292,220,"Choisissez ou vérifiez le contexte avant l’exécution.",12,"#6F7D75")]
            if key=="speech":
                card(s,292,242,820,105,"SOURCE CAPCUT LIÉE","SÉLECTION EXPLICITE")
                s += [txt(312,311,"Actualiser les vidéos CapCut liées",11,"#50655A",600),txt(754,311,"Aucune vidéo sélectionnée",10,"#87938C")]
                card(s,292,362,346,287,"SEGMENTS","REVUE DES PAROLES")
                s += [txt(312,444,"Aucun segment à relire",12,"#50645A",600),txt(312,470,"Les bornes, le texte et la décision seront éditables.",10,"#7C8A82")]
                card(s,656,362,456,287,"TRANSCRIPTION","ANALYSE LOCALE")
                for i,label in enumerate(controls[1:5]):
                    y=416+i*43;s += [txt(676,y,label,10,"#52635A",550),rect(676,y+8,408,25,"#F7F9F7",5,"#DDE5DF")]
                button(s,312,676,"Précontrôler les segments",False,190);button(s,514,676,"Analyser les paroles",True,162)
                card(s,292,726,820,104,"RAPPORT ET RÉSULTAT","APRÈS VALIDATION")
                s += [txt(312,796,result,10,"#718078")]
            elif key=="captures":
                blank_preview(s,292,242,484,309,"Aperçu source","Aucune vidéo sélectionnée")
                card(s,794,242,318,309,"CAPTURES","RÉGLAGES")
                for i,label in enumerate(controls[1:]):
                    y=311+i*47;s += [txt(814,y,label,10,"#52635A",550),rect(814,y+8,278,25,"#F7F9F7",5,"#DDE5DF")]
                button(s,814,489,"Créer les planches",True,154)
                card(s,292,570,820,240,"BRIEF ET PLANCHES","RÉSULTATS")
                for i in range(4): blank_preview(s,312+i*190,623,174,101,"Planche "+str(i+1),"Pas encore créée")
            elif key in ("voice","audio"):
                card(s,292,242,250,311,"SOURCE","ENTRÉE AUDIO")
                for i,label in enumerate(controls[:4]):
                    y=310+i*52;s += [txt(312,y,label,10,"#52635A",550),rect(312,y+8,210,27,"#F7F9F7",5,"#DDE5DF")]
                card(s,560,242,552,311,"ÉCOUTE COMPARATIVE","VARIANTES")
                for i,label in enumerate(["Source","Variante 1","Variante 2"]):
                    y=319+i*62;s += [txt(580,y,label,10,"#52635A",600),rect(680,y-15,409,38,"#F7F9F7",5,"#DDE5DF")];waveform(s,688,y-9,390,26)
                card(s,292,574,820,237,"APPROBATION ET EXPORT","RÉSULTATS DU PIPELINE")
                s += [txt(312,654,"Choix explicite de la variante et de l’approbation.",12,"#50645A",600),txt(312,681,result,10,"#7C8A82")]
                button(s,312,729,"Précontrôler",False,120);button(s,448,729,primary,True,max(145,len(primary)*7+24))
            elif key in ("capcut","reuse","frame-animation"):
                card(s,292,242,396,263,"SOURCE","BROUILLON LIÉ")
                blank_preview(s,312,294,356,128,"Source CapCut","Aucun média sélectionné")
                s += [txt(312,456,"La source reste inchangée.",10,"#617168",600)]
                card(s,704,242,408,263,"COPIE DE TRAVAIL","DESTINATION VÉRIFIÉE")
                blank_preview(s,724,294,368,128,"Aperçu de la copie","Aucune copie créée")
                s += [txt(724,456,"Sauvegarde · titre exact · empreinte",10,"#617168",600)]
                card(s,292,519,820,291,"REVUE ET CONFIRMATION","PRÉCONTRÔLE")
                for i,label in enumerate(controls[:5]):
                    y=585+i*30;s += [rect(312,y-11,12,12,"#DFE8E0",3),txt(334,y,label,10,"#52635A")]
                button(s,312,755,"Précontrôler",False,120);button(s,448,755,primary,True,max(145,len(primary)*7+24))
            elif key=="comparison":
                for i,label in enumerate(["Vidéo A","Vidéo B"]):
                    x=292+i*416;card(s,x,242,398,355,label.upper(),"SOURCE "+str(i+1));blank_preview(s,x+20,294,358,185,label,"Aucune vidéo sélectionnée");field(s,x+20,500,358,label)
                card(s,292,612,820,198,"ASSEMBLAGE","ORDRE ET SORTIE")
                s += [txt(312,690,"Les deux sources sont préparées avant la construction du plan.",12,"#52635A"),txt(312,716,"Prévisualisation consultable sans remplacer CapCut.",10,"#7C8A82")]
                button(s,312,753,"Précontrôler",False,120);button(s,448,753,primary,True,184)
            elif key in ("motion","motion-hyperframes","dynamic-text","quiz-video"):
                blank_preview(s,292,242,490,356,"Aperçu de la composition","Aucun rendu de démonstration")
                card(s,800,242,312,356,"STRUCTURE","ÉDITEUR DU MODULE")
                for i,label in enumerate(controls[:5]):
                    y=309+i*48;s += [txt(820,y,label,10,"#52635A",550),rect(820,y+8,272,25,"#F7F9F7",5,"#DDE5DF")]
                card(s,292,615,820,195,"RENDU ET RÉSULTAT","APERÇU LOCAL")
                s += [txt(312,692,result,12,"#50645A",600),txt(312,718,"Les scènes et sorties apparaissent après précontrôle.",10,"#7C8A82")]
                button(s,312,755,"Précontrôler",False,120);button(s,448,755,primary,True,max(145,len(primary)*7+24))
            elif key in ("visual-variation","compilation"):
                card(s,292,242,820,110,"SOURCES","SÉLECTION ET ORDRE")
                for i,label in enumerate(controls[:4]):
                    col=i%2;row=i//2;x=312+col*390;y=302+row*37;s += [txt(x,y,label,10,"#52635A",550),rect(x,y+7,360,24,"#F7F9F7",5,"#DDE5DF")]
                card(s,292,365,820,240,"APERÇU DES SORTIES","VARIANTES / PLANS")
                for i in range(3): blank_preview(s,312+i*254,419,234,138,"Sortie "+str(i+1),"Pas encore générée")
                card(s,292,617,820,193,"RENDU","PRÉCONTRÔLE")
                s += [txt(312,693,result,12,"#50645A",600),txt(312,718,"Les sources ne sont pas remplacées.",10,"#7C8A82")]
                button(s,312,752,"Précontrôler",False,120);button(s,448,752,primary,True,max(145,len(primary)*7+24))
            elif key in ("hyperframes","vectorize"):
                card(s,292,242,492,356,"APERÇU","COMPOSITION LOCALE")
                blank_preview(s,312,294,452,236,"Aucun aperçu disponible","Importez ou sélectionnez une source")
                card(s,802,242,310,356,"STRUCTURE","ENTRÉES ET OPTIONS")
                for i,label in enumerate(controls[:5]):
                    y=309+i*48;s += [txt(822,y,label,10,"#52635A",550),rect(822,y+8,270,25,"#F7F9F7",5,"#DDE5DF")]
                card(s,292,615,820,195,"VALIDATION","SORTIES ET HISTORIQUE")
                s += [txt(312,692,result,12,"#50645A",600),txt(312,718,"Les fichiers et rapports suivent le projet actif.",10,"#7C8A82")]
                button(s,312,755,"Précontrôler",False,120);button(s,448,755,primary,True,max(145,len(primary)*7+24))
            elif key=="scripts":
                card(s,292,242,258,568,"TÂCHES","WORKFLOWS ET TEMPLATES")
                s += [txt(312,325,"Aucune tâche en cours",12,"#50645A",600),txt(312,350,"Les workflows déclarés apparaissent ici.",10,"#7C8A82"),line(312,380,530,"#E5EBE6"),txt(312,410,"Templates",11,"#50645A",600)]
                card(s,568,242,544,250,"DÉTAIL DE LA TÂCHE","ENTRÉES ET ÉTAT")
                s += [txt(588,328,"Sélectionnez une tâche pour lire son plan.",11,"#50645A"),txt(588,355,"Les commandes disponibles dépendent du catalogue.",10,"#7C8A82")]
                card(s,568,508,544,302,"JOURNAL ET RÉSULTATS","EXÉCUTION LOCALE")
                s += [rect(588,570,504,180,"#F1F5F1",7,"#E0E8E1"),txt(606,608,"Aucune sortie de tâche",11,"#64766C",600),txt(606,637,result,10,"#7C8A82")]
                button(s,312,752,"Actualiser les tâches",True,171)
            elif key=="dossiers":
                card(s,292,242,242,568,"PLAN","TÂCHES")
                s += [txt(312,326,"Aucun plan sélectionné",12,"#50645A",600),txt(312,354,"Les prompts sont liés au dossier actif.",10,"#7C8A82")]
                card(s,552,242,560,308,"PROMPT","CONTENU CONSULTABLE")
                s += [rect(572,297,520,166,"#F2F5F2",7,"#E0E8E1"),txt(590,330,"Sélectionnez un prompt pour lire son contenu.",11,"#64766C"),txt(590,359,"Le texte est copié sans transformation.",10,"#7C8A82")];button(s,572,479,"Copier le prompt",False,142)
                card(s,552,565,560,245,"NOTES","RETOUR LOCAL")
                s += [rect(572,620,520,111,"#FAFCFA",7,"#E0E8E1"),txt(590,651,"Notes liées au dossier",11,"#64766C"),txt(590,680,"Aucune note enregistrée",10,"#7C8A82")];button(s,572,755,"Enregistrer les notes",True,174)
            else: # media
                s += [txt(292,242,"Classification calculée par média",13,"#50645A",600),txt(292,267,"Les origines et traitements sont vérifiables par élément.",10,"#7C8A82")]
                card(s,292,289,820,318,"MÉDIAS DU PROJET","ORIGINE · TRAITEMENTS · RÉSUMÉ")
                s += [rect(312,337,780,34,"#EAF0EA",5),txt(324,359,"Média",10,"#52635A",650),txt(558,359,"Origine",10,"#52635A",650),txt(706,359,"Traitements",10,"#52635A",650),txt(922,359,"Résumé",10,"#52635A",650),rect(312,385,780,154,"#FAFCFA",5,"#E2E9E3"),txt(332,451,"Aucun média chargé",12,"#64766C",600),txt(332,479,"Actualisez le dossier pour afficher les classifications calculées.",10,"#7C8A82")]
                card(s,292,627,820,183,"DÉTAIL DU MÉDIA","PROVENANCE")
                s += [txt(312,703,"Aucun média sélectionné",12,"#50645A",600),txt(312,728,result,10,"#7C8A82")]
                button(s,312,758,"Actualiser les médias",True,166)
        # Shared project and services inspector for every web tool route.
        s += [txt(1178,132,"DOSSIER ACTIF",9,"#698176",700),txt(1178,158,"Aucun projet sélectionné",12,"#334C40",600),txt(1178,183,"Titre Studio = titre CapCut",10,"#7B8981"),line(1178,201,1396,"#E5EAE6"),txt(1178,229,"ÉTAT DES SERVICES",9,"#698176",700),txt(1178,255,"Vérification disponible",11,"#56675E"),line(1178,275,1396,"#E5EAE6"),txt(1178,302,"RÉSULTATS DU PROJET",9,"#698176",700),txt(1178,328,"Aucun résultat sélectionné",11,"#56675E"),txt(1178,353,"Les reçus réels s’afficheront ici.",10,"#87938C"),line(1178,373,1396,"#E5EAE6"),txt(1178,402,"ACTIONS DE PAGE",9,"#698176",700),txt(1178,430,"Précontrôler avant écriture",10,"#5C7065")]
    s.append('</svg>')
    return '\n'.join(s)

def main():
    NATIVE.mkdir(parents=True,exist_ok=True); WEB.mkdir(parents=True,exist_ok=True)
    for page in PAGES:
        (NATIVE/(page[0]+".svg")).write_text(render_native_page(page),encoding="utf-8")
    native_modules = [module for module in MODULES if module[0] != "motion-hyperframes"]
    for module in native_modules:
        (NATIVE/("module-"+module[0]+".svg")).write_text(render_native_module(module),encoding="utf-8")
    extra_native = {
        "preflight-blocked": ("Précontrôle bloquant", "speech", "Préconditions explicites", "Le projet actif, le brouillon ou la source ne satisfait pas encore les préconditions."),
        "operation-running": ("Opération en cours", "scripts", "Progression et journal", "Le statut réel sera mis à jour par l’opération."),
        "artifact-preview": ("Prévisualisation d’artefact", "captures", "Résultat local", "Aucun artefact réel dans la maquette."),
    }
    for key,(title,owner,eyebrow,detail) in extra_native.items():
        s=native_shell(title,"État partagé · "+eyebrow)
        inspector(s,"Contexte de l’opération")
        card(s,288,236,786,142,"ÉTAT",""+title.upper())
        s += [txt(308,319,detail,13,"#526157",550),txt(308,345,"Les états bloquants, erreurs et reçus restent lisibles et associés au projet.",10,"#879289")]
        if key=="preflight-blocked":
            card(s,288,397,786,282,"RAISONS","À CORRIGER AVANT L’ACTION")
            s += [txt(308,480,"projectId explicite requis",12,"#6B5842",600),txt(308,510,"draftId CapCut lié requis",12,"#6B5842",600),txt(308,540,"Révision attendue à revalider",12,"#6B5842",600)]
        elif key=="operation-running":
            card(s,288,397,786,282,"PROGRESSION","STATUT EN COURS")
            s += [txt(308,465,"Étape en cours · progression communiquée par l’opération",11,"#526157",600),rect(308,486,746,162,"#F3F6F2",7,"#E0E5DE"),txt(326,519,"Journal de l’opération",11,"#526157",600),txt(326,549,"Aucune sortie réelle dans la maquette.",10,"#879289")]
        else:
            blank_preview(s,288,397,786,282,"Prévisualisation locale","Le lecteur dépend du type d’artefact")
        button(s,308,714,"Revenir au module",False,151)
        s.append('</svg>')
        (NATIVE/(key+".svg")).write_text('\n'.join(s),encoding="utf-8")
    (WEB/"dashboard-setup.svg").write_text(web_shell("Ton poste de préparation vidéo", "", True, False),encoding="utf-8")
    (WEB/"dashboard-ready.svg").write_text(web_shell("Préparer une vidéo, outil par outil.", "", True, True),encoding="utf-8")
    for tool in WEB_TOOLS:
        (WEB/("tool-"+tool[0]+".svg")).write_text(web_shell(tool[1],tool[0]),encoding="utf-8")
    for state in ["loading","recovery","terminal","operation","results"]:
        (WEB/("state-"+state+".svg")).write_text(web_shell({"loading":"Chargement de /tools","recovery":"Récupérer la vue /tools","terminal":"Terminal","operation":"Opération locale","results":"Résultats du projet"}[state],state),encoding="utf-8")
    # Delete the web-only route's previous accidental native mockup if it exists.
    (NATIVE/"module-motion-hyperframes.svg").unlink(missing_ok=True)
    native_modules = [module for module in MODULES if module[0] != "motion-hyperframes"]
    lines = [
        "# Galerie — refonte Track Content",
        "",
        "Maquettes source en SVG et rendus PNG, tous au format 1440 × 900. Les bandeaux `MAQUETTE` et les zones vides évitent de présenter des projets, mesures ou opérations fictifs comme des données réelles.",
        "",
        "## Captures de l’interface actuelle",
        "",
        "| Écran | Capture PNG |",
        "|---|---|",
    ]
    for name,label in [("home-current","Accueil"),("production-current","Nouvelle production"),("sites-current","Sites et médias"),("speech-current","Paroles et transcription"),("tools-recovery-current","Récupération `/tools`")]:
        lines.append(f"| {label} | [PNG](observations/{name}.png) |")
    lines += ["", "## Destinations natives et états", "", "| Écran | Maquette PNG | Source SVG |", "|---|---|---|"]
    for key,title,_,_ in PAGES:
        lines.append(f"| {title} | [PNG](native/{key}.png) | [SVG](native/{key}.svg) |")
    lines += ["", "## Modules natifs", "", "| Module | Maquette PNG | Source SVG |", "|---|---|---|"]
    for key,title,mission,_,_,_ in native_modules:
        lines.append(f"| {title} · `{key}` | [PNG](native/module-{key}.png) | [SVG](native/module-{key}.svg) |")
    lines += ["", "## États natifs partagés", "", "| État | Maquette PNG | Source SVG |", "|---|---|---|"]
    for key,title in [("preflight-blocked","Précontrôle bloquant"),("operation-running","Opération en cours"),("artifact-preview","Prévisualisation d’artefact")]:
        lines.append(f"| {title} | [PNG](native/{key}.png) | [SVG](native/{key}.svg) |")
    lines += ["", "## `/tools` — tableau de bord", "", "| État | Maquette PNG | Source SVG |", "|---|---|---|"]
    for key,title in [("dashboard-setup","Sans projet lié"),("dashboard-ready","Projet lié · données de maquette")]:
        lines.append(f"| {title} | [PNG](web/{key}.png) | [SVG](web/{key}.svg) |")
    lines += ["", "## `/tools` — routes des 19 outils", "", "| Outil | Maquette PNG | Source SVG |", "|---|---|---|"]
    for key,title,detail in WEB_TOOLS:
        lines.append(f"| {title} · `{key}` | [PNG](web/tool-{key}.png) | [SVG](web/tool-{key}.svg) |")
    lines += ["", "## `/tools` — états du shell et des résultats", "", "| État | Maquette PNG | Source SVG |", "|---|---|---|"]
    for key,title in [("loading","Chargement"),("recovery","Récupération protégée"),("terminal","Terminal"),("operation","Opération locale"),("results","Centre de résultats")]:
        lines.append(f"| {title} | [PNG](web/state-{key}.png) | [SVG](web/state-{key}.svg) |")
    lines += ["", "La spécification, l’inventaire de sources et les règles avant implémentation se trouvent dans [implementation-spec.md](implementation-spec.md).", ""]
    (ROOT/"GALLERY.md").write_text("\n".join(lines),encoding="utf-8")
    print(f"Generated {len(PAGES)} native screens/states, {len(native_modules)} native modules, 3 extra native states, 2 web dashboard states, {len(WEB_TOOLS)} web tools, and 5 web states.")

if __name__ == "__main__":
    main()
