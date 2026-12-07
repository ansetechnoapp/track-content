# Audit Final (Passe 2) — Lot M0 : 5 correctifs résiduels pour validation complète

- **Date :** 2026-12-07
- **Statut :** Backend Rust (`studio_motion_ops.rs`, `studio_data.rs`, `parity_contract_tests.rs`), `types.ts`, `previewVectorRig.ts`, `motionWorkspace.svelte.ts`, `MotionCanvasRibbon.svelte`, `MotionDopeSheetPanel.svelte`, `MotionToolRail.svelte` et `studio-motion-workspace.css` sont **validés**.
- **Raison du blocage :** `pnpm check` remonte encore **8 erreurs** (objectif obligatoire : **0 erreur**) et 4 fichiers ciblés dans `LOT-M0-AUDIT.md` n'ont pas reçu leurs modifications complètes (`MotionCurvePanel.svelte`, `StudioPreviewStage.svelte`, `previewStageModel.ts`, `StudioTimelineStrip.svelte` / `TimelineTrackHeaders.svelte`, `MotionRightInspector.svelte`).

Appliquer **strictement dans l'ordre** les 5 correctifs ci-dessous, puis exécuter les validations séquentielles de la Section 6 jusqu'au **code retour 0 sur TOUTES les commandes**.

---

## Fix A (CRITIQUE — 6 erreurs `svelte-check`) : `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionCurvePanel.svelte`

`normalizeKeyframeInterpolation` retourne `{ kind: 'Hold' | 'Linear' | 'CubicBezier'; x1: number; y1: number; x2: number; y2: number }` — il n'existe **aucune** propriété `.bezier`.

1. Remplacer la ligne `activeKey` :
   ```ts
   return (
     kfs.find((k) => normalizeKeyframeInterpolation(k.interpolation).kind === 'CubicBezier') ??
     kfs[0] ??
     null
   );
   ```
2. Remplacer `activeBezier` :
   ```ts
   const activeBezier = $derived.by<[number, number, number, number]>(() => {
     if (!activeKey) return [0.42, 0, 0.58, 1];
     const norm = normalizeKeyframeInterpolation(activeKey.interpolation);
     if (norm.kind === 'CubicBezier') {
       return [norm.x1, norm.y1, norm.x2, norm.y2];
     }
     return [0.42, 0, 0.58, 1];
   });
   ```

---

## Fix B (CRITIQUE — Outil dessin bloqué par hit-box + Solo partiel + Fil de fer absent + Feather) : `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`

*(Garder le fichier strictement ≤ 43 Ko.)*

1. Remplacer l'import `computeClipMaskCss` par `computeClipMaskCssParts` depuis `./preview/previewVectorRig`.
2. Ajouter :
   ```ts
   const effectivePanTool = $derived(
     panToolActive || (motionWorkspaceMode && activeCanvasTool === 'hand'),
   );
   ```
   et utiliser `effectivePanTool` dans `handleViewportPointerDown`, `class:is-pan-ready={effectivePanTool && !isPanning}`, `onclick` et `ondblclick` sur `.stage-frame`.
3. **Filtrer TOUTES les pistes par `soloTrackIds` :**
   * Dans `activeVisualLayers` (boucles `video_clips` et `image_clips`) : ajouter `if (soloTrackIds.size > 0 && !soloTrackIds.has(v.track_id)) continue;` (et `im.track_id`).
   * Dans `activeTexts` et `activeQuizzes` : ajouter `if (soloTrackIds.size > 0 && !soloTrackIds.has(tx.track_id)) return false;` (et `q.track_id`).
   * Pour `audioSpecs` : filtrer par `soloTrackIds.size === 0 || soloTrackIds.has(clipTrackId)` (ou passer les pistes filtrées).
4. **Fusionner `extraFilter` du masque sans doublon CSS `filter:` :**
   Dans `layerTransformStyle` et `overlayKeyframeStyle`, remplacer `computeClipMaskCss(...)` par :
   ```ts
   const maskParts = computeClipMaskCssParts(comp?.clip_masks?.[clipId]);
   const mergedFilter = [fx.filter !== 'none' ? fx.filter : '', maskParts.extraFilter ?? '']
     .filter(Boolean)
     .join(' ');
   ```
   et émettre `${mergedFilter ? ` filter: ${mergedFilter};` : ''}${fx.mixBlendMode !== 'normal' ? ` mix-blend-mode: ${fx.mixBlendMode};` : ''}${maskParts.css}`.
5. **Débloquer les outils de dessin sur le canevas :**
   Sur `<PreviewTransformOverlay>`, remplacer la garde `{#if interactiveCanvas && !panToolActive}` par :
   ```svelte
   {#if interactiveCanvas && !effectivePanTool && !isDrawToolActive}
   ```
   (Sinon `.stage-hit-box` intercepte le `pointerdown` avant `.stage-frame` quand on clique sur une vidéo/image.)
6. **Rendre la couche Fil de fer (`wireframeMode`) :**
   Dans `.stage-frame` (juste après `</div>` de `.stage-clip-mask`), ajouter :
   ```svelte
   {#if wireframeMode && interactiveCanvas}
     <div class="stage-wireframe-layer">
       {#each canvasBoxes as box (box.clipId)}
         {@const clipLabel = studio.allClips.find((c) => c.clipId === box.clipId)?.label ?? box.kind}
         <button
           type="button"
           class="stage-wireframe-box"
           style="left:{(box.centerX / Math.max(1, comp.width)) * 100}%; top:{(box.centerY / Math.max(1, comp.height)) * 100}%; width:{(box.width / Math.max(1, comp.width)) * 100}%; height:{(box.height / Math.max(1, comp.height)) * 100}%; transform: translate(-50%, -50%) rotate({box.rotationDeg}deg);"
           onclick={(e) => {
             e.stopPropagation();
             studio.selectClip(box.clipId);
           }}
         >
           <span class="stage-wireframe-tag">{clipLabel}</span>
         </button>
       {/each}
     </div>
   {/if}
   ```

---

## Fix C (Héritage `transform_groups` sur boîtes de sélection et captures PNG) : `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewStageModel.ts`

1. Importer `evaluateEffectiveClipTransform` depuis `./previewVectorRig`.
2. Dans `buildStageCanvasBoxes` (boucle `activeVisualLayers` + `addOverlayBox`) et dans `captureStageFramePng` (`visualLayers`, `graphicLayers`, `textLayers`), évaluer `const eff = evaluateEffectiveClipTransform(comp, clipId, localUs, playheadUs, evaluateProperty);` et utiliser `eff.scaleX`, `eff.scaleY`, `eff.posX`, `eff.posY`, `eff.rotationDeg`, `eff.opacity` (combinés avec `resolveDraftNumber` dans `buildStageCanvasBoxes`).

---

## Fix D (CRITIQUE — erreur `svelte-check` sur `motionMode` + Section 3 SPEC) : `StudioTimelineStrip.svelte` & `TimelineTrackHeaders.svelte`

1. **`native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`** *(garder < 43 Ko)* :
   * Ajouter `motionMode = false` dans `let { ... }: { expandedTimeline?: boolean; rhythmView?: boolean; motionMode?: boolean; timelineHeightPx?: number } = $props();`.
   * Passer `showSoloControls={motionMode}` à `<TimelineTrackHeaders ... />`.
2. **`native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineTrackHeaders.svelte`** :
   * Importer `motionWorkspace` depuis `../../../lib/motionWorkspace.svelte` et `tooltip` depuis `../../../lib/tooltip`.
   * Ajouter `showSoloControls = false` dans `$props()`.
   * Calculer pour chaque piste `track` :
     * `masterInstance` : instance dans `comp.template_instances ?? []` dont `master_clip_id` est posé sur `track.track_id` (via `comp.video_clips`, `image_clips`, `text_clips`, `graphic_clips`, `audio_clips`).
     * `trackFamily`: `'template'` si `masterInstance` ou `track.name.startsWith('template/')`, sinon `'audio'` si la piste contient uniquement des `audio_clips`, sinon `'visual'` si elle contient un clip visuel, sinon `'empty'`.
     * `audioAboveVisual`: vrai si `trackFamily === 'audio'` et qu'au moins une piste d'index `> tIdx` a une famille `'visual'` ou `'template'`.
   * Appliquer `class:family-visual={trackFamily === 'visual'}`, `class:family-audio={trackFamily === 'audio'}`, `class:family-template={trackFamily === 'template'}` sur `.tl-track-head`.
   * Si `masterInstance` est présent, afficher juste avant `.track-name` un bouton compact chevron (`chevronRight` si `masterInstance.is_collapsed`, `chevronDown` sinon) avec `use:tooltip={masterInstance.is_collapsed ? 'Déplier les sous-pistes du gabarit' : 'Replier les sous-pistes du gabarit'}` appelant `e.stopPropagation(); void motionWorkspace.toggleTemplateCollapse(masterInstance.instance_id);`.
   * Si `audioAboveVisual` est vrai, afficher un indicateur discret `<span style="color:var(--warning); display:inline-flex;" use:tooltip={'Piste audio au-dessus de pistes visuelles (haut = premier plan en pile Z)'}><Icon name="alertTriangle" size={11} /></span>`.
   * Si `showSoloControls` est vrai, afficher dans la zone boutons droite le bouton `<button type="button" class="tl-solo-btn" class:active={motionWorkspace.soloTrackIds.includes(track.track_id)} use:tooltip={'Solo de piste'} onclick={(e) => { e.stopPropagation(); motionWorkspace.toggleSoloTrack(track.track_id); }}>S</button>`.

---

## Fix E (Finition Inspecteur VectorRig + Raccourci `Alt+3`) : `MotionRightInspector.svelte` & `StudioMotionWorkspace.svelte`

1. **`MotionRightInspector.svelte`** :
   Dans la carte **Apparence Vectorielle**, si `selectedGraphic.box_style?.vector_rig?.elements?.[0]` existe (`firstEl`), ajouter un bloc compact permettant d'éditer en direct `stroke_width` (si applicable), `fill` (si `rect`/`circle`/`path`), `stroke` (si `rect`/`circle`/`line`/`viewfinder`/`path`), et pour `firstEl.kind === 'path'` les curseurs `trim_start` et `trim_end` (0 à 1, pas 0.05) qui appellent `motionWorkspace.updateGraphic(selectedGraphic.clip_id, { vectorRig: updatedRig })`.
2. **`StudioMotionWorkspace.svelte`** :
   Dans le gestionnaire `Alt+1..8`, si `altTools[e.key] === 'anchor'` et `studio.selectedClipId`, déclencher également `void motionWorkspace.alignSelectedClips('center_h'); void motionWorkspace.alignSelectedClips('center_v');`.

---

## Section 6 — Validations séquentielles obligatoires (TOUTES à code retour 0)

Exécuter **dans l'ordre exact**, une par une, et ajouter `## 4. Validation finale Lot M0` dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M0-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **BLOQUANT : code 0 (`0 errors`)**. *(Corriger absolument toute erreur restante dans les fichiers M0 si > 0.)*
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **BLOQUANT : code 0**, `dist/index.html` régénéré.
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` → **BLOQUANT : code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **BLOQUANT : code 0 (0 warning)**.
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` → **BLOQUANT : 5 passed, 0 failed**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **BLOQUANT : 3 passed, 0 failed**.
7. Vérifier les tailles : **0 fichier UI v2 > 46 080 octets** et **0 fichier `.rs` > 204 800 octets**.
