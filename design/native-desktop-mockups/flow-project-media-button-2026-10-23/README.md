# Navigateur — bouton « Médias » — 23 octobre 2026

## Écran et preuve de départ

- Écran : **Studio de montage** avec le panneau droit **Navigateur**, mode Flow actif et projet cible **Une minute pour commencer**.
- La capture jointe à la demande montre la barre prune du navigateur à environ `1290 × 810`. Le bouton « Médias du projet » y est coupé après « Médias » et empiète visuellement sur les commandes icônes.
- Une capture native indépendante a été prise avec `agent-control.mjs snapshot`, dans le même écran et le même projet, à `1280 × 820`. Elle montre le même découpage du bouton. Le framebuffer egui ne contient pas les pixels CEF; l’état de profil en erreur est visible en bas. L’identité exacte du build n’est pas exposée par la capture. Le code source et les contrôles visibles de l’en-tête concordent.
- Capture de référence : `C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\78cf449c4bae8c118eb423c6022584504a7a270940a845f0ba8f32f0e3d7463f.png` (SHA-256 `db16aeffef9262e5aca61c1e5ee8d630c10964cb0b3549d675ad57a52bbf978c`).

## Maquette pré-code

![Maquette déterministe du bouton Médias dans l’en-tête Flow](proposal.png)

Cette composition reprend le framebuffer natif et ne change que le bouton cible : fond `NAVIGATOR_RAIL`, texte `NAVIGATOR_PLUM` en gras, contour `NAVIGATOR_PLUM_EDGE` et libellé « Médias ». Les icônes, leur ordre, le titre du projet, le shell et l’état affiché sont conservés. Le résultat est une proposition de style, pas une capture après compilation.

## Spécification de l’action

- Dans la barre Flow pleine largeur, afficher **Médias** sur une pastille crème avec texte prune, contour du thème prune et hauteur minimale de 28 points.
- Garder l’infobulle complète : « Afficher les médias rattachés au projet cible. »
- Conserver le même clic : ouvrir les médias du projet cible en transmettant `project_id` et, si disponible, `operation_id`.
- Dans les autres contextes, garder le libellé existant **Médias du projet**.
- Aucun autre contrôle, ordre, état ou comportement métier ne change.

## Responsive : maquette approuvée

La largeur réservée à la cible ne tient pas compte de toutes les actions à droite : `action_width` vaut 120 points alors que les quatre commandes de 32 points et leurs espacements utilisent 164 points. La disposition approuvée garde le titre du projet tronqué en premier, réserve une largeur fixe aux actions avec un intervalle de 8 points, et réorganise la barre sous 422 points de largeur intérieure. Dans ce mode, le contexte du projet reste sur la première rangée et les commandes passent sur la seconde.

![Maquette pré-code de la barre Flow à 512, 390 et 320 px](responsive-layout.png)

La [spécification responsive](implementation-spec.md) décrit la grille et la règle mobile pour un long menu. La [source de génération](render_responsive_mockup.py) produit la maquette déterministe; ce n’est pas une capture après compilation.

## Vérification post-build

Le bundle diagnostique `e71c81fc36fa41575d05f304c5fe9904dc499b0f11f8fff0f0092282f1a5905c` compile la source modifiée. SHA-256 de l’exécutable : `f38ad2f7adc0ce8c9cff9dd25ed59afa907d1eed124310b8ce310e021847e1c2`.

- [500 px — barre sur une rangée](post-build/final-e71c81/flow-toolbar-500.png), viewport `1280 × 820`, SHA-256 `32c41b7e920db8d3cdc697571b37c05990b8f051794d4dde4998ae32ff81ec5f`.
- [390 px — actions sur la deuxième rangée](post-build/final-e71c81/flow-toolbar-390.png), viewport `980 × 680`, SHA-256 `c5daaf16752bd584061918fa63bec72b344da41581651ccfc5999afd2471876d`.
- [320 px — bouton Médias toujours visible](post-build/final-e71c81/flow-toolbar-320.png), viewport `980 × 680`, SHA-256 `9a71b3f009ba16f0cfe8265f78785e716b8756703970d84aafe4996b5fd453f1`.

Les captures `sites-flow-dock` utilisent un projet de diagnostic synthétique et prouvent la géométrie egui de l’en-tête. Elles ne contiennent pas la page CEF et ne valident pas un clic sur Médias. Le build rapporte 43 avertissements Rust déjà présents; aucun test n’a été lancé.
