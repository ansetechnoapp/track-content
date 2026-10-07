# Aperçu HyperFrames dans le panneau latéral

## Contexte

Le 7 octobre 2026, l’utilisateur a demandé de prévisualiser le rendu déjà terminé dans le panneau à côté du module **Scripts agents**. La capture fournie montrait une exécution `hyperframes.render` achevée et les étapes `780/780 images`, mais la colonne latérale ne proposait que **Infos projet**, **Terminal** et `+`.

## Faits vérifiés

- Le projet est `00000002`, `La discipline bat la motivation`, `projectId=projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952`.
- Le run Desktop `agent-run-b90edf3b-d074-424b-959d-c7b7ad16e878` est terminé et inscrit sous `hyperframes-agent-agent-run-b90edf3b-d074-424b-959d-c7b7ad16e878`.
- `track-content-desktop.exe --compact artifacts <projectId>` renvoie le MP4 `hyperframes-agent-agent-run-b90edf3b-d074-424b-959d-c7b7ad16e878-0`, son SHA-256 `de45975e97a1be17e37ddf57fe4d590a40afdd15bae22390eddcca4108e54c35`, ainsi que le WebM et le rapport du même run.
- FFprobe confirme MP4 H.264, 1080 × 1920, durée 26 s, audio AAC 48 kHz stéréo. Une image extraite à 13 s montre la courbe vectorielle animée et la légende « Quand l'envie baisse, garde le cap et respecte ton rythme. »
- Le code avant correction ne proposait le lecteur vidéo qu’au centre des écrans Module/HyperFrames et Opérations; `RightPanelTab` ne comportait pas d’onglet d’aperçu vidéo.

## Cause confirmée

Le fichier avait bien été produit, vérifié et inscrit dans le registre d’artefacts Desktop. L’absence du panneau était une lacune d’interface : le lecteur partagé ne pouvait être rendu que dans le contenu central, même quand le résultat avait été sélectionné dans **Scripts agents**.

## Correction appliquée

- Ajout d’un onglet **Aperçu vidéo** dans le panneau latéral natif; il apparaît pendant la préparation et reste lié au projet et à son artefact sélectionnés.
- Le chargement continue d’utiliser le lecteur d’artefacts existant, qui revalide le SHA-256 avant lecture. Le panneau affiche un état de préparation ou l’erreur de validation, puis le premier cadre et les commandes de lecture/position.
- Quand un nouveau `hyperframes.render` finit, le MP4 de ce run s’ouvre automatiquement dans le panneau. Les détails d’un run déjà fini proposent **Prévisualiser le MP4 dans le panneau de droite**; les autres actions **Aperçu intégré** ouvrent le même panneau.
- Le lecteur s’adapte à la largeur du panneau afin de conserver le ratio vertical.
- Le plan de production du projet `00000002` a été mis à jour : le rendu est prêt pour revue; aucune piste CapCut n’a été modifiée.

## Validation réalisée

- `cargo check --locked --jobs 2` réussit après le changement d’interface; `cargo build --locked --jobs 2` reconstruit `native/track-content-desktop/target/debug/track-content-desktop.exe` en 1 min. Cinq avertissements `dead_code` existent dans des fonctions non liées à cette correction.
- `git diff --check` ciblé ne relève pas d’erreur de whitespace. `rustfmt --check` a repéré deux écarts dans les lignes ajoutées; `rustfmt --edition 2024 native/track-content-desktop/src/app.rs` les a corrigés.
- L’artefact MP4, son entrée de registre et son contenu image/son sont vérifiés indépendamment de la capture utilisateur.
- L’interface réelle après reconstruction n’a pas été observée dans cette session. La capture utilisateur est antérieure au changement; elle ne prouve pas que son instance chargée a le nouveau code. Aucun parcours de clic en fenêtre n’est déclaré validé.

## Prévention

- Quand l’utilisateur demande un aperçu « dans le panneau à côté », ne pas le renvoyer vers un écran central voisin : ouvrir ou offrir explicitement le panneau latéral.
- Distinguer le statut du run, l’existence de l’artefact, le contrôle technique du média et l’observation de la fenêtre réelle. Seuls les deux premiers ne prouvent pas qu’un lecteur est visible.
- Le MP4 n’est pas importé dans CapCut tant que l’utilisateur n’a pas examiné le rendu et demandé la suite.
