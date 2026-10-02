# Statut du lecteur Quiz vidéo

## Contexte

Track Content Desktop, audit de parité natif, le 2 octobre 2026.

## Symptôme observé

Le catalogue natif et le README affirmaient que Quiz vidéo n’avait pas de lecteur MP4 intégré et ouvrait la vidéo dans le lecteur Windows par défaut.

## Cause confirmée

`quiz_video_module_screen` affiche les artefacts enregistrés et appelle `artifact_video_preview_screen`. Les artefacts vidéo exposent l’action « Aperçu intégré », qui passe par `module_artifact_actions` et son lecteur FFmpeg partagé dans la fenêtre Desktop. Le statut et le README n’avaient pas suivi cette intégration.

## Résolution

- Le statut de `quiz-video` décrit maintenant l’aperçu MP4 dans le lecteur vidéo partagé.
- Le statut de `dynamic-text` avait le même défaut; son README et son catalogue indiquent maintenant également le lecteur partagé.
- Les paragraphes README des deux modules ont été corrigés.
- Le test `partial_module_status_matches_connected_desktop_adapters` vérifie la présence du lecteur partagé et interdit le retour des affirmations périmées.

## Prévention

- Avant d’affirmer qu’un écran n’a pas de fonction, suivre le rendu de l’écran, ses actions d’artefact et les composants partagés.
- Distinguer l’existence du code du lecteur de sa validation visuelle et de son exécution sur le paquet installé.
- Garder le statut de parité honnête : présence du lecteur ne valide ni le rendu Remotion ni son usage dans une installation.

## Validation

- `cargo test --locked --manifest-path native/track-content-desktop/Cargo.toml` : 116 réussis, 0 échec, 1 test D1 local ignoré.
- `git diff --check` : code 0; seules les notifications habituelles de conversion LF/CRLF ont été émises.
- Recherche des formulations « pas de lecteur » dans les sources non générées : aucune affirmation périmée ne subsiste dans le catalogue ou les guides actifs.

## Limites / risques

Le paquet installé r27 précède ces corrections de description. Aucun rendu MP4 n’a été lancé et le lecteur n’a pas été inspecté visuellement dans ce travail; la migration complète des 18 modules reste en cours.
