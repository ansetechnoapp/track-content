# Audit Architecte & Correctifs Chirurgicaux — Lot T4

- **Date :** 2026-12-06
- **Verdict d'audit :** **CORRECTIONS REQUISES (6 anomalies détectées à la relecture ligne par ligne)**
- **Destinataire :** Agent d'implémentation local.

L'implémentation globale du Lot T4 (compilation, Clippy, tests existants, modularité < 45 Ko) est propre et fonctionnelle, mais l'audit ligne par ligne a révélé **6 bugs concrets** (dont **1 bug critique backend** et **2 bugs visuels/ergonomiques majeurs frontend**) à corriger avant validation finale.

Appliquer **strictement** les 6 correctifs ci-dessous, puis relancer les vérifications et compléter `LOT-T4-REPORT.md`.

---

## Correctif 1 (CRITIQUE) — `native/track-content-desktop/src/ui_bridge/studio_timeline_ops.rs`

### Problème constaté
1. Dans `apply_move_clips`, `main_track_id` est lu **après** `create_track_at_index(composition, insert_idx)`. Lorsque l'utilisateur dépose un clip à `00:36.000` dans la zone d'insertion supérieure (`insertTrackAtIndex: Some(0)`) alors que `main_track_magnet == true` (état par défaut dans `studio.svelte.ts`), la nouvelle piste en index `0` devient `main_track_id`, `touched_main_track` passe à `true`, et `compact_track_clips` **téléporte le clip de `00:36.000` vers `00:00.000`**.
2. Lors d'un déplacement multi-clips / liés avec `insert_track_at_index` ou `create_track_on_drop`, la condition `if request.insert_track_at_index.is_some() || request.create_track_on_drop` court-circuitait aussi la détection de chevauchement pour les clips liés qui restent sur leur piste d'origine (`old_track`).

### Modification exacte dans `apply_move_clips`
1. Capturer `orig_main_track_id` **avant** le bloc `let resolved_target_track = ...` :
   ```rust
   let orig_main_track_id = composition.tracks.first().map(|t| t.track_id.clone());
   ```
2. Supprimer l'ancien `let main_track_id = composition.tracks.first().map(|t| t.track_id.clone());` situé après `resolved_target_track`.
3. Dans la boucle `for (clip_id, old_start, duration_us, old_track) in &items`, remplacer le calcul de `is_main` et `final_track` par :
   ```rust
   let moving_into_fresh_track = (request.insert_track_at_index.is_some()
       || request.create_track_on_drop)
       && resolved_target_track.as_deref() == Some(desired_track.as_str());
   let moving_is_audio = clip_is_audio(composition, clip_id);
   let ignore_refs: HashSet<&str> = ignore_owned.iter().map(String::as_str).collect();
   let is_main = !moving_into_fresh_track
       && orig_main_track_id.as_deref() == Some(desired_track.as_str())
       && is_track_compatible_with_clip(
           composition,
           &desired_track,
           moving_is_audio,
           &ignore_refs,
       );
   if is_main {
       touched_main_track = true;
   }
   let final_track = if moving_into_fresh_track {
       desired_track
   } else if request.main_track_magnet
       && is_main
       && composition.image_sequencers.is_empty()
   {
       desired_track
   } else {
       choose_or_insert_stack_track_id(
           composition,
           &desired_track,
           old_track,
           moving_is_audio,
           next_start,
           *duration_us,
           &ignore_refs,
       )?
   };
   ```
4. Après la boucle `for (clip_id, next_start, final_track) in &placements`, utiliser `orig_main_track_id` :
   ```rust
   if request.main_track_magnet
       && touched_main_track
       && composition.image_sequencers.is_empty()
       && let Some(ref main_tid) = orig_main_track_id
   {
       compact_track_clips(composition, main_tid);
   }
   ```
5. **Ajouter un test de non-régression** dans `studio_timeline_ops::tests` :
   ```rust
   #[test]
   fn move_clips_insert_track_at_index_zero_with_magnet_preserves_start_time() {
       let mut comp = sample_comp_with_text();
       let orig_track0 = comp.tracks[0].track_id.clone();
       comp.text_clips[0].start_us = 36_000_000;
       apply_move_clips(
           &mut comp,
           &MoveClipsRequest {
               clip_ids: vec!["text-1".into()],
               delta_us: 0,
               anchor_clip_id: Some("text-1".into()),
               target_track_id: None,
               create_track_on_drop: false,
               insert_track_at_index: Some(0),
               main_track_magnet: true,
           },
       )
       .expect("insert track at index 0 with magnet preserves timestamp");
       assert_eq!(comp.tracks.len(), 2);
       assert_ne!(comp.tracks[0].track_id, orig_track0);
       assert_eq!(comp.text_clips[0].track_id, comp.tracks[0].track_id);
       assert_eq!(comp.text_clips[0].start_us, 36_000_000);
   }
   ```

---

## Correctif 2 (MAJEUR) — `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/timelineDrag.ts`

### Problème constaté
Dans `findLaneHitWithLock`, la garde `if (clientY < firstRect.top)` ne couvre **pas** le scénario scrollé vers le bas (`scrollTop > 2`) avec en-tête/règle fixe : lorsque le curseur monte sur la règle fixe (`clientY < scrollRect.top`), `firstRect.top` se trouve déjà au-dessus de `scrollRect.top` (`firstRect.top < clientY < scrollRect.top`), si bien que la boucle `for` sélectionne une piste **cachée derrière la règle** au lieu de rester sur la première piste visible pendant l'auto-scroll. Le même décalage survient sous `scrollRect.bottom` quand on n'est pas encore en bas du scroll.

### Modification exacte dans `findLaneHitWithLock`
Remplacer le bloc compris entre `const scrollRect = tracksScrollEl?.getBoundingClientRect();` et la boucle `for` par :

```ts
  const maxScrollTop = tracksScrollEl
    ? Math.max(0, tracksScrollEl.scrollHeight - tracksScrollEl.clientHeight)
    : 0;

  // 1. Curseur au-dessus du viewport visible (sur la regle fixe)
  if (scrollRect && clientY < scrollRect.top) {
    if (scrollTop <= 2) {
      return {
        trackId: null,
        belowLast: false,
        aboveFirst: true,
        insertTrackAtIndex: 0,
        trackLocked: false,
      };
    }
    const visibleFirst =
      lanes.find((lane) => lane.getBoundingClientRect().bottom > scrollRect.top + 4) ?? lanes[0];
    const trackId = visibleFirst.dataset.trackId ?? null;
    return {
      trackId,
      belowLast: false,
      aboveFirst: false,
      insertTrackAtIndex: null,
      trackLocked: trackId ? lockedTrackIds.has(trackId) : false,
    };
  }

  // 2. Curseur sous le viewport visible alors qu'il reste encore du scroll vers le bas
  if (scrollRect && clientY > scrollRect.bottom && scrollTop < maxScrollTop - 2) {
    let visibleLast = lanes[lanes.length - 1];
    for (let i = lanes.length - 1; i >= 0; i -= 1) {
      if (lanes[i].getBoundingClientRect().top < scrollRect.bottom - 4) {
        visibleLast = lanes[i];
        break;
      }
    }
    const trackId = visibleLast.dataset.trackId ?? null;
    return {
      trackId,
      belowLast: false,
      aboveFirst: false,
      insertTrackAtIndex: null,
      trackLocked: trackId ? lockedTrackIds.has(trackId) : false,
    };
  }

  // 3. Haut de la toute premiere piste quand scrollTop == 0 (zone d'insertion index 0)
  if (clientY <= firstRect.top + 4 && scrollTop <= 2) {
    return {
      trackId: null,
      belowLast: false,
      aboveFirst: true,
      insertTrackAtIndex: 0,
      trackLocked: false,
    };
  }
```

---

## Correctif 3 (MAJEUR) — `native/track-content-desktop/resources/ui-v2/src/styles/studio-timeline.css`

### Problèmes constatés
1. `.tl-insert-indicator` fait `height: 4px` alors que `.tl-drop-ghost` à l'intérieur a `top: 3px; bottom: 3px;` -> le fantôme du clip est écrasé à **0 px de hauteur**.
2. `.tl-insert-indicator-pill` utilise `left: 10px;` alors que `.tl-headers` (`position: sticky; left: 0; width: var(--tl-head-w, 172px); z-index: 15`) recouvre les premiers pixels à gauche lors d'un scroll horizontal -> la pilule `+ Nouvelle piste ici` disparaît derrière la colonne d'en-têtes.
3. `.tl-lane:nth-child(even)` compte les `.tl-gridline` précédents, faisant clignoter le zébrage des pistes au zoom.

### Modifications exactes dans `studio-timeline.css`
1. Remplacer `.tl-lane:nth-child(even)` par :
   ```css
   .tl-lane.is-even {
     background: color-mix(in srgb, var(--text-primary) 2.5%, transparent);
   }
   ```
2. Dans `.tl-insert-indicator-pill`, remplacer `left: 10px;` par :
   ```css
   left: calc(var(--tl-head-w, 172px) + 12px);
   ```
3. Ajouter immédiatement après `.tl-insert-indicator-pill` :
   ```css
   .tl-insert-indicator .tl-drop-ghost {
     top: 50%;
     bottom: auto;
     height: 26px;
     transform: translateY(-50%);
     background: color-mix(in srgb, var(--accent) 26%, var(--bg-panel));
     box-shadow: 0 3px 10px rgba(0, 0, 0, 0.25);
     z-index: 17;
   }
   ```

---

## Correctif 4 (MAJEUR) — `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`

### Problèmes constatés
1. `createTrackDropArmed` est vrai dès que `clipDrag.createTrackOnDrop` est vrai — même lors d'une insertion en haut (`index 0`) ou entre deux pistes — ce qui arme à tort la piste fantôme du bas et duplique les ghosts.
2. Quatre imports inutilisés subsistent après l'extraction de `TimelineTracksArea.svelte` (`Icon`, `formatRulerLabel`, `clipKeyframeDots`, `clipVisualBadges`).

### Modifications exactes dans `StudioTimelineStrip.svelte`
1. Retirer les 4 imports inutilisés : `Icon`, `formatRulerLabel`, `clipKeyframeDots`, `clipVisualBadges`.
2. Remplacer la définition de `createTrackDropArmed` par :
   ```ts
   const insertingAtBottom = $derived(
     clipDrag?.mode === 'move' &&
       clipDrag.moved &&
       clipDrag.insertTrackAtIndex !== null &&
       clipDrag.insertTrackAtIndex >= (comp?.tracks.length ?? 0),
   );
   const createTrackDropArmed = $derived(
     createTrackDropActive &&
       (insertingAtBottom || (externalDrop?.belowLast ?? false)),
   );
   ```

---

## Correctif 5 (MAJEUR) — `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineTracksArea.svelte`

### Problèmes constatés
1. En bas de pile (`insertTargetIndex >= comp.tracks.length`), `.tl-insert-indicator` et `.tl-lane-drop` affichent tous les deux `newTrackMovingGhosts` en double.
2. Lors d'une insertion en haut (`index 0`) ou entre deux pistes, `.tl-lane-drop` en bas affiche aussi `newTrackMovingGhosts` au lieu du libellé `+ Glisser ici pour créer`.
3. Manque la classe `class:is-even={tIdx % 2 === 1}` sur `.tl-lane` pour remplacer `:nth-child(even)`.

### Modifications exactes dans `TimelineTracksArea.svelte`
1. Sur `.tl-lane`, ajouter `class:is-even={tIdx % 2 === 1}`.
2. Supprimer le bloc dupliqué `{#if showInsertIndicator && insertTargetIndex >= comp.tracks.length} ... {/if}` situé juste avant `{#if createTrackDropActive}` (la zone `.tl-lane-drop` juste en dessous gère déjà l'insertion en bas avec `createTrackDropArmed`).
3. Dans `{#if createTrackDropActive}`, changer `{:else if newTrackMovingGhosts.length > 0}` en :
   ```svelte
   {:else if createTrackDropArmed && newTrackMovingGhosts.length > 0}
   ```

---

## Correctif 6 (Vérifications obligatoires & mise à jour du rapport)

Exécuter dans l'ordre et ajouter une section `## 4. Revalidation post-audit T4` à la fin de `native/track-content-desktop/docs/timeline-evolution/LOT-T4-REPORT.md` :

```powershell
pnpm --dir native/track-content-desktop/resources/ui-v2 check
pnpm --dir native/track-content-desktop/resources/ui-v2 build
cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2
cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings
cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_timeline_ops --jobs 2
cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_data --jobs 2
```

Critères bloquants :
- `pnpm check` : **0 erreur**.
- `pnpm build` : **code 0**, `resources/ui-v2/dist/index.html` régénéré.
- `cargo check` et `cargo clippy --all-targets -- -D warnings` : **0 erreur, 0 warning**.
- `cargo test studio_timeline_ops` : **13 passed, 0 failed** (incluant `move_clips_insert_track_at_index_zero_with_magnet_preserves_start_time`).
