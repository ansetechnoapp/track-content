# Recettes de scènes : du sens aux gestes

Lire la recette correspondant au sujet. Ce sont des partitions de départ; les textes, temps, dimensions et styles sont illustratifs. Elles n'imposent ni durée de film, ni nombre de scènes, ni création de médias supplémentaires. Le mouvement secondaire et la finition sont gouvernés par le fichier 03.

## A. Titre éditorial calme — 6 secondes

**Brief d'exercice** : « Moins de friction. Plus de création. » Format 16:9, pas de voix requise par le brief. Ici, les deux phrases expriment un changement : le second geste doit répondre au premier.

**Composition** : fond uni travaillé selon la direction, texte sur deux lignes à gauche, bloc d'environ 65 % de la largeur utile. Accent réservé au mot « création » ou à une forme qui lui est liée; grande zone vide à droite. Mesurer le texte réel avant de choisir le corps.

| Temps | Action et pose | Attention / intention |
|---|---|---|
| 0–0,35 s | Une courte barre accent s'allonge depuis l'axe du texte | Installer la ligne de lecture |
| 0,35–0,95 s | Première phrase révélée par masque vertical; déplacement d'environ 0,3 hauteur de ligne | Le lecteur découvre le problème |
| 0,95–1,35 s | Le mouvement se pose, la seconde ligne reste absente | Laisser comprendre la première phrase |
| 1,35–1,95 s | La barre devient le soulignement ou l'origine du reveal de la seconde phrase | Le même élément relie problème et réponse |
| 1,95–4,90 s | Deux phrases lisibles, légère dérive du seul support accent | Lecture et résolution |
| 4,90–6 s | L'accent se rassemble pour le raccord suivant, ou clôture dans le cadre | Conclure sans effacer la réponse trop tôt |

**Implémentation** : deux blocs de texte mesurés; masque distinct de leur position. Garder le fond et le placement des lignes stables. Définir la pose finale de chaque ligne avant de calculer son entrée. Animer le support d'accent, plutôt que les caractères, pendant la lecture.

**Défauts à chercher** : ponctuation coupée par le masque, deuxième ligne qui apparaît avant que la première soit lisible, texte rapetissé pour rentrer, entrée et sortie mécaniquement symétriques. Examiner le transfert barre→soulignement et les quelques frames qui l'entourent.

**Variation expressive** : réduire les délais, donner une petite réaction à la barre au contact du mot. **Variation documentaire** : retirer cette réaction, accentuer par le contraste. La structure de sens reste identique; les comportements changent.

## B. Comparaison de données — 8 secondes

**Brief d'exercice** : comparer **10 minutes** et **6 minutes** sur la même tâche, valeurs explicitement fictives. La différence est 4 minutes, soit une baisse de 40 % depuis 10; ne pas annoncer « 40 % plus rapide », qui changerait l'interprétation.

**Composition** : deux barres partageant une origine et une échelle. Étiquettes fixes et unités proches des valeurs. Le gain apparaît dans une zone réservée, sans pousser les autres blocs. Ne pas découper ou déplacer l'axe pour amplifier la différence.

| Temps | Action | Ce que le mouvement explique |
|---|---|---|
| 0–0,60 s | Axe, tâche et labels deviennent lisibles | Établit ce qui est comparé |
| 0,60–1,60 s | Barre 10 min atteint sa longueur, valeur finale se pose | Installe la base |
| 1,80–2,60 s | Barre 6 min se développe depuis la même origine | Permet la comparaison |
| 2,60–3,40 s | Segment différentiel relie les deux extrémités; « −4 min » apparaît | Montre d'où vient le gain |
| 3,40–6,80 s | Valeurs fixes, accent mobile discret sur le segment différentiel | Laisse lire la différence et « −40 % de durée » |
| 6,80–8 s | La zone du gain devient le sujet du plan suivant | Transfert vers la conséquence |

**Choix** : un compteur est facultatif. Si le nombre animé n'a pas de signification, afficher la valeur finale et animer la géométrie suffit. Si la vitesse de progression représente un temps réel, utiliser une progression honnête et documentée.

**Implémentation** : même fonction valeur→longueur pour les deux barres. Réserver la largeur maximale aux nombres et unités; ne pas réappliquer un centrage au texte entier à chaque changement de chiffre. L'accent mobile ne modifie pas la longueur informative des barres.

**Défauts à chercher** : unités qui sautent, labels instables, compteur visible avant le label, trait différentiel mal ancré, pourcentage calculé depuis la mauvaise base, effet plus visible que la différence.

## C. Interface : action → résultat — 10 secondes

**Brief** : montrer une commande réelle à partir de captures ou d'une interface déjà disponible, puis son résultat vérifié. Ne pas inventer des boutons, chiffres, contenus ou temps de réponse pour embellir une démonstration.

**Composition** : fenêtre assez grande pour lire la commande; annotation attachée à l'élément, sans le recouvrir. Décider si le film utilise des captures réelles ou une recréation illustrative. La recréation conserve les libellés et la structure utiles.

| Temps | Action | Invariant |
|---|---|---|
| 0–1 s | Fenêtre et contexte entrent ensemble | Un cadre et une échelle lisibles |
| 1–2,20 s | Annotation révèle la cible; caméra se rapproche si nécessaire | Position relative de la commande et de son label |
| 2,20–3 s | Pointeur va à la cible, contact bref au moment de l'action | Action située au vrai contrôle |
| 3–5 s | Montrer la réponse avec le délai réel ou une ellipse explicitée | L'action précède son résultat |
| 5–8,50 s | Résultat lisible; annotation souligne uniquement ce qui a changé | Le spectateur voit la preuve |
| 8,50–10 s | Résultat conservé au changement de cadre | Continuité de l'information |

**Implémentation** : définir les coordonnées de la cible dans l'espace de la fenêtre, puis appliquer la même transformation que pour l'image. Un déplacement de caméra doit déplacer annotation et pointeur avec elle. Pour une capture vidéo, utiliser sa source et son timecode réels; voir le contrat des assets dans Patterns Canvas.

**Défauts à chercher** : pointeur qui manque la cible après zoom, annotation qui couvre le label, click avant arrivée du pointeur, résultat affiché avant action, capture trop petite, écran fictif présenté comme fonction opérationnelle.

**Repli créatif** : si la vraie interface n'est pas disponible, proposer un diagramme du fonctionnement et le décrire comme illustration. Une interface inventée n'est pas une démonstration vérifiée.

## D. Processus causal — 9 secondes

**Brief** : expliquer « Entrée → traitement → résultat ». Remplacer ces noms génériques par les objets réels du sujet. Montrer **ce qui change** entre entrée et résultat, plutôt que seulement trois cartes avec trois titres.

**Composition** : axe de lecture unique, trois emplacements stables. Un objet identifiable voyage et se transforme. Les traits de connexion sont derrière les nœuds; les labels restent lisibles.

| Temps | Action | Sens |
|---|---|---|
| 0–1 s | Entrée et label sont révélés | Ce qui entre dans le système |
| 1–2,40 s | Connexion tracée vers le traitement; objet suit le chemin | Relation de cause, pas décor |
| 2,40–4 s | Le contenant de traitement s'ouvre; transformation visible de l'objet | Le mécanisme devient compréhensible |
| 4–5,40 s | Sortie du même objet transformé vers le résultat | Continuité de l'identité |
| 5,40–8 s | Résultat lisible; un indicateur discret maintient le regard | Ce qu'on obtient |
| 8–9 s | Résultat grossit ou rejoint la prochaine idée | Nouvelle conséquence |

**Implémentation** : un seul objet animé le long du chemin, position calculée depuis le temps. Pendant la transformation, conserver silhouette, couleur ou détail identifiant. Le chemin et le trajet doivent employer la même géométrie.

**Défauts à chercher** : les trois étapes apparaissent et rebondissent ensemble, objet disparaissant puis remplacé ailleurs, résultat identique à l'entrée sans changement expliqué, liens traversant les labels.

## E. Transformation d'un contenant — 4 secondes

**Brief** : une carte informative devient une fenêtre de détail. Ici, le changement de forme exprime un changement d'échelle d'information. Cette recette convient aussi à un détail qui devient le sujet principal.

**Poses** : A = carte au centre; B = même contenant élargi avec rayon réduit; C = fenêtre lisible et détail révélé. Définir les rectangles et leurs centres avant de choisir les courbes.

| Temps | Action | Précaution |
|---|---|---|
| 0–0,80 s | Carte stable et lisible | Garder l'idée de départ |
| 0,80–1,60 s | Interpoler centre, largeur, hauteur et rayon du même contenant | Le dessiner une seule fois |
| 1,10–1,70 s | Ancien contenu s'efface; nouveau contenu reste masqué | Pas de double contenu fantôme |
| 1,60–2,30 s | Nouveau contenu révélé depuis l'ancre conservée | L'œil retrouve le même endroit |
| 2,30–4 s | Fenêtre et détail lisibles, maintien vivant discret | La transformation est résolue |

**Implémentation** : dessiner le fond, puis le contenant interpolé, clipper son intérieur, puis dessiner le contenu avec des fenêtres de visibilité explicites. Les décorations appartenant au contenant suivent sa géométrie. Une largeur et une hauteur positives n'empêchent pas un rayon impossible : borner le rayon à la moitié du plus petit côté.

**Défauts à chercher** : deux surfaces superposées au milieu, rayon qui dépasse la hauteur, contenu qui fuit hors du clip, pivot qui change, trajectoire continue mais vitesse cassée au raccord, nouvelle fenêtre déjà visible avant son reveal.

## Adapter une recette

Modifier d'abord la métaphore, le cadrage et l'ordre des idées; ensuite seulement les durées et le style. Deux films aux sujets différents doivent pouvoir employer des gestes différents. Garder un comportement reconnaissable pour une même famille d'objets dans un même film.

Pour une narration longue, combiner les recettes par leur invariant de raccord. Ne pas les répéter comme un carrousel de cartes qui entrent et sortent de la même façon. Revoir les durées sur l'audio et le média effectifs.
