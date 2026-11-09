# Skill Motion Design : Reel cinétique HUD & Typographie technique

## Intention artistique
Inspiré des showreels de motion design technique à haute cadence (60 i/s), ce skill allie la rigueur d'une interface de télémétrie industrielle (HUD, coordonnées, timecode frame-accurate, indicateurs de mesure BPM) à l'énergie percutante de la typographie cinétique (contrastes d'échelle massifs, répétitions en grille, alternance plein/contour, transitions franches au beat).

Il structure le regard en superposant :
1. Une couche de repères périphériques fixes ou incrémentaux (coins de visée `┌ ┐ └ ┘`, libellé projet, chronomètre milliseconde, métronome BPM/BAR).
2. Une zone centrale dédiée au contenu textuel mis en scène (titre principal, liste de paramètres, équations physiques ou grille typographique cinétique).
3. Une palette contrastée par bloc : fond sombre technique (`#0A0A0F`), ivoire éditorial (`#F4EFE6`), bleu électrique (`#2B4CFF`), jaune acide (`#D6FF38`) et corail signature (`#FF4E36`).

## Chorégraphie du mouvement

1. **Amorce & Calibrage (0.0s – 0.3s) :**
   - Apparition immédiate des 4 repères de coins (`┌ ┐ └ ┘`).
   - Saisie progressive ou frappe monospace du titre technique supérieur.
   - Démarrage synchrone du timecode frame-accurate et de l'indicateur BPM.

2. **Transition de section (au beat musical / chaque 2 à 3 secondes) :**
   - Incrément sec de l'étiquette de scène (`01 - IDENTITY` → `02 - EASING` → `03 - MORPHING`, etc.).
   - Changement franc de la couleur dominante ou de l'arrière-plan du bloc de texte.
   - Transition d'entrée snappy (courbe `cubic_bezier` nerveuse type expo-out ou back-out en 6 à 10 frames).

3. **Mise en scène typographique :**
   - **Mode Données & Listes :** Titre éditorial avec empattements doublé d'une liste monospace numérotée (`01 linear`, `02 ease-in-out`), révélée en cascade cadencée.
   - **Mode Télémétrie & Formules :** Paramètres physiques encadrés (`SPRING F=2.6 ζ=0.30`, `TRUCHET × 153`, `VERTICES 576`).
   - **Mode Typographie cinétique (Kinetic Grid) :** Défilement horizontal ou vertical accéléré de mots répétés en grille (`NEVER NEVER NEVER`), opposant une ligne centrale pleine ultra-bold à des lignes satellites en contour fin.
   - **Mode Signature & Verrouillage (Lockup) :** Logo central, nom en titrage massif, qualificatif cursif contrasté (*`motion designer`*) et cartel de clôture inférieur.

## Règles de mise en œuvre pour l'agent

- **Substitution impérative au sous-titre brut :** Lorsqu'un passage existant est mis en scène avec ce skill, toujours retirer (`remove_text_clip`) ou transformer (`update_text_clip`) le clip texte brut d'origine lié au passage (situé par défaut en bas d'écran à `y = 85 %`). C'est la chorégraphie typographique cinétique qui porte désormais le texte du passage : il ne doit jamais subsister de sous-titre blanc brut faisant doublon ou entrant en collision avec la télémétrie inférieure.
- **Police & Hiérarchie :** Utiliser des graisses fortes (700 à 900) pour les mots clés, du monospace pour les métadonnées de mesures et les timecodes, et un style cursif élégant pour les sous-titres d'auteur.
- **Précision temporelle :** Les transitions doivent coïncider rigoureusement avec les temps forts du tempo (128 BPM = ~0.468s par temps musical, 8 temps par mesure).
- **Propositions créatives dans Texte & audio :**
  - **Partition A (Télémétrie complète) :** Cadre HUD périphérique complet avec timecode dynamique, badges de section et grille cinétique remplaçant le sous-titre brut.
  - **Partition B (Typographie épurée) :** Focus sur les listes de paramètres et le cartel final avec fond corail et texte contrasté, sans sous-titre brut redondant.
