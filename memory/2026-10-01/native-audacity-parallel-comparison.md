# Comparaison simultanée A/B du pipeline Audacity Desktop

## Contexte

Le 1er octobre 2026, poursuite de la migration native de `/tools`, module Audio/Audacity de Track Content Desktop.

## Symptôme observé

Le workspace savait consulter les sorties d’un run Audacity et en écouter un fichier à la fois. Il n’offrait pas de comparaison directe des variantes produites par la même prise.

## Cause confirmée

Le panneau `audacity.run-files` ne proposait qu’une préécoute unitaire. Il disposait déjà des chemins Desktop, tailles et SHA-256 des sorties; le lecteur MCI commun a depuis reçu des alias uniques afin que chaque lecteur adresse son instance Windows indépendamment.

## Résolution

- Le workspace accepte la sélection de deux à quatre sorties audio disponibles dans le run Audacity affiché.
- Les fichiers non audio, absents, vides, sans SHA-256 valide ou supérieurs à 32 Mio sont exclus.
- Une préparation en arrière-plan convertit les fichiers l’un après l’autre avec `prepare_preview`, qui recalcule et vérifie le SHA-256. Le cache WAV total est limité à 64 Mio.
- Les sorties sont ouvertes avec des alias MCI distincts. « Tout lire ensemble » repart de zéro; arrêt, fermeture, changement de run et sortie de l’action nettoient les lecteurs et fichiers temporaires.
- L’écoute unitaire ferme le comparatif en cours et réciproquement, pour éviter deux sessions de lecture concurrentes dans ce workspace.
- `native/track-content-desktop/docs/tool-parity.md` et la section Audacity du guide vidéo décrivent ce parcours et ses limites.

## Prévention

Ne comparer que les sorties du run courant inscrites dans le reçu `audacity.run-files`. Garder le contrôle de stockage Desktop, vérifier à nouveau les empreintes au moment de la conversion et borner les fichiers temporaires avant d’ouvrir MCI.

## Validation

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml -- --skip imports_real_project_production_to_a_temporary_desktop_copy_when_configured` : 95 réussis, 0 échec, 1 ignoré; le test opt-in d’import réel a été filtré.
- Le test `comparison_only_lists_available_bounded_audio_files_with_hashes` garde seulement les sorties audio disponibles, bornées et dotées d’une empreinte correcte.
- `git diff --check` : réussi pour les fichiers modifiés de cette tranche.

## Limites / risques

Aucun vrai run Audacity n’a été comparé après ce changement. Le son MCI simultané, l’interface visuelle Release, la reprise d’un run après interruption, l’essai d’écriture sur une copie CapCut et le paquet installé n’ont pas été vérifiés dans cette étape.
