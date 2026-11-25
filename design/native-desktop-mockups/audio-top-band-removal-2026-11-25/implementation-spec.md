# Spécification d'implémentation — suppression du bandeau supérieur Audio

## Périmètre

Vue **Audio** (`EditingStudioView::AudioWorkshop`) du Studio natif Rust/egui :
- `native/track-content-desktop/src/app/editing_studio_audio_ui.rs`
- `native/track-content-desktop/src/app/editing_studio_audio_ui/timeline_toolbar.rs`

## Contrats à préserver

| Élément | Contrat |
|---|---|
| Raccourcis clavier | `Ctrl+Z` (Annuler), `Ctrl+Y` / `Ctrl+Maj+Z` (Rétablir) dans `handle_audio_workbench_shortcuts` inchangés |
| Boutons Annuler / Rétablir | `TimelineIcon::Undo` (`audio-timeline-undo`) et `TimelineIcon::Redo` (`audio-timeline-redo`) dans `draw_timeline_toolbar`, activés selon `can_undo()` / `can_redo()` |
| Sélecteur de chronologie | `editing_studio_composition_ui::composition_selector` affiché sous Windows quand `compositions.len() > 1`, avec un seul appel par frame (ID `studio-composition-select`) |
| Cible non-Windows | Bandeau supérieur conservé sous `#[cfg(not(windows))]` comme dans `editing_studio_text_audio_ui.rs` |
| Zone timeline vide | Sans composition active (`active.is_none()`), `paint_empty_timeline` inchangé |

## Modifications

1. **`src/app/editing_studio_audio_ui.rs` (`audio_workbench_ui`)**
   - Encadrer le bandeau supérieur (`inline_navigation`, `band`, `band_rect`, `STRIP()` et `SEPARATOR()`) par `#[cfg(not(windows))]`.
   - Sous Windows, la vue démarre directement avec `composition_render_status_ui` (si applicable) puis les panneaux `audio_workbench_full` / `audio_workbench_compact`.

2. **`src/app/editing_studio_audio_ui/timeline_toolbar.rs` (`draw_timeline_toolbar`)**
   - Calculer la zone droite (`right_ui`) en premier sur `(width * 0.45).min(260.0)` puis lire `right_used_left = right_ui.min_rect().left()`.
   - Allouer `left_ui` jusqu'à `(right_used_left - ITEM_SPACING).max(rect.left())` pour éviter tout chevauchement tout en laissant place à `composition_selector`.
   - Dans `left_ui`, après `TimelineIcon::Redo`, rendre sous `#[cfg(windows)]` lorsque `workspace.composition.compositions.len() > 1` : `vertical_separator(&mut left_ui)` suivi de `super::super::editing_studio_composition_ui::composition_selector(&mut left_ui, &mut workspace.composition)`.
   - Calculer `center_left = left_ui.min_rect().right() + ITEM_SPACING` et `center_right = right_used_left - ITEM_SPACING` pour afficher les commandes de zoom et de densité dès que l'espace disponible atteint `120.0` points (et le slider à partir de `310.0` points et `width >= ROOMY_WIDTH`).

## Critères d'acceptation

- Sous Windows, aucun bandeau `STRIP()` n'apparaît au-dessus des panneaux `Sources`, `Lecteur` et `Console & Mesures` dans **Audio**.
- `Annuler` et `Rétablir` restent accessibles en icônes dans la barre d'outils de la timeline Audio et au clavier.
- Lorsque le projet possède au moins 2 chronologies, `Chronologie 01 ▾` apparaît dans la barre d'outils de la timeline Audio sans chevaucher les contrôles voisins (large et compact).
- Aucune régression de compilation ni de tests sur `track-content-desktop`.

## Validation et limites

- `rustfmt --edition 2024 --check --config skip_children=true native/track-content-desktop/src/app/editing_studio_audio_ui.rs` : réussi.
- `git diff --check` sur `editing_studio_audio_ui.rs` et `editing_studio_audio_ui/timeline_toolbar.rs` : réussi.
- `cargo test --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop editing_studio_audio_ui -- --test-threads=2` : **32 réussis, 0 échec**.
- `cargo test --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop windows_studio_views_omit_duplicate_top_title_and_free_top_space -- --test-threads=2` : **1 réussi, 0 échec**.
- Non vérifié en capture post-build : `Build-AgentUpdate.mjs --diagnostics` échoue sur des erreurs préexistantes dans `editing_studio_text_audio_ui.rs` (`text_audio_captions_open` / `text_motion_skills_open` absents de `EditingStudioUiState`). Le binaire en cours d'exécution chez l'utilisateur n'a pas été relancé.
