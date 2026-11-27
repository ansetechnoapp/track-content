# Suppression de la latence de chargement de l’espace Visuels

## Constat

L’ouverture de **Studio → Visuels** d’un projet de production prenait environ 47 secondes, dont l’essentiel dans une seule commande `ffprobe -show_frames` sur `medias/00000016/01_sources/b-roll/SC01_BROLL_pixabay-vallee-305242_raw.mp4`. Le document SQLite et les montages n’étaient donc visibles qu’après l’indexation complète des images de chaque vidéo trouvée dans `01_sources/`.

## Cause confirmée

`start_load` (thread `studio-script-visuals-load`) parcourait `01_sources/b-roll` et `01_sources/images` **avant** de renvoyer le document, et chaque MP4 passait par `inspect_media_cancellable`, qui indexe toutes les images (`-show_frames`) pour construire un `FrameIndex`. La galerie n’a besoin que des métadonnées d’en-tête : durée, dimensions, cadence. Le coût était donc payé deux fois — une indexation inutile et un chargement bloqué qui n’affichait rien entre-temps.

## Résolution

- `editing_studio::inspect_media_header_cancellable` : sonde d’en-tête dédiée (`-show_entries format=…:stream=…`, sans `-show_frames`), réutilisée par `inspect_media_cancellable`, qui conserve son contrat et son `FrameIndex` pour les appelants qui en ont besoin.
- Migration SQLite `user_version` 16 → 17 avec `local_media_probe_cache`, clé `(canonical_path, byte_len, modified_key)` : à la réouverture d’un projet inchangé, ni octet relu ni `ffprobe` relancé. Le cache n’altère aucun `ScriptVisualDocument` existant.
- Nouveau sous-module `app/editing_studio_script_visuals_ui/local_sources.rs` (pré-filtrage d’extensions, normalisation de chemins, cache, scan) : `start_load` ne fait plus que les lectures SQLite, puis un thread `studio-script-visuals-local-scan` annulable livre les candidats un par un via `poll_scan`.
- Les sources découvertes sont ajoutées **sans `mark_dirty`** : la galerie se remplit sans auto-sauvegarde non sollicitée, et `local_scan_running` reste hors de `busy_state` pour que la vue demeure interactive.

## Prévention

Une sonde de galerie ne doit jamais emprunter un chemin qui décode le média entier. Avant d’ajouter un appel dans le thread de chargement d’une vue, vérifier ce que l’utilisateur voit immédiatement : ici, les requêtes SQLite suffisent, tout le reste est une découverte progressive.

## Mesure et validation

Sur la machine de développement, commande identique au code pour le même fichier de 40 195 924 octets :

- index complet `-show_frames` (ancien chemin) : **35,5 s** ;
- sonde d’en-tête seule (nouveau chemin) : **0,47 s**, désormais hors du thread de chargement et mémorisée en base.

Contrôles exécutés après les dernières corrections (`local_sources.rs` : sonde d’en-tête MP4 avant SHA-256, contrôle des chemins bruts/canonisés, `continue` sur message de génération obsolète sans arrêter le scan actif ; `agent_snapshot.rs` : `.to_owned()` pour `gui-diagnostics`) : `cargo fmt --check`, `cargo check --all-targets --features gui-diagnostics`, les filtres de tests `media` (100 réussis, 1 ignoré), `storage` (37 réussis), `script_visuals` (68 réussis), `local_sources` (5 réussis), `git diff --check` et `cargo build --bin track-content-desktop` (`target/debug/track-content-desktop.exe` recompilé, 84 517 888 octets).

Limite : le test d’intégration `no_unprotected_commands` (lancé avant les dernières retouches) échoue de façon préexistante sur `src/editing_studio/code_artifacts_scanner.rs` (hors périmètre de ce lot) ; l’ouverture interactive de la fenêtre Desktop sur le projet `00000016` reste à vérifier visuellement après relance du binaire.
