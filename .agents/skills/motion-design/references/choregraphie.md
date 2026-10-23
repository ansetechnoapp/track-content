# Chorégraphie : dessiner le temps

Lire pour la conception du mouvement ou une correction de rythme. Les plages temporelles sont des hypothèses de départ à vérifier à vitesse réelle, adaptées à la matière, à l'audio et au public.

## 1. Donner un verbe à chaque geste

| Verbe | Geste possible | Effet sur le regard |
|---|---|---|
| Révéler | Masque découvrant une ligne, ouverture d'un contenant | Rend une information disponible |
| Comparer | Axe stable, remplacement ou rapprochement de deux états | Permet de lire une différence |
| Relier | Trait parcouru de la cause à la conséquence | Explique une relation |
| Transformer | Un objet garde une partie de son identité en changeant | Assure une continuité d'idée |
| Accentuer | Variation brève de taille, trait ou contraste | Marque un seul événement |
| Conclure | Regroupement et stabilisation vers un résultat | Offre une résolution claire |

Sans verbe utile, retirer ou réduire le geste. Le mouvement de support reste subordonné au porteur d'attention prévu par la finition du fichier 03.

## 2. Organiser les beats

Un beat est un changement perceptible qui fait avancer l'idée, pas nécessairement une coupe. Composer une alternance d'installation, action, lecture et passage. Une scène peut contenir plusieurs beats; un titre court peut n'en avoir que deux.

```text
Début–fin / frames | Narration, mot ou idée | Matières et couches choisies
                  | Foyer du regard et actions coordonnées | État avant → après
                  | Amplitude / courbe / décalage | Accent sonore / raccord suivant
```

Développer cette partition dans le storyboard existant, selon le contrat [Animation composée seconde par seconde](../../../../memory/agents/03-video-capcut-medias.md#animation-composée-seconde-par-seconde) :

1. Placer les repères réellement entendus : idées, mots forts, pauses et accents. Découper les scènes en actions, plutôt qu’en simples périodes d’affichage d’un titre.
2. Pour chaque action, choisir la combinaison de matières, les états avant/après et les gestes de chaque couche. Décrire une action exécutable (« le mot se replie en case, le crayon trace le premier trait »), plutôt qu’une intention vague (« animation dynamique »).
3. Dérouler les tranches `00:00–00:01`, `00:01–00:02`, etc., jusqu’à la fin exacte. Pour une action qui en traverse plusieurs, décrire son évolution dans chacune. Relier ces tranches à la même action continue quand c’est pertinent.
4. Préparer la sortie dans l’action en cours et l’entrée dans la suivante. Repérer les secondes où ne subsistent que la source filmée, la décoration ou un texte tenu; recomposer ces passages selon le contrat.
5. Vérifier cette carte sur l’animatic puis sur le rendu, en inscrivant les intervalles réellement observés et ceux encore non vérifiés.

Exemple fictif de quatre secondes pour illustrer le passage de l’attente au premier geste; adapter les durées aux vrais repères sonores :

| Temps | Combinaison et action composée | Passage et appui |
|---|---|---|
| 0–1 s | B-roll de bureau, mots « plus tard » révélés en deux groupes; une illustration d’horloge rassemble ces mots autour de son cadran | Le regard converge vers l’aiguille; accent sur l’arrivée du second groupe |
| 1–2 s | L’aiguille entraîne les mots, puis le cadran se déplie en page de carnet; le texte utile reste lisible pendant la transformation | Le cercle devient la marge de la page; froissement léger au pli |
| 2–3 s | Un crayon en découpage trace une première ligne; une légende courte s’aligne sur le trait et une coche se dessine | Le geste d’écriture répond au mot de narration; appui au contact |
| 3–4 s | La ligne prolonge la coche en chemin; un objet le parcourt et entraîne le masque qui révèle le plan suivant | Direction conservée à la jonction; son de passage lié au déplacement |

Caler le début de lecture sur la stabilisation du contenu utile. Ne pas compter toute la durée de la scène comme temps de lecture alors que le texte est encore masqué ou traversé par un objet.

Pour une courte phrase, essayer 1–2 s une fois lisible; pour une comparaison ou une interface, partir de 2–4 s et regarder la séquence sans la mettre en pause. La longueur du texte, sa familiarité et l'action montrée décident. Si elle est incompréhensible à vitesse réelle, raccourcir le contenu ou allonger le beat.

## 3. Choisir la courbe par fonction

| Fonction | Courbe candidate | Pourquoi / point à vérifier |
|---|---|---|
| Arriver et se poser | Décélération cubic/quint | Fort départ, approche douce; attention au long flottement final |
| Partir | Accélération | L'objet quitte le cadre avec décision; garder le départ lisible |
| Se déplacer entre deux poses | Courbe en S | Départ et arrivée calmes; éviter une sensation molle sur un trajet court |
| Progresser à vitesse informative | Linéaire | Lecture honnête d'une vitesse ou d'un temps; ne pas easing une donnée si cela change son sens |
| Objet souple ou réaction expressive | Overshoot contrôlé ou ressort déterministe | Réaction matérielle; éviter le rebond de texte pendant sa lecture |

Points de départ à 30 i/s : reveal compact 8–16 frames, entrée de groupe 14–24, transformation majeure 20–36, décalage entre items 2–4. Pour une direction lente, augmenter les durées et diminuer les amplitudes; pour une direction vive, raccourcir sans supprimer la phase de lecture. Convertir les secondes à la cadence du manifeste plutôt que recopier les frames d'un autre FPS.

Une courbe avec overshoot peut dépasser 1. L'utiliser pour une position, une rotation ou une échelle appropriée, jamais directement pour l'alpha, une largeur négative ou une progression de donnée. Borne ces dernières propriétés séparément.

## 4. Composer plusieurs mouvements sans désordre

Un objet peut cumuler le déplacement du groupe, sa propre entrée et une respiration. Calculer chaque contribution depuis le temps absolu et les combiner explicitement. Éviter deux fonctions qui écrivent alternativement la même propriété.

Exemple : `position = ancre + trajetDuGroupe + offsetEntree`; `échelle = échelleDeBase × entrée × respiration`. Un seul espace de coordonnées est propriétaire de chaque contribution.

Pour un groupe, retarder les éléments suivant leur ordre de lecture, pas un index arbitraire. Sur dix items, un stagger de 4 frames dure déjà 36 frames avant que le dernier commence. Réduire ce délai ou regrouper les items si leur apparition dépasse le beat.

L'asymétrie donne du rythme : entrée organisée, maintien vivant, sortie différente selon le raccord. Ne pas inverser automatiquement l'entrée pour produire toutes les sorties.

## 5. Préparer un transfert d'attention

Une transition efficace conserve un repère perceptible : objet, centre, silhouette, direction, couleur ou sens. Choisir lequel est déterminant.

| Situation | Raccord possible | Invariant à préserver |
|---|---|---|
| Une carte devient une fenêtre | Interpolation du même contenant | Centre et contenu jusqu'au reveal suivant |
| Un détail devient le sujet | Recentrage et changement d'échelle | Position du détail pendant le transfert |
| Deux idées partagent une forme | Match de silhouettes | Forme ou axe au point de passage |
| Un processus avance | Élément passant d'une étape à l'autre | Direction et identité de l'élément |
| Changement de chapitre | Coupe franche ou rideau simple | Rythme et nouvelle hiérarchie clairs |

Un fondu convient à une ellipse ou à un changement d'atmosphère. Un morphing convient à une continuité d'objet. Une coupe peut être plus juste qu'une transformation artificielle. Ne pas forcer tous les raccords à devenir des morphings.

Écrire pour les raccords importants :

```text
Début et fin du raccord :
Objet porteur et invariant conservé :
Ce qui disparaît / moment où le nouveau contenu devient lisible :
Vitesse et direction à la jonction :
Traitement du fond, du masque et du son :
```

Contrôler la pose avant, la jonction et la pose après. Une position continue peut encore donner un à-coup si la vitesse change brutalement. Un même objet doit être dessiné une seule fois pendant sa transformation, sinon un fondu croisé peut produire un fantôme.

## 6. Anticipation, réaction et maintien

Une légère préparation peut rendre une action intelligible : le contenant se tend avant de s'ouvrir, le personnage regarde l'objet avant de le saisir. L'anticipation ne doit pas retarder chaque micro-action.

Une réaction suit l'événement : compression, retard d'un accessoire, retour d'un curseur. Éviter que les éléments réagissent tous avec la même amplitude et le même ressort.

Pendant la lecture, stabiliser les lettres et les repères utiles; poursuivre l’action avec les illustrations, objets, annotations ou relations prévus dans la partition. Les gestes coordonnés peuvent se répondre avec des accents décalés. Une respiration, une dérive ou du grain restent une couche de finition subordonnée à cette progression; les évaluer selon le contrat du fichier 03. Vérifier qu’ils ne font pas vibrer les lettres ni déplacer les repères de comparaison.

## 7. Caméra et profondeur

Un mouvement de caméra guide vers un détail ou révèle une relation. Définir sa cible et ce qui doit rester lisible. Les mouvements locaux des objets se composent ensuite sous cette transformation globale.

- Éviter le zoom continu identique sur tous les plans; il efface les accents narratifs.
- Réduire les rotations sur du texte ou une interface informative.
- Une parallaxe exige des plans de profondeur cohérents et des vitesses relatives crédibles.
- Pour une fausse 3D, contrôler silhouette, ordre des faces et pivot dans les poses extrêmes. Si les faces s'inversent ou les occultations échouent, simplifier le geste ou la représentation avant de polir l'éclairage.

## 8. Son et mouvement

Le son possède son propre rythme. Repérer l'accent utile : contact, ouverture, arrivée ou résolution. Le début du geste peut précéder cet accent; ne pas aligner mécaniquement tous les débuts sur le beat.

Une voix se synchronise au sens : l'objet important devient visible au mot ou à l'idée correspondante. Un compteur ne doit pas voler l'attention pendant l'explication de sa légende. L'écoute du média final, avec ses vrais timecodes, décide du calage; un événement inscrit dans le code ne prouve pas sa perception.
