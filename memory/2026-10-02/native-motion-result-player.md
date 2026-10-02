# Lecteur des résultats Motion Desktop

## Contexte

Track Content Desktop, raccordement des résultats du workspace Remotion du module Motion, le 2 octobre 2026.

## Symptôme observé

Les MP4 Motion avaient un bouton « Lire le MP4 » qui ouvrait le lecteur Windows associé. Cela faisait sortir l’aperçu de l’application Desktop alors que les résultats des autres modules peuvent utiliser le lecteur intégré partagé.

## Cause confirmée

`motion_templates_screen` listait les artefacts avec des commandes d’ouverture spécifiques (`explorer.exe` et `rundll32.exe`). Elle n’appelait ni `module_artifact_actions`, qui vérifie les artefacts et propose « Aperçu intégré », ni `artifact_video_preview_screen`, qui dessine le lecteur partagé.

## Résolution

- Les artefacts Motion utilisent maintenant `module_artifact_actions`, donnant les mêmes contrôles vérifiés, copie de contenu et enregistrement d’une copie que les autres écrans.
- L’écran Motion appelle `artifact_video_preview_screen` après la liste; la vidéo sélectionnée est lue dans le lecteur partagé de Desktop.
- Le catalogue CLI, la matrice de parité et le README indiquent maintenant que les MP4 sont prévisualisables depuis Motion; ils distinguent cette fonction du rendu animé spécialisé des 53 séquences, toujours incomplet.

## Prévention

- Réutiliser les actions d’artefacts partagées pour les nouveaux écrans au lieu de lancer directement une application externe.
- Après un raccord d’artefact, afficher le composant de lecteur partagé dans l’écran appelant et garder le contrôle de chemin/empreinte du job.
- Ne pas confondre l’intégration du lecteur MP4 avec l’aperçu animé des séquences ou la parité complète Motion.

## Validation

- `cargo test --locked --manifest-path native/track-content-desktop/Cargo.toml` : 116 réussis, 0 échec, 1 test D1 local ignoré; le code compile et les assertions catalogue passent.
- `git diff --check` : code 0; seules les notifications habituelles LF/CRLF apparaissent.
- Aucun MP4 de production n’a été rendu; aucun projet CapCut n’a été ouvert ou modifié.

## Limites / risques

Le paquet installé r27 ne contient pas cette correction; elle doit entrer dans le prochain paquet. Le rendu animé interactif spécialisé, les WebM des 53 séquences, les raccords CapCut et l’inspection visuelle de l’installation restent à valider.
