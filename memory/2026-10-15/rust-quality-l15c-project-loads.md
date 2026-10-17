# L15c — Chargements de projets Comparaison et Médias

Date : **15 octobre 2026**

## Constat

Les écrans Comparaison et Médias appelaient `Database::open()` et plusieurs requêtes SQLite depuis leurs fonctions `ensure_*_loaded`, invoquées pendant le rendu egui. Un projet volumineux ou un profil lent pouvait donc bloquer la fenêtre. Si la lecture échouait, l’identifiant de projet ne passait pas à l’état chargé; le rendu réessayait alors la même ouverture à chaque image. Le catalogue Médias recalculait aussi son index de rapprochement dans ce chemin synchrone.

## Correction appliquée

- Le chargement Comparaison (révision et artefacts) s’exécute maintenant dans un worker; le résultat est appliqué uniquement si le `projectId` est toujours actif.
- Le chargement Médias (révision, artefacts, actifs médias, opérations et rapprochement du catalogue) s’exécute aussi dans un worker.
- Les écrans montrent un état de chargement, ignorent une réponse appartenant à un projet quitté et arrêtent les tentatives automatiques après une erreur. Une action explicite relance le chargement.
- Le catalogue Médias non enregistré reste en mémoire lors d’un changement de projet; l’écran demande de revenir au projet propriétaire avant de reprendre.

Ces changements retirent les requêtes SQLite et le rapprochement du thread UI pour ces deux chargements. Aucune durée d’ouverture ou amélioration de latence n’a été mesurée.

## Contrôles

- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit sous le bail partagé du scheduler (4 096 Mio, 2 threads, `cargo-target:native-track-content-desktop`). La compilation signale une cible `src/main.rs` déclarée deux fois et des avertissements sur des variables/membres inutilisés dans `terminal.rs` et les modules Flow; aucun avertissement ne vise les changements de chargement.
- `rustfmt --edition 2024 --config skip_children=true --check` sur les quatre fichiers touchés réussit.
- `git diff --check` ciblé réussit.
- Aucun test automatisé ni essai dans une fenêtre réelle n’a été exécuté pendant cette tranche.

## Suite requise

L15c reste ouvert. La prochaine tranche doit déplacer `save_comparison_draft`/`export_comparison_plan` et `save_media_catalog`, puis traiter les reçus Capture/conversion et leurs écritures SQLite (`capture_ui.rs`), les opérations fichiers/SQLite de CapCut (`capcut_ui.rs`) et le chargement DB/fichier de Voice (`voice_ui.rs`). Les tests avec I/O bloquante, erreurs injectées et reçus périmés, l’audit complet des limites d’octets et une mesure de latence restent à réaliser avant de fermer L15c ou d’annoncer un gain mesuré.

Une première commande de recherche a échoué car elle employait l’expansion de chemins Bash sous PowerShell. Elle n’a rien exécuté; les recherches ont été reprises avec des chemins PowerShell explicites.
