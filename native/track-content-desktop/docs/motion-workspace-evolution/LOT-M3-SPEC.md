# Spécification d'implémentation — Lot M3 : Masques interactifs sur canevas, Motion Path spatial & Mode Isolation (Pré-compositions)

> **Destinataire :** Agent d'implémentation local.
> **Objectif :** Compléter l'ergonomie visuelle directe sur le canevas de l'atelier **Motion & Vector** (`Vues du Studio → Timeline`) sans ajouter de dette ni de nouveaux schémas Rust (tous les RPC backend `set_clip_mask`, `batch_update_keyframes` et `toggle_template_collapse` sont déjà opérationnels) :
> 1. **Micro-finitions M2 :** ajouter la classe CSS `.motion-drag-dims` et alléger `StudioPreviewStage.svelte` en déplaçant son bloc `<style>` dans `studio-preview.css` pour conserver une marge confortable sous 45 Ko.
> 2. **Masques interactifs sur le canevas (`MotionMaskOverlay.svelte` + `motionMaskHelpers.ts`) :** dessin direct par cliquer-glisser quand l'outil Masque (`G` / `Alt+7`) est actif, déplacement du masque, 8 poignées de redimensionnement (`Maj` proportionnel), poignée de rayon d'angle (`rounded_rect`), aperçu 60 fps via `liveMaskOverride` et barre flottante (Forme, Inverser, Adoucir, Supprimer).
> 3. **Trajectoire spatiale (`MotionPathOverlay.svelte` + `motionPathHelpers.ts`) :** affichage automatique sur le canevas dès qu'un calque sélectionné possède ≥ 2 clés `PositionX` ou `PositionY`, avec courbe échantillonnée, points de cadence (spacing dots), clic pour sauter à la frame clé, et drag direct des points clés sur l'image avec commit atomique `batchUpdateKeyframes`.
> 4. **Mode Isolation / Pré-compositions (`isolationContext`) :** entrer dans un `template_instance` ou un `transform_group` (Null) pour isoler instantanément ses pistes sur la timeline et sur le lecteur central, avec fil d'Ariane cliquable (`Chronologie 01 › Gabarit / Null`) et sortie par clic fil d'Ariane ou `Échap`.
> **Rapport obligatoire à générer en fin de tâche :** `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M3-REPORT.md`

---

## 0. Inventaire exact des fichiers à créer / modifier

### Nouveaux fichiers UI v2 (tous < 15 Ko)
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/motionMaskHelpers.ts` *(fonctions pures : projection masque ↔ canevas, calcul drag/resize 8 poignées + rayon, création masque par cliquer-glisser)*
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionMaskOverlay.svelte` *(overlay SVG canevas pour dessiner et éditer le masque à 60 fps + barre flottante)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/motionPathHelpers.ts` *(fonctions pures : collecte des clés spatiales `PositionX`/`PositionY`, échantillonnage de courbe et points de vitesse, conversion coordonnées canevas ↔ `PositionX`/`PositionY`)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionPathOverlay.svelte` *(overlay SVG non-bloquant de trajectoire spatiale + drag direct des clés sur le canevas)*

### Fichier Rust existant à modifier (1 seul fichier)
1. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter les 4 nouveaux fichiers UI v2 M3 dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

### Fichiers UI v2 existants à modifier
1. `native/track-content-desktop/resources/ui-v2/src/lib/motionWorkspace.svelte.ts` *(état `liveMaskOverride`, `showMotionPath`, `isolationContext`, getter `effectiveSoloTrackSet`, actions `enterTemplateIsolation`, `enterGroupIsolation`, `exitIsolation`)*
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(déplacer `<style>` vers `studio-preview.css`, ajouter props `liveMaskOverride` et `showMotionPath`, monter `<MotionMaskOverlay>` et `<MotionPathOverlay>` ; **rester strictement ≤ 43 Ko**)*
3. `native/track-content-desktop/resources/ui-v2/src/styles/studio-preview.css` *(recevoir les 4 règles extraites de `<style>` de `StudioPreviewStage.svelte`)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionCanvasRibbon.svelte` *(fil d'Ariane cliquable en mode Isolation, bouton contextuel `Isoler` sur un clip membre de gabarit/groupe, toggle `Trajectoire`)*
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionRightInspector.svelte` *(bouton `Isoler` sur chaque carte de `Groupes Parents (Null)`)*
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` *(en `motionMode` + `isolationContext`, filtrer `hiddenTrackIds` pour n'afficher que les pistes de la pré-composition isolée ; **rester strictement ≤ 43 Ko**)*
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineTrackHeaders.svelte` *(bouton compact `Isoler` sur les pistes maîtres de gabarit quand `showSoloControls` est vrai)*
8. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` *(passer `soloTrackIds={motionWorkspace.effectiveSoloTrackSet}`, `liveMaskOverride`, `showMotionPath`, retirer la branche `mask` de `handleCanvasToolPointerDown` désormais gérée par `MotionMaskOverlay`, et sortir de l'isolation sur `Escape`)*
9. `native/track-content-desktop/resources/ui-v2/src/styles/studio-motion-workspace.css` *(styles `.motion-drag-dims`, overlay masque, poignées masque, motion path, pilule isolation)*

### Garde-fous stricts
* **0 fichier UI v2 > 45 Ko** (`46 080` octets) — ne PAS modifier `studio.svelte.ts`.
* **0 fichier `.rs` > 200 Ko** (`204 800` octets).
* **Zéro dépendance Cargo nouvelle.**
* **Svelte 5 Runes :** toujours utiliser `$state.snapshot(...)` avant tout `structuredClone(...)`.
* **Ne pas déclencher Play/Pause ou Aperçu agrandi** au clic/double-clic sur un masque ou un point de Motion Path (`stopPropagation()` + garde sur `.stage-frame`).

---

## 1. Micro-finitions M2 & Hygiène de taille (`StudioPreviewStage.svelte` + `studio-preview.css` + `studio-motion-workspace.css`)

1. **Allègement de `StudioPreviewStage.svelte` :**
   * Déplacer les 4 règles du bloc `<style>` en bas de `StudioPreviewStage.svelte` (`.expanded-controls-bar`, `.stage-empty`, `.stage-graphic-overlay`, `.stage-quiz-card`) dans `native/track-content-desktop/resources/ui-v2/src/styles/studio-preview.css`, puis supprimer le bloc `<style>...</style>` de `StudioPreviewStage.svelte`. *(Cela libère ~950 octets et garantit `StudioPreviewStage.svelte` ≤ 43 Ko.)*
2. **Style `.motion-drag-dims` dans `studio-motion-workspace.css` :**
   * Ajouter `.motion-drag-dims` (pilule flottante compacte en haut à droite de `.motion-vector-overlay` / `.motion-mask-overlay`).

---

## 2. Store d'Isolation, Masque live & Trajectoire (`src/lib/motionWorkspace.svelte.ts`)

Ajouter dans `MotionWorkspaceStore` :

```ts
export interface MotionIsolationContext {
  kind: 'template' | 'group';
  id: string;
  label: string;
  memberClipIds: string[];
  trackIds: string[];
}
```

* **Champs `$state` :**
  * `liveMaskOverride = $state<{ clipId: string; mask: CompositionClipMask } | null>(null);`
  * `showMotionPath = $state<boolean>(true);`
  * `isolationContext = $state<MotionIsolationContext | null>(null);`
* **Réinitialisation dans `syncCompositionContext` :** remettre `this.liveMaskOverride = null;` et `this.isolationContext = null;`.
* **Getter `effectiveSoloTrackSet` :**
  ```ts
  get effectiveSoloTrackSet(): Set<string> {
    if (!this.isolationContext) return new Set(this.soloTrackIds);
    const iso = new Set(this.isolationContext.trackIds);
    if (this.soloTrackIds.length === 0) return iso;
    const inter = this.soloTrackIds.filter((id) => iso.has(id));
    return new Set(inter.length > 0 ? inter : this.isolationContext.trackIds);
  }
  ```
* **Helper privé `collectTrackIdsForClips(comp, clipIds): string[]` :** collecte les `track_id` de tous les clips trouvés dans `video_clips`, `image_clips`, `text_clips`, `graphic_clips`, `quiz_clips`, `audio_clips`.
* **Méthodes publiques :**
  * `async enterTemplateIsolation(instanceId: string): Promise<void>` :
    * Trouve `inst` dans `studio.activeComp?.template_instances ?? []`.
    * Si `inst.is_collapsed` est vrai, appelle `await this.toggleTemplateCollapse(instanceId, false)` afin que les sous-pistes soient visibles dans la pré-composition.
    * Calcule `trackIds` = union de `collectTrackIdsForClips(comp, inst.member_clip_ids)` et `Object.values(inst.track_ids ?? {})` (filtrés sur les pistes existantes de `comp.tracks`).
    * Définit `this.isolationContext = { kind: 'template', id: inst.instance_id, label: inst.template_id, memberClipIds: [...inst.member_clip_ids], trackIds }`.
    * Sélectionne `inst.master_clip_id` si aucun membre n'est actuellement sélectionné.
  * `enterGroupIsolation(groupId: string): void` :
    * Trouve `grp` dans `studio.activeComp?.transform_groups ?? []`.
    * Calcule `trackIds = collectTrackIdsForClips(comp, grp.member_clip_ids)`.
    * Définit `this.isolationContext = { kind: 'group', id: grp.group_id, label: grp.name, memberClipIds: [...grp.member_clip_ids], trackIds }`.
    * Définit `this.selectedGroupId = grp.group_id`.
  * `exitIsolation(): void` :
    * `this.isolationContext = null;`
  * `findIsolationTargetForClip(clipId: string): { kind: 'template' | 'group'; id: string; label: string } | null` :
    * Cherche d'abord dans `comp.template_instances` (`inst.member_clip_ids.includes(clipId)`), puis dans `comp.transform_groups` (`grp.member_clip_ids.includes(clipId)`).

---

## 3. Masques interactifs sur le canevas (`motionMaskHelpers.ts` + `MotionMaskOverlay.svelte`)

### 3.1 `motionMaskHelpers.ts` (fonctions pures)
1. `export interface ClipStageBoundsPct { left: number; top: number; width: number; height: number }` (en `%` du canevas `0..100`).
2. `computeClipStageBoundsPct(comp: Composition, box: ClipCanvasBox | null): ClipStageBoundsPct` :
   * Si `box` existe : `width = Math.max(2, (box.width / Math.max(1, comp.width)) * 100)`, `height = Math.max(2, (box.height / Math.max(1, comp.height)) * 100)`, `left = (box.centerX / Math.max(1, comp.width)) * 100 - width * 0.5`, `top = (box.centerY / Math.max(1, comp.height)) * 100 - height * 0.5`.
   * Sinon : `{ left: 0, top: 0, width: 100, height: 100 }`.
3. `maskToCanvasRect(mask: CompositionClipMask, bounds: ClipStageBoundsPct): { left: number; top: number; width: number; height: number; cx: number; cy: number }` :
   * Projette les coordonnées locales `0..100%` du masque dans la boîte du clip sur le canevas (`cx = bounds.left + (mask.x_percent / 100) * bounds.width`, etc.).
4. `canvasPointToMaskPct(pt: { x: number; y: number }, bounds: ClipStageBoundsPct): { x: number; y: number }` :
   * Convertit un point canevas (`0..100%`) en coordonnées locales du clip clampées dans `0..100`.
5. `buildMaskFromCanvasDrag(start: { x: number; y: number }, end: { x: number; y: number }, bounds: ClipStageBoundsPct, shape: ClipMaskShape, shiftKey: boolean): CompositionClipMask` :
   * Calcule un nouveau `CompositionClipMask` valide (`width_percent` et `height_percent` bornés `5..100`, `x_percent` / `y_percent` bornés `0..100`, `corner_radius_px: shape === 'rounded_rect' ? 14 : 0`, `feather_px: 0`, `invert: false`).
6. `resizeMaskByHandle(orig: CompositionClipMask, handle: 'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w', deltaLocalX: number, deltaLocalY: number, shiftKey: boolean): CompositionClipMask` :
   * Met à jour proprement les bords `left/right/top/bottom` en gardant la largeur/hauteur ≥ `4%` et bornés dans `0..100%`.

### 3.2 `MotionMaskOverlay.svelte`
* Props : `comp: Composition`, `stageFrameEl: HTMLElement | null`, `selectedBox: ClipCanvasBox | null`.
* Résout `clipId = studio.selectedClipId` et `activeMask = motionWorkspace.liveMaskOverride?.clipId === clipId ? motionWorkspace.liveMaskOverride.mask : (clipId ? comp.clip_masks?.[clipId] ?? null : null)`.
* **Si `!clipId` :** affiche une pilule discrète en bas `.motion-pen-bar` : *« Sélectionnez un calque visuel pour dessiner ou éditer son masque »*.
* **Si `clipId` sans masque :**
  * Cliquer-glisser sur `.motion-mask-overlay` trace un aperçu live (`liveMaskOverride` ou rectangle SVG ambre) et appelle `motionWorkspace.setClipMask(clipId, built)` au `pointerup` (ou crée un masque `60% × 60%` au clic simple).
* **Si `clipId` avec masque :**
  * Dessine dans le SVG `viewBox="0 0 100 100" preserveAspectRatio="none"` :
    * Un contour pointillé ambre `#f59e0b` (`<rect>` avec `rx` si `rectangle`/`rounded_rect`, `<ellipse>` si `ellipse`).
    * Une zone centrale déplaçable (`cursor: move`) qui translate `x_percent` / `y_percent`.
    * 8 poignées carrées (`nw`, `n`, `ne`, `e`, `se`, `s`, `sw`, `w`) appelant `resizeMaskByHandle(...)`.
    * Si `activeMask.shape === 'rounded_rect'`, une poignée ronde bleue/ambre à l'intérieur du coin haut-gauche pour glisser `corner_radius_px` (`0..120`).
  * Tous les drags mettent à jour `motionWorkspace.liveMaskOverride` à 60 fps, puis commit unique via `motionWorkspace.setClipMask(clipId, finalMask)` au `pointerup` + remise à `null` de `liveMaskOverride`.
  * **Barre flottante `.motion-pen-bar` en bas du canevas :**
    * `<select>` forme (`Rectangle` / `Arrondi` / `Ellipse`).
    * Bouton toggle **`Inverser`** (`activeMask.invert`).
    * Champ compact **`Adoucir`** (`feather_px`, `0..60`).
    * Bouton **`Supprimer`** (`setClipMask(clipId, null)`).
  * `onclick={(e) => e.stopPropagation()}` et `ondblclick={(e) => e.stopPropagation()}` obligatoires sur `.motion-mask-overlay`.

---

## 4. Trajectoire spatiale éditable sur l'image (`motionPathHelpers.ts` + `MotionPathOverlay.svelte`)

### 4.1 `motionPathHelpers.ts` (fonctions pures)
1. `export interface MotionPathKeyPoint { frame: number; timeUs: number; posX: number; posY: number; canvasX: number; canvasY: number; hasX: boolean; hasY: boolean }`
2. `export interface MotionPathData { clipId: string; startUs: number; fps: number; baseCenterX: number; baseCenterY: number; keyPoints: MotionPathKeyPoint[]; samplePoints: Array<{ canvasX: number; canvasY: number }>; }`
3. `buildSpatialMotionPath(opts: { comp: ExtendedComposition; clipId: string; evaluateProperty: (id: string, prop: string, localUs: number) => number; liveOverride?: { frame: number; posX: number; posY: number } | null }): MotionPathData | null` :
   * Filtre `(comp.keyframes ?? [])` pour `k.clip_id === clipId` et `normalizeAnimationProperty(k.property)` dans `'position_x' | 'position_y'`.
   * Collecte les frames uniques triées. Si `frames.length < 2`, retourne `null`.
   * Résout la position de base `(baseCenterX, baseCenterY)` du clip en pixels composition :
     * Pour `text_clips` / `graphic_clips` : `((clip.x_percent / 100) * comp.width, (clip.y_percent / 100) * comp.height)`.
     * Pour `video_clips` / `image_clips` / `quiz_clips` / `transform_groups` : `(comp.width / 2, comp.height / 2)`.
   * Pour chaque frame clé `f`, calcule `posX` / `posY` (ou `liveOverride` si `liveOverride.frame === f`), puis `canvasX = ((baseCenterX + posX) / comp.width) * 100`, `canvasY = ((baseCenterY + posY) / comp.height) * 100`.
   * Entre `firstFrame` et `lastFrame`, échantillonne `N = Math.min(72, Math.max(16, lastFrame - firstFrame))` points équidistants en temps (`t = firstUs + (i / N) * (lastUs - firstUs)`), en évaluant `evaluateProperty` (et si `liveOverride` est actif, applique une interpolation linéaire rapide sur les 2 segments adjacents à `liveOverride.frame` pour un retour visuel 60 fps immédiat).

### 4.2 `MotionPathOverlay.svelte`
* Props : `comp: ExtendedComposition`, `stageFrameEl: HTMLElement | null`, `clipId: string`.
* Calcule `pathData = $derived(buildSpatialMotionPath({ comp, clipId, evaluateProperty: (id, p, t) => studio.evaluateProperty(id, p, t), liveOverride: dragPoint }))`.
* Si `!pathData`, ne rend rien.
* **Conteneur `.motion-path-overlay` (`pointer-events: none; z-index: 94;`) :**
  * `<polyline>` ou `<path>` reliant `pathData.samplePoints` en cyan pointillé.
  * Petits points circulaires (`r="0.28"`) aux `samplePoints` (spacing dots montrant l'accélération/décélération).
  * Sur chaque `kp` de `pathData.keyPoints` : losange/cercle interactif (`.motion-path-key`, `pointer-events: auto; cursor: move;`) mis en évidence si `kp.frame === currentFrame` (couleur `#f59e0b`).
    * `onpointerdown`: stopPropagation, démarre drag pointeur :
      * Si non déplacé (`< 3px`) → `studio.seek(pathData.startUs + kp.timeUs)`.
      * Si déplacé → calcule `nextPosX = ((pct.x / 100) * comp.width) - pathData.baseCenterX` et `nextPosY = ((pct.y / 100) * comp.height) - pathData.baseCenterY`, met à jour `dragPoint = { frame: kp.frame, posX: nextPosX, posY: nextPosY }`.
      * Au `pointerup` : préserve l'interpolation existante (`normalizeKeyframeInterpolation`) de `PositionX` et `PositionY` à `kp.frame`, puis appelle **1 seul RPC atomique** `motionWorkspace.batchUpdateKeyframes(clipId, [], [upsertX, upsertY])`.
  * Si `dragPoint` est actif : affiche la pilule `.motion-drag-dims` : `F{dragPoint.frame} · X {Math.round(dragPoint.posX)} · Y {Math.round(dragPoint.posY)}`.

---

## 5. Intégration Stage, Ruban (Fil d'Ariane), Inspecteur & Timeline

1. **`StudioPreviewStage.svelte`** *(rester strictement ≤ 43 Ko)* :
   * Props ajoutés : `liveMaskOverride?: { clipId: string; mask: CompositionClipMask } | null`, `showMotionPath?: boolean`.
   * Dans `layerTransformStyle` et `overlayKeyframeStyle`, résoudre le masque effectif :
     `const effectiveMask = liveMaskOverride?.clipId === clipId ? liveMaskOverride.mask : comp?.clip_masks?.[clipId];`
   * Mettre à jour :
     * `isDrawToolActive = $derived(motionWorkspaceMode && activeCanvasTool === 'text');`
     * `isMaskOverlayActive = $derived(motionWorkspaceMode && interactiveCanvas && activeCanvasTool === 'mask');`
     * Ajouter `|| isMaskOverlayActive` aux gardes `onclick`, `ondblclick` et `<PreviewTransformOverlay>`.
   * Monter dans `.stage-frame` :
     * `{#if motionWorkspaceMode && interactiveCanvas && showMotionPath && (studio.selectedClipId || motionWorkspace.selectedGroupId) && !isVectorOverlayActive && !isMaskOverlayActive}` → `<MotionPathOverlay {comp} {stageFrameEl} clipId={motionWorkspace.selectedGroupId ?? studio.selectedClipId!} />`
     * `{#if isMaskOverlayActive && comp}` → `<MotionMaskOverlay {comp} {stageFrameEl} selectedBox={selectedCanvasBox} />`
2. **`MotionCanvasRibbon.svelte` :**
   * Fil d'Ariane interactif :
     * Si `motionWorkspace.isolationContext` est actif : le nom de chronologie devient un `<button class="motion-crumb-btn" onclick={() => motionWorkspace.exitIsolation()}>` suivi de `›` et d'une pilule `.motion-isolation-pill` affichant `{iso.kind === 'template' ? 'Pré-comp' : 'Null'} · {iso.label}` + bouton `Quitter (Échap)`.
     * Sinon, si `selectedInfo` appartient à un gabarit ou un groupe (`const isoTarget = motionWorkspace.findIsolationTargetForClip(selectedInfo.id)`), afficher dans le ruban central un bouton compact **`Isoler`** appelant `enterTemplateIsolation` ou `enterGroupIsolation`.
   * Dans la zone droite du ruban : ajouter un bouton toggle **`Trajectoire`** (icône `node` ou `pen` avec `use:tooltip={'Afficher / Masquer la trajectoire spatiale (Motion Path)'}`, `class:active={motionWorkspace.showMotionPath}`, `onclick={() => (motionWorkspace.showMotionPath = !motionWorkspace.showMotionPath)}`).
3. **`MotionRightInspector.svelte` :**
   * Dans la section `Groupes Parents (Null)`, ajouter un bouton **`Isoler`** à côté de `Animer` appelant `motionWorkspace.enterGroupIsolation(grp.group_id)`.
4. **`StudioTimelineStrip.svelte` & `TimelineTrackHeaders.svelte` :**
   * Dans `StudioTimelineStrip.svelte` → `hiddenTrackIds`:
     ```ts
     if (motionMode && motionWorkspace.isolationContext) {
       const allowed = new Set(motionWorkspace.isolationContext.trackIds);
       for (const tr of comp?.tracks ?? []) {
         if (!allowed.has(tr.track_id)) merged.add(tr.track_id);
       }
     }
     ```
   * Dans `TimelineTrackHeaders.svelte` : lorsque `showSoloControls && masterInstance`, ajouter un discret bouton `.track-btn` (icône `expand`, `use:tooltip={'Isoler la pré-composition du gabarit'}`) appelant `e.stopPropagation(); void motionWorkspace.enterTemplateIsolation(masterInstance.instance_id);`.
5. **`StudioMotionWorkspace.svelte` :**
   * Passer `soloTrackIds={motionWorkspace.effectiveSoloTrackSet}`, `liveMaskOverride={motionWorkspace.liveMaskOverride}`, `showMotionPath={motionWorkspace.showMotionPath}` à `<StudioPreviewStage>`.
   * Sur `Escape` dans `handleKeyDown` : si `motionWorkspace.isolationContext` est actif et `motionWorkspace.activeTool !== 'pen'`, appeler `motionWorkspace.exitIsolation()`.
   * Dans `handleCanvasToolPointerDown`, ne conserver que `if (tool === 'text')` (le masque est désormais géré par `MotionMaskOverlay`).

---

## 6. Validations séquentielles obligatoires (TOUTES à code retour 0)

Exécuter **séquentiellement** (une par une) et consigner tous les résultats exacts (codes retour, compteurs de tests, tailles des fichiers clés dont `StudioPreviewStage.svelte` et `StudioTimelineStrip.svelte`) dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M3-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **BLOQUANT : code 0 (`0 errors`)**.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **BLOQUANT : code 0**, `dist/index.html` régénéré.
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` → **BLOQUANT : code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **BLOQUANT : code 0 (0 warning)**.
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` → **BLOQUANT : 15 passed, 0 failed**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **BLOQUANT : 3 passed, 0 failed**.
7. Vérifier les tailles exactes en octets : **0 fichier UI v2 > 46 080 octets** et **0 fichier `.rs` > 204 800 octets**.
