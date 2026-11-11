# Ouverture immédiate du modal TTS — 10 novembre 2026

## Contexte

Studio de montage natif, atelier Audio. L’utilisateur signale qu’il ne parvient plus à ouvrir la fenêtre TTS et joint une capture vidéo.

## Symptôme observé

La vidéo ne dure qu’une frame d’environ 33 ms : elle montre le bouton « + Générer une voix TTS » et aucun modal, mais ne contient pas de séquence de clic permettant de conclure depuis les pixels seuls. `agent-control.mjs status` indique qu’aucune session Desktop live n’est ouverte.

## Cause confirmée

`Response::clicked()` déclenche l’ouverture au relâchement du bouton. Le même frame appelle ensuite `render_tts_generation_modal`, dont la fermeture lisait directement `pointer.button_released(Primary)` pour toute la surface de l’atelier hors du panneau. Le relâchement d’ouverture se trouvant à l’extérieur du panneau centré, le modal était fermé immédiatement.

## Résolution

`editing_studio_audio_ui.rs` centralise désormais l’ouverture et enregistre le numéro de frame egui dans les données temporaires du contexte. Le rendu du modal consomme ce marqueur et ignore seulement le relâchement du frame d’ouverture. Le bouton Sources et les trois commandes agent qui ouvrent le modal passent par cette fonction. Les clics extérieurs ultérieurs, Échap et les bornes de la surface restent actifs.

## Prévention

Toute entrée qui ouvre cette modale doit appeler la transition centralisée. Une fermeture basée sur les événements pointeur bruts doit tenir compte du frame qui a ouvert la fenêtre, afin que le même relâchement ne joue pas deux rôles. La zone du fond doit continuer à respecter les bornes de la surface propriétaire.

## Validation

`git diff --check` passe. Un test de non-régression simule le relâchement du bouton et vérifie que le modal reste ouvert; il n’a pas été exécuté, car l’ordonnanceur signale un bail actif `cargo-target:native-track-content-desktop`. Aucun binaire ou rendu live post-correction n’a été vérifié : la session Desktop est arrêtée.

## Limites / risques

La capture fournie ne documente pas l’interaction et ne permet pas de confirmer le comportement de la fenêtre après compilation. Le test ajouté et le build natif attendent la libération du bail Cargo partagé.
