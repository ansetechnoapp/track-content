# L15a — Isolation du cache des tâches Sites

**Date : 14 octobre 2026**  
**Statut : sous-lot terminé; L15 reste en cours**

## Constat

`Workspace::poll` mettait `jobs_project_id` à jour avant la lecture SQLite. Si le projet A était affiché, puis que la lecture du projet B échouait, `jobs` gardait les lignes de A alors que l’écran de tâches les affichait sous B. Les boutons de pause, reprise et annulation restaient actifs. Le téléchargement reconstruisait une demande pour le projet courant à partir d’une ligne précédente; son précontrôle rejetait certains croisements, mais les transitions restaient une action possible sur l’ancien `request_id`.

## Correction

- Au premier poll suivant un changement de projet, vider les tâches précédentes avant d’ouvrir SQLite et enregistrer l’identité du nouveau cache.
- Si un rafraîchissement échoue ensuite pour ce même projet, ne pas vider ses dernières lignes valides.
- Dans `tasks_panel`, n’afficher et ne rendre actionnables que les lignes dont l’identité de cache correspond au `project_id` du panneau.
- Le helper testé ne touche pas au cache lorsque le projet demandé est identique. Le test porte sur cette transition d’état; il n’injecte pas encore d’échec SQLite réel. Les requêtes, mutations et opérations répétées SQLite restent synchrones à ce stade; elles sont traitées par L15b/L15c.

Cette correction est une garde de cohérence de contexte, pas encore une preuve d’absence de blocage UI. Eframe appelle `App::update` à chaque nouveau rendu; les polls doivent donc rester courts et les accès bloquants seront déplacés dans le sous-lot suivant ([eframe — `App`](https://docs.rs/eframe/0.33.3/eframe/trait.App.html)). Pour ce déplacement, la UI peut lire les résultats via `Receiver::try_recv` et un worker peut demander un repaint à la fin ([Rust — `Receiver`](https://doc.rust-lang.org/std/sync/mpsc/struct.Receiver.html), [egui — `Context`](https://docs.rs/egui/0.33.3/egui/struct.Context.html)). Les changements fréquents d’état devront coalescer les refreshs; une file bornée doit signaler sa saturation sans perdre silencieusement une mutation ([Rust — `sync_channel`](https://doc.rust-lang.org/std/sync/mpsc/fn.sync_channel.html)).

## Validation

- `rustfmt --edition 2024 --check native/track-content-desktop/src/sites.rs` : réussi.
- Test ciblé `sites::tests::changing_sites_project_invalidates_other_jobs_and_same_project_refresh_keeps_cache` : **1 réussi**.
- La suite complète a été lancée sous le verrou `cargo-target:native-track-content-desktop`; la compilation s’est arrêtée dans le fichier éditeur Studio modifié en parallèle. L’appel `design_board_modal(ctx, workspace, editor_ui, navigation_rect)` fournit quatre arguments alors que la définition actuelle en prend trois (`src/app/editing_studio_editor_ui.rs:103,273`), erreur E0061. Ce fichier utilisateur n’a pas été modifié. La suite complète reste à relancer après résolution de cette erreur.
- Aucun échec spécifique à `sites.rs` observé avant cet arrêt; les trois avertissements `unused_variables` de `terminal.rs` et l’avertissement de cible double persistent.

## Prochain travail ordonné

1. **L15b :** sortir des polls UI les accès Sites/Flow/favoris et le rafraîchissement du registre projet. Le worker Sites doit borner les commandes et retours, coalescer les lectures, porter projet+génération, préserver le cache du projet courant sur erreur et rendre visibles les erreurs de sauvegarde du journal favoris. Garder l’exécuteur de job distinct de l’acteur SQLite.
2. **L15c :** sortir la persistance des reçus et l’I/O des écrans Comparaison, Capture/conversion, CapCut, Media et Voix; borner les lectures/décodages avant allocation et permettre une reprise explicite après erreur.
3. **L15d :** terminer l’inventaire, puis traiter les opérations Credential Manager et le démarrage/arrêt CEF hors des callbacks egui; établir le comportement timeout/fermeture avant la revue L16 FFI.

Les audits détaillés de Sites et des écrans natifs ont été réalisés en lecture seule par les agents `rust_persistence_audit` et `rust_ui_runtime_audit`; la recherche de pratiques de workers s’est appuyée sur les documentations officielles listées ci-dessus. Aucun autre fichier fonctionnel n’a été modifié par ces audits.
