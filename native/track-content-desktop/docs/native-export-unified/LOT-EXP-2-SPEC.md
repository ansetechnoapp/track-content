# LOT-EXP-2-SPEC — Vrai `WebGL2Compositor` Partagé 1:1 (Aperçu WebView2 ↔ Export `Class C` CEF OSR), Coordonnées Logiques Fixes & Portage Complet `QuizClip` / `MOTION_PATTERNS` / `ImageSequencer`

- **Plan parent :** `docs/native-export-unified/MASTER-PLAN.md`
- **Dépendance :** `LOT-EXP-1-SPEC.md` implémenté.
- **Mode d'exécution :** **100 % Code-Only** (ne lancer aucun `pnpm` ni `cargo` à la fin de ce lot ; enchaîner directement sur `LOT-EXP-3-SPEC.md`).

---

## 1. Portage des Composants Manquants vers `resources/ui-v2/src/lib/scene-engine/`

Avant toute purge des anciens scripts en Lot 4, extraire et unifier dans `resources/ui-v2/src/lib/scene-engine/` (utilisé **à la fois** par WebView2 UI v2 et par `tc-scene-engine.js` côté export) :
1. **`quizAndPatterns.ts` (< 18 Ko) :**
   - Porter la logique complète et animée de **`QuizClip`** (`quizVideoTiming`, cartes, drapeau/indice, barre de compte à rebours, reveal spring) depuis `tools/studio-hyperframes-scene.mjs:434-500, 1228-1236`.
   - Porter les **13 `MOTION_PATTERNS` SVG procéduraux** depuis `tools/studio-hyperframes-scene.mjs:43-286`.
   - Porter la projection des **7 layouts `ImageSequencer`** depuis `tools/studio-hyperframes-image-sequencer.mjs`.
   - Porter le rendu DOM mot-à-mot des **`text_audio.animations`** (synchronisé sur `localTimeSec`).

---

## 2. Vrai `WebGL2Compositor` 1-Pass Unifié (`webgl2Compositor.ts` + `visualFxWebgl2.ts`)

Transformer `resources/ui-v2/src/lib/studio/webgl2Compositor.ts` (< 22 Ko, réutilisable hors Svelte depuis `tc-scene-engine.js`) de coquille vide en **véritable compositeur GPU WebGL 2** :
1. **Intégration réelle de `VISUAL_FX_WEBGL2_FRAGMENT_SHADER` (`visualFxWebgl2.ts:26-73`) :**
   - Supporter les **9 paramètres `ColorGradeSpec`** (`exposure`, `contrast`, `saturation`, `temperature`, `highlights`, `shadows`, `vignette`, `fade`, `intensity`) + `AdjustmentLayerClip` global.
   - Supporter les **8 transitions dual-texture** de `VisualFxIrV1` (`cross_dissolve`, `dip_to_black`, `dip_to_white`, `wipe_left`, `wipe_right`, `slide_left`, `zoom_in`, `blur_dissolve`) sur `(u_texA, u_texB, u_progress)`.
   - Supporter les **masques SDF géométriques** (`rectangle`, `rounded_rect`, `ellipse`, `feather_px`, `invert`) et les masques alpha de détourage sujet (`subject_mask`).
   - Supporter le **flou gaussien séparable DoF** (pour `StageCamera.aperture` + `z_depth` en 2.5D) et les **modes de fusion réels** (`normal`, `screen`, `multiply`, `add`).
   - Supporter la transformée affine 2D + parallaxe caméra 2.5D (`1 + z * 0.45`) + deltas `CharacterBodyRig` Puppet.
2. **Cycle de vie propre :**
   - Upload efficace par frame (`texImage2D`) des textures vidéo/image actives déjà décodées par le navigateur (sans allouer de pool `<video>` mort inutilisé).
   - Gestion propre de `webglcontextlost` / `webglcontextrestored` avec repli CSS automatique si le contexte WebGL 2 est indisponible.

---

## 3. Verrouillage 100 % WYSIWYG dans `PreviewCanvasLayers.svelte` & `StudioPreviewStage.svelte`

Éliminer définitivement les 6 divergences identifiées entre l'aperçu WebView2 et l'export :
1. **Invariant Coordonnées Logiques Natives (`comp.width × comp.height`) :**
   - Dans `PreviewCanvasLayers.svelte`, envelopper le plan de scène dans un conteneur `.stage-logical-root` de dimensions fixes `width: {comp.width}px; height: {comp.height}px` mis à l'échelle par **un unique `transform: scale({stageScale})`** sur le parent `.stage-viewport-fit`.
   - **Supprimer toutes les multiplications `* stageScale` et planchers `Math.max(10, ...)`** sur `font-size`, bordures, ombres, paddings et rayons dans `PreviewCanvasLayers.svelte`, `previewHelpers.ts` et `previewMediaSync.ts` : les sauts de ligne CSS, la chasse des glyphes et les positions px deviennent mathématiquement identiques entre l'aperçu 480 px et l'export 1080p/4K.
2. **Montage réel de `<canvas bind:this={webglCanvasEl}>` dans `PreviewCanvasLayers.svelte` :**
   - Monter la balise `<canvas bind:this={webglCanvasEl} width={comp.width} height={comp.height} class="stage-webgl-canvas"></canvas>` et piloter `webglCompositor.renderFrame(...)` sur les frames actives dès qu'au moins un effet GPU (transition, étalonnage `ColorGradeSpec`, `AdjustmentLayerClip`, masque `feather_px`, `blendMode != normal` ou DoF 2.5D) est actif, en consommant directement les `HTMLVideoElement` / `HTMLImageElement` actifs.
   - Conserver en DOM au-dessus (dans `.stage-logical-root`, à `comp.width × comp.height`) : `{@render sceneLayer?.()}` (`LiveScene`), `TextClip` (incluant animations mot-à-mot), `GraphicClip` (`VectorRig` + `MOTION_PATTERNS`), **`QuizClip` complet animé** (remplaçant le stub statique de 2 lignes !), `ImageSequencer` et `MotionStageAtmosphereOverlay` (`StageWorld` / `StageLights`).
3. **Suppression de l'interpréteur Canvas 2D divergent (`renderCompositeFrameToPng`) :**
   - Remplacer l'ancien dessin Canvas 2D manuel de `previewHelpers.ts:440-614` (`captureStageFramePng`) par une capture directe de la vérité rendue (`desktop.screenshot --zone preview` sans poignées via `captureDesktopPreviewPng`, ou export du canvas WebGL 2 + scène partagée), garantissant qu'un cliché PNG de l'UI montre toujours exactement les `treatments`, `VectorRig`, `QuizClip`, `LiveScene`, transitions et étalonnages réels.
4. **Polices éditoriales déterministes :**
   - Ajouter dans le CSS commun de `scene-engine/` et UI v2 `-webkit-font-smoothing: antialiased; text-rendering: geometricPrecision;` et charger les polices locales disponibles en `@font-face` pour éviter toute dérive de métriques entre WebView2 et CEF OSR.

---

## 4. Export `Class C` Identique 1:1 via CEF OSR (`osr_composite.rs` + `tc-osr-stage.html`)

1. Créer `resources/motion-runtimes/tc-osr-stage.html` (< 12 Ko) :
   - Page hôte légère de dimensions fixes `comp.width × comp.height` chargeant **`tc-scene-engine.js`** (strictement le même bundle `WebGL2Compositor + StageDOM + QuizClip + VectorRig + StageWorld/Lights` que WebView2) et exposant `window.__tcRenderSpanFrame(frameIndex, timeSec)`.
2. Créer `src/editing_studio/native_export/osr_composite.rs` (< 18 Ko) :
   - Pilote `CanvasRenderer` (CEF OSR interne déjà stabilisé au Lot 0, avec repli Edge `--guest` isolé en mode CLI sans fenêtre Desktop) sur les seuls spans `Class C` (transitions WebGL 2, caméra 2.5D/DoF/Puppet multi-plans, blend modes inter-pistes, multi-vidéo), puis encode en profil maître uniforme BT.709 H.264 pour `concat -c:v copy`.
