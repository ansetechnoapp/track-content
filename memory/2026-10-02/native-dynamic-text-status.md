# Statut du lecteur vidéo Texte dynamique

## Faits observés

- `dynamic_text_module_screen` affiche les résultats propres au module puis appelle `artifact_video_preview_screen`.
- Le lecteur vidéo partagé accepte les artefacts du projet Desktop et affiche ses contrôles intégrés.
- `tool_catalog.rs` disait néanmoins que le module Texte dynamique n’avait pas de lecteur vidéo intégré.

## Cause confirmée

Le statut natif du catalogue était périmé après l’ajout du lecteur partagé. La GUI et la matrice de parité concordaient déjà sur l’existence du lecteur; seule la description publiée par `track-content-desktop tool dynamic-text` était fausse.

## Résolution appliquée

- Statut corrigé pour préciser que l’aperçu MP4 passe par le lecteur partagé des artefacts.
- Texte de l’aperçu statique corrigé : il distingue maintenant l’aperçu des réglages du rendu Remotion et indique où apparaît le MP4 enregistré.
- Le statut conserve les limites encore valides : l’action de rendu CLI exige l’approbation Desktop et le parcours de rendu installé reste à valider.
- Ajout d’assertions empêchant le retour du libellé « pas de lecteur ».

## Prévention à conserver

- Vérifier les appels de l’écran et les composants de résultats avant de déclarer une fonction absente.
- Distinguer la présence d’un chemin UI de la validation visuelle ou de son test sur installation.
- Le snapshot r27 a été assemblé avant cette correction de libellé; ne pas lui attribuer la nouvelle description. La correction doit entrer dans le prochain paquet produit.

## Validation réalisée

- `cargo test --locked --manifest-path native/track-content-desktop/Cargo.toml` : 116 réussis, 0 échec, 1 test opt-in D1 ignoré.
- Le smoke du dossier r27 a validé le précontrôle Texte dynamique installé; il ne lance pas le rendu MP4.
- Aucun rendu accepté par l’interface ni contrôle visuel du lecteur n’a été réalisé dans cette correction.
