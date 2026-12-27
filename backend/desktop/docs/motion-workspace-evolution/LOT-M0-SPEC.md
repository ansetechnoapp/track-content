# Spécification d'implémentation — Lot M0 : Assainissement transversal & Châssis dédié « Motion & Vector » (Vue Timeline)

> **Destinataire :** Agent d'implémentation local.
> **Objectif :**
> 1. Corriger les incohérences structurelles identifiées sur la vue `Timeline` et le lecteur central (rendu absent de `VectorRig`, `clip_masks` et `transform_groups` en UI v2 ; manque de contrôle de pliage/dépliage des `template_instances` multi-pistes ; entrée `Effects` absente du menu `Panneaux` de `PreviewTransportBar` ; doublon de `StudioMontageView` pour `timeline`).
> 2. Créer le socle backend Rust modulaire (`src/ui_bridge/studio_motion_ops.rs`) + le store Svelte 5 dédié (`src/lib/motionWorkspace.svelte.ts`) + la nouvelle vue dédiée `StudioMotionWorkspace.svelte` (direction **After Effects × Illustrator**, synchronisée en temps réel avec toutes les autres vues sur le modèle `Composition` unique).
> **Rapport obligatoire à générer en fin de tâche :** `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M0-REPORT.md`

---

## 0. Inventaire exact des fichiers à créer / modifier

### Nouveaux fichiers Rust (backend `ui_bridge`)
1. `native/track-content-desktop/src/ui_bridge/studio_motion_ops.rs` *(5 nouveaux handlers RPC + tests unitaires)*

### Fichiers Rust existants à modifier
1. `native/track-content-desktop/src/ui_bridge/mod.rs` *(déclarer `pub mod studio_motion_ops;`)*
2. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` *(router les 5 nouvelles méthodes RPC `studio.composition.*`)*
3. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter les nouveaux modules M0 dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

### Nouveaux fichiers UI v2 (`resources/ui-v2/src/`)
1. `native/track-content-desktop/resources/ui-v2/src/lib/motionWorkspace.svelte.ts`
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewVectorRig.ts`
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte`
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionToolRail.svelte`
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionCanvasRibbon.svelte`
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionRightInspector.svelte`
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionDopeSheetPanel.svelte`
8. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionCurvePanel.svelte`
9. `native/track-content-desktop/resources/ui-v2/src/styles/studio-motion-workspace.css`

### Fichiers UI v2 existants à modifier
1. `native/track-content-desktop/resources/ui-v2/src/lib/types.ts` *(ajouter `ClipMaskShape`, `CompositionClipMask`, `ClipTransformGroup`, `VectorRigSpec` / `VectorRigElement` / `RigNumber` et champs correspondants sur `TextClipBoxStyle` & `Composition`)*
2. `native/track-content-desktop/resources/ui-v2/src/lib/catalog.ts` *(mettre à jour `detail` de la vue `timeline` vers `'Motion · Vector · Courbes · Masques'`, sans changer `id` ni `label`)*
3. `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` *(autoriser `'Effects'` dans la signature de `toggleTimelineWorkspacePanel` uniquement — ne rien ajouter d'autre pour rester sous 45 Ko !)*
4. `native/track-content-desktop/resources/ui-v2/src/components/Icon.svelte` *(ajouter 14 icônes vectorielles pour le rail Motion/Vector et le ruban d'alignement)*
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewTransportBar.svelte` *(ajouter `Effects` dans `PANEL_MENU_ITEMS`)*
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewStageModel.ts` *(utiliser `evaluateEffectiveTransform` incluant `transform_groups` + `clip_masks` & `vector_rig` dans `captureStageFramePng`)*
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(brancher `previewVectorRig.ts` pour `VectorRig` SVG, `clip_masks`, `transform_groups`, plus props optionnels `motionWorkspaceMode`, `wireframeMode`, `soloTrackIds`, `onCanvasToolClick` — rester strictement **≤ 42 Ko**)*
8. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineTrackHeaders.svelte` *(bouton chevron 1-clic pour plier/déplier un `template_instance` + badge famille `V`/`A` + avertissement visuel discret si une piste audio est au-dessus d'une piste visuelle + bouton Solo optionnel en mode Motion)*
9. `native/track-content-desktop/resources/ui-v2/src/App.svelte` *(monter `<StudioMotionWorkspace />` quand `app.studioView === 'timeline'`, garder `<StudioMontageView />` pour `'montage_video'` et `'rhythm'`)*
10. `native/track-content-desktop/resources/ui-v2/src/styles/studio.css` *(importer `./studio-motion-workspace.css`)*

### Contrainte stricte de modularité
* **AUCUN** fichier dans `resources/ui-v2/src/` ne doit dépasser **45 Ko** (`46 080` octets).
* **AUCUN** fichier Rust ne doit dépasser **200 Ko**.
* **Reconstruire obligatoirement** `resources/ui-v2/dist/index.html` via `pnpm`.

---

## 1. Backend Rust : `src/ui_bridge/studio_motion_ops.rs`

Créer le nouveau module `native/track-content-desktop/src/ui_bridge/studio_motion_ops.rs` et l'exporter dans `src/ui_bridge/mod.rs`.

Utiliser `super::studio_data::{mutate_composition, required_str, resolve_insert_track_id}` et `crate::editing_studio::{...}`.

### 1.1 `handle_composition_toggle_template_collapse`
* **Méthode RPC :** `"studio.composition.toggle_template_collapse"`
* **Paramètres :** `{ projectId, compositionId, instanceId: string, collapsed?: boolean }`
* **Comportement :**
  * Recherche `instance` dans `composition.template_instances` via `instance.instance_id == instance_id` (erreur `"Gabarit introuvable dans cette composition."` si absent).
  * Met à jour `instance.is_collapsed = collapsed.unwrap_or(!instance.is_collapsed)`.
  * Appelle `composition.validate()` et renvoie `{ "composition": saved, "isCollapsed": next_state }`.

### 1.2 `handle_composition_add_graphic`
* **Méthode RPC :** `"studio.composition.add_graphic"`
* **Paramètres :**
  * `compositionId: string` (requis)
  * `startUs?: i64` (défaut `0`, clamp `>= 0`)
  * `durationUs?: i64` (défaut `4_000_000`, clamp `200_000..=120_000_000`)
  * `trackId?: string`
  * `createTrackOnDrop?: bool` (défaut `false`)
  * `label?: string` (défaut `"Forme vectorielle"`, max 120 chars)
  * `colorHex?: string` (défaut `"#22b8cf"`, validé via `parse_color`)
  * `xPercent?: f64` (défaut `50.0`, clamp `0.0..=100.0`)
  * `yPercent?: f64` (défaut `50.0`, clamp `0.0..=100.0`)
  * `boxStyle?: Value` (désérialisé en `TextClipBoxStyle` si présent, sinon défaut `{ width_percent: Some(28.0), height_percent: Some(28.0), ..Default }`)
  * `vectorRig?: Value` (optionnel : si présent, désérialisé en `VectorRigSpec`, validé via `validate_vector_rig`, et assigné à `box_style.vector_rig`)
  * `placeholderLabel?: string | null`
* **Comportement :**
  * Crée `clip_id = format!("gfx-{}", uuid::Uuid::new_v4().simple())`.
  * Résout `track_id` via `resolve_insert_track_id(composition, requested_track, create_track_on_drop, start_us, duration_us, &HashSet::new())?`.
  * Pousse `GraphicClip` dans `composition.graphic_clips`.
  * Valide via `composition.validate()`.
  * Retourne `{ "composition": saved, "createdClipId": clip_id }`.

### 1.3 `handle_composition_update_graphic`
* **Méthode RPC :** `"studio.composition.update_graphic"`
* **Paramètres :**
  * `compositionId: string`, `clipId: string` (requis)
  * Champs optionnels : `label`, `colorHex`, `xPercent`, `yPercent`, `placeholderLabel` (chaîne vide => `None`), `boxStyle` (remplace ou patch `widthPercent`, `heightPercent`, `backgroundColorHex`, `borderColorHex`, `borderWidthPx`, `cornerRadiusPx`, `paddingXPx`, `paddingYPx`), `vectorRig` (remplace `box_style.vector_rig` si objet, supprime si `null`).
* **Comportement :**
  * Vérifie que la piste du clip n'est pas verrouillée.
  * Met à jour le `GraphicClip` correspondant.
  * Valide via `composition.validate()` et retourne `{ "composition": saved }`.

### 1.4 `handle_composition_set_clip_mask`
* **Méthode RPC :** `"studio.composition.set_clip_mask"`
* **Paramètres :** `{ projectId, compositionId, clipId: string, mask: CompositionClipMask | null }`
* **Comportement :**
  * Vérifie que `clip_id` existe et que sa piste n'est pas verrouillée.
  * Si `mask` est `null` : `composition.clip_masks.remove(clip_id)`.
  * Sinon : désérialise `CompositionClipMask` (accepter `snake_case` natif Rust `x_percent`, `y_percent`, `width_percent`, `height_percent`, `corner_radius_px`, `feather_px`, `invert`, `shape`), appelle `mask.validate()?`, insère dans `composition.clip_masks`.
  * Appelle `composition.validate()` et retourne `{ "composition": saved }`.

### 1.5 `handle_composition_align_clips`
* **Méthode RPC :** `"studio.composition.align_clips"`
* **Paramètres :** `{ projectId, compositionId, clipIds: string[], alignment: "left" | "center_h" | "right" | "top" | "center_v" | "bottom", playheadUs?: i64 }`
* **Comportement :**
  * Vérifie qu'au moins un `clipId` est fourni et qu'aucune piste cible n'est verrouillée.
  * Pour chaque clip visuel valide :
    * Calcule la cible par rapport au canevas `(composition.width, composition.height)` :
      * Pour `TextClip` et `GraphicClip` sans keyframes de position (`PositionX` / `PositionY`) :
        * `"left"` → `x_percent = 12.0` (ou `width_percent / 2` clampé à `5.0..=50.0` si `box_style.width_percent` est défini)
        * `"center_h"` → `x_percent = 50.0`
        * `"right"` → `x_percent = 88.0` (ou `100.0 - width_percent / 2` clampé à `50.0..=95.0`)
        * `"top"` → `y_percent = 12.0` (ou `height_percent / 2` clampé à `5.0..=50.0`)
        * `"center_v"` → `y_percent = 50.0`
        * `"bottom"` → `y_percent = 88.0` (ou `100.0 - height_percent / 2` clampé à `50.0..=95.0`)
      * Pour `VideoClip`, `ImageClip`, `QuizClip` ou `TextClip`/`GraphicClip` ayant déjà des keyframes de position :
        * Calcule `frame = us_to_frame(composition, (playhead_us - clip_start_us).max(0)).min(max_keyframe_frame(composition, clip_duration_us))`.
        * Définit/met à jour la keyframe `PositionX` (`-0.25 * width` / `0.0` / `+0.25 * width`) ou `PositionY` (`-0.25 * height` / `0.0` / `+0.25 * height`) selon `alignment` (`"center_h"` met `PositionX = 0.0`, `"center_v"` met `PositionY = 0.0`).
  * Valide via `composition.validate()` et retourne `{ "composition": saved }`.

### 1.6 Routage dans `src/ui_bridge/handlers/studio_dispatch.rs`
Ajouter dans le `match method` :
```rust
"studio.composition.toggle_template_collapse" => {
    studio_motion_ops::handle_composition_toggle_template_collapse(pid, params)
}
"studio.composition.add_graphic" => {
    studio_motion_ops::handle_composition_add_graphic(pid, params)
}
"studio.composition.update_graphic" => {
    studio_motion_ops::handle_composition_update_graphic(pid, params)
}
"studio.composition.set_clip_mask" => {
    studio_motion_ops::handle_composition_set_clip_mask(pid, params)
}
"studio.composition.align_clips" => {
    studio_motion_ops::handle_composition_align_clips(pid, params)
}
```

### 1.7 Tests unitaires obligatoires dans `studio_motion_ops.rs`
Écrire 5 tests unitaires `#[cfg(test)]` couvrant :
1. `add_graphic_with_vector_rig_validates_and_persists` (avec `VectorRigElement::Rect` et `VectorRigElement::Path` avec `trim_start`/`trim_end`).
2. `update_graphic_updates_style_and_vector_rig_respecting_lock`.
3. `set_clip_mask_adds_updates_and_removes_mask`.
4. `align_clips_centers_text_and_resets_video_position_keyframe`.
5. `toggle_template_collapse_flips_is_collapsed_flag`.

---

## 2. Contrats TypeScript & Rendu Partagé (`types.ts` + `previewVectorRig.ts` + `StudioPreviewStage.svelte`)

### 2.1 `resources/ui-v2/src/lib/types.ts`
Ajouter les interfaces exactes miroir de `composition.rs` et `vector_rig.rs` :
* `ClipMaskShape = 'rectangle' | 'rounded_rect' | 'ellipse'`
* `CompositionClipMask` (`shape`, `x_percent`, `y_percent`, `width_percent`, `height_percent`, `corner_radius_px`, `feather_px`, `invert`)
* `ClipTransformGroup` (`group_id`, `name`, `member_clip_ids`)
* `RigNumber = number | { from: number; to: number; phase?: 'intro' | 'progress' | 'outro'; easing?: 'linear' | 'ease_out' | 'snappy' | 'spring' } | { base: number; amp: number; freq?: number; phase_offset?: number }`
* `VectorRigElement` (union discriminée sur `kind`: `'rect' | 'circle' | 'line' | 'grid' | 'bars' | 'nodes' | 'viewfinder' | 'split_backdrop' | 'path'`)
* `VectorRigSpec = { version: number; elements: VectorRigElement[] }`
* Ajouter `vector_rig?: VectorRigSpec | null;` dans `TextClipBoxStyle`.
* Ajouter `clip_masks?: Record<string, CompositionClipMask>;` et `transform_groups?: ClipTransformGroup[];` dans `Composition`.

### 2.2 Nouveau module `resources/ui-v2/src/components/studio/preview/previewVectorRig.ts`
Module TypeScript pur (< 18 Ko) fournissant :
1. `evaluateRigNumber(num: RigNumber | undefined, progress: number, intro: number, fallback?: number): number` — miroir exact de `RigNumber::evaluate` dans `vector_rig.rs` (incluant `ease_out`, `snappy`, `spring`, `wave`).
2. `resolveRigColor(token: string | null | undefined, accentHex: string): string` — résout `'accent'`, `'surface'`, `'border'`, `'text'`, `'secondary'`, `'none'` et `#RRGGBB`.
3. `renderVectorRigToSvgMarkup(rig: VectorRigSpec, accentHex: string, progress: number, intro: number): string` — génère un `<svg viewBox="0 0 100 100" preserveAspectRatio="none" class="stage-vector-rig-svg">` déterministe supportant les 9 primitives (`rect`, `circle`, `line`, `grid`, `bars`, `nodes`, `viewfinder`, `split_backdrop`, `path` avec `pathLength="100"` et `stroke-dasharray` / `stroke-dashoffset` pour `trim_start` / `trim_end`!).
   * **Sécurité :** échapper tout attribut de chaîne et valider les nombres (`Number.isFinite`) afin qu'aucune injection HTML/SVG ne soit possible.
4. `computeClipMaskCss(mask: CompositionClipMask | undefined): string` :
   * Retourne `''` si aucun masque.
   * Pour `rectangle` / `rounded_rect` : `clip-path: inset(top% right% bottom% left% round radiusPx);` (et si `invert: true`, utilise un `clip-path: path(evenodd, ...)` ou `polygon(evenodd, 0 0, 100% 0, 100% 100%, 0 100%, 0 0, L T, R T, R B, L B, L T)`!).
   * Pour `ellipse` : `clip-path: ellipse(rx% ry% at cx% cy%);` (si `invert: true`, applique un masque radial `mask-image: radial-gradient(...)` propre).
   * Si `feather_px > 0` : ajoute une transition douce via `mask-image` ou `filter` léger non destructif documenté.
5. `evaluateEffectiveClipTransform(comp: ExtendedComposition | null, clipId: string, localUs: number, playheadUs: number, evaluateProp: (id: string, prop: string, t: number) => number)`:
   * Évalue les propriétés locales (`posX`, `posY`, `scaleX`, `scaleY`, `rotationDeg`, `opacity`).
   * Cherche si `clipId` appartient à un `ClipTransformGroup` dans `comp.transform_groups`.
   * Si oui, calcule `groupStartUs` (minimum `startUs` des membres) et compose la transformation parente (`posX += pPosX`, `posY += pPosY`, `scaleX *= pScaleX`, `scaleY *= pScaleY`, `rotationDeg += pRot`, `opacity *= pOp`).
6. `createDefaultShapeRig(preset: 'rect' | 'rounded_rect' | 'circle' | 'line' | 'arrow' | 'viewfinder' | 'path_wave', colorHex: string): { label: string; boxStyle: TextClipBoxStyle }` — fabrique les formes vectorielles prêtes à l'emploi pour le rail d'outils Illustrator (`U` / `P`).

### 2.3 Mise à jour de `StudioPreviewStage.svelte` & `previewStageModel.ts`
* **Contrainte taille :** `StudioPreviewStage.svelte` doit rester **≤ 42 Ko**.
* Ajouter props optionnels sur `StudioPreviewStage.svelte` :
  * `motionWorkspaceMode?: boolean` (défaut `false`)
  * `wireframeMode?: boolean` (défaut `false`)
  * `soloTrackIds?: Set<string>` (défaut vide = aucun solo)
  * `activeCanvasTool?: string` (défaut `'select'`)
  * `onCanvasToolPointerDown?: (coords: { xPercent: number; yPercent: number; shiftKey: boolean }) => void`
* **Rendu `GraphicClip` avec `vector_rig` :**
  * Dans `{#each activeGraphics as g}`, si `g.box_style?.vector_rig` est présent, rendre le SVG généré par `renderVectorRigToSvgMarkup(g.box_style.vector_rig, g.color_hex, progress, intro)` dans un conteneur dimensionné par `width_percent`/`height_percent` (défaut `28% × 28%`) sans masquer la forme derrière un fond opaque inutile.
* **Rendu `clip_masks` :**
  * Appliquer `computeClipMaskCss(comp.clip_masks?.[clipId])` sur les calques visuels (`video`, `image`, `graphic`, `text`, `quiz`).
* **Héritage `transform_groups` :**
  * Utiliser `evaluateEffectiveClipTransform(...)` dans `layerTransformStyle`, `overlayKeyframeStyle`, et `buildStageCanvasBoxes`.
* **Support `soloTrackIds` :**
  * Si `soloTrackIds && soloTrackIds.size > 0`, filtrer `activeVisualLayers`, `activeGraphics`, `activeTexts`, `activeQuizzes` et `audioSpecs` pour ne conserver que les pistes dans `soloTrackIds`.
* **Mode Fil de fer (`wireframeMode`) :**
  * Quand `wireframeMode === true`, appliquer la classe `.is-wireframe` sur `.stage-frame` : affiche un contour vectoriel discret (`1px dashed var(--accent)`) et une étiquette compacte (`clip.label`) sur chaque `canvasBox` active, permettant de repérer et sélectionner instantanément un calque masqué sous un autre (comme un titre caché sous un B-roll).
* **Support clic outil canevas (`activeCanvasTool` ∈ `['shape', 'pen', 'text', 'mask']`) :**
  * Quand `motionWorkspaceMode` est vrai et `activeCanvasTool !== 'select'` et `activeCanvasTool !== 'hand'`, afficher un curseur `crosshair` sur `.stage-frame` et invoquer `onCanvasToolPointerDown({ xPercent, yPercent, shiftKey })` au clic gauche (au lieu de lancer Play/Pause).

### 2.4 Correctif `PreviewTransportBar.svelte` & `studio.svelte.ts`
* Dans `PreviewTransportBar.svelte`, ajouter `{ tab: 'Effects', label: 'Effets', hint: 'Afficher ou masquer les effets vidéo de la composition' }` dans `PANEL_MENU_ITEMS` entre `Texte` et `Template`.
* Dans `studio.svelte.ts`, ajouter `'Effects'` au type union de `toggleTimelineWorkspacePanel` (changement minimal de 10 octets, ne pas ajouter d'autres méthodes dans `studio.svelte.ts`).

---

## 3. Assainissement Timeline (`TimelineTrackHeaders.svelte`)

1. **Pliage / Dépliage 1-clic des gabarits (`template_instances`) :**
   * Pour chaque piste `track`, détecter si elle porte le `master_clip_id` d'une `TemplateInstanceMetadata` dans `comp.template_instances`.
   * Si oui, afficher un bouton compact chevron (`chevronRight` si `is_collapsed`, `chevronDown` sinon) avec `use:tooltip` (*« Déplier les N sous-pistes du gabarit »* / *« Replier les N sous-pistes du gabarit »*) appelant `motionWorkspace.toggleTemplateCollapse(instance.instance_id)`.
2. **Badges de famille & détection de pile inversée :**
   * Calculer la famille de chaque piste (visuelle / audio / vide).
   * Afficher une pastille couleur ultra-fine (`3px` bordure gauche de `.tl-track-head`) : cyan pour visuel, bleu-violet pour audio, ambre pour gabarit.
   * Si une piste audio se trouve au-dessus d'une piste visuelle dans `comp.tracks`, afficher un petit badge d'avertissement discret (ou tooltip sur le nom) signalant l'ordre de pile visuelle (haut = avant-plan).
3. **Bouton Solo (`S`) optionnel :**
   * Ajouter un prop optionnel `showSoloControls?: boolean` (propagé depuis `StudioTimelineStrip.svelte` quand `motionMode={true}`) affichant un bouton compact `S` (actif = ambre/accent) pilotant `motionWorkspace.toggleSoloTrack(track.track_id)`.

---

## 4. Nouveau Store & Châssis dédié « Motion & Vector » (`app.studioView === 'timeline'`)

### 4.1 `resources/ui-v2/src/lib/motionWorkspace.svelte.ts`
Store Svelte 5 dédié (ne pas gonfler `studio.svelte.ts`) gérant :
* `activeTool: 'select' | 'node' | 'anchor' | 'shape' | 'pen' | 'text' | 'mask' | 'hand'` (défaut `'select'`)
* `shapePreset: 'rect' | 'rounded_rect' | 'circle' | 'line' | 'arrow' | 'viewfinder' | 'path_wave'` (défaut `'rounded_rect'`)
* `shapeFillColor: string` (`'#22b8cf'`), `shapeStrokeColor: string` (`'#ffffff'`), `shapeStrokeWidth: number` (`2`)
* `timelineMode: 'tracks' | 'dopesheet' | 'graph'` (défaut `'tracks'`)
* `wireframeMode: boolean` (défaut `false`)
* `soloTrackIds: string[]` (réinitialisé au changement de composition/projet)
* `leftDrawerTab: string | null` (défaut `null` = fermé pour maximiser l'espace canevas ; valeurs `'Médias' | 'Texte' | 'Effects' | 'Template' | 'Skills' | 'Séquences'`)
* `rightInspectorOpen: boolean` (défaut `true`)
* `rightInspectorTab: 'design' | 'layers'` (défaut `'design'`)
* `selectedAnimProp: string` (défaut `'PositionX'`)
* **Actions RPC synchronisées avec `studio.mutate(...)`** (bénéficient automatiquement de la file d'attente, de la pile Undo/Redo et de la synchronisation SQLite) :
  * `toggleTemplateCollapse(instanceId: string, collapsed?: boolean)`
  * `createShapeAt(xPercent: number, yPercent: number, preset?: ...)` → appelle `studio.mutate('studio.composition.add_graphic', ...)` puis sélectionne le clip créé et repasse en outil `'select'` (sauf si `Maj` maintenu).
  * `createTextAt(xPercent: number, yPercent: number)` → appelle `studio.mutate('studio.composition.add_text', { startUs: studio.playheadUs, xPercent, yPercent, text: 'Titre' })` puis sélectionne le clip créé.
  * `updateGraphic(clipId: string, patch: Record<string, unknown>)` → appelle `studio.mutate('studio.composition.update_graphic', { clipId, ...patch })`.
  * `setClipMask(clipId: string, mask: CompositionClipMask | null)` → appelle `studio.mutate('studio.composition.set_clip_mask', { clipId, mask })`.
  * `alignSelectedClips(alignment: 'left' | 'center_h' | 'right' | 'top' | 'center_v' | 'bottom')` → appelle `studio.mutate('studio.composition.align_clips', { clipIds, alignment, playheadUs: studio.playheadUs })`.
  * `applyEasingPresetAtPlayhead(clipId: string, property: string, preset: 'linear' | 'ease' | 'ease_out_expo' | 'snap' | 'overshoot' | 'hold')` → applique les coordonnées `CubicBezier` exactes sur la clé active (ou la clé précédente) via `studio.updateClipExtended`.

### 4.2 `MotionToolRail.svelte` (rail vertical 40px à gauche du canevas — ADN Illustrator)
Boutons 100 % icônes `Icon.svelte` + `use:tooltip` avec raccourci clavier :
* `V` Sélection & Transformation
* `A` Sélection directe (nœuds — sélection profonde des calques en M0, édition Bézier complète en M2)
* `Y` Centrer le point d'ancrage / réinitialiser le décalage du calque
* `U` Forme vectorielle (avec menu rapide déroulant des 7 presets : Rectangle, Arrondi, Cercle, Ligne, Flèche, Viseur, Courbe SVG)
* `P` Tracé vectoriel (crée un `VectorRig.Path` éditable avec `trim_end` animé à l'endroit cliqué)
* `T` Texte direct sur le canevas
* `M` Masque (applique/édite un masque sur le clip sélectionné)
* Séparateur
* `Ctrl+Y` Mode Fil de fer (*Outline*)
* Boutons d'accès rapide aux tiroirs gauche (`Médias`, `Template`, `Effects`, `Séquences`) en bas du rail.

### 4.3 `MotionCanvasRibbon.svelte` (barre fine 34px au-dessus du lecteur)
* **Gauche :** fil d'Ariane (`Chronologie active › [Nom du clip sélectionné]` ou *« Aucun calque sélectionné »*) + badge type (`Vidéo`, `Vecteur`, `Texte`, `Image`, `Quiz`).
* **Centre (quand ≥ 1 calque visuel sélectionné) :** 6 boutons icônes d'alignement (`alignLeft`, `alignCenterH`, `alignRight`, `alignTop`, `alignCenterV`, `alignBottom`) + bouton *Réinitialiser la transformation* (`restore`) + bouton *Masque* (`mask`, actif si `comp.clip_masks?.[clipId]`).
* **Droite :** badge Solo actif (avec bouton *Quitter Solo* si `soloTrackIds.length > 0`) + bascule Fil de fer (`wireframe`) + bascule Inspecteur droit (`rightPanel`).

### 4.4 `MotionRightInspector.svelte` (panneau droit Design & Motion)
* En-tête à 2 onglets compacts : **`Design & Propriétés`** | **`Pile Calques (Z)`**.
* Dans **`Design & Propriétés`** :
  * Si un `GraphicClip` est sélectionné : section **Apparence Vectorielle (Illustrator)** permettant d'éditer en direct `label`, `color_hex`, `width_percent`, `height_percent`, `background_color_hex`, `border_color_hex`, `border_width_px`, `corner_radius_px`, et si `vector_rig` contient un `Path` ou `Rect`/`Circle`, d'ajuster `fill`, `stroke`, `stroke_width` et `trim_start` / `trim_end` !
  * Pour tout clip visuel sélectionné (`video`, `image`, `text`, `graphic`, `quiz`) : section **Masque du calque** (Activer/Désactiver, Forme `Rectangle / Arrondi / Ellipse`, `X%`, `Y%`, `L%`, `H%`, `Rayon`, `Adoucissement`, `Inverser`) persistée via `studio.composition.set_clip_mask`.
  * En dessous, réutilise `<StudioInspector />` (en évitant tout doublon visuel) pour garder 100 % des réglages Vidéo, Audio, Vitesse, Texte, Effets, Fusion et Pauses.
* Dans **`Pile Calques (Z)`** :
  * Liste des pistes ordonnées du premier plan (`Z1`, haut) vers l'arrière-plan (bas), avec indicateur Visuel/Audio, boutons Visibilité, Solo (`●`), Verrou, boutons Monter/Descendre (`studio.moveTrack`), et sélection directe du premier clip actif sous la tête de lecture.

### 4.5 Zone inférieure à 3 modes (`Pistes` | `Dope Sheet` | `Courbes`)
Dans `StudioMotionWorkspace.svelte`, placer une fine barre de commutation (hauteur 28px) ou un îlot contextuel au-dessus de la zone inférieure permettant de basculer instantanément entre :
1. **`Pistes`** : `<StudioTimelineStrip expandedTimeline={true} motionMode={true} timelineHeightPx={...} />` (100 % synchronisé avec la timeline unifiée).
2. **`Dope Sheet`** (`MotionDopeSheetPanel.svelte`) :
   * Affiche pour le clip sélectionné (ou tous les clips ayant des keyframes dans la composition) les 6 pistes de propriétés (`Position X`, `Position Y`, `Échelle X`, `Échelle Y`, `Rotation`, `Opacité`) alignées sur le temps local du clip.
   * Permet en 1 clic de : sauter sur un losange de clé, créer/supprimer une clé au curseur (`◇`/`◆`), appliquer **Easy Ease (`F9`)** sur la clé active, filtrer uniquement les propriétés animées (touche `U`).
3. **`Courbes`** (`MotionCurvePanel.svelte`, `Maj+F3`) :
   * Affiche un graphe SVG propre (`0..1` × `0..1`, avec dépassement `-0.5..1.5` pour l'overshoot) de la courbe `CubicBezier` du segment actif pour la propriété choisie, avec points de contrôle P1/P2 visualisés et **6 presets 1-clic** (*Linéaire*, *Easy Ease*, *Ease Out Expo*, *Snap*, *Overshoot*, *Maintien*) + champs précis `x1/y1/x2/y2` synchronisés via `studio.updateClipExtended`.

### 4.6 Raccourcis clavier de `StudioMotionWorkspace.svelte`
Ignorer si le focus est dans `<input>`, `<textarea>`, `<select>` ou `[contenteditable]`.
* `V` → outil Sélection (`select`)
* `U` → si aucun texte focalisé : en mode `Dope Sheet` filtre les propriétés animées, sinon sélectionne l'outil Forme (`shape`)
* `P` → outil Plume / Tracé (`pen`)
* `T` → outil Texte (`text`)
* `M` → ne PAS casser le raccourci `M` (Marqueur) global de la timeline ! Utiliser `Maj+M`? Non, `Maj+M` est Mute Master. Utiliser **`G`** pour l'outil Masque (ou **`Ctrl+Maj+M`**) afin de préserver 100 % des raccourcis existants (`M` marqueur, `Maj+M` mute, `A/B/Q/W/P/N/S/I/O/X/D` timeline). Documenter exactement ce raccourci dans le tooltip de `MotionToolRail.svelte` !
* `Ctrl+Y` (quand pas en train de faire Redo ? Attention : `Ctrl+Y` est Redo dans `timelineShortcuts.ts` !) → Utiliser **`Alt+W`** pour Fil de fer (*Wireframe*) afin de ne jamais entrer en conflit avec `Ctrl+Y` (Rétablir) !
* `F9` → Easy Ease sur la clé active en mode `Dope Sheet` ou `Courbes`.
* `Maj+F3` → basculer le mode `Courbes` (*Graph Editor*).

> **Note importante anti-conflit raccourcis :** Vérifier `timelineShortcuts.ts` avant de câbler tout raccourci lettre seule (`A`, `B`, `Q`, `W`, `P`, `N`, `S`, `I`, `O`, `X`, `D`, `M`, `V`, `J`, `K`, `L`). Pour les outils vectoriels qui entreraient en conflit avec `timelineShortcuts.ts`, utiliser des raccourcis non conflictuels ou limiter les touches à la zone canevas / modificateur `Alt` (ex. `Alt+1`..`Alt+7` pour le rail d'outils + `Alt+W` Fil de fer + `F9` Easy Ease + `Maj+F3` Courbes), afin de garantir **0 conflit clavier** avec la timeline !

### 4.7 Routage `App.svelte` & `catalog.ts`
* Dans `App.svelte` :
  * Importer `StudioMotionWorkspace from './components/studio/motion-workspace/StudioMotionWorkspace.svelte'`.
  * Remplacer la branche `app.studioView === 'timeline'` pour rendre `<StudioMotionWorkspace />` directement (tout en gardant `<StudioMontageView mode="montage" />` pour `'montage_video'` et `<StudioMontageView mode="rhythm" />` pour `'rhythm'`).
* Dans `catalog.ts` :
  * Ligne `timeline` : `{ id: 'timeline', label: 'Timeline', icon: 'timeline', detail: 'Motion · Vector · Courbes · Masques' }`.

---

## 5. Commandes de validation obligatoires

Exécuter dans l'ordre exact et consigner tous les résultats réels (codes retour, compteurs de tests, tailles des fichiers modifiés/créés) dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M0-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check`
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build`
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2`
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings`
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --jobs 2 studio_motion_ops`
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --jobs 2 parity_contract_tests`
7. Vérifier qu'aucun fichier dans `resources/ui-v2/src/` ne dépasse `46 080` octets (45 Ko) et qu'aucun fichier dans `src/` ne dépasse `204 800` octets (200 Ko).
