# Ordre horizontal Projets et rail — 28 octobre 2026

## Décision utilisateur

Après clarification, l’ordre demandé est **Projets à gauche, puis le rail de navigation à sa droite**. Ici, « derrière » décrit l’ordre spatial; le panneau ne se superpose pas au rail. La première proposition composite (`proposal.png` et `proposal.svg`) montrait une superposition et reste une exploration historique. La solution de repli où Projets deviendrait un rail n’est pas nécessaire : la disposition principale conserve la largeur totale actuelle.

## Baseline native avant code

- [Capture réelle du logiciel, 1280 × 820](baseline-native-before-rail-order-1280x820.png), écran **Sites et médias**, prise avec le bundle Desktop `97d71c1c0753fd976042afb1ac3979c13eaefbcbdb91973b4e7bf3844112368f` avant la correction de l’ordre.
- Profil Desktop de capture isolé sous `work/native-project-panel-order-audit-home-20261028/TrackContent/Desktop`; aucun projet n’était actif. Le registre partagé du dépôt fournit les projets visibles dans la liste.
- Le snapshot est une capture du framebuffer egui (`scope: egui_framebuffer`). Les pixels des pages CEF enfant sont une surface séparée; la capture montre le panneau natif du navigateur, pas le contenu d’une page CEF.
- Le build de référence `cargo build --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` a terminé avec le code 0 en 9 min 46 s. Il signale 58 avertissements préexistants; aucune erreur. Les six erreurs observées lors d’un build antérieur sont déjà corrigées dans les changements présents au workspace.

## Maquette avant code

- [Proposition basée sur la capture native](proposal-native-horizontal-1280x820.png) : elle réordonne seulement les deux colonnes sous la barre d’onglets. Le contenu de Projets passe à x=0; le rail passe après lui; la zone centrale et le dock droit restent à leur position actuelle.
- [Recomposition basée sur la capture fournie](proposal-horizontal.svg) : référence directionnelle avec l’image utilisateur annotée.
- [Capture utilisateur annotée, 938 × 604](reference-user-capture-938x604.png) : elle montre la disposition d’origine et ne permet pas d’identifier son build.
- Les captures et maquettes antérieures de superposition sont conservées dans `proposal.png` et `proposal.svg` à titre historique, sans servir de spécification.

## Spécification

- Ordre gauche → droite quand le rail et Projets sont ouverts : **Projets (260 pt)**, puis **rail (76 pt)**, puis le contenu principal.
- Les deux panneaux continuent de réserver **336 pt** au total. La largeur centrale et le viewport CEF ne changent donc pas.
- Si Projets est fermé, le rail reprend le bord gauche. Sur les écrans qui n’affichent pas le rail global, Projets reste docké à gauche à 260 pt.
- Recherche, sélection du projet actif, navigation et interactions des icônes restent identiques.

## Implémentation et validation

Le shell Windows appelle maintenant `active_project_sidebar` avant `navigation_rail` dans `native/track-content-desktop/src/app.rs`. Les deux SidePanels gardent leurs IDs et largeurs : Projets **260 pt**, rail **76 pt**. La zone centrale conserve donc le même départ et la même largeur.

- Le build de diagnostic post-correction a réussi et publié le bundle `e6fba4dab0175178a2425d688e994ee293e5ef8f11b51a032c180c16c80474b3` le `2026-10-28T12:47:54Z`; le binaire a pour SHA-256 `8c0c093e50805ed83e7a3e67e32b40a5f7b6ad69f7b5a21977923a4c701be889`. Le runtime CEF 7 a été vérifié dans le statut du processus capturé.
- [Capture réelle après correction, 1280 × 820](capture-native-after-project-first-1280x820.png) : écran **Sites et médias**, panneau Projets à gauche, rail ensuite, centre à partir d’environ x=340 et dock droit à x=890. Le toast de diagnostic a été fermé avant cette capture.
- La capture est un snapshot du framebuffer natif egui (`scope: egui_framebuffer`), empreinte SHA-256 `85a26332da4002ba19b2bb18486bfb8301e5d2e9fbf6a9955449860b1c31e963`. L’audit visuel indépendant confirme l’ordre et l’absence de chevauchement; il ne relève pas de déplacement du centre ou du dock.
- L’essai a utilisé un profil Desktop isolé; aucun projet n’était actif et les données de production n’ont pas été modifiées.
- Le snapshot n’inclut pas les pixels de la vue enfant CEF. Il prouve la disposition native des panneaux, pas le contenu de la page embarquée.
