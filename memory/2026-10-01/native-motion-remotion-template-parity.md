# Workspace natif des templates Remotion Motion

## Faits observés

- Le catalogue natif est généré depuis `app/domain/motion-template-catalog.ts` et contient 123 templates, dont des templates classiques et des chaînes multi-outils.
- Le workspace egui est lié au `projectId`; il conserve réglages, média et storyboard dans SQLite et la bibliothèque Desktop.
- Les demandes de précontrôle/rendu sont versionnées et fermées. Le runner local vérifie le catalogue, les médias, Remotion, FFmpeg, Chromium headless, la destination et les ressources, puis inscrit un MP4 contrôlé dans les résultats.
- Une incohérence du moteur existant a été confirmée : `provided-images` permet des emplacements vides dans le contrat `/tools`, mais le service Remotion exigeait auparavant que toutes les images soient présentes. Le contrôle a été corrigé : une image reste requise hors mode vidéo, les emplacements vides de ce mode sont admis.

## Changements réalisés

- Séparation visible des templates classiques et chaînes multi-outils; détails affichés pour mouvement, profil, transition, effet, disposition, automatisation, entrées, paramètres, sorties et étapes déclarées du pipeline.
- En mode « Images fournies », le storyboard peut ajouter, retirer et réordonner des emplacements. Une copie d’image peut être enregistrée après vérification de l’appartenance au projet, des métadonnées et de l’empreinte.
- Les recettes d’automatisation sont copiables, persistées comme artefacts de projet et exportables par `motion templates recipe <request.json>`. Les MP4 et JSON Motion sont listés depuis l’écran natif et peuvent être copiés ou ouverts avec les applications Windows associées.
- Documentation du catalogue CLI et de l’état partiel mise à jour.

## Cause, résolution et prévention

- Cause confirmée : le précontrôle du moteur Remotion ne distinguait pas le storyboard à cadence fixe du mode d’images fournies.
- Résolution : l’exigence du nombre exact d’images reste attachée au mode fixe; le mode fourni vérifie une image utilisable, avec blocage si le storyboard est vide.
- Prévention : garder un test du contrat runner pour ces deux modes et ne pas signaler la parité Motion complète tant que chaque option web, les 53 rendus spécialisés, le lecteur intégré, les pipelines exécutables, CapCut et l’installation autonome n’ont pas été validés.

## Validation

- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 104 réussis, 0 échec, 1 ignoré (import d’une vraie sauvegarde D1, variable `TRACK_CONTENT_TEST_D1_SOURCE` requise).
- `node --test tests/motion-template-runner-contract.test.mjs` : 2 réussis.
- `pnpm run scripts:doctor` : 81 entrées du registre, cohérence validée.
- Aucun rendu utilisateur complet, test CapCut sur copie, lecteur Remotion interactif intégré ou installateur autonome n’a été validé dans cette étape.
