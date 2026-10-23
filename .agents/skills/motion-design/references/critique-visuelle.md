# Critique visuelle : observer, diagnostiquer, corriger

Lire pour toute revue, correction ou qualification d'un aperçu. Les passes et conditions de livraison sont définies dans [03 — Finition](../../../../memory/agents/03-video-capcut-medias.md#finition-des-petits-détails); ce document explique comment en tirer des constats utiles.

## 1. Identifier ce qui a réellement été vu

Un constat porte sur une version précise du média rendu : chemin, identifiant de run ou empreinte disponible, dimensions, FPS, durée et date de revue. Une image clé ne prouve pas le mouvement. Une lecture muette ne prouve pas le son. Un MP4 décodable ne prouve ni qualité artistique ni synchronisation.

Si le visionnage ou l'écoute sont impossibles, consigner « non vérifié » et préparer le contrôle manquant. Ne pas inventer les observations ni qualifier un film de professionnel depuis son code.

## 2. Choisir les preuves selon le défaut

| Question | Preuve utile | Limite |
|---|---|---|
| Le message et le rythme se comprennent-ils ? | Lecture intégrale à vitesse réelle, muette puis avec son | Des frames isolées ne montrent pas le temps de lecture |
| Chaque seconde porte-t-elle l’action composée prévue ? | Partition timecodée confrontée à toute la lecture; inspection ciblée des intervalles faibles selon le [contrat du fichier 03](../../../../memory/agents/03-video-capcut-medias.md#animation-composée-seconde-par-seconde) | Du mouvement dans le média source ou dans un décor ne prouve pas une progression conçue |
| L'image est-elle composée et lisible ? | Images clés, miniature, taille de diffusion et détails en grand | Un plan central ne vérifie pas le masque d'entrée |
| Le raccord conserve-t-il l'objet ? | Séquence dense avant / pendant / après, poses extrêmes | Le milieu seul peut cacher une apparition précoce |
| Une zone scintille-t-elle ? | Lecture et frames consécutives autour du défaut | Une extraction à 1 i/s peut le manquer |
| Le hold est-il vivant et lisible ? | Début, milieu et fin du maintien, puis lecture de toute sa durée | Deux images identiques n'établissent pas seules l'absence de mouvement entre elles |
| Le son marque-t-il l'action ? | Écoute de la sortie courante avec timecodes | Une piste identique à la source ne prouve pas son calage |

Aux transitions rapides, choisir un pas inférieur aux phases à mesurer. Une phase de trois frames demande une inspection à la frame, pas une planche à 10 i/s. Les avant/après utilisent les mêmes temps ou les mêmes frames décodées. Vérifier également les scènes voisines après un correctif.

## 3. Diagnostiquer avant d'ajouter des effets

| Symptôme observable | Causes à vérifier | Correction possible |
|---|---|---|
| « Tout se ressemble » | Même composition, même reveal, mêmes durées quelle que soit l'idée | Varier la mise en scène selon comparaison, démonstration ou transformation; garder le système graphique |
| « Ça bouge, mais on ne comprend pas » | Actions simultanées, hiérarchie faible, résultat non montré | Désigner le porteur, séparer les beats, rendre visible le changement |
| « Ça fait diaporama » | Aucun geste interne ou continuité entre plans, contenu successivement remplacé | Mettre en scène une relation ou conserver un objet au raccord |
| « Le B-roll est réussi, la composition est pauvre » | Titres occasionnels, seules évolutions venant du fond, mêmes gestes répétés; partition absente ou non confrontée au média | Recomposer les intervalles faibles avec typographie, illustration, objet, interface ou schéma agissant ensemble selon l’idée; suivre la méthode de chorégraphie |
| « On attend entre les animations » | Action finie trop tôt, préparation de la suivante absente, longs plateaux autour des raccords | Prolonger la progression utile, répartir les révélations et préparer le passage dans l’action courante |
| « Ça paraît mou » | Longue décélération, distance trop courte, absence d'accent | Raccourcir le geste, augmenter le contraste entre action et lecture; vérifier à vitesse réelle |
| « Ça paraît nerveux » | Multiples rebonds, trop de cuts, pas de stabilisation | Réduire les accents et amplitudes, allonger la lecture, subordonner le support |
| « Le texte fait amateur » | Police de repli, corps petits, ruptures de ligne, mesures approximatives | Vérifier police/graisses, recomposer et mesurer avant de réanimer |
| « Le nombre tremble » | Chasse variable et bloc recentré à chaque frame | Réserver la largeur, stabiliser l'ancre et l'unité |
| « L'objet se téléporte » | Ancres ou espaces différents, changement de pivot | Unifier l'espace et interpoler depuis des poses explicitement définies |
| « Il y a un fantôme » | Deux versions du même objet en fondu croisé | Dessiner un seul objet transformé; séparer la visibilité des contenus |
| « La 3D n'est pas crédible » | Silhouette, pivot, occultations ou faces incohérentes | Corriger les poses extrêmes ou simplifier le traitement |
| « Le résultat ne ressemble pas à la référence » | Palette copiée mais cadrage, timings et transitions non observés | Comparer les poses et phases mesurées, conserver les écarts explicites |
| « C'est beau, mais inutile » | Décor sans relation au fait, absence de progression | Réécrire la métaphore et montrer une preuve ou une conséquence |

Ces causes sont des hypothèses de diagnostic, pas des conclusions automatiques. Vérifier dans le rendu et le code pertinent avant d'affirmer la cause.

## 4. Grille ancrée dans des observations

La grille sert à décider la prochaine correction, pas à s'attribuer un diplôme. Noter chaque axe **0 absent**, **1 fragile**, **2 maîtrisé**, **3 particulièrement abouti**, avec un exemple et son timecode. Si un axe n'a pas pu être observé, inscrire **non vérifié**, sans lui donner une note.

| Axe | 1 — fragile | 2 — maîtrisé | 3 — particulièrement abouti |
|---|---|---|---|
| Message et progression | Texte lu mais changement difficile à expliquer | Le changement et sa conséquence se comprennent | Mise en scène concise, mémorable, chaque beat contribue |
| Couverture temporelle et variété | B-roll ou décor mobiles tandis que la composition cesse d’évoluer; mêmes reveals partout | Partition confrontée à toute la durée, actions composées et modes adaptés aux idées | Renouvellement inventif et cohérent, actions et raccords se répondant sans temps délaissé |
| Composition et typographie | Regard hésitant ou détail essentiel illisible | Hiérarchie claire, texte mesuré, lecture au format visé | Cadrage et détails optiques servent précisément le propos |
| Chorégraphie et rythme | Actions concurrentes, à-coups ou holds inconfortables | Accents séparés, temps de lecture, comportements cohérents | Rythme expressif, anticipation et résolution convaincantes |
| Continuité et raccords | Perte d'identité, fantôme ou transfert peu clair | Invariant conservé et nouveau sujet lisible | Raccord naturel et porteur de sens sans surenchère |
| Finition et son | Props approximatifs, clipping ou appuis mal calés | Détails et écoute contrôlés, image/son cohérents | Matière et son apportent une précision perceptible |

Un axe absent ou fragile indique une reprise utile; une moyenne élevée ne masque pas un problème central. Les seuils ci-dessus sont des repères de critique. L'approbation et les conditions de livraison restent celles des autorités du projet.

## 5. Boucle de correction

1. Écrire le défaut au timecode, son effet sur le spectateur et la cause vérifiée ou à tester.
2. Corriger d'abord le problème de sens, de composition ou de continuité qui affecte le plus de scènes.
3. Regrouper les changements liés; produire un aperçu par le chemin autorisé du dépôt.
4. Examiner le média nouveau, la zone corrigée et ses voisins; recommencer si le défaut subsiste.
5. Mettre à jour le rapport pour ce média, sans réutiliser une preuve de l'ancienne version pour la zone modifiée.

Un avis indépendant apporte un regard utile sur les passages risqués. Lui donner le brief, le média et les contraintes nécessaires sans lui dicter la note ni les défauts attendus. Si aucune revue indépendante n'est disponible, l'indiquer; ne pas la remplacer par un agent qui décrit seulement ce qu'il aurait voulu voir.

## 6. Canevas de constat

```text
Rendu / version / format / FPS :
Lecture réelle effectuée (muette / sonore) :
Images ou intervalles inspectés :
Couverture de la partition / secondes faibles ou non vérifiées :
Axe et défaut, timecode :
Effet sur le regard ou la compréhension :
Cause confirmée / hypothèse à tester :
Correction et nouvelle preuve :
Écarts restants / contrôles non effectués :
Avis utilisateur déjà enregistré :
```

Réutiliser le rapport de qualité existant dans le dossier de production plutôt que multiplier les fichiers pour la même revue.

## 7. Exercices pour vérifier la progression des agents

Après une mise à jour du skill, ou lors d'une production réelle adaptée, comparer un petit nombre de réalisations avec le même brief, les mêmes entrées et le même budget :

- Titre français 6–8 s : hiérarchie, mesure des caractères, maintien et résolution.
- Comparaison fictive 10→6 minutes : calcul, axe commun, nombres stables et lecture.
- Action d'interface sur captures existantes : véracité, pointeur, annotation et résultat.
- Transformation d'un contenant : identité, vitesse à la jonction, absence de double surface.

Tester une direction sobre et une direction expressive lorsque cela aide à vérifier la capacité d'adaptation. Une critique de plans en texte vérifie l'utilisation de la méthode; seuls des rendus visionnés permettent d'évaluer la qualité du motion design. Ces exercices ne déclenchent pas d'eux-mêmes une production ou une dépense supplémentaire.
