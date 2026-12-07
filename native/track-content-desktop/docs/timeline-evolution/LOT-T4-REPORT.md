# Rapport d'implémentation — Lot T4 : Glisser-déposer CapCut, Auto-Scroll Réactif & Correction des Anomalies Timeline

## 1. Résumé des modifications réalisées

1. **Backend Rust (`studio_data.rs`, `studio_timeline_ops.rs`) :**
   - Ajout de `TrackMediaFamily`, `clip_is_audio`, `track_media_family`, `is_track_compatible_with_clip`, `create_track_at_index` et `choose_or_insert_stack_track_id` dans `studio_data.rs`.
   - Ajout de `insert_track_at_index: Option<usize>` dans `MoveClipsRequest` et parsing de `insertTrackAtIndex` dans `handle_composition_move_clips`.
   - Mise à jour de `apply_move_clips` : création de piste à index exact, garde de compatibilité de famille sur `main_track_magnet`, et auto-empilement CapCut sans rebond vers la piste d'origine.
   - Ajout des 3 tests unitaires demandés dans `studio_timeline_ops::tests`.

2. **Store & Actions UI v2 (`studio.svelte.ts`, `studioActions.ts`) :**
   - Ajout de `insertTrackAtIndex?: number` dans `moveClips` et `moveClipsAction`.

3. **Moteur de drag & forme d'onde (`timelineDrag.ts`, `timelineMediaVisuals.ts`) :**
   - Extension de `ClipDragState` (`movingIsAudio`, `insertTrackAtIndex`, `willAutoStack`, `targetTrackIncompatible`).
   - Ajout de `getTrackFamily` et `isTrackFamilyCompatible`.
   - Mise à jour de `findLaneHitWithLock` (zones `aboveFirst` avec garde `scrollTop <= 2`, `between` à 5 px sur `data-track-index`, `belowLast`).
   - Correction de `computeAutoScrollDelta` avec `laneHeadersWidth` et clamping doux au-delà des bords.
   - Mise à jour de `updateClipDragOnMove` avec pointeur virtuel `{ clientX, clientY, ctrlKey }` pour le recalcul continu dans le RAF `ensureAutoScroll`.
   - Forme d'onde audio HD adaptative (120 à 2048 points, stride 256) et `buildWaveformPath` en un seul `<path>` SVG.

4. **Modularisation & UX (`TimelineTracksArea.svelte`, `StudioTimelineStrip.svelte`, `TimelineRuler.svelte`, `studio-timeline.css`) :**
   - Extraction de `TimelineTracksArea.svelte` depuis `StudioTimelineStrip.svelte`.
   - Capture pointeur sur `tracksScrollEl`, recalcul continu du drag dans `ensureAutoScroll`, masquage de `rulerHover` et des infobulles `title` pendant le drag, clamping de `.tl-delta-pill` sous la règle.
   - Indicateur horizontal `.tl-insert-indicator`, retours visuels `.drag-target-valid` / `.drag-target-autostack` / `.drag-target-locked`, contraste des couloirs vides, scrollbars lisibles et style `.tl-clip-wave path`.

---

## 2. Résultats des vérifications (Section 7)

| Vérification | Commande | Code retour | Résultat |
|---|---|---|---|
| Svelte / TypeScript | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | `0` | 0 erreur (75 warnings préexistants) |
| Build UI v2 | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | `0` | `dist/index.html` généré en 24.30s |
| Cargo check | `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` | `0` | 0 erreur |
| Cargo clippy | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` | `0` | 0 erreur, 0 warning |
| Tests `studio_timeline_ops` | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_timeline_ops --jobs 2` | `0` | 12 passed, 0 failed (dont les 3 nouveaux tests) |
| Tests `studio_data` | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_data --jobs 2` | `0` | 2 passed, 0 failed |

---

## 3. Contrôle du budget de modularité (UI v2)

| Fichier | Taille (octets) | Limite | Statut |
|---|---|---|---|
| `TimelineTracksArea.svelte` | 18 216 | <= 28 Ko | Conforme |
| `StudioTimelineStrip.svelte` | 39 309 | < 45 Ko | Conforme |
| `timelineDrag.ts` | 21 791 | < 45 Ko | Conforme |
| `timelineMediaVisuals.ts` | 7 625 | < 45 Ko | Conforme |
| `TimelineRuler.svelte` | 6 916 | < 45 Ko | Conforme |
| `studio.svelte.ts` | 45 329 | <= 46 Ko | Conforme |
| `studioActions.ts` | 27 332 | < 45 Ko | Conforme |
| `studio-timeline.css` | 18 997 | < 45 Ko | Conforme |

---

## 4. Revalidation post-audit T4

Suite à l'audit ([LOT-T4-AUDIT.md](LOT-T4-AUDIT.md)), les 5 correctifs chirurgicaux (`studio_timeline_ops.rs`, `timelineDrag.ts`, `studio-timeline.css`, `StudioTimelineStrip.svelte`, `TimelineTracksArea.svelte`) et le test de non-régression `move_clips_insert_track_at_index_zero_with_magnet_preserves_start_time` ont été appliqués et revalidés :

| Vérification | Commande | Code retour | Résultat |
|---|---|---|---|
| Svelte / TypeScript | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | `0` | 0 erreur (75 warnings préexistants) |
| Build UI v2 | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | `0` | `dist/index.html` régénéré en 23.69s |
| Cargo check | `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` | `0` | 0 erreur |
| Cargo clippy | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` | `0` | 0 erreur, 0 warning |
| Tests `studio_timeline_ops` | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_timeline_ops --jobs 2` | `0` | **13 passed, 0 failed** (incluant `move_clips_insert_track_at_index_zero_with_magnet_preserves_start_time`) |
| Tests `studio_data` | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_data --jobs 2` | `0` | **2 passed, 0 failed** |
