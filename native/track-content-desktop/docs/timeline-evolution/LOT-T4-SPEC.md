# Spécification d'implémentation — Lot T4 : Glisser-déposer CapCut, Auto-Scroll Réactif & Correction des Anomalies Timeline

> **Destinataire :** Agent d'implémentation local.
> **Objectif :** Corriger de façon définitive l'ensemble des défauts constatés en test réel sur la timeline `--ui=v2` :
> 1. Verrouillage vertical d'un clip sur la piste 0 (`Piste 1` occupée par l'audio) et rebond systématique vers sa piste d'origine au relâchement.
> 2. Impossibilité d'insérer une nouvelle piste en haut (index `0`) ou entre deux pistes existantes, et absence d'auto-empilement intelligent type CapCut lors d'une collision ou d'une incompatibilité de famille (clip Texte/Visuel vs piste Audio).
> 3. Auto-scroll figé pendant un glisser quand le curseur reste immobile près du bord haut (sous la règle fixe) ou bas/gauche/droite, et erreur de bord gauche (`laneHeadersWidth` non soustrait).
> 4. Chevauchement visuel entre le badge noir de survol de la règle (`00:36.120`) et la pilule flottante de delta (`Δ +0.160s`), et fuite d'infobulles natives (`title`) hors zone pendant le glisser.
> 5. Couloirs vides (`Piste 4..9`) presque invisibles en thème clair, barre de défilement horizontale peu lisible, et forme d'onde audio trop grossière (`96` barres) sur les longs clips (ex. 15 min 42 s).
> 6. Dépassement du budget de modularité de `StudioTimelineStrip.svelte` (actuellement 50,4 Ko > 45 Ko) -> extraction propre de `TimelineTracksArea.svelte`.

---

## 0. Inventaire exact des fichiers à créer / modifier

### Nouveaux fichiers à créer (UI v2)
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineTracksArea.svelte` *(extraction des couloirs, clips, ghost, ligne d'insertion CapCut et tête de lecture depuis `StudioTimelineStrip.svelte`)*

### Fichiers existants à modifier
1. `native/track-content-desktop/src/ui_bridge/studio_data.rs` *(helpers de compatibilité de famille de piste + `choose_or_insert_stack_track_id` + insertion à un index précis)*
2. `native/track-content-desktop/src/ui_bridge/studio_timeline_ops.rs` *(support `insertTrackAtIndex` dans `MoveClipsRequest` / `apply_move_clips`, auto-empilement CapCut sans rebond vers la piste d'origine, garde `main_track_magnet` par compatibilité de famille, + 3 tests unitaires)*
3. `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` *(ajouter `insertTrackAtIndex?: number` dans la signature de `moveClips`)*
4. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioActions.ts` *(transmettre `insertTrackAtIndex` dans `moveClipsAction`)*
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/timelineDrag.ts` *(hit-test CapCut avec `insertTrackAtIndex` haut/entre-pistes/bas, filtrage par famille de piste `audio` vs `visual`, garde auto-scroll `scrollTop <= 1` avant `aboveFirst`, correction `laneHeadersWidth` dans `computeAutoScrollDelta`, prise en charge `willAutoStack` et recalcul sans événement souris pendant le RAF auto-scroll)*
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/timelineMediaVisuals.ts` *(forme d'onde HD adaptative jusqu'à 2048 points rendue en un seul `<path>` SVG)*
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineRuler.svelte` *(masquage propre de `rulerHover` lorsqu'un drag timeline est actif)*
8. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` *(allègement < 30 Ko via `TimelineTracksArea.svelte`, capture pointeur sur `tracksScrollEl`, rafraîchissement live du drag dans le RAF `ensureAutoScroll`, clamping intelligent de `.tl-delta-pill`, suppression de `rulerHover` pendant drag)*
9. `native/track-content-desktop/resources/ui-v2/src/styles/studio-timeline.css` *(lignes de couloirs contrastées en clair/sombre, zébrage léger, indicateur horizontal d'insertion `.tl-insert-indicator`, styles `.tl-delta-pill.autostack` / `.insert`, scrollbars haute lisibilité, `.tl-lanes-wrap.is-clip-dragging` coupant les `pointer-events` parasites, style `.tl-clip-wave path`)*

### Contraintes strictes
* **AUCUN** fichier dans `resources/ui-v2/src/` ne doit dépasser **45 Ko** (`StudioTimelineStrip.svelte` **<= 32 Ko**, `TimelineTracksArea.svelte` **<= 28 Ko**, `studio.svelte.ts` **<= 46 Ko** — ne faire qu'un ajout d'une seule ligne dans `studio.svelte.ts`).
* Ne modifier **aucun** contrat RPC existant de manière cassante (`insertTrackAtIndex` est strictement optionnel ; `createTrackOnDrop` reste 100 % compatible).
* Conserver 100 % des libellés français, raccourcis clavier et parité `egui`.

### Fichier de retour obligatoire à créer à la fin
* `native/track-content-desktop/docs/timeline-evolution/LOT-T4-REPORT.md`

---

## 1. Backend Rust : Compatibilité de famille, insertion à index exact & auto-empilement CapCut

### 1.1 Helpers dans `native/track-content-desktop/src/ui_bridge/studio_data.rs`

Ajouter les 4 fonctions `pub(super)` suivantes (juste à côté de `choose_free_track_id`) :

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TrackMediaFamily {
    Empty,
    AudioOnly,
    VisualOnly,
    Mixed,
}

pub(super) fn clip_is_audio(composition: &Composition, clip_id: &str) -> bool {
    composition.audio_clips.iter().any(|c| c.clip_id == clip_id)
}

pub(super) fn track_media_family(
    composition: &Composition,
    track_id: &str,
    ignore_clip_ids: &HashSet<&str>,
) -> TrackMediaFamily {
    let has_audio = composition
        .audio_clips
        .iter()
        .any(|c| c.track_id == track_id && !ignore_clip_ids.contains(c.clip_id.as_str()));
    let has_visual = composition
        .video_clips
        .iter()
        .any(|c| c.track_id == track_id && !ignore_clip_ids.contains(c.clip_id.as_str()))
        || composition
            .image_clips
            .iter()
            .any(|c| c.track_id == track_id && !ignore_clip_ids.contains(c.clip_id.as_str()))
        || composition
            .text_clips
            .iter()
            .any(|c| c.track_id == track_id && !ignore_clip_ids.contains(c.clip_id.as_str()))
        || composition
            .graphic_clips
            .iter()
            .any(|c| c.track_id == track_id && !ignore_clip_ids.contains(c.clip_id.as_str()))
        || composition.quiz_clips.iter().any(|c| {
            !ignore_clip_ids.contains(c.clip_id.as_str())
                && composition
                    .clip_timing_on_track(&c.clip_id)
                    .is_some_and(|(_, _, tid)| tid == track_id)
        })
        || composition
            .image_sequencers
            .iter()
            .any(|c| c.track_id == track_id && !ignore_clip_ids.contains(c.instance_id.as_str()));

    match (has_audio, has_visual) {
        (false, false) => TrackMediaFamily::Empty,
        (true, false) => TrackMediaFamily::AudioOnly,
        (false, true) => TrackMediaFamily::VisualOnly,
        (true, true) => TrackMediaFamily::Mixed,
    }
}

pub(super) fn is_track_compatible_with_clip(
    composition: &Composition,
    track_id: &str,
    moving_is_audio: bool,
    ignore_clip_ids: &HashSet<&str>,
) -> bool {
    match track_media_family(composition, track_id, ignore_clip_ids) {
        TrackMediaFamily::Empty => true,
        TrackMediaFamily::AudioOnly => moving_is_audio,
        TrackMediaFamily::VisualOnly => !moving_is_audio,
        TrackMediaFamily::Mixed => true,
    }
}
```

Ajouter ensuite deux helpers d'insertion / empilement CapCut :

```rust
/// Cree une nouvelle piste et l'insere exactement a `insert_index` (borne a `0..=tracks.len()`).
pub(super) fn create_track_at_index(
    composition: &mut Composition,
    insert_index: usize,
) -> Result<String, String> {
    let new_id = composition
        .add_track()
        .ok_or_else(crate::editing_studio::track_limit_reached_message)?;
    let appended_idx = composition
        .track_index(&new_id)
        .ok_or_else(|| "Nouvelle piste introuvable.".to_owned())?;
    let new_track = composition.tracks.remove(appended_idx);
    let clamped = insert_index.min(composition.tracks.len());
    composition.tracks.insert(clamped, new_track);
    Ok(new_id)
}

/// Resolution d'empilement facon CapCut lors d'un deplacement vers `desired_track_id` :
/// 1. Si `desired_track_id` est deverrouillee, compatible avec la famille du clip et libre sur `[start_us, end_us]`, la garder.
/// 2. Sinon, si l'utilisateur change volontairement de piste (`desired_track_id != origin_track_id`),
///    chercher d'abord une piste compatible libre au-dessus de `desired_idx` (de `desired_idx - 1` vers `0`),
///    en EXCLUANT `origin_track_id` pour ne jamais faire rebondir le clip a sa position de depart.
/// 3. Si aucune piste libre compatible n'existe au-dessus, creer automatiquement une nouvelle piste
///    juste AU-DESSUS de `desired_idx` (pour un clip visuel/texte) ou juste EN DESSOUS (`desired_idx + 1`) pour un clip audio.
pub(super) fn choose_or_insert_stack_track_id(
    composition: &mut Composition,
    desired_track_id: &str,
    origin_track_id: &str,
    moving_is_audio: bool,
    start_us: i64,
    duration_us: i64,
    ignore_clip_ids: &HashSet<&str>,
) -> Result<String, String> {
    let desired_idx = composition
        .track_index(desired_track_id)
        .ok_or_else(|| "Piste de destination introuvable.".to_owned())?;
    let desired_locked = composition.tracks[desired_idx].locked;
    let desired_compat = is_track_compatible_with_clip(
        composition,
        desired_track_id,
        moving_is_audio,
        ignore_clip_ids,
    );
    let desired_overlap = track_has_interval_overlap(
        composition,
        desired_track_id,
        start_us,
        duration_us,
        ignore_clip_ids,
    );

    if !desired_locked && desired_compat && !desired_overlap {
        return Ok(desired_track_id.to_owned());
    }

    let forbid_origin = desired_track_id != origin_track_id;

    // Recherche vers le haut (priorite visuelle CapCut) pour un clip visuel/texte,
    // ou vers le bas pour un clip audio.
    if !moving_is_audio {
        for idx in (0..desired_idx).rev() {
            let tid = &composition.tracks[idx].track_id;
            if forbid_origin && tid == origin_track_id {
                continue;
            }
            if !composition.tracks[idx].locked
                && is_track_compatible_with_clip(composition, tid, false, ignore_clip_ids)
                && !track_has_interval_overlap(composition, tid, start_us, duration_us, ignore_clip_ids)
            {
                return Ok(tid.clone());
            }
        }
        // Aucune piste libre compatible au-dessus -> insertion automatique juste au-dessus de desired_idx
        return create_track_at_index(composition, desired_idx);
    }

    // Clip audio : chercher d'abord une piste audio/vide libre en dessous de desired_idx
    for idx in (desired_idx + 1)..composition.tracks.len() {
        let tid = &composition.tracks[idx].track_id;
        if forbid_origin && tid == origin_track_id {
            continue;
        }
        if !composition.tracks[idx].locked
            && is_track_compatible_with_clip(composition, tid, true, ignore_clip_ids)
            && !track_has_interval_overlap(composition, tid, start_us, duration_us, ignore_clip_ids)
        {
            return Ok(tid.clone());
        }
    }
    // Sinon inserer juste en dessous de desired_idx
    create_track_at_index(composition, desired_idx + 1)
}
```

### 1.2 Mise à jour de `native/track-content-desktop/src/ui_bridge/studio_timeline_ops.rs`

1. Importer `choose_or_insert_stack_track_id`, `clip_is_audio`, `create_track_at_index`, `is_track_compatible_with_clip` depuis `super::studio_data` (retirer `choose_free_track_id` et `track_has_interval_overlap` si plus utilisés dans ce fichier pour éviter tout warning `unused_imports` sous `-D warnings`).
2. Dans `MoveClipsRequest`, ajouter :
   ```rust
   pub insert_track_at_index: Option<usize>,
   ```
3. Dans `handle_composition_move_clips`, parser le paramètre JSON optionnel :
   ```rust
   let insert_track_at_index = params
       .get("insertTrackAtIndex")
       .and_then(Value::as_u64)
       .map(|v| v as usize);
   ```
   et le passer dans `MoveClipsRequest`.
4. Dans `apply_move_clips` :
   * Résolution de `resolved_target_track` :
     ```rust
     let resolved_target_track = if let Some(insert_idx) = request.insert_track_at_index {
         Some(create_track_at_index(composition, insert_idx)?)
     } else if request.create_track_on_drop {
         let new_track_id = composition
             .add_track()
             .ok_or_else(crate::editing_studio::track_limit_reached_message)?;
         Some(new_track_id)
     } else if let Some(ref tid) = request.target_track_id {
         if composition.track_index(tid).is_none() {
             return Err("Piste de destination introuvable.".to_owned());
         }
         if composition.track_is_locked(tid) {
             return Err("La piste de destination est verrouillée.".to_owned());
         }
         Some(tid.clone())
     } else {
         None
     };
     ```
   * Dans la boucle `for (clip_id, old_start, duration_us, old_track) in &items` :
     * Calculer `let moving_is_audio = clip_is_audio(composition, clip_id);`
     * Calculer `let ignore_refs: HashSet<&str> = ignore_owned.iter().map(String::as_str).collect();`
     * Vérifier `let is_main = main_track_id.as_deref() == Some(desired_track.as_str()) && is_track_compatible_with_clip(composition, &desired_track, moving_is_audio, &ignore_refs);`
       *(Ainsi, déposer un clip Texte sur une `Piste 1` audio-only ne déclenche PLUS `compact_track_clips` et n'envoie plus le texte à 15:42 !)*
     * Si `request.main_track_magnet && is_main && composition.image_sequencers.is_empty()` -> garder `desired_track` (et `touched_main_track = true`).
     * Sinon -> appeler :
       ```rust
       choose_or_insert_stack_track_id(
           composition,
           &desired_track,
           old_track,
           moving_is_audio,
           next_start,
           *duration_us,
           &ignore_refs,
       )?
       ```
     * **Important pour le multi-clip :** si `items.len() > 1` et que `choose_or_insert_stack_track_id` crée une piste pour le clip ancre, penser à vérifier les chevauchements avec les placements déjà décidés dans la même boucle : si on place chaque clip immédiatement via `set_clip_start_and_track`? Non, garder `placements` mais pour les groupes de clips sur la même piste source qui partent sur une nouvelle piste créée par `insert_track_at_index`, `resolved_target_track` est déjà la nouvelle piste vide donc aucun chevauchement interne ne se produit si les clips d'origine ne se chevauchaient pas ! Pour sécuriser, mettre `if request.insert_track_at_index.is_some() || request.create_track_on_drop { desired_track }` directement sans re-tester `choose_or_insert_stack_track_id` sur la piste fraîchement créée.
5. Mettre à jour tous les tests existants de `studio_timeline_ops.rs` pour inclure `insert_track_at_index: None` dans `MoveClipsRequest`, et **ajouter 3 nouveaux tests unitaires** dans `studio_timeline_ops.rs::tests` :
   * `move_clips_insert_track_at_index_zero_creates_top_track()` : vérifie qu'un clip déplacé avec `insert_track_at_index: Some(0)` crée une nouvelle piste en index `0` et y place le clip.
   * `move_clips_text_dropped_on_audio_track_zero_auto_stacks_above_never_bounces_back()` : reproduit exactement le scénario de la vidéo (piste 0 = clip audio long `0..10s`, piste 1 = image, piste 2 = texte `TITRE PRINCIPAL` à `2..5s`) ; appelle `apply_move_clips` avec `target_track_id: Some(track0)` et `main_track_magnet: true` -> vérifie que :
     - une nouvelle piste est créée en index `0` (au-dessus de l'audio),
     - `TITRE PRINCIPAL` est placé sur cette nouvelle piste (et **jamais** renvoyé sur piste 2 ni déplacé à `10s`),
     - le clip audio reste intact à `start_us == 0` sur sa piste (désormais index `1`).
   * `move_clips_overlapping_visual_track_stacks_above_instead_of_origin()` : vérifie qu'un texte déplacé depuis piste 2 vers piste 1 (occupée par un autre texte au même instant) crée une piste au-dessus de piste 1 plutôt que de rebondir sur piste 2.

---

## 2. Store & Actions UI v2 (`studio.svelte.ts` & `studioActions.ts`)

1. Dans `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`, ajouter `insertTrackAtIndex?: number;` dans le paramètre `opts` de `async moveClips(...)`.
2. Dans `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioActions.ts`, ajouter `insertTrackAtIndex?: number;` dans `moveClipsAction` et transmettre `...(opts.insertTrackAtIndex !== undefined ? { insertTrackAtIndex: opts.insertTrackAtIndex } : {})` dans l'appel RPC `studio.composition.move_clips`.

---

## 3. Moteur de glisser-déposer CapCut (`timelineDrag.ts`)

Modifier `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/timelineDrag.ts` avec les évolutions suivantes :

### 3.1 Extension de `ClipDragState`
Ajouter les champs :
```ts
movingIsAudio: boolean;
insertTrackAtIndex: number | null;
willAutoStack: boolean;
targetTrackIncompatible: boolean;
```
*(Conserver `createTrackOnDrop: boolean` synchronisé avec `insertTrackAtIndex !== null` ou en fin de pile pour ne rien casser.)*

### 3.2 Classification de famille côté frontend
Ajouter deux fonctions pures exportées :
```ts
export type TrackFamily = 'empty' | 'audio' | 'visual' | 'mixed';

export function getTrackFamily(
  trackId: string,
  allClips: UnifiedClipRef[],
  ignoreClipIds?: Set<string>,
): TrackFamily {
  let hasAudio = false;
  let hasVisual = false;
  for (const c of allClips) {
    if (c.trackId !== trackId || ignoreClipIds?.has(c.clipId)) continue;
    if (c.kind === 'audio') hasAudio = true;
    else hasVisual = true;
  }
  if (!hasAudio && !hasVisual) return 'empty';
  if (hasAudio && !hasVisual) return 'audio';
  if (!hasAudio && hasVisual) return 'visual';
  return 'mixed';
}

export function isTrackFamilyCompatible(family: TrackFamily, movingIsAudio: boolean): boolean {
  if (family === 'empty' || family === 'mixed') return true;
  return movingIsAudio ? family === 'audio' : family === 'visual';
}
```

### 3.3 Hit-test vertical CapCut (`findLaneHitWithLock`)
Remplacer/enrichir `findLaneHitWithLock` pour gérer :
1. `tracksScrollEl: HTMLElement | null` (en plus de `lanesInnerEl`) afin de connaître `scrollTop` et les bornes visibles du viewport.
2. Les **3 zones d'insertion de piste** :
   * **En haut (`aboveFirst`) :** si `clientY < firstLaneRect.top` ET `(tracksScrollEl?.scrollTop ?? 0) <= 2` -> retourne `{ trackId: null, belowLast: false, aboveFirst: true, insertTrackAtIndex: 0, trackLocked: false }`.
     *Note critique (scénario scrollé en bas avec en-tête fixe) :* si `clientY < tracksScrollRect.top` mais `tracksScrollEl.scrollTop > 2`, **NE PAS** armer `aboveFirst` tout de suite : retourner la première piste actuellement visible dans le viewport pendant que l'auto-scroll remonte doucement les pistes cachées sous la règle fixe ! Dès que `scrollTop` atteint `0` et que le curseur reste au-dessus de la piste 0, `insertTrackAtIndex = 0` s'arme automatiquement !
   * **Entre deux pistes (`between` — bande de 5 px de part et d'autre de la frontière entre deux pistes visibles) :** si le pointeur est dans les `5 px` supérieurs d'une piste `i > 0` (et que `i` correspond à son index réel dans `comp.tracks`), armer `{ trackId: null, belowLast: false, aboveFirst: false, insertTrackAtIndex: realTrackIndex, trackLocked: false }` afin de permettre d'insérer une nouvelle piste exactement entre deux pistes existantes comme dans CapCut !
     *(Pour que chaque `.tl-lane` connaisse son index réel dans `comp.tracks`, ajouter `data-track-index={tIdx}` sur `.tl-lane`.)*
   * **En bas (`belowLast`) :** si `clientY > lastLaneBottom` -> retourne `{ trackId: null, belowLast: true, aboveFirst: false, insertTrackAtIndex: totalTracksCount, trackLocked: false }`.
   * **Sur une piste existante :** retourne `{ trackId, belowLast: false, aboveFirst: false, insertTrackAtIndex: null, trackLocked }`.

### 3.4 Correction de `computeAutoScrollDelta`
Signature mise à jour :
```ts
export function computeAutoScrollDelta(
  clientX: number,
  clientY: number,
  tracksScrollEl: HTMLElement | null,
  laneHeadersWidth: number,
): { dx: number; dy: number }
```
* Zone horizontale utile des couloirs : `lanesLeft = r.left + laneHeadersWidth`, `lanesRight = r.right`.
* Zone d'accélération : `edgePx = 36`, vitesse max horizontale `18 px/frame`, verticale `12 px/frame`.
* **Clamping vital** quand le curseur dépasse les bords du conteneur (ex. curseur monté sur la règle fixe au-dessus de `.tl-tracks-scroll`) :
  * Clamper le ratio d'entrée à `Math.min(1.35, (r.top + edgePx - clientY) / edgePx)` pour que remonter le curseur sur la règle déclenche un défilement fluide et contrôlable (jamais un saut brutal).
  * Si `clientY < r.top - 120` (curseur sorti très loin dans le lecteur) ou `clientY > r.bottom + 80`, plafonner la vitesse.
  * Ne défiler verticalement vers le haut que si `tracksScrollEl.scrollTop > 0`, et vers le bas que si `tracksScrollEl.scrollTop < tracksScrollEl.scrollHeight - tracksScrollEl.clientHeight`.

### 3.5 Mise à jour de `updateClipDragOnMove` (avec pointeur virtuel pour RAF auto-scroll)
* Remplacer le paramètre `event: PointerEvent` par un objet léger `pointer: { clientX: number; clientY: number; ctrlKey: boolean }` afin que `StudioTimelineStrip.svelte` puisse appeler `updateClipDragOnMove` **à la fois** dans `handleWindowPointerMove(event)` **et** dans la boucle `requestAnimationFrame` d'`ensureAutoScroll()` lorsque `scrollLeft` ou `scrollTop` vient de bouger !
* Calculer :
  * `const ignoreIds = new Set(current.movingClipIds);`
  * Si `lane.insertTrackAtIndex !== null` et `ctx.canCreateTrack` :
    - `insertTrackAtIndex = lane.insertTrackAtIndex`
    - `createTrackOnDrop = true`
    - `willAutoStack = false`
    - `targetTrackIncompatible = false`
    - `collision = false`
  * Sinon si `lane.trackId` :
    - Vérifier `targetTrackLocked = lane.trackLocked`
    - Vérifier compatibilité de famille : `const family = getTrackFamily(lane.trackId, ctx.allClips, ignoreIds);`
    - `const incompatible = !isTrackFamilyCompatible(family, current.movingIsAudio);`
    - Vérifier chevauchement : `const hasOverlap = hasMultiClipCollision(candidateNext, ctx.allClips);`
    - Si `incompatible || hasOverlap` (et `!lane.trackLocked`) :
      - `willAutoStack = true`
      - `targetTrackIncompatible = incompatible`
      - `collision = false` *(car le déplacement ne sera PAS rejeté — il sera résolu proprement par auto-empilement CapCut au relâchement !)*
    - Si `lane.trackLocked` :
      - `collision = true`
      - `willAutoStack = false`
* Dans `commitClipDragAction` :
  * Passer `insertTrackAtIndex` si `d.insertTrackAtIndex !== null` (au lieu du seul `createTrackOnDrop: true`) :
    ```ts
    const trackChanged =
      d.insertTrackAtIndex !== null || d.createTrackOnDrop || d.previewTrackId !== d.origTrackId;
    ```
    et dans `actions.moveClips({...})` :
    ```ts
    ...(d.insertTrackAtIndex !== null
      ? { insertTrackAtIndex: d.insertTrackAtIndex }
      : d.createTrackOnDrop
        ? { createTrackOnDrop: true }
        : d.previewTrackId !== d.origTrackId
          ? { targetTrackId: d.previewTrackId }
          : {}),
    ```

---

## 4. Forme d'onde audio HD (`timelineMediaVisuals.ts`)

Modifier `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/timelineMediaVisuals.ts` :
1. Remplacer la constante fixe `WAVEFORM_BINS = 96` par un calcul adaptatif basé sur la durée décodée :
   ```ts
   const targetBins = Math.max(120, Math.min(2048, Math.round(decoded.duration * 6)));
   ```
2. Échantillonner jusqu'à 256 points par bin (stride adaptatif) pour conserver des crêtes précises même sur un fichier de 15 minutes sans ralentir le thread principal.
3. Exporter une fonction pure `buildWaveformPath(peaks: number[], height = 28): string` générant **un seul tracé SVG symétrique centré** (`M 0,14 L ... Z`) pour éviter de créer 2048 `<rect>` dans le DOM :
   ```ts
   export function buildWaveformPath(peaks: number[], height = 28): string {
     if (peaks.length === 0) return '';
     const mid = height / 2;
     const halfMax = height * 0.44;
     let top = `M 0 ${mid.toFixed(2)}`;
     let bottom = '';
     for (let i = 0; i < peaks.length; i += 1) {
       const amp = Math.max(0.06, Math.min(1, peaks[i])) * halfMax;
       const x = i + 0.5;
       top += ` L ${x} ${(mid - amp).toFixed(2)}`;
       bottom = ` L ${x} ${(mid + amp).toFixed(2)}` + bottom;
     }
     return `${top} L ${peaks.length} ${mid.toFixed(2)}${bottom} Z`;
   }
   ```

---

## 5. Modularisation (`TimelineTracksArea.svelte`) & Corrections UX (`StudioTimelineStrip.svelte`, `TimelineRuler.svelte`)

### 5.1 Extraire `TimelineTracksArea.svelte`
Créer `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineTracksArea.svelte` en déplaçant tout le contenu interne de `<div class="tl-lanes-wrap">` (grilles, bande de partage, boucle `{#each comp.tracks as track, tIdx}`, clips, vignettes, waveform `<path>`, badges, losanges images-clés, poignées trim, indicateur horizontal d'insertion `.tl-insert-indicator`, zone `+ Glisser ici pour créer`, `previewAxisUs`, `activeSnapGuideUs`, `tl-playhead`).

Exigences précises dans `TimelineTracksArea.svelte` :
1. Chaque `.tl-lane` porte `data-track-id={track.track_id}` **et** `data-track-index={tIdx}` ainsi que les classes dynamiques pendant un `clipDrag?.moved && clipDrag.mode === 'move'` :
   * `class:drag-target-valid={clipDrag?.moved && clipDrag.mode === 'move' && clipDrag.insertTrackAtIndex === null && clipDrag.previewTrackId === track.track_id && !clipDrag.targetTrackLocked && !clipDrag.willAutoStack}`
   * `class:drag-target-autostack={clipDrag?.moved && clipDrag.mode === 'move' && clipDrag.insertTrackAtIndex === null && clipDrag.previewTrackId === track.track_id && clipDrag.willAutoStack}`
   * `class:drag-target-locked={clipDrag?.moved && clipDrag.mode === 'move' && clipDrag.previewTrackId === track.track_id && clipDrag.targetTrackLocked}`
2. Sur `.tl-lanes-wrap`, ajouter `class:is-clip-dragging={Boolean(clipDrag?.moved)}`.
3. Sur chaque `.tl-clip`, **supprimer l'infobulle native pendant le drag** :
   ```svelte
   title={clipDrag?.moved ? undefined : `${clip.label} · ${formatRulerLabel(effStart / 1_000_000)}–${formatRulerLabel((effStart + effDur) / 1_000_000)} (${(effDur / 1_000_000).toFixed(2)} s)`}
   ```
4. **Indicateur visuel d'insertion CapCut (`.tl-insert-indicator`) :**
   Lorsque `clipDrag?.moved && clipDrag.mode === 'move' && clipDrag.insertTrackAtIndex !== null` :
   * Rendre un `<div class="tl-insert-indicator">` juste **avant** la piste d'index `tIdx === clipDrag.insertTrackAtIndex` (ou à la fin après toutes les pistes si `insertTrackAtIndex >= comp.tracks.length`).
   * Afficher à l'intérieur :
     * une ligne lumineuse horizontale sur toute la largeur ;
     * une étiquette sticky à gauche (`+ Nouvelle piste ici · {nextTrackLabel}`) ;
     * le fantôme du/des clips en cours de déplacement alignés sur `startUs` et `durationUs` !
5. **Forme d'onde SVG unique :** remplacer `{#each wavePeaks ...}<rect .../>{/each}` par :
   ```svelte
   {#if wavePeaks && wavePeaks.length > 0}
     <svg class="tl-clip-wave" viewBox={`0 0 ${wavePeaks.length} 28`} preserveAspectRatio="none" aria-hidden="true">
       <path d={buildWaveformPath(wavePeaks, 28)} />
     </svg>
   {/if}
   ```

### 5.2 Mises à jour dans `StudioTimelineStrip.svelte`
1. Remplacer l'ancien bloc `.tl-lanes-wrap` inline par `<TimelineTracksArea ... />` pour ramener `StudioTimelineStrip.svelte` **sous 32 Ko**.
2. **Capture pointeur fiable :** mémoriser `activeDragPointerId: number | null = null`. Dans `startClipPointer`, capturer le pointeur sur `tracksScrollEl` (`try { tracksScrollEl?.setPointerCapture(event.pointerId); activeDragPointerId = event.pointerId; } catch {}`), et le relâcher proprement dans `handleWindowPointerUp` et `cancelActiveTimelineDrags`.
3. **Recalcul en continu pendant l'auto-scroll (`ensureAutoScroll`) :**
   Mémoriser `lastPointerPos = { x: 0, y: 0, ctrlKey: false }`.
   Dans le callback `step` de `ensureAutoScroll` :
   ```ts
   const { dx, dy } = computeAutoScrollDelta(
     lastPointerPos.x,
     lastPointerPos.y,
     tracksScrollEl,
     laneHeadersWidth,
   );
   let scrolled = false;
   if (dx !== 0 && tracksScrollEl) {
     const prev = tracksScrollEl.scrollLeft;
     tracksScrollEl.scrollLeft = Math.max(0, prev + dx);
     if (tracksScrollEl.scrollLeft !== prev) {
       syncHorizontalScroll();
       scrolled = true;
     }
   }
   if (dy !== 0 && tracksScrollEl) {
     const prev = tracksScrollEl.scrollTop;
     const maxTop = Math.max(0, tracksScrollEl.scrollHeight - tracksScrollEl.clientHeight);
     tracksScrollEl.scrollTop = Math.max(0, Math.min(maxTop, prev + dy));
     if (tracksScrollEl.scrollTop !== prev) {
       scrolled = true;
     }
   }
   if (scrolled && clipDrag) {
     const { next } = updateClipDragOnMove(
       clipDrag,
       { clientX: lastPointerPos.x, clientY: lastPointerPos.y, ctrlKey: lastPointerPos.ctrlKey },
       buildDragMoveCtx(),
     );
     clipDrag = applyCreateTrackCap(next);
   }
   ```
4. **Suppression du conflit `rulerHover` ↔ `.tl-delta-pill` :**
   * Dans `startClipPointer`, poser immédiatement `rulerHover = null;`.
   * Dans `updateRulerHover`, ajouter `if (clipDrag) { rulerHover = null; return; }`.
   * Dans le template de `StudioTimelineStrip.svelte`, n'afficher `.tl-ruler-ghost` que si `{#if rulerHover && !clipDrag}`.
   * Passer `dragActive={Boolean(clipDrag)}` à `TimelineRuler.svelte` pour que `TimelineRuler.svelte` masque `.tl-ruler-badge` quand `dragActive` est vrai.
5. **Clamping intelligent et libellé clair de `.tl-delta-pill` :**
   * Calculer `pillTop` borné sous le haut de la zone des pistes (`tracksScrollEl?.getBoundingClientRect().top ?? 0`) afin que la pilule **ne monte jamais par-dessus la règle temporelle** :
     ```ts
     const tracksTop = tracksScrollEl?.getBoundingClientRect().top ?? 0;
     const pillTop = Math.max(tracksTop + 4, clipDrag.pointerY - 26);
     const pillLeft = Math.min(
       (typeof window !== 'undefined' ? window.innerWidth : 1280) - 190,
       Math.max(8, clipDrag.pointerX + 14),
     );
     ```
   * Classes et libellé de `.tl-delta-pill` :
     * `class:collision={clipDrag.collision}` (uniquement piste verrouillée ou collision de trim)
     * `class:insert={clipDrag.insertTrackAtIndex !== null}`
     * `class:autostack={clipDrag.willAutoStack && clipDrag.insertTrackAtIndex === null}`
     * Texte :
       - Si `clipDrag.targetTrackLocked` -> `Piste verrouillée`
       - Sinon si `clipDrag.insertTrackAtIndex !== null` -> `+ Nouvelle piste · Δ {formatDeltaSeconds(deltaUs)}s`
       - Sinon si `clipDrag.willAutoStack` -> `Empilement auto · Δ {formatDeltaSeconds(deltaUs)}s`
       - Sinon -> `Δ {formatDeltaSeconds(deltaUs)}s` (+ ` · N clips` si multi-sélection)

---

## 6. Feuille de style (`studio-timeline.css`)

Mettre à jour `native/track-content-desktop/resources/ui-v2/src/styles/studio-timeline.css` :
1. **Lisibilité des couloirs vides (thèmes Clair & Sombre) :**
   * Renforcer `.tl-lane` :
     ```css
     .tl-lane {
       height: 36px;
       min-height: 36px;
       border-bottom: 1px solid color-mix(in srgb, var(--text-primary) 11%, transparent);
       position: relative;
       box-sizing: border-box;
       transition: background 90ms ease;
     }
     .tl-lane:nth-child(even) {
       background: color-mix(in srgb, var(--text-primary) 2.5%, transparent);
     }
     ```
   * Assurer la même `box-sizing: border-box; height: 36px; min-height: 36px;` sur `.tl-track-head` afin que les en-têtes à gauche et les couloirs à droite restent rigoureusement alignés au pixel près sur 10, 20 ou 50 pistes.
2. **Retours visuels de piste pendant le glisser :**
   * `.tl-lane.drag-target-valid { background: color-mix(in srgb, var(--accent) 10%, transparent); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 45%, transparent); }`
   * `.tl-lane.drag-target-autostack { background: rgba(245, 158, 11, 0.12); box-shadow: inset 0 2px 0 0 #f59e0b; }`
   * `.tl-lane.drag-target-locked { background: rgba(239, 68, 68, 0.12); box-shadow: inset 0 0 0 1px rgba(239, 68, 68, 0.55); }`
3. **Indicateur d'insertion horizontale CapCut (`.tl-insert-indicator`) :**
   ```css
   .tl-insert-indicator {
     position: relative;
     height: 4px;
     margin: -2px 0;
     background: var(--accent);
     box-shadow: 0 0 8px color-mix(in srgb, var(--accent) 75%, transparent);
     z-index: 16;
     pointer-events: none;
   }
   .tl-insert-indicator-pill {
     position: sticky;
     left: 10px;
     top: 0;
     transform: translateY(-50%);
     display: inline-flex;
     align-items: center;
     gap: 4px;
     padding: 1px 7px;
     border-radius: 999px;
     background: var(--accent);
     color: var(--accent-fg, #091317);
     font-size: 9.5px;
     font-weight: 700;
     white-space: nowrap;
     box-shadow: 0 2px 8px rgba(0, 0, 0, 0.28);
   }
   ```
4. **Suppression des tooltips/survols parasites pendant le drag :**
   ```css
   .tl-lanes-wrap.is-clip-dragging .tl-clip:not(.dragging) {
     pointer-events: none;
   }
   ```
5. **Pilule delta (`.tl-delta-pill`) :**
   * `.tl-delta-pill.insert { background: color-mix(in srgb, var(--accent) 92%, #081216); border-color: var(--accent); color: var(--accent-fg, #071317); font-weight: 700; }`
   * `.tl-delta-pill.autostack { background: rgba(180, 110, 12, 0.94); border-color: #f59e0b; color: #fff; }`
6. **Scrollbars toujours visibles et faciles à saisir sur `.tl-tracks-scroll` :**
   ```css
   .tl-tracks-scroll {
     scrollbar-width: thin;
     scrollbar-color: color-mix(in srgb, var(--text-primary) 34%, transparent) transparent;
   }
   .tl-tracks-scroll::-webkit-scrollbar {
     width: 10px;
     height: 10px;
   }
   .tl-tracks-scroll::-webkit-scrollbar-track {
     background: color-mix(in srgb, var(--text-primary) 5%, transparent);
   }
   .tl-tracks-scroll::-webkit-scrollbar-thumb {
     background: color-mix(in srgb, var(--text-primary) 28%, transparent);
     border-radius: 5px;
     border: 2px solid transparent;
     background-clip: padding-box;
   }
   .tl-tracks-scroll::-webkit-scrollbar-thumb:hover {
     background: color-mix(in srgb, var(--text-primary) 45%, transparent);
     background-clip: padding-box;
   }
   ```
7. **Forme d'onde `<path>` :**
   ```css
   .tl-clip-wave path {
     fill: #a5d8ff;
   }
   ```

---

## 7. Vérifications obligatoires à exécuter par l'agent local

Exécuter dans l'ordre et consigner les résultats exacts (codes retour, nombre de tests, tailles des fichiers) dans `native/track-content-desktop/docs/timeline-evolution/LOT-T4-REPORT.md` :

1. **Vérification Svelte / TypeScript :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   ```
   Attendu : **0 erreur**.
2. **Build complet UI v2 (synchronisation `dist/index.html`) :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 build
   ```
   Attendu : **code 0**, `resources/ui-v2/dist/index.html` mis à jour.
3. **Compilation & Clippy Rust strict :**
   ```powershell
   cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings
   ```
   Attendu : **0 erreur, 0 warning**.
4. **Tests unitaires Rust ciblés :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_timeline_ops --jobs 2
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_data --jobs 2
   ```
   Attendu : **100 % PASS** (incluant les 3 nouveaux tests `move_clips_insert_track_at_index_zero_creates_top_track`, `move_clips_text_dropped_on_audio_track_zero_auto_stacks_above_never_bounces_back`, `move_clips_overlapping_visual_track_stacks_above_instead_of_origin`).
5. **Contrôle du budget de modularité :**
   Reporter dans `LOT-T4-REPORT.md` la taille en octets de tous les fichiers créés ou modifiés (chaque fichier UI v2 doit être **< 45 Ko**, `StudioTimelineStrip.svelte` **<= 32 Ko**).
