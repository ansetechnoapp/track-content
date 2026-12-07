# Audit Architecte & Correctifs Obligatoires — Lot M0

- **Date :** 2026-12-07
- **Verdict d'audit :** **NON VALIDÉ — CORRECTIONS BLOQUANTES REQUISES**
- **Destinataire :** Agent d'implémentation local.

L'audit ligne par ligne des 22 fichiers du Lot M0 a confirmé que la modularité (< 45 Ko UI v2, < 200 Ko Rust) et l'architecture des dossiers sont conformes, mais a identifié **10 défauts critiques/bloquants** (erreurs de compilation Rust, double enveloppe JSON RPC, 51 erreurs `svelte-check` causées par des noms de propriétés inventés, désalignement `VectorRig` face à `#[serde(deny_unknown_fields)]`, et 3 sections de `LOT-M0-SPEC.md` non implémentées).

Appliquer **strictement et intégralement** les 10 correctifs ci-dessous dans l'ordre, sans en sauter aucun, puis exécuter toutes les commandes de validation (Section 11) jusqu'au **code retour 0 sur chaque commande**.

---

## Correctif 1 (CRITIQUE — Rust) : `native/track-content-desktop/src/ui_bridge/studio_motion_ops.rs`

### Problèmes constatés
1. **Double enveloppe JSON sur les 5 handlers :** `mutate_composition(...)` retourne déjà `Ok(json!({ "composition": saved }))`. Ré-envelopper le retour dans `Ok(json!({ "composition": saved }))` produit `{"composition": {"composition": ...}}` et casse `studio.replaceComposition(...)`.
2. **Types & champs inexistants (ne compile pas) :** `Keyframe` n'existe pas (le vrai type est `CompositionKeyframe`), `comp.clip_keyframes` n'existe pas (le vrai champ est `comp.keyframes: Vec<CompositionKeyframe>`), `KeyframeInterpolation::Linear` n'a pas de champ `bezier` (c'est un enum), `target_val` est `f32` alors que `CompositionKeyframe.value` est `f64`.
3. **Tests unitaires invalides :** `VideoClip` et `TemplateInstanceMetadata` n'implémentent pas `Default` (`..Default::default()` ne compile pas), `align_clips` référence `asset-1` absent de `comp.assets`, et `setup_project_and_comp()` écrit inutilement dans la vraie base SQLite locale.

### Correction exacte requise
1. Importer :
   ```rust
   use super::studio_data::{mutate_composition, required_str, resolve_insert_track_id};
   use crate::editing_studio::{
       AnimationProperty, Composition, CompositionClipMask, CompositionKeyframe, GraphicClip,
       KeyframeInterpolation, TextClipBoxStyle, max_keyframe_frame, parse_color, us_to_frame,
       vector_rig::{VectorRigSpec, validate_vector_rig},
   };
   ```
2. **Ne jamais ré-envelopper `mutate_composition` :**
   * Pour `toggle_template_collapse` :
     ```rust
     let mut next_state = false;
     let mut response = mutate_composition(project_id, composition_id, |comp| {
         next_state = apply_toggle_template_collapse(comp, instance_id, requested_collapsed)?;
         Ok(())
     })?;
     response["isCollapsed"] = json!(next_state);
     Ok(response)
     ```
   * Pour `add_graphic` :
     ```rust
     let mut response = mutate_composition(project_id, composition_id, |comp| {
         apply_add_graphic(comp, ...)
     })?;
     response["createdClipId"] = json!(created_clip_id);
     Ok(response)
     ```
   * Pour `update_graphic`, `set_clip_mask`, `align_clips` : retourner directement `mutate_composition(project_id, composition_id, |comp| ...)` !
3. **Extraire des fonctions pures `pub(crate)`** (`apply_toggle_template_collapse`, `apply_add_graphic`, `apply_update_graphic`, `apply_set_clip_mask`, `apply_align_clips`) opérant sur `&mut Composition` — exactement comme `studio_timeline_ops.rs` — afin que les 5 tests unitaires s'exécutent en mémoire pure (zéro écriture SQLite).
4. **Dans `apply_align_clips` :**
   * Vérifier `has_pos_kf` sur `comp.keyframes` :
     ```rust
     let has_pos_kf = comp.keyframes.iter().any(|kf| {
         kf.clip_id == *cid
             && matches!(kf.property, AnimationProperty::PositionX | AnimationProperty::PositionY)
     });
     ```
   * Calculer `canvas_w = f64::from(comp.width)` et `canvas_h = f64::from(comp.height)` (`f64`).
   * Upsert dans `comp.keyframes` :
     ```rust
     if let Some(existing) = comp.keyframes.iter_mut().find(|kf| {
         kf.clip_id == *cid && kf.property == prop && kf.frame == frame
     }) {
         existing.value = target_val;
     } else {
         comp.keyframes.push(CompositionKeyframe {
             keyframe_id: uuid::Uuid::new_v4().to_string(),
             clip_id: cid.clone(),
             property: prop,
             frame,
             value: target_val,
             interpolation: KeyframeInterpolation::Linear,
         });
     }
     ```
5. **Dans `apply_update_graphic` :** supporter également `boxStyle.vectorRig` ou `vectorRig` racine, et conserver les champs `box_style` existants non mentionnés dans le patch.
6. **Dans les 5 tests unitaires `#[cfg(test)]` :**
   * Utiliser `Composition::blank_with_aspect_ratio("proj-test", "Test Motion", CompositionAspectRatio::Landscape16x9)` en mémoire (sans `StudioStore::open()`).
   * Construire des fixtures 100 % valides passant `comp.validate()` :
     * Pour `align_clips_centers_text_and_resets_video_position_keyframe`, ajouter un `CompositionAsset` de type `Video` (`sha256: "a".repeat(64)`, `duration_us: 10_000_000`, `width: 1920`, `height: 1080`, `fps_num: 30`, `fps_den: 1`) avant d'ajouter le `VideoClip` (sans `..Default::default()`).
     * Pour `toggle_template_collapse_flips_is_collapsed_flag`, ajouter 2 `GraphicClip`s (`clip-master`, `clip-child`), les lier via `comp.link_clip_group(vec!["clip-master".into(), "clip-child".into()])`, et construire `TemplateInstanceMetadata` avec tous ses champs explicites (`template_version: 1`, `category: "quiz".into()`, `member_clip_ids`, `role_clip_ids`, `track_ids`, `start_us: 0`, `duration_us: 4_000_000`, `is_collapsed: false`, etc.).

---

## Correctif 2 (Rust) : `native/track-content-desktop/src/ui_bridge/studio_data.rs`

### Problème constaté
Dans `handle_composition_add_text`, `yPercent` est lu depuis `params`, mais `x_percent` est codé en dur à `50.0` (ignorant `xPercent`). L'outil Texte direct (`T`) sur le canevas place donc toujours le texte centré horizontalement au lieu de la position cliquée.

### Correction exacte
Dans `handle_composition_add_text` (`native/track-content-desktop/src/ui_bridge/studio_data.rs`), lire aussi `xPercent` :
```rust
let x_percent = params
    .get("xPercent")
    .and_then(Value::as_f64)
    .unwrap_or(50.0)
    .clamp(5.0, 95.0) as f32;
```
et l'utiliser dans `TextClip { ..., x_percent, y_percent, ... }`.

---

## Correctif 3 (CRITIQUE — Contrat `VectorRig`) : `types.ts` + `previewVectorRig.ts`

### Problème constaté
`src/editing_studio/vector_rig.rs` utilise `#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]`. Le `types.ts` et le `previewVectorRig.ts` actuels utilisent des champs inexistants en Rust (`opacity`, `corner_len`, `x/y/w/h` sur `viewfinder`, `split_x`/`left_fill`/`right_fill` sur `split_backdrop`, `points` sur `nodes`) — ce qui provoque un **rejet immédiat à la désérialisation Rust**.

### Correction exacte
1. **Dans `native/track-content-desktop/resources/ui-v2/src/lib/types.ts`**, aligner strictement `VectorRigElement` sur `src/editing_studio/vector_rig.rs` :
   * `rect`: `{ kind: 'rect'; x?: RigNumber; y?: RigNumber; w: RigNumber; h: RigNumber; rx?: number; fill?: string | null; stroke?: string | null; stroke_width?: number; alpha?: RigNumber }`
   * `circle`: `{ kind: 'circle'; cx: RigNumber; cy: RigNumber; r: RigNumber; fill?: string | null; stroke?: string | null; stroke_width?: number; alpha?: RigNumber }`
   * `line`: `{ kind: 'line'; x1: RigNumber; y1: RigNumber; x2: RigNumber; y2: RigNumber; stroke?: string | null; stroke_width?: number; alpha?: RigNumber }`
   * `grid`: `{ kind: 'grid'; x?: number; y?: number; w?: number; h?: number; cols: number; rows: number; gap?: number; rx?: number; fill?: string | null; wave_fill?: string | null; center_fill?: string | null; settle_fill?: string | null; active_fill?: string | null; active_col?: number | null; active_row?: number | null; wave_speed?: number }`
   * `bars`: `{ kind: 'bars'; x?: number; y?: number; w?: number; h?: number; count: number; gap?: number; orientation?: string; mode?: string; fill?: string | null; track_fill?: string | null; rx?: number; values?: number[] }`
   * `nodes`: `{ kind: 'nodes'; x?: number; y?: number; w?: number; h?: number; count: number; orientation?: string; node_rx?: number; fill?: string | null; stroke?: string | null; accent?: string | null; pulse_speed?: number }`
   * `viewfinder`: `{ kind: 'viewfinder'; corner_size?: number; stroke?: string | null; stroke_width?: number; rec_dot?: boolean }`
   * `split_backdrop`: `{ kind: 'split_backdrop'; split_percent?: number; orientation?: string; left_color?: string | null; right_color?: string | null }`
   * `path`: `{ kind: 'path'; d: string; view_box?: [number, number, number, number] | null; fill?: string | null; stroke?: string | null; stroke_width?: number; line_cap?: 'round' | 'butt' | 'square'; trim_start?: RigNumber; trim_end?: RigNumber; alpha?: RigNumber }`
2. **Dans `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewVectorRig.ts` :**
   * Aligner `renderElement` et `createDefaultShapeRig` sur exactement ces noms de champs (`alpha` au lieu de `opacity`, `corner_size` et `rec_dot` sur `viewfinder` sans `x/y/w/h`, `split_percent`/`left_color`/`right_color` sur `split_backdrop`, `count`/`orientation`/`node_rx`/`accent` sur `nodes`).
   * Dans `evaluateEffectiveClipTransform`, interroger `'RotationDegrees'` (et **jamais** `'Rotation'`).
   * **Éliminer le doublon CSS `filter:` dans `computeClipMaskCss` :** faire retourner `{ css: string; extraFilter: string | null }` par `computeClipMaskCssParts(mask)` (et conserver `computeClipMaskCss` sans propriété `filter:` en doublon), puis fusionner `extraFilter` dans le `filter:` unique de `StudioPreviewStage.svelte`.

---

## Correctif 4 (CRITIQUE — Store & Contrats Svelte) : `motionWorkspace.svelte.ts`

Remplacer toutes les APIs inexistantes par les vraies APIs de `studio.svelte.ts`, `studioHelpers.ts` et `studio_timeline_ops.rs` :
1. Remplacer `studio.activeComposition` → `studio.activeComp`.
2. Retirer les paramètres génériques `<{ createdClipId?: string }>` sur `studio.mutate(...)` (sa signature est non-générique `mutate(method, params?, recordUndo?): Promise<Record<string, unknown> | null>`) et lire `typeof res?.createdClipId === 'string' ? res.createdClipId : null`.
3. Dans `applyEasingPresetAtPlayhead(clipId, property, preset)` :
   * Lire `const kfs = (comp.keyframes ?? []).filter((k) => k.clip_id === clipId && normalizeAnimationProperty(k.property) === normalizeAnimationProperty(property));` (importer `normalizeAnimationProperty` depuis `./studio/studioHelpers`).
   * Si aucune clé n'existe encore sur cette propriété à la frame courante, créer une clé à la frame courante avec la valeur évaluée (`studio.evaluateProperty(clipId, property, localUs)`).
   * Envoyer le payload réel attendu par `studio_timeline_ops.rs::handle_composition_update_clip_extended` :
     ```typescript
     const interp = preset === 'linear' ? 'Linear' : preset === 'hold' ? 'Hold' : 'CubicBezier';
     const [x1, y1, x2, y2] =
       preset === 'linear' || preset === 'hold' ? [0.25, 0.1, 0.25, 1.0] : EASING_BEZIER_MAP[preset];
     await studio.updateClipExtended(clipId, {
       setKeyframe: {
         property,
         frame: targetFrame,
         value: targetValue,
         interpolation: interp,
         x1,
         y1,
         x2,
         y2,
       },
     });
     ```
4. Ajouter une action `resetSelectedTransformations(): Promise<void>` qui appelle `studio.updateClipExtended(studio.selectedClipId, { resetTransformations: true })`.

---

## Correctif 5 (CRITIQUE — Composants `motion-workspace/*` & `Icon.svelte`)

1. **`native/track-content-desktop/resources/ui-v2/src/components/Icon.svelte` :**
   * Ajouter l'icône manquante `template` (utilisée par `MotionToolRail.svelte`) :
     ```typescript
     template: '<rect x="3" y="3" width="18" height="18" rx="2"/><line x1="3" y1="9" x2="21" y2="9"/><line x1="9" y1="21" x2="9" y2="9"/>',
     ```
2. **`MotionCanvasRibbon.svelte` :**
   * Remplacer `studio.activeComposition` → `studio.activeComp`.
   * Pour les clips vidéo/image, afficher le vrai nom d'asset via `comp.assets.find((a) => a.asset_id === v.asset_id)?.name ?? v.asset_id` (au lieu de l'UUID brut `v.asset_id`).
   * Pour Quiz, remplacer `q.question` → `q.draft?.question || 'Quiz'`.
   * Pour le bouton *Réinitialiser la transformation* (`restore`), appeler `void motionWorkspace.resetSelectedTransformations()` (au lieu d'enchaîner 2 `alignSelectedClips`).
   * Dans le fil d'Ariane, afficher `{comp?.name ?? 'Chronologie active'}` au lieu de la chaîne fixe `'Chronologie active'`.
3. **`MotionDopeSheetPanel.svelte` :**
   * Remplacer `studio.activeComposition` → `studio.activeComp`.
   * Lire `comp.keyframes ?? []` en filtrant par `k.clip_id === clipId && normalizeAnimationProperty(k.property) === normalizeAnimationProperty(prop.id)`.
   * Remplacer `studio.seekTo(...)` → `studio.seek(...)`.
   * Remplacer `upsertKeyframe: { ... bezier: null }` → `setKeyframe: { property: propId, frame: currentFrame, value: val, interpolation: 'Linear' }`.
   * Afficher le nom humain du clip sélectionné (`studio.selectedClip?.label ?? 'Aucun clip'`) au lieu de l'UUID `clipId`.
4. **`MotionCurvePanel.svelte` :**
   * Remplacer `studio.activeComposition` → `studio.activeComp`.
   * Lire `comp.keyframes ?? []` + `normalizeAnimationProperty` + `normalizeKeyframeInterpolation(kf.interpolation)` depuis `../../../lib/studio/studioHelpers`.
   * Ajouter un `<select>` compact dans la barre d'outils pour changer directement `motionWorkspace.selectedAnimProp` (`PositionX`, `PositionY`, `ScaleX`, `ScaleY`, `RotationDegrees`, `Opacity`).
   * Ajouter 4 champs numériques (`x1`, `y1`, `x2`, `y2`) permettant d'éditer finement la courbe `CubicBezier` et d'appeler `studio.updateClipExtended(clipId, { setKeyframe: { property: prop, frame: activeKey.frame, value: activeKey.value, interpolation: 'CubicBezier', x1, y1, x2, y2 } })`.
5. **`MotionRightInspector.svelte` :**
   * Remplacer `studio.activeComposition` → `studio.activeComp`.
   * Remplacer `studio.toggleTrack(track.track_id, 'visible', !track.visible)` et `'locked'` par `void studio.toggleTrackField(track.track_id, 'visible')` et `void studio.toggleTrackField(track.track_id, 'locked')`.
   * Dans la carte **Apparence Vectorielle**, si `selectedGraphic.box_style?.vector_rig?.elements?.[0]` existe, exposer des contrôles directs pour : `fill` (couleur/aucun), `stroke` (couleur/aucun), `stroke_width`, et pour `kind === 'path'` : `trim_start` (0..1) et `trim_end` (0..1, si constant) qui envoient `motionWorkspace.updateGraphic(selectedGraphic.clip_id, { vectorRig: nextRig })`.
6. **`StudioMotionWorkspace.svelte` & `MotionToolRail.svelte` :**
   * Remplacer `studio.projectId` → `studio.data?.projectId ?? null`, `studio.activeComposition` → `studio.activeComp`.
   * **Éliminer tout conflit de raccourcis clavier avec `timelineShortcuts.ts`** (`A`, `B`, `Q`, `W`, `P`, `N`, `S`, `M`, `V`, `I`, `O`, `X`, `D`, `J`, `K`, `L`) :
     * Câbler `Alt+1` Sélection, `Alt+2` Nœuds, `Alt+3` Centrer/Ancrage, `Alt+4` Forme, `Alt+5` Tracé, `Alt+6` Texte, `Alt+7` Masque, `Alt+8` Main, `Alt+W` Fil de fer, `F9` Easy Ease, `Maj+F3` Courbes, et uniquement les lettres libres hors `timelineShortcuts.ts` (`U` = Forme ou Animées en Dope Sheet, `T` = Texte, `G` = Masque).
     * Mettre à jour tous les libellés `use:tooltip` dans `MotionToolRail.svelte` en conséquence.
   * Si l'utilisateur clique sur l'outil `anchor` (`Centrer`) dans `MotionToolRail.svelte` alors qu'un clip est sélectionné, centrer immédiatement (`alignSelectedClips('center_h')` + `'center_v'`) ou le faire au clic canevas.
   * Ajouter un séparateur horizontal `.row-resizer` entre `.motion-workspace-top` et `.motion-workspace-bottom` utilisant `resolveTimelineHeight(rootHeight, studio.timelineHeightOverride, 'timeline')` et passer `motionMode={true}` et `timelineHeightPx={bottomContentHeight}` à `<StudioTimelineStrip>` !

---

## Correctif 6 (CRITIQUE — Lecteur Partagé) : `StudioPreviewStage.svelte` & `previewStageModel.ts`

1. **`StudioPreviewStage.svelte` (rester strictement ≤ 42 Ko) :**
   * **Inclure `graphic_clips` dans `compHasContent` et `audioOnly` :**
     * `compHasContent` : ajouter `+ comp.graphic_clips.length`.
     * `audioOnly` : ajouter `&& comp.graphic_clips.length === 0 && comp.quiz_clips.length === 0`.
   * **Appliquer `soloTrackIds` partout (pas seulement `activeGraphics`) :**
     * Filtrer `activeVisualLayers`, `activeGraphics`, `activeTexts`, `activeQuizzes` et `audioSpecs` par `(!soloTrackIds.size || soloTrackIds.has(trackId))`.
   * **Brancher `activeCanvasTool` et `onCanvasToolPointerDown` :**
     * `const isDrawToolActive = $derived(motionWorkspaceMode && ['shape', 'pen', 'text', 'mask'].includes(activeCanvasTool));`
     * `const effectivePanTool = $derived(panToolActive || (motionWorkspaceMode && activeCanvasTool === 'hand'));` (utiliser `effectivePanTool` dans `handleViewportPointerDown`, les classes `is-pan-ready`, et la condition de `<PreviewTransformOverlay>`).
     * Sur `.stage-frame`, ajouter `class:is-tool-draw={isDrawToolActive}` et `class:is-wireframe={wireframeMode}`.
     * Sur `.stage-frame` `onpointerdown`: si `isDrawToolActive && onCanvasToolPointerDown && e.button === 0 && !e.altKey`, calculer `xPercent` / `yPercent` depuis `stageFrameEl.getBoundingClientRect()`, appeler `e.preventDefault(); e.stopPropagation(); suppressNextFrameClick = true; onCanvasToolPointerDown({ xPercent, yPercent, shiftKey: e.shiftKey });` (et remettre `suppressNextFrameClick = false` après 80 ms).
     * Masquer `<PreviewTransformOverlay>` quand `isDrawToolActive` est vrai (pour que le clic sur une vidéo/image pose bien la forme/texte/masque au lieu de déplacer le fond).
   * **Mode Fil de fer (`wireframeMode`) :**
     * Quand `wireframeMode` est vrai, rendre dans `.stage-frame` une couche `.stage-wireframe-layer` affichant pour chaque `box` de `canvasBoxes` un rectangle pointillé positionné (`left`, `top`, `width`, `height`, `rotate`) avec son étiquette `.stage-wireframe-tag` (cliquable pour sélectionner même un calque masqué dessous).
   * **Fusionner `extraFilter` du masque avec `fx.filter`** dans `layerTransformStyle` et `overlayKeyframeStyle` (un seul attribut CSS `filter:`).
2. **`previewStageModel.ts` :**
   * Utiliser `evaluateEffectiveClipTransform(...)` (incluant `transform_groups`) dans `buildStageCanvasBoxes` et `captureStageFramePng` (pour que les boîtes de sélection et captures PNG héritent bien du parent).

---

## Correctif 7 (Section 3 de SPEC oubliée) : `TimelineTrackHeaders.svelte` & `StudioTimelineStrip.svelte`

1. **`StudioTimelineStrip.svelte` (rester strictement < 43 Ko) :**
   * Ajouter prop optionnel `motionMode = false` (`motionMode?: boolean`) et le transmettre comme `showSoloControls={motionMode}` à `<TimelineTrackHeaders>`.
2. **`TimelineTrackHeaders.svelte` :**
   * Importer `motionWorkspace` depuis `../../../lib/motionWorkspace.svelte` et `tooltip` depuis `../../../lib/tooltip`.
   * Ajouter prop optionnel `showSoloControls = false`.
   * **Pliage/dépliage 1-clic des gabarits (`template_instances`) :**
     * Détecter `masterInstance` : l'instance dont `master_clip_id` appartient à `track.track_id` (via `comp.video_clips`, `image_clips`, `text_clips`, `graphic_clips`, `audio_clips`).
     * Si trouvée, afficher un bouton chevron compact (`chevronRight` si `masterInstance.is_collapsed`, `chevronDown` sinon) avec `use:tooltip` appelant `void motionWorkspace.toggleTemplateCollapse(masterInstance.instance_id)`.
   * **Badge de famille + alerte pile inversée :**
     * Calculer la famille (`template` / `visual` / `audio` / `empty`) et appliquer `class:family-visual`, `class:family-audio`, `class:family-template` (bordure gauche 3px).
     * Détecter `audioAboveVisual`: vrai si la piste est `audio` et qu'il existe une piste `visual` ou `template` à un index supérieur dans `comp.tracks`. Si vrai, afficher un discret indicateur `alertTriangle` (11px, couleur `var(--warning)`) avec `use:tooltip={'Piste audio au-dessus de pistes visuelles : en pile Z, les pistes du haut passent au premier plan.'}`.
   * **Bouton Solo (`S`)** : quand `showSoloControls` est vrai, afficher un bouton compact `S` (actif si `motionWorkspace.soloTrackIds.includes(track.track_id)`) appelant `motionWorkspace.toggleSoloTrack(track.track_id)`.

---

## Correctif 8 (Design System CSS) : `studio-motion-workspace.css`

Remplacer **tous** les jetons CSS inexistants par les vrais jetons de `src/styles/tokens.css` :
* `--radius-md` → `var(--radius-panel, 10px)`
* `--radius-sm` → `var(--radius-btn, 6px)`
* `--bg-hover` → `var(--bg-surface-hover)`
* `--bg-elevated` → `var(--bg-panel)` + `box-shadow: var(--shadow-popup);`
* `--bg-subtle` → `var(--bg-app)`
* `--border-subtle` → `var(--separator)`
* Utiliser `background: var(--bg-panel); box-shadow: var(--shadow-island);` sur les îlots principaux (`.motion-tool-rail`, `.motion-canvas-ribbon`, `.motion-left-drawer-wrap`, `.motion-right-inspector`, `.motion-workspace-bottom`) pour une intégration 100 % native en thème Clair ET Sombre.
* Ajouter les styles `.stage-vector-rig-svg`, `.stage-frame.is-tool-draw`, `.stage-wireframe-layer`, `.stage-wireframe-box`, `.stage-wireframe-tag`, ainsi que `.tl-track-head.family-visual`, `.tl-track-head.family-audio`, `.tl-track-head.family-template`, `.tl-solo-btn`.

---

## Correctif 9 (Tests de contrat) : `src/ui_bridge/parity_contract_tests.rs`

Ajouter dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present` :
* `"resources/ui-v2/src/lib/motionWorkspace.svelte.ts"`
* `"resources/ui-v2/src/components/studio/preview/previewVectorRig.ts"`
* `"resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte"`
* `"resources/ui-v2/src/styles/studio-motion-workspace.css"`

---

## Section 11 — Validations bloquantes obligatoires (TOUTES à code retour 0)

Exécuter **séquentiellement** (ne PAS lancer 4 commandes Cargo en parallèle pour éviter le verrou Cargo) et consigner tous les résultats exacts dans une nouvelle section `## 3. Revalidation post-audit M0` de `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M0-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **OBLIGATOIRE : code 0 (`0 errors`)** !
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **OBLIGATOIRE : code 0**, `dist/index.html` régénéré.
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` → **OBLIGATOIRE : code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **OBLIGATOIRE : code 0 (0 warning)**.
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` → **OBLIGATOIRE : 5 passed, 0 failed**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **OBLIGATOIRE : 3 passed, 0 failed**.
7. Vérifier les tailles exactes en octets : **0 fichier UI v2 > 46 080 octets** (notamment `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `studio.svelte.ts`) et **0 fichier `.rs` > 204 800 octets**.
