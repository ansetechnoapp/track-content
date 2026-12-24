---
name: motion-design
description: >
  Concevoir, animer et critiquer les scènes de motion design vidéo de Track Content :
  titres, données, interfaces filmées ou recréées, illustrations et transitions.
  Appliquer une direction artistique, une chorégraphie mesurable et une revue du rendu.
  Utiliser pour une création ou une correction de vidéo graphique; pour le mouvement
  de l'interface du logiciel, utiliser native-ui-ux-motion.
metadata:
  source: track-content-repo
---

# Motion design pour Track Content

Concevoir un parcours d'attention dans le temps. Le mouvement sert une idée : révéler, comparer, relier, transformer ou conclure. Une bibliothèque d'effets aide à réaliser ce parcours; elle ne choisit pas le message à la place du concepteur.

Le périmètre et les autorités du dépôt sont dans [11-motion-design](../../../memory/agents/11-motion-design.md), et la matrice de routage technique (Natif / `VectorRig` / `CodeMotion` GSAP-Three / Pipelines externes via `editing-studio motion capabilities|validate|preview-frames`) est dans [12-echelle-creative-agents](../../../memory/agents/12-echelle-creative-agents.md). Pour toute nouvelle vidéo ou refonte, appliquer aussi [Recherche créative avant conception](../../../memory/agents/03-video-capcut-medias.md#recherche-créative-avant-conception); concevoir ensuite et contrôler chaque seconde selon le contrat [Animation composée seconde par seconde](../../../memory/agents/03-video-capcut-medias.md#animation-composée-seconde-par-seconde). Les passes de finition et la sélection finale dans le Lecteur vidéo du Studio restent décrites dans le même fichier. Le contrat du moteur est dans [08-remotion-hyperframes](../../../memory/agents/08-remotion-hyperframes.md). Ce skill apporte la méthode, pas un second registre de production ni de nouvelles permissions d'exécution.

## Charger les références utiles

| Travail | Lecture |
|---|---|
| Toute conception nouvelle ou refonte visuelle | [Direction artistique](references/direction-artistique.md), puis [Chorégraphie](references/choregraphie.md) |
| Refonte ou nouvelle direction | Comparer plusieurs références observées; inscrire liens, timecodes, observations et choix dans les documents de préproduction existants selon la règle de recherche du fichier 03 |
| Agent travaillant dans le Studio **Texte & audio** | Appliquer dans [11 — Motion design](../../../memory/agents/11-motion-design.md) la mission de l’atelier, son ordre de travail et son contrat de passage de relais; cette étape prépare des éléments typographiques animés et éditables, sans devenir une galerie de presets ni un parcours de sous-titrage |
| Titre, donnée, interface, explication ou transformation d'objet | La recette correspondante dans [Recettes de scènes](references/recettes-scenes.md); adapter, ne pas recopier le même film |
| Dessin ou animation codée Canvas | [Patterns Canvas](references/canvas-patterns.md) et le guide d'exécution du dépôt |
| Toute correction ou revue | [Critique visuelle](references/critique-visuelle.md), puis uniquement la référence liée au défaut |

## Utiliser l'atelier natif « Texte & audio »

Cette section sert à mettre en scène les textes graphiques de la vidéo. Pour travailler dans son catalogue, commencer par les capacités de la CLI `editing-studio text-audio capabilities`, puis lire le `motion_template_catalog` et le `motion_template_guide_markdown` renvoyés par la commande. Choisir un modèle à partir du message et du plan, fournir le passage ou le texte et son minutage, prévisualiser dans le lecteur partagé, puis appliquer l'opération `apply_motion_template` seulement après la revue créative. Le catalogue publie explicitement ses sorties et sa qualification; ne pas annoncer une capacité d'annotation, de 3D ou d'export qu'il ne déclare pas.

## Transformer la demande en décisions

Reprendre le brief, les préférences et les validations déjà présents. Déduire les choix ordinaires du contexte; demander seulement une information dont l'absence change réellement le résultat. Pour une correction ciblée, garder les décisions valides et traiter le défaut, sans rouvrir tout le brief.

Quand un utilisateur commente une réalisation, décomposer son retour en éléments **réussis**, **à corriger**, **souhaités** et **déjà approuvés**. Convertir le défaut principal en critère visible ou audible pour le prochain rendu. Conserver l’élément explicitement apprécié, puis traduire le souhait en actions reliées au script et aux repères sonores. Une liste de techniques est un ensemble de possibilités; elle ne remplace ni la recherche ni un choix justifié. Consigner ce raisonnement avec la preuve dans le rapport de la production, selon [Comprendre les retours et les transformer en mise en scène](../../../memory/agents/03-video-capcut-medias.md#comprendre-les-retours-et-les-transformer-en-mise-en-scène).

Pour une création, formuler dans les documents de préproduction existants :

- **Message** : ce que le spectateur doit comprendre ou ressentir, public et contexte de visionnage.
- **Direction** : une phrase concrète sur les formes, la composition, la typographie, la matière et le comportement du mouvement.
- **Progression** : ce qui change entre le début et la fin; chaque plan a une fonction, pas seulement un titre.
- **Partition temporelle** : développer cette progression dans le storyboard existant avec [Chorégraphie — Organiser les beats](references/choregraphie.md#2-organiser-les-beats).
- **Risque** : le geste qui pourrait rendre le film peu crédible ou coûteux à reprendre.

### Chercher, comparer et inventer

Avant de choisir une direction, comprendre d’abord le sujet et observer des réalisations pertinentes. Pour une nouvelle vidéo ou une refonte, appliquer le plancher et le relevé demandés dans [Recherche créative avant conception](../../../memory/agents/03-video-capcut-medias.md#recherche-créative-avant-conception). Chercher des mécanismes visuels, des rapports entre forme et sens et des idées venant de plusieurs domaines; ne pas réduire la recherche à une palette, un style à la mode ou une seule vidéo trouvée en ligne.

Après l’observation, énoncer plusieurs pistes, choisir la plus juste pour le public et la narration, puis transformer les références en une réalisation originale. Pour chaque référence, répondre : qu’est-ce qui arrive concrètement dans l’image, à quel moment, pourquoi ce geste sert le propos, et quel principe sera adapté ? La créativité se voit dans l’adaptation et les relations inventées entre les matières — texte, film, image, illustration, formes, son et mouvement — pas dans le nombre d’effets utilisés. Enregistrer la décision dans le storyboard ou la fiche déjà en place.

Exemple de direction exploitable : « titres alignés à gauche, ivoire et orange, illustrations de papier aux silhouettes simples; les mots se recomposent en objets, les objets réagissent au discours et passent d’un plan à l’autre par masques et transformations; le B-roll apporte les gestes réels et reçoit des annotations liées à ces gestes ». Cela décrit des décisions contrôlables. « Animation incroyable façon meilleur modèle » ne permet aucune vérification.

## Construire dans l'ordre où les erreurs coûtent le moins

1. **Composer avant de bouger.** Préparer les images clés à la définition et au ratio prévus. Vérifier lecture, poids visuel et cohérence du système. Ne pas tenter de sauver une composition confuse avec plus d'animation.
2. **Prototyper le geste déterminant.** Réaliser le plan et son raccord les plus risqués. Vérifier leur silhouette, leur temporalité et leur crédibilité avant de décliner toutes les scènes.
3. **Faire le blocking.** Poser poses, entrées, sorties, actions coordonnées et transferts d'attention avec peu de détails. Confronter toute la partition au contrat du fichier 03, puis examiner la séquence à vitesse réelle.
4. **Raffiner les mouvements.** Choisir courbes, décalages et amplitudes par fonction et matière. Donner de l'espace à la lecture; composer les accents avec le son déjà validé.
5. **Finir et revoir.** Appliquer la finition du fichier 03 avec la méthode de diagnostic de la référence Critique visuelle. Corriger le défaut qui affecte le plus le parcours du regard avant les textures.

Ce sont des passes de travail, pas des demandes systématiques d'approbation entre chaque passe. Adapter leur profondeur à la durée et au risque; réutiliser les documents et outils existants.

## Vérifier la qualité de la décision

À chaque beat, pouvoir écrire : « le spectateur regarde **cet élément**, parce que **ce changement** lui apprend **cette idée**; son regard sera ensuite conduit vers **cet élément suivant** ».

Si la phrase échoue, corriger la hiérarchie ou la progression. Un effet décoratif ne répare pas une idée absente. Si deux mouvements forts se disputent le regard, séparer leurs accents ou rendre le mouvement de support moins visible.

Pour toute référence, distinguer observations et interprétations. Décrire ce que font les objets et ce qui varie dans le temps; ne pas réduire le style à une palette. S'inspirer de règles de composition et de rythme pour créer une réalisation originale. Si aucune référence n'est fournie, construire une direction cohérente et la juger contre le brief, sans inventer un benchmark prétendument équivalent à un modèle.

## Reprendre une réalisation faible

Localiser le défaut dans le rendu et expliquer son effet. Exemple : « le titre change de largeur pendant le compteur, donc l'œil suit les déplacements du libellé au lieu de comparer le nombre ». Fixer ensuite la largeur du bloc, réserver la place de l'unité et contrôler le rendu corrigé.

Remplacer « je vais rendre ça plus pro » par une correction précise : taille/placement du sujet, rupture de continuité, délai de lecture, masque, poids du trait, vitesse ou concurrence d'attention. Utiliser la table symptôme→cause→correction de la référence Critique visuelle.

La fin de travail décrit le rendu réellement examiné, les améliorations constatées et les contrôles encore absents. Un export réussi ou une autoévaluation ne suffit pas à déclarer le film validé.
