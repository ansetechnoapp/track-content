# L3 — Extraction du comparateur audio Audacity

## Contexte

Réforme structurelle du Desktop Rust dans le dépôt partagé, le 7 octobre 2026. `TrackContentApp` cumulait six champs et le rendu/cycle de vie du comparateur A/B Audacity, répartis dans `app.rs`. Un diff indépendant de Focus/Restore et de confirmation d’écriture était déjà présent dans ce fichier; il a été préservé.

## Symptôme observé

Le comparateur gérait sélection de 2 à 4 sorties, préparation asynchrone des WAV, création/lecture/arrêt des lecteurs, erreurs et suppression des caches dans le shell de 29 014 lignes. Ses transitions étaient dispersées entre l’écran, `update`, la fermeture d’application et la sortie de l’espace audio.

## Cause confirmée

Le lecteur Audacity avait un état de cycle de vie cohérent, mais ses champs (`run_id`, sélection, lecteurs, canal, chargement, erreur) étaient stockés individuellement dans `TrackContentApp`; ses méthodes UI et de nettoyage étaient dans le gros `impl`. Le sujet est une responsabilité de structure, pas un incident audio constaté.

## Résolution

- Les six champs ont été remplacés par un `AudacityComparisonState` dans `app/audacity_comparison_ui.rs`.
- L’écran, la préparation/polling, les commandes de lecture et le nettoyage sont maintenant regroupés dans ce sous-module; le shell conserve la coordination avec l’aperçu audio partagé et les transitions de surface.
- Les deux constructeurs utilisent `Default`. Le polling par frame, le nettoyage à l’arrêt et la remise à zéro en quittant l’espace audio délèguent au nouvel état.
- Le test existant de filtrage des sorties reste dans `app.rs`; aucun comportement UI ou stockage n’a été modifié.

## Prévention

Extraire un domaine complet quand ses données et son cycle de vie sont cohésifs. Garder dans `TrackContentApp` l’orchestration inter-domaines, et faire déléguer les points de cycle de vie au composant propriétaire. Ne pas réorganiser tout `app.rs` en une seule passe ni écraser les modifications partagées.

## Validation

- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : réussi sous bail partagé (4 096 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`). Cinq avertissements `dead_code` préexistants restent dans `dossiers.rs`, `storage.rs` et `tools_web_workspace.rs`; aucun nouveau warning d’extraction.
- Test ciblé `comparison_only_lists_available_bounded_audio_files_with_hashes` : 1 réussi.
- Suite Rust complète avec `--test-threads=2` : 206 réussis, 0 échec, 1 test D1 ignoré (207 découverts).
- Le nouveau module a été formaté; `git diff --check` passe. L’écart rustfmt global préexistant d’`app.rs` n’a pas été reformatté.

## Limites / risques

La suite compile et teste les constructeurs et contrats existants, mais n’exerce pas l’ouverture réelle de lecteurs waveOut, l’écoute du son ni l’interface graphique. Ces validations nécessitent une observation Desktop. Aucun fichier CapCut ou dossier de production n’a été utilisé.
