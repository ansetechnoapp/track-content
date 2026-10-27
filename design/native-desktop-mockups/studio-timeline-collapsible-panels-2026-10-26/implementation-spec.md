# Timeline — panneaux latéraux repliables

## Décision et portée

Cette modification concerne uniquement **Studio de montage → Timeline**. La vue **Montage vidéo** conserve son agencement et son comportement actuels. Au premier affichage, les panneaux latéraux sont repliés afin de laisser toute la largeur de la zone supérieure à l’aperçu. Pendant l’édition normale d’une composition, les commandes **Médias**, **Séquences** et **Inspecteur** restent visibles pour rouvrir les panneaux.

La timeline du bas occupe déjà toute la largeur de l’écran; la replier ne l’élargit pas. Le gain est horizontal dans la zone d’aperçu. Les panneaux fermés libèrent la place du lecteur, tandis que la règle et les pistes restent visibles en dessous.

## Comportement

- Sur une fenêtre large, **Médias** et **Séquences** ouvrent le même panneau gauche et choisissent le contenu correspondant. **Inspecteur** ouvre ou ferme indépendamment le panneau droit.
- Cliquer sur l’onglet gauche déjà actif replie le panneau gauche. Les commandes donnent un état sélectionné quand leur panneau ou leur contenu est ouvert.
- Sous 920 points, un seul panneau latéral est affiché à la fois dans la zone d’aperçu. Les trois commandes restent accessibles et le panneau actif peut être refermé en recliquant sa commande. La timeline demeure visible.
- L’état des commandes et l’onglet choisi pour Timeline sont conservés séparément de la sélection partagée de **Montage vidéo**. Le projet, la composition, le clip sélectionné et les actions métier ne changent pas.
- **Bibliothèque**, import, liste des séquences et champs de l’inspecteur gardent leurs fonctions existantes.

## Comparaison et propositions

La baseline [`native-live-current-988b2fd8.png`](../studio-capcut-timeline-2026-10-26/baseline/native-live-current-988b2fd8.png) est une capture du bundle `988b2fd8…`, à 1280 × 820, avec Médias et Inspecteur ouverts. Les sources locales comprennent des modifications Timeline antérieures qui ne sont pas dans ce bundle; cette image sert donc à comparer la géométrie de départ, pas à certifier l’état de toute la source actuelle. Les trois autres images illustrent l’état replié et les deux chemins de réouverture. Ce sont des propositions de disposition, pas des captures post-build. L’aperçu vidéo des propositions est composé à partir de la frame séparée [`player-frame-current.png`](../studio-capcut-timeline-2026-10-26/baseline/player-frame-current.png), car les pixels WebView2 ne figurent pas dans le framebuffer natif.

![Timeline avec les deux panneaux repliés](proposal-panels-collapsed.png)

![Panneaux Médias et Inspecteur ouverts](proposal-media-inspector-open.png)

![Panneaux Séquences et Inspecteur ouverts](proposal-sequences-inspector-open.png)

## Validation requise

Après modification, vérifier la compilation Rust et examiner une capture native Timeline dans les états replié, Médias ouvert, Séquences ouvert, Inspecteur ouvert, puis une fenêtre étroite. Vérifier également que **Montage vidéo** ne change pas. Les interactions de lecture dans WebView2 doivent être évaluées dans la fenêtre réelle, car le framebuffer egui n’inclut pas cette surface.
