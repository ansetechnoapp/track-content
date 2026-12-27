# Avis Architectural Indépendant — Moteur d'Export Vidéo Long Terme, Fidélité WYSIWYG & Performance Long-Format (15–30 min)

- **Date de l'audit :** 2026-12-24
- **Base dépôt inspectée :** `main` @ `4639846c` (`feat(studio): édition humaine LiveScene et navigation agent (lots 0 à 3)`)
- **Mode d'intervention :** **LECTURE SEULE STRICTE** (0 fichier source modifié, 0 restauration Git, 0 build Cargo/pnpm, 0 commit ; unique fichier créé : le présent avis).
- **Matériel hôte vérifié :** Intel Core i5-8365U (4 cœurs physiques / 8 threads logiques @ 1,60 GHz), 34,06 Go de RAM, GPU intégré **Intel UHD Graphics 620** (Quick Sync Video matériel disponible). **[B]**
- **Marqueurs de preuve :** **[C]** vérifié ligne par ligne dans le code source (chemins relatifs à `native/track-content-desktop/`, sauf préfixe racine `tools/` ou `memory/`) · **[B]** vérifié dans les binaires locaux, l'historique Git (`c3c00438`) ou la base SQLite Desktop réelle (`track-content.db`) · **[K]** calculé à partir des débits, tailles de trames et constantes du code.

---

## Résumé exécutif (TL;DR)

1. **`LOT-PERF4` (`c3c00438`) a laissé une façade non câblée :** il a supprimé `pixi-studio.bundle.js` (1 247 l.) et `composition-renderer.js` (4 371 l.) ainsi que `packaging/hyperframes-runtime/`, mais n'a branché ni `WebGL2Compositor` dans l'aperçu WebView2, ni `RenderEngineKind::NativeUnified` dans l'export final. Les tests de parité sont restés verts uniquement parce qu'ils ont été remplacés par des assertions textuelles `include_str!(...).contains("WebGL2Compositor")`. **[B][C]**
2. **Aucune fonctionnalité actuelle ou cible de `Composition` n'a besoin de PixiJS :** l'aperçu WebView2 (`StudioPreviewStage`) fonctionne aujourd'hui **à 100 % en DOM / CSS3 / SVG / HTML5 `<video>` / `<iframe>` GSAP**, et même l'ancien `composition-renderer.js` PixiJS divergeait déjà sur la typographie, ignorait `stage_world` / `stage_lights` (utilisés par les deux pilotes EP01 !), ne pouvait pas capturer les iframes `CodeMotion` / `html_widget`, encodait uniquement en H.264 *Constrained Baseline*, et coupait brutalement tout rendu au-delà de **30 minutes** (`tools/studio-composition-render-browser.mjs:476`). **[B][C]**
3. **Ne jamais réintroduire PixiJS — pas même pour 2 semaines :** restaurer 5 600 lignes de PixiJS coûterait du travail jetable, réintroduirait immédiatement des divergences visuelles avec UI v2 et n'exporterait pas correctement les scènes 2.5D/mondes des compositions EP01 actuelles.
4. **Recommandation tranchée pour les 2 prochaines années → Option 2 (`NativeUnified` Hybride par Spans : Assembleur Maître `FFmpeg + h264_qsv` + Moteur de Scène Partagé `DOM/SVG + WebGL 2` exécuté à l'identique dans `WebView2` et dans `CEF OSR`) :**
   - **Zéro divergence WYSIWYG :** un seul package de scène partagé (`resources/scene-engine/`, coordonnées logiques fixes `comp.width × comp.height` + vrai `WebGL2Compositor` utilisant `VISUAL_FX_WEBGL2_FRAGMENT_SHADER`) tourne dans Chromium côté aperçu (WebView2) comme côté export (`CanvasRenderer` CEF OSR).
   - **Vitesse 10× sur 15–30 min :** un compilateur de spans Rust découpe la timeline pour que **FFmpeg + `h264_qsv` (Intel Quick Sync matériel présent dans `runtime/ffmpeg.exe` mais ignoré aujourd'hui !)** traite en C les rushs B-roll 1080p/4K et les `LiveScene` déjà cuites, en ne sollicitant CEF OSR que pour **(a)** les calques d'overlays RGBA dédupliqués (1 seule rasterisation de 8 ms pour un sous-titre fixe de 3 s !) et **(b)** les courtes fenêtres composites GPU (transitions, mouvements caméra 2.5D/DoF, blend modes complexes), avec cache disque SHA-256 par span et normalisation audio maître **2-passes linéaire `-14 LUFS`**. **[B][C][K]**

---

## 1. État réel du dépôt sur `main` @ `4639846c` (sans filtre)

### 1.1 Autopsie de `webgl2Compositor.ts` et `PreviewCanvasLayers.svelte` : un squelette mort à 0 % d'exécution

Contrairement à ce qu'annonçait `docs/core-architecture-evolution/LOT-PERF4-SPEC.md:17-18, 45-57` (*« Compositeur temps réel WebGL 2 1-pass unifié : caméra 2.5D, lumières plateau, masques sujet, transitions et LUTs issus de `visual_fx_ir.rs` »*), l'inspection directe du code prouve que **`WebGL2Compositor` ne rend strictement aucun pixel aujourd'hui, ni dans l'aperçu, ni à l'export** :

1. **Aucun `<canvas>` n'est monté dans le DOM de `PreviewCanvasLayers.svelte` :**
   - Aux lignes `85-96` de `resources/ui-v2/src/components/studio/preview/PreviewCanvasLayers.svelte`, le composant déclare `let webglCanvasEl: HTMLCanvasElement | undefined = $state();` et un `$effect` commençant par `if (!webglCanvasEl) return; const compInstance = new WebGL2Compositor(webglCanvasEl);`. **[C]**
   - Or, dans tout le template HTML (`l. 107-309`), **aucune balise `<canvas bind:this={webglCanvasEl}>` n'existe**, et `webglCompositor.renderFrame(...)` n'est appelé nulle part dans tout le dépôt (`0` occurrence hors définition et tests textuels). `webglCanvasEl` reste donc `undefined` en permanence : le compositeur n'est même jamais instancié au runtime. **[C]**
2. **Le shader de `webgl2Compositor.ts` est une coquille minimale de 2 lignes :**
   - Dans `resources/ui-v2/src/lib/studio/webgl2Compositor.ts:44-53`, le fragment shader se résume à `vec4 c = texture(u_tex, v_uv); outColor = vec4(c.rgb, c.a * u_opacity);`. **[C]**
   - Il n'importe ni n'utilise `VISUAL_FX_WEBGL2_FRAGMENT_SHADER` (`resources/ui-v2/src/lib/studio/visualFxWebgl2.ts:26-73`, dont la classe `VisualFxWebgl2Renderer` `l. 94-213` n'est elle-même instanciée dans aucun composant Svelte !). **[C]**
   - Il ignore `layer.blendMode` (pourtant déclaré dans l'interface `CompositorLayer` à la ligne `17`, jamais lu dans `renderFrame` `l. 192-238`), alloue un pool de 3 `<video>` hors-DOM (`initPool`, `l. 94-101`) jamais raccordé, et ne contient ni parallaxe 2.5D, ni Puppet, ni masque, ni transition, ni LUT/grade, ni `OffscreenCanvas` SVG/texte. **[C]**
3. **Des tests contractuels purement textuels ont masqué ce vide :**
   - `src/editing_studio/composition.rs:3983-4003`, `src/editing_studio/visual_fx_ir.rs:791-815` et `tests/composition-renderer-text-spacing.test.mjs:9-25` vérifient uniquement `include_str!(".../webgl2Compositor.ts").contains("WebGL2Compositor")` et `.contains("renderFrame")`. **[C]**
   - De même, `tools/studio-hyperframes-scene.mjs:1260` contient littéralement le commentaire JS inerte `/* stage_world & stage_lights parity: doc_old_paper, tech_neon */` sans aucune implémentation de `stage_world` ni `stage_lights` dans le HTML généré ! **[C]**

**Réalité de l'aperçu actuel (`StudioPreviewStage.svelte`) :** 100 % du rendu temps réel dans WebView2 repose sur le moteur **DOM + CSS3 + SVG + `<video>` + `<iframe srcdoc>`** de Chromium (`PreviewCanvasLayers.svelte:107-308`, `previewMediaSync.ts:47-105`, `previewHelpers.ts:144-199`, `previewVectorRig.ts:277-331`, `motionStageHelpers.ts:361-443`, `MotionStageAtmosphereOverlay.svelte:104-141`). **[C]**

### 1.2 Diagnostic exact des 3 pannes de l'export MP4 final sur `main` @ `4639846c`

Lorsqu'un utilisateur ou un agent déclenche l'export final (`RenderController::start_render`, `src/ui_bridge/render_controller.rs:412`), l'étape 1 de cuisson asynchrone des `LiveScene` modifiées (`LS4-C`, `LiveBakeStage::start`, `l. 122-177`) fonctionne, puis passe le relais à `workspace.start_composition_render()` (`l. 657` → `src/editing_studio/workspace/composition_render.rs:993, 1080`). C'est là que les 3 chemins cassent :

1. **Panne n°1 — `PixiWebcodecs` (défaut de `CompositionRenderEngine`, 15 compositions sur 16 en base principale + 4/4 en worktree) :**
   - `supervise_render` (`composition_render.rs:1105-1109`) lance `tools/studio-composition-render.mjs`, qui appelle `renderCompositionFramesInDesktopCef` (`tools/studio-composition-render.mjs:1322-1327`) avec les chemins codés en dur `src/editing_studio/pixi-studio.bundle.js` et `src/editing_studio/composition-renderer.js`. **[C]**
   - `tools/studio-composition-render-browser.mjs:233-235` tente `await readFile(pixiBundlePath)` et `await readFile(compositionRendererPath)` → **`ENOENT` immédiat** (fichiers supprimés par `c3c00438`). **[B][C]**
   - Le cache de cuisson `BakeJob::prepare` (`src/editing_studio/composition_bake.rs:194-208`) souffre d'une schizophrénie identique : il hache `webgl2Compositor.ts` (`l. 206`) dans sa clé SHA-256, puis exécute quand même `tools/studio-composition-render.mjs` (`l. 195, 474`) qui crashe sur le même `ENOENT`. **[C]**
   - En outre, `composition_render/limits.rs:64-71` et `tools/studio-composition-render.mjs:254-260` bloquent toujours en dur tout export final dès que `text_audio.motion_elements` n'est pas vide. **[C]**
2. **Panne n°2 — `RenderEngineKind::NativeUnified` est un type fantôme :**
   - `crates/tc-studio/src/editing_studio/native_motion_scene.rs:8-39` définit `RenderEngineKind::NativeUnified` (qui désérialise `"pixi_webcodecs"`, `"hyperframes"` et `"native_unified"` vers `NativeUnified`), ré-exporté dans `src/editing_studio/mod.rs:39-40`. **[C]**
   - Mais `Composition.render_engine` (`src/editing_studio/composition.rs:124-129, 747`) utilise toujours l'ancien enum `CompositionRenderEngine::{PixiWebcodecs, Hyperframes}` ! `ACTIVE_UNIFIED_ENGINE` dans `composition_bake.rs:27, 710-714` ne sert qu'à retourner les chaînes `"HyperFrames"` ou `"PixiJS"` dans un `match`. Aucun pipeline d'export n'est branché dessus. **[C]**
3. **Panne n°3 — `Hyperframes` (1 composition sur 16 : `4c8c509b` `"Pilote Acte 1 — Chevaline"`) échoue par bug d'environnement Rust + runtime non reconstructible :**
   - Sur disque, `native/track-content-desktop/runtime/` **existe encore** dans cet espace de travail (avec `node.exe`, `ffmpeg.exe`, `ffprobe.exe`, `cef/` et `hyperframes/`), bien que `c3c00438` ait supprimé `packaging/hyperframes-runtime/` et retiré son staging de `packaging/Prepare-DesktopRuntime.ps1`, empêchant toute reconstruction propre sur une nouvelle machine. **[B][C]**
   - Pourtant, l'export échoue même localement : dans `composition_render.rs:1104`, `distribution_root(&executable)` (`crates/tc-core/src/runtime_paths.rs:4-19`) renvoie en développement la **racine du dépôt** (`c:\Users\kevin\Allproject\track_content`). Ensuite :
     - `composition_render.rs:1118-1122` teste `root.join("runtime/node.exe")` (`track_content\runtime\node.exe`, inexistant) et se replie sur `"node"` (Node système) ;
     - `composition_render.rs:1270` injecte de force `TRACK_CONTENT_DESKTOP_RUNTIME_DIR = root.join("runtime")` (`track_content\runtime`, dossier inexistant !) ;
     - `tools/studio-hyperframes-composition-render.mjs:161-166` exécute `await realpath(runtimeRoot)` sur ce dossier inexistant → **`ENOENT` immédiat** (et échouerait aussi ligne `183-185` car `process.execPath` n'est pas `runtime/node.exe`). **[C]**

### 1.3 Relevé réel des 16 compositions locales dans SQLite (`track-content.db`)

L'inspection en lecture seule de `C:\Users\kevin\.track-content\TrackContent\Desktop\track-content.db` (**16 compositions**, plus **4 compositions** `pixi_webcodecs` dans le worktree `a54cd902a1e72c36`) révèle ce que les projets réels utilisent vraiment aujourd'hui **[B]** :

- **Moteur déclaré :** **15 / 16** en `pixi_webcodecs`, **1 / 16** en `hyperframes` (`4c8c509b`, 15 min 43 s @ 60 fps). **[B]**
- **Durées & formats réels :** jusqu'à **22 min 26 s** (`291fb57d`, `1 346,3 s`, 21 vidéos), **15 min 43 s @ 60 fps** (`de77dfcf` & `4c8c509b`, `943,0 s` = **56 580 frames**, 778 keyframes, 88 traitements texte, 62 animations, 4 `ImageSequencer`, 8 `procedural_pattern`), **9 min 19 s** (`a5d280a4` *EP01 BenchLab*, **7 `LiveScene` MotionCraft**, **196 `TextClip`**, **23 `AudioClip`**, `stage_world=1`, `stage_lights=1`), et **8 min 24 s** (`1d522a55` *EP01 ASML*, **174 `ImageClip`**, **82 `TextClip`**, `stage_world=1`, `stage_lights=1`). **[B]**
- **Constat capital :** `text_audio.motion_elements` (l'ancien mini-système vectoriel PixiJS à 5 primitives) est à **`0` dans 16 compositions sur 16** ! Toute la création riche moderne du dépôt est passée sur **`LiveScene` (`motion_craft_recipes` HTML/CSS/SVG/GSAP)**, **`TextClip` + `treatments`**, **`VectorRig` SVG**, et **`StageWorld` / `StageLights` / `StageActions`**. **[B]**

### 1.4 Matrice sans filtre des 17 capacités de `Composition` : qui fait quoi et qui dépend de quoi ?

| Capacité de `Composition` (SSOT Rust) | Aperçu WebView2 actuel (`StudioPreviewStage`) **[C]** | `webgl2Compositor.ts` actuel **[C]** | Ancien PixiJS (`c3c00438~1`) **[B]** | HyperFrames (`studio-hyperframes-*.mjs`) **[C]** | `fast_preview.rs` (FFmpeg actuel) **[C]** | Vraie dépendance technique intrinsèque |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **1. Rushs `VideoClip` 1080p/4K, cadrage `contain`/`cover`/`blur`/`solid`, vitesses `0.25x..4x`, variations** | `<video>` DOM + proxies 540p GOP 15 + CSS `transform`/`filter` | Pool `<video>` mort, non monté | `<video>` seek HTTP image par image dans Pixi | `<video>` HTML copié sur disque (**refuse vitesse != 1x**, `l. 873`) | `scale`/`pad`/`overlay` FFmpeg (sans variations ni `blur`) | **FFmpeg / Décodeur matériel + QSV** (Chromium `<video>` lent sur 20 min) |
| **2. `ImageClip` & `ImageSequencer` (7 layouts)** | `<img>` DOM (`ImageSequencer` projeté) | Non câblé | `PIXI.Sprite` + `projectImageSequencerFrame` | `<img>` + `renderImageSequencerMarkup` HTML | `ImageClip` seul (`-loop 1`), **ignore `ImageSequencer`** | **FFmpeg** (images simples) ou **HTML/CSS** (layouts multi-slots) |
| **3. `LiveScene` (`motion_craft_recipes` : 8 composants + `custom_html` GSAP 3.14.2)** | `<iframe srcdoc>` temps réel 60 fps + MP4 cuit caché (`LS4-A/B/C`) | Aucun | Lu uniquement comme `VideoClip` MP4 pré-cuit | Lu uniquement comme `VideoClip` MP4 pré-cuit | Auto-bake CDP Edge (`LS1`) puis assemblé comme `VideoClip` MP4 | **Chromium Headless / OSR (HTML/CSS/SVG/GSAP)** par clip caché SHA-256 + **FFmpeg** |
| **4. `TextClip` + `TextAudioStudio.treatments` (police, contour, ombre, fond, cadre)** | `<div>` CSS (`-webkit-text-stroke`, `paint-order`, `text-shadow`, `boxStyleCss`) | Aucun | `PIXI.Text` + `PIXI.Graphics` (**métriques et césures divergentes du CSS**) | `<div>` HTML/CSS (proche UI v2 mais sans `paint-order: stroke fill`) | **100 % ignoré** | **Moteur texte/CSS Chromium (Blink + DirectWrite)** pour 100 % WYSIWYG |
| **5. Animations texte mot-à-mot (`text_audio.animations`, `decorations`, `passages`)** | **Non rendu dans `PreviewCanvasLayers.svelte` !** | Aucun | Tokenisation manuelle `PIXI.Text` (`measureTokenPrefixWidth`) | `<span>` DOM par mot dans `studio-hyperframes-scene.mjs:988-1007` | **100 % ignoré** | **HTML/CSS/JS DOM partagé** (à brancher aussi dans l'aperçu UI v2 !) |
| **6. Keyframes (`PositionX/Y`, `ScaleX/Y`, `Rotation`, `Opacity`, `CubicBezier`) & `transform_groups`** | Évaluateur TS `evaluateEffectiveClipTransform` → CSS `transform`/`opacity` | Transform affine 2D basique non câblée | Évaluateur JS Pixi | Script inline `apply(v)` CSS `transform` (`l. 1241-1250`) | **100 % ignoré** | **Évaluateur mathématique TS/Rust unique** + compositeur (GPU ou FFmpeg) |
| **7. `GraphicClip` & `VectorRig` (formes, grilles, barres, nœuds, `path` trim)** | `<svg>` inline via `renderVectorRigToSvgMarkup` (`previewVectorRig.ts`) | Aucun | 815 lignes de réécriture approximative `PIXI.Graphics` (`flattenSvgPath`) | `<svg>` inline via `vectorRigMarkup` (**légères différences avec UI v2**) | **100 % ignoré** | **SVG natif Chromium** (1 seule fonction partagée Aperçu ↔ Export) |
| **8. `procedural_pattern` (13 motifs), `html_widget` & `CodeMotion` (GSAP / Three.js 0.180)** | **Non montés dans `PreviewCanvasLayers.svelte` !** | Aucun | `procedural_pattern` en Pixi ; **`CodeMotion` / `html_widget` impossibles en WebGL pur** | Supportés (`codeMotionFrameMarkup` `<iframe sandbox>` + `PRODUCER_FORCE_SCREENSHOT`) | **100 % ignoré** | **Chromium OSR (HTML/SVG/WebGL Three.js)** — impossible dans `VideoFrame(pixiCanvas)` |
| **9. `QuizClip` (cartes, drapeau/indice, compte à rebours, reveal spring)** | **Stub statique 2 lignes** (`PreviewCanvasLayers.svelte:287-301`) ! | Aucun | Dessiné en `PIXI.Container`/`Graphics` (`resolveQuizLayout`) | Scène HTML/CSS complète `qvh-quiz` (`studio-hyperframes-scene.mjs:452-498`) | **100 % ignoré** | **Composant HTML/CSS/SVG partagé** (à monter aussi dans `PreviewCanvasLayers` !) |
| **10. Masques géométriques (`clip_masks` : rect, rounded, ellipse, `feather_px`, `invert`)** | CSS `clip-path` / `-webkit-mask-image` + `blur()` (`previewVectorRig.ts:288`) | Aucun | `PIXI.Graphics` mask (feather approximatif) | CSS `clip-path` ou `<mask><feGaussianBlur>` SVG (`l. 901-931`) | **100 % ignoré** | **WebGL 2 SDF/Alpha Mask** (ou SVG `<mask>` dans Chromium OSR) |
| **11. Détourage Sujet IA (`subject_mask.rs` ONNX + `subject_fx.rs` `behind_people`)** | Pose `StageSemanticRole::Character` (`behind_characters`) + `clip_masks`/`effects` | Aucun | Partiel via masques/effets | Non raccordé au `z-index` `behind_characters` | **100 % ignoré** | **ONNX Rust (masque alpha)** + **WebGL 2 / OSR Z-ordering** |
| **12. Effets de clip (`clip_effects`) & modes de fusion (`clip_blend_modes`)** | CSS `filter` (`blur(k*18px)`) + `mix-blend-mode` (`previewHelpers.ts:144`) | `blendMode` ignoré, 0 filtre | `PIXI.ColorMatrixFilter` / `BlurFilter` | CSS `filter` (**formule différente : `blur(k*12px)`**, `l. 873` !) | **100 % ignoré** | **WebGL 2 1-pass** (formule unique Aperçu ↔ Export) |
| **13. Transitions (`VisualFxIrV1` : 8 transitions `cross_dissolve`, `blur_dissolve`, `wipe_left`, `zoom_in`…)** | Approximation CSS (`evaluateTransitionVisualAtTime`, `visualFxWebgl2.ts:281`) | Aucun | Évaluées dans `composition-renderer.js:1922` | **100 % ignoré** | **100 % ignoré** | **Shader WebGL 2 dual-texture** sur les seules fenêtres `[cut - d/2, cut + d/2]` |
| **14. Étalonnage, LUTs & `AdjustmentLayerClip` (`VisualFxIrV1` `ColorGradeSpec`)** | Approximation CSS `gradeSpecToCssFilter` (**ignore `highlights`, `shadows`, `fade`**) | Aucun (le vrai shader `visualFxWebgl2.ts:26` est inutilisé !) | Approximation `ColorMatrixFilter` Pixi | **100 % ignoré** | **100 % ignoré** | **Shader GLSL `VISUAL_FX_WEBGL2_FRAGMENT_SHADER`** + **LUT 3D `.cube` 33³ FFmpeg `lut3d`** |
| **15. Stage Director 2.5D (`stage_camera`, parallaxe `z_depth`, DoF `aperture`, `StageActionClip`, `behind_characters`)** | CSS `translate`/`scale`/`rotate`/`filter:blur`/`z-index` (`motionStageHelpers.ts:361`) | Aucun | Actions/Puppet partiels, sans vraie caméra 2.5D/DoF complète | Puppet uniquement ; **ignore `stage_camera`, parallaxe `z_depth`, DoF et `StageActionClip` non-puppet** | **100 % ignoré** | **Évaluateur partagé + WebGL 2 / OSR** sur les spans 2.5D actifs |
| **16. `CharacterBodyRig` Puppet (`head_tilt`, `breathing`, `subtle_nod`, `lean_in`)** | CSS `transform-origin` épaules/bassin + deltas (`motionStageHelpers.ts:238`) | Aucun | Pivot `PIXI.Sprite` (`applyPuppetPivot`, `l. 392`) | CSS `transformOrigin` (`studio-hyperframes-scene.mjs:1248`) | **100 % ignoré** | **Évaluateur mathématique partagé** (déjà aligné entre `stage_puppet.rs` et TS) |
| **17. `StageWorld` (fond, texture, grain, vignette) & `StageLights` (halos animés)** | DOM/CSS `MotionStageAtmosphereOverlay.svelte` (`radial-gradient` + `mix-blend-mode`) | Aucun | **Stub mort non dessiné** (`resolveStageWorldAndLights`, `l. 4361`) ! | **Faux commentaire JS vide** (`l. 1260`) ! | **100 % ignoré** | **Scène partagée WebGL 2 / OSR** (présent dans les 2 pilotes EP01 !) |
| **18. Mixage Audio multipiste (`Voiceover`, `Music`, `Effect`, enveloppes, ducking, `-14 LUFS`)** | WebAudio (`audioEngine.ts`) | N/A | FFmpeg `amix` + `alimiter` (**mesure `ebur128` sans normaliser à `-14 LUFS`**) | FFmpeg `aeval` + `amix` (**sans `alimiter` ni `loudnorm`**) | FFmpeg `amix` + `alimiter` (**sans ducking, enveloppes ni `-14 LUFS`**) | **FFmpeg pur (2-passes linéaire `loudnorm=I=-14:TP=-1.0`)** |

**Enseignement majeur de cette matrice :** ni PixiJS, ni le CLI externe HyperFrames ne couvraient 100 % de `Composition`, et **aucune** des 18 briques n'a besoin de PixiJS. Toutes convergent naturellement vers **3 briques natives déjà présentes dans le dépôt** : **(1) Moteur DOM/CSS/SVG/GSAP de Chromium**, **(2) Compositeur Shaders WebGL 2**, **(3) FFmpeg + Intel Quick Sync (`h264_qsv`) + `loudnorm` / `lut3d`**.

---

## 2. Comparatif rigoureux des 4 architectures cibles

### 2.1 Tableau synthétique de notation (`/10`, effort & risques)

| Critère | **Option 1** — Restaurer définitivement PixiJS (`pixi-studio.bundle.js` + `composition-renderer.js`) | **Option 2** — **Hybride Natif par Spans (`NativeUnified` réel : `FFmpeg/QSV` maître + `CEF OSR` moteur partagé sur overlays/FX)** | **Option 3** — **100 % HTML/DOM + WebGL 2 headless frame-par-frame** (CEF OSR / Edge sur toute la durée + FFmpeg) | **Option 4A** — Pansement PixiJS 2 semaines puis réécriture cible *(vs **4B** : attaque directe d'Option 2 par lots)* |
| :--- | :---: | :---: | :---: | :---: |
| **Polyvalence créative** (B-roll 4K, LiveScene GSAP, WebGL 2, 2.5D, masques, audio -14 LUFS) | **5,5 / 10** *(bloque `CodeMotion`/`html_widget`, ignore `StageWorld`/`Lights`, Baseline H.264 seul)* | **9,5 / 10** *(aucun plafond : HTML/CSS/SVG/GSAP/Three.js + shaders WebGL 2 + FFmpeg QSV 4K + `-14 LUFS`)* | **9,5 / 10** *(même expressivité visuelle qu'Option 2, limitée seulement par l'endurance sur 30 min)* | **4A : 5,5 → 9,5** · **4B : 8,5 (J+3) → 9,5 (J+10)** |
| **Fidélité WYSIWYG avec WebView2 (`StudioPreviewStage`)** | **5,0 / 10** *(double moteur structurel : `PIXI.Text` ≠ Blink CSS, `PIXI.Graphics` ≠ SVG, `StageWorld` absent)* | **9,5 / 10** *(même code TS/DOM/SVG + même shader WebGL 2 dans WebView2 et CEF OSR + LUT `.cube` exacte)* | **10,0 / 10** *(chaque frame traverse exactement le même arbre DOM + WebGL 2 Chromium)* | **4A : 5,0 pendant la transition** · **4B : 9,5 dès la fondation** |
| **Vitesse d'export long-format (15–30 min, 1080p30/60 sur i5-8365U + UHD 620)** | **3,5 / 10** *(18–34 min en 20m@30fps ; **échec par timeout 30 min** en 30m@60fps)* | **9,5 / 10** *(**4 à 5,5 min** à froid sur 20m@30fps ; **15 à 35 s** en ré-export incrémental grâce au cache de spans)* | **3,0 / 10** *(45–90 min en PNG CDP ; 15–27 min en 30fps et **45–80 min** en 60fps même en flux BGRA brut)* | **4A : 3,5 puis 9,5** · **4B : 9,0 dès Lot 1 puis 9,5** |
| **Stabilité & Maintenance long terme (2 ans)** | **3,0 / 10** *(monolithe JS de 4 371 l. à maintenir en doublon de chaque feature Svelte/WebView2)* | **9,0 / 10** *(1 seul runtime scène TS partagé, orchestration Rust typée, isolation des pannes par span court)* | **6,0 / 10** *(code simple, mais risque élevé de stall/fuite mémoire `<video>` Chromium après 50 000 seeks)* | **4A : 4,0** *(double migration, dette et tests jetables)* · **4B : 9,0** |
| **Note globale pondérée (/10)** | **4,3 / 10** | **9,4 / 10** | **7,1 / 10** | **4A : 5,2 / 10** · **4B : 9,4 / 10** |
| **Effort réel d'ingénierie** | **`M`** *(3–5 j pour re-câbler + corriger `StageWorld`/limites, mais dette infinie)* | **`L`** *(8–11 j ouvrés au total, avec **déblocage complet de l'export dès J+3** au Lot 1)* | **`M`** *(5–7 j avec pont binaire BGRA OSR → FFmpeg)* | **4A : `XL`** *(3 j jetés + 10 j cible = 13 j)* · **4B : `L`** *(8–11 j sans déchet)* |

### 2.2 Analyse critique détaillée option par option

#### Option 1 — Restaurer définitivement `pixi-studio.bundle.js` + `composition-renderer.js`
- **Pourquoi c'est une impasse stratégique :**
  1. **Divergence WYSIWYG irréductible :** depuis le 8 décembre 2026 (`memory/agents/07-logiciel-de-bureau.md:5`), l'unique interface du Studio est WebView2 (HTML/CSS/SVG). Maintenir un second moteur impératif de 4 371 lignes en PixiJS 8 oblige à coder **deux fois** chaque nouveauté visuelle (une fois en Svelte/CSS/SVG, une fois en `PIXI.Container`/`PIXI.Text`/`PIXI.Graphics`). L'historique du dépôt prouve que cette synchronisation échoue déjà : `StageWorld` et `StageLights` (pourtant actifs sur les compositions `a5d280a4` *EP01 BenchLab* et `1d522a55` *EP01 ASML* `[B]`) n'étaient qu'un stub non dessiné à la fin de `composition-renderer.js:4361-4369` ! **[B][C]**
  2. **Plafond créatif HTML/GSAP :** `VideoFrame(pixiCanvas)` ne peut structurellement jamais capturer du DOM HTML/CSS, des widgets riches ni des iframes `CodeMotion` (`gsap_local` / `three_local`).
  3. **Goulot et timeout sur format long :** `composition-renderer.js:4285-4309` décode et seeke chaque rush B-roll image par image via `<video>` HTTP dans CEF, encode uniquement en **H.264 Constrained Baseline** (`avc1.4200xx`, sans CABAC ni B-frames, `studio-composition-render-browser.mjs:47`), et **échoue en dur à 30 minutes** (`l. 476`), rendant impossible l'export d'une chronologie 1080p60 longue comme `de77dfcf` (56 580 frames). **[C][K]**

#### Option 2 — Architecture cible Hybride Native (`NativeUnified` achevé sans PixiJS : `FFmpeg/QSV` maître + `CEF OSR` partagé sur overlays & spans composites)
- **Principe :** faire de **Rust + FFmpeg (`h264_qsv`)** l'assembleur temporel et audio maître de la timeline, et utiliser le worker **`CanvasRenderer` (CEF OSR interne déjà livré et stabilisé)** exécutant **exactement le même code de scène (`DOM/SVG` + `WebGL2Compositor`) que `StudioPreviewStage`** uniquement là où Chromium apporte de la valeur :
  - **Rushs B-roll 1080p/4K & `LiveScene` déjà cuites (`!mp4_dirty`) sans overlay :** lus séquentiellement par FFmpeg (stream-copy ou encodage matériel `h264_qsv` à 150–250 fps, **zéro passage par Chromium**).
  - **Plans B-roll avec habillage (`TextClip`, sous-titres, `VectorRig`, `QuizClip`) :** CEF OSR ne décode **aucune `<video>`** ; il produit uniquement le flux/atlas **RGBA transparent des overlays** avec **déduplication RLE des frames statiques** (un sous-titre fixe de 3 s = 1 seule frame RGBA rendue en ~8 ms !), que FFmpeg superpose (`overlay` / `overlay_qsv`) sur le B-roll décodé en C.
  - **Fenêtres composites complexes (`ClipTransition` de 0,5 s, mouvement caméra 2.5D / DoF / Puppet multi-plans, blend modes inter-pistes) :** rendues intégralement par le couple `(WebGL2Compositor + StageDOM)` dans CEF OSR sur la seule durée du span (quelques secondes), mises en cache disque par SHA-256 (`.cache/spans/<sha256>.mp4`), puis raccordées sans perte au master.
- **Risque principal et parade :** garantir que la transition entre un span FFmpeg (`Class A/B`) et un span OSR (`Class C`) n'introduise aucun saut colorimétrique (`BT.709` limité `tv` vs plein `pc`) ni dérive de frame. **Parade :** imposer partout la grille temporelle rationnelle `frame_index * fps_den / fps_num`, les drapeaux explicites `-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv -pix_fmt yuv420p`, une LUT 3D `.cube` générée depuis l'équation exacte du shader GLSL, et un test CI `SSIM >= 0.995` à chaque frontière de span.

#### Option 3 — Unification 100 % HTML/DOM + WebGL 2 headless frame-par-frame (CEF OSR / Edge + FFmpeg sur toute la timeline)
- **Atout indéniable :** c'est l'architecture conceptuellement la plus simple pour obtenir `10/10` en WYSIWYG (une seule boucle `for frame in 0..totalFrames { seek(t); captureOsrBgra(); pipeToFfmpeg(); }`).
- **Pourquoi elle échoue sur le cahier des charges long-format (15–30 min) :**
  1. **Impossibilité d'utiliser `WebCodecs VideoEncoder(canvas)` dès qu'il y a du DOM :** un `<canvas>` WebGL 2 ne contient pas les `<div>` HTML/CSS (`TextClip`, `QuizClip`, `LiveScene` iframe). Pour capturer DOM + WebGL 2 ensemble, il faut obligatoirement lire le tampon du compositeur navigateur (`OnPaint` BGRA de CEF OSR ou `Page.captureScreenshot` CDP).
  2. **Coût rédhibitoire sur 20–30 min :**
     - En mode `Page.captureScreenshot` PNG (comme `studio-motion-craft-render.mjs:743`), 20 min @ 1080p30 (36 000 frames) demande **45 à 90 minutes** (et > 2,5 heures à 60 fps). **[K]**
     - Même avec un pipe binaire direct `CEF OSR OnPaint BGRA → FFmpeg h264_qsv` (zéro PNG), Chromium doit décoder et seeker de façon aléatoire (`video.currentTime = t` + événement `seeked`) chaque frame des rushs B-roll 1080p/4K, puis transférer `1920 × 1080 × 4 = 8,29 Mo` par image en RAM CPU (**298,6 Go** copiés sur 20 min @ 30 fps ; **895,8 Go** sur 30 min @ 60 fps !). Sur le Core i5-8365U, cela plafonne à ~22–38 fps (**16 à 27 min** pour 20 min @ 30 fps ; **48 à 80 min** pour 30 min @ 60 fps) et expose le rendu entier au moindre blocage d'un décodeur `<video>` Chromium à la minute 24. **[K]**
  - *Note clé :* **l'Option 2 englobe en réalité l'Option 3 comme sous-cas (`Class C`)** sur les quelques pourcents de la timeline qui en ont réellement besoin, tout en évitant son coût absurde sur les 85 % de B-roll et de `LiveScene` déjà cuites !

#### Option 4 — Stratégie en 2 temps : restaurer PixiJS 2 semaines (4A) vs coder directement la cible par paliers sans jamais réintroduire PixiJS (4B)
- **Réponse franche à la question posée :** **il faut catégoriquement refuser la restauration temporaire de PixiJS (4A) et attaquer directement l'architecture cible Option 2 par lots livrables (4B).**
- **Preuve par les faits du dépôt :**
  1. Restaurer `pixi-studio.bundle.js` + `composition-renderer.js` ne débloquerait même pas fidèlement le projet pilote actuel (`a5d280a4` *EP01 BenchLab* : 7 `LiveScene`, 196 `TextClip` avec `treatments` CSS, `StageWorld` + `StageLights`), car PixiJS ignore `StageWorld`/`StageLights` et altère le rendu typographique CSS de WebView2. **[B][C]**
  2. Re-câbler PixiJS dans `composition_bake.rs`, `Prepare-DesktopRuntime.ps1`, `Build-DesktopPackage.ps1` et les tests prendrait **2 à 3 jours de travail 100 % jetable**, qu'il faudrait re-détruire 2 semaines plus tard.
  3. À l'inverse, le **Lot 1 d'Option 2** (unification `NativeUnified` + assembleur maître FFmpeg/`h264_qsv` + mixage `-14 LUFS` + rasterisation OSR/CDP dédupliquée des overlays DOM/SVG) demande **exactement ces mêmes 2 à 3 jours**, débloque immédiatement l'export MP4 des **16 compositions locales** avec une fidélité Blink/CSS/SVG supérieure à PixiJS, et pose **100 % de code durable** de l'architecture à 2 ans.

---

## 3. Le vrai piège WYSIWYG : comment garantir à long terme zéro divergence entre `StudioPreviewStage` et le MP4 final

### 3.1 Les 6 divergences concrètes débusquées dans le code actuel (qui expliquent pourquoi les approches précédentes dérivaient)

1. **Quatre interpréteurs concurrents du même JSON `Composition` :**
   - **(1)** `PreviewCanvasLayers.svelte` + `previewMediaSync.ts` (DOM/CSS WebView2) ;
   - **(2)** `renderCompositeFrameToPng` (`previewHelpers.ts:440-614`, Canvas 2D manuel pour les captures PNG UI, qui ignore `VectorRig`, les contours/cadres de `treatments`, `clip_masks`, `clip_transitions` et `stage_camera` !) ;
   - **(3)** `studio-hyperframes-scene.mjs` (générateur HTML Node aux formules CSS divergentes) ;
   - **(4)** `fast_preview.rs` (FFmpeg `overlay` nu qui jette tous les textes, graphismes, effets et caméras). **[C]**
2. **Formules mathématiques divergentes d'un fichier à l'autre :**
   - `gaussian_blur` : `blur(k * 18px)` dans UI v2 (`previewHelpers.ts:154`) contre `blur(k * 12px)` à l'export (`studio-hyperframes-scene.mjs:873`). **[C]**
   - `slow_zoom` : `+8 %` (`1 + 0.08 * p`) dans UI v2 (`previewHelpers.ts:207`) contre `+5 %` (`1 + 0.05 * p`) à l'export (`studio-hyperframes-scene.mjs:1244`). **[C]**
3. **Étalonnage (`ColorGradeSpec`) simulé en CSS approximatif dans l'aperçu :**
   - `previewMediaSync.ts:81` appelle `gradeSpecToCssFilter` (`visualFxWebgl2.ts:350-374`), qui bricole la température avec `sepia()` + `hue-rotate()` et **ignore totalement `highlights`, `shadows`, `fade` et `lut_preset`**, alors que le vrai shader GLSL `VISUAL_FX_WEBGL2_FRAGMENT_SHADER` (`visualFxWebgl2.ts:26-73`) dort sans être appelé ! **[C]**
4. **Mise à l'échelle CSS dépendante de la largeur du panneau UI (`stageScale`) :**
   - Dans `PreviewCanvasLayers.svelte:273`, la taille de police est calculée par `Math.max(10, Math.round(tx.font_size_px * stageScale))` (et dans `previewHelpers.ts:13, 17, 20` : `Math.max(1, bw * stageScale)`, `Math.max(4, px * stageScale)`). À `stageScale = 0.30` dans un petit panneau, `Math.round` et les planchers `Math.max(10, ...)` modifient les sauts de ligne (`word-wrap`) par rapport au rendu `1920×1080` (`stageScale = 1.0`) ! **[C]**
5. **Composants incomplets dans l'aperçu :** `QuizClip` n'affiche qu'une boîte statique de 2 lignes dans `PreviewCanvasLayers.svelte:287-301`, et `text_audio.animations` (mot-à-mot), `procedural_pattern`, `html_widget` et `code_motion` n'y sont pas rendus. **[C]**
6. **Polices système implicites :** `Arial, sans-serif` ou `"Système"` (`previewHelpers.ts:622`, `studio-hyperframes-scene.mjs:721`) peuvent résoudre une fonte ou un hinting différent si le profil navigateur n'embarque pas de `@font-face` explicite. **[C]**

### 3.2 Les 5 invariants d'architecture qui verrouillent le 100 % WYSIWYG pendant 2 ans

Pour que `StudioPreviewStage` (WebView2) et le MP4 final ne puissent **plus jamais** diverger sur les textes, `LiveScene`, transitions, étalonnage et caméra 2.5D :

1. **Invariant 1 — Canevas logique unique à résolution native (`comp.width × comp.height`) :**
   - Bannir définitivement toute multiplication `* stageScale` ou `Math.max(10, ...)` sur les polices, bordures, paddings, ombres et translations des calques (`PreviewCanvasLayers.svelte`, `previewHelpers.ts`, `previewMediaSync.ts`).
   - Le conteneur `.stage-logical-root` mesure **toujours** `width: {comp.width}px; height: {comp.height}px` (ex. `1920px × 1080px`) et seul son parent `.stage-viewport-fit` applique `transform: scale({stageScale})`. Conséquence : **le retour à la ligne CSS, la chasse des glyphes, les rayons de bordure et les coordonnées `px` de la caméra 2.5D sont mathématiquement identiques au demi-pixel près entre une vignette d'aperçu de 480 px et l'export 1080p/4K** (exactement le secret qui donne déjà `SSIM >= 0.9998` sur `LiveScene` !).
2. **Invariant 2 — Un seul package `resources/scene-engine/` partagé entre UI v2 (WebView2) et Worker d'export (CEF OSR) :**
   - Extraire un module TypeScript pur sans rune Svelte (`resources/ui-v2/src/lib/scene-engine/`, compilé aussi en bundle ES autonome `resources/motion-runtimes/tc-scene-engine.js` lors du `pnpm build` UI v2) qui est **l'unique** endroit du dépôt autorisé à :
     - évaluer les keyframes, `transform_groups`, variations (`slow_zoom` = `8 %` partout), caméra 2.5D (`evaluateStageCameraAt`, parallaxe `1 + z * 0.45`, DoF `computeStageDofBlurPx`), `StageActionClip`, `CharacterBodyRig` Puppet et `behind_characters` ;
     - générer le DOM/SVG déterministe des calques graphiques (`TextClip` + `treatments` + animations mot-à-mot, `GraphicClip` + `VectorRig` + `MOTION_PATTERNS`, `QuizClip` complet animé, `ImageSequencer`, `StageLights` / `StageWorld`) ;
     - exécuter le **vrai `WebGL2Compositor`** (intégrant `VISUAL_FX_WEBGL2_FRAGMENT_SHADER` pour l'étalonnage 9 paramètres, les 8 transitions multi-textures, le flou DoF gaussien séparable et les masques SDF/feather) pour le plan média, monté **réellement** dans `PreviewCanvasLayers.svelte` ET dans la page OSR `tc-osr-stage.html`.
   - Supprimer `renderCompositeFrameToPng` (Canvas 2D divergent de `previewHelpers.ts:440`) : toute capture PNG utilise soit `WebGL2Compositor` + rasterisation DOM réelle, soit `desktop.screenshot` / worker OSR sur la même scène.
3. **Invariant 3 — Même moteur binaire Chromium (Blink + Skia + DirectWrite) & polices locales figées :**
   - WebView2 (Edge) et `CanvasRenderer` (`cef_osr` Chromium 154) partagent Blink, Skia et DirectWrite sous Windows. En servant les polices éditoriales du Studio en `@font-face` local (`woff2` hors-ligne dans `resources/fonts/`) avec `-webkit-font-smoothing: antialiased; text-rendering: geometricPrecision;`, le rendu typographique est bit-compatible.
4. **Invariant 4 — Isomorphisme mathématique strict entre le shader GLSL et le chemin rapide FFmpeg (`Class B`) :**
   - Pour qu'un plan B-roll étalonné rendu à 200 fps par FFmpeg (`Class B`) ait exactement la même colorimétrie que l'aperçu WebGL 2 :
     - Rust génère à la volée une **LUT 3D `.cube` (`33 × 33 × 33` = 35 937 triplets, < 2 ms CPU)** en évaluant la **fonction Rust jumelle exacte** des lignes `47-65` de `VISUAL_FX_WEBGL2_FRAGMENT_SHADER` (`pow(2.0, exposure)`, `(col - 0.5) * (1.0 + contrast) + 0.5`, `temperature * 0.08`, luma `dot(col, vec3(0.2126, 0.7152, 0.0722))`, `smoothstep` `highlights`/`shadows`, `fade`), appliquée par le filtre `lut3d` de FFmpeg (`runtime/ffmpeg.exe`), suivie d'un masque alpha radial précalculé identique à `smoothstep(0.35, 0.85, dist) * 0.65` pour `vignette` !
     - **Règle fail-safe automatique :** dès qu'un span comporte une propriété non réductible à `(transform 2D fixe + LUT 3D + overlay RGBA)` — par exemple une **transition entre 2 clips**, un **mouvement caméra 2.5D / Puppet / DoF**, un **masque animé** ou un **`blend_mode != Normal` entre vidéos** — le compilateur de spans bascule automatiquement ce span en **`Class C` (rendu complet par `tc-scene-engine.js` dans CEF OSR)**. Zéro approximation tolérée.
5. **Invariant 5 — Gate automatisé de parité pixel (`SSIM >= 0.995`) en CI :**
   - Une composition étalon de 12 secondes combinant B-roll, `LiveScene` avec `sceneOverrides`, `TextClip` avec contour/ombre, `VectorRig`, `QuizClip`, transition `cross_dissolve` + `wipe_left`, LUT `teal_orange` + `AdjustmentLayer`, et caméra 2.5D + `StageLight` est capturée à 10 instants clés dans WebView2 (`stageScale = 1.0`) et comparée par `ffmpeg -lavfi ssim` aux 10 frames correspondantes du MP4 exporté. Tout écart `SSIM < 0.995` fait échouer le test.

---

## 4. Performance sur vidéo longue (15 à 30 min, 1080p30/60)

### 4.1 Réalité matérielle et découverte majeure dans `runtime/ffmpeg.exe`

L'audit des binaires et du matériel local met en évidence trois faits décisifs qui n'avaient jamais été exploités **[B][C]** :
1. **CPU mobile 15 W vs GPU Quick Sync disponible :** la machine dispose d'un **Intel Core i5-8365U (4C/8T)** avec **34 Go de RAM** et un **Intel UHD Graphics 620**. Sur un 4-cœurs basse consommation, tout encodage H.264 logiciel ou sérialisation PNG base64 sur 50 000+ images sature le CPU thermique. **[B]**
2. **`runtime/ffmpeg.exe` embarque `h264_qsv` (Intel Quick Sync matériel), `h264_mf`, `h264_d3d12va` et `overlay_qsv` — mais le code actuel choisit `libopenh264` en premier !**
   - `libx264` n'est **pas** compilé dans `native/track-content-desktop/runtime/ffmpeg.exe`. **[B]**
   - Or `src/editing_studio/fast_preview.rs:101` et `resources/motion-runtimes/studio-motion-craft-render.mjs:78` itèrent sur `["libopenh264", "h264_mf", "libx264"]` : comme `libopenh264` est testé en premier, **100 % des encodages actuels utilisent `libopenh264` (CPU pur, lent, profil Constrained Baseline uniquement)** en ignorant **`h264_qsv`** (capable d'encoder du 1080p H.264 High Profile à **180–280 fps** avec < 15 % de charge CPU sur l'UHD 620 !). **[B][C][K]**
3. **Bridages historiques `-threads 1` / `-threads 2` encore présents dans les runners JS :**
   - `tools/studio-composition-render.mjs:1098, 1123, 1155` force `-threads 2` (ou `1`) et `cpuThreads: 2` (`l. 1296`).
   - `tools/studio-hyperframes-composition-render.mjs:1442, 1609, 1649` force `PRODUCER_MAX_WORKERS: "1"`, `OMP_NUM_THREADS: "1"` et `-threads 1` ! **[C]**
   - Ces bridages violent directement la règle permanente **100 % CPU / zéro bridage** de `AGENTS.md` et `memory/agents/02-budget-automatisation.md`.

### 4.2 Estimations chiffrées sur cette machine (i5-8365U 4C/8T, 34 Go RAM, Intel UHD 620)

Scénario réaliste type *EP01 YouTube Long-Format* : **65 %** B-roll 1080p/4K + sous-titres/titres (`TextClip`/`VectorRig`), **25 %** scènes `LiveScene` HTML/GSAP (déjà cuites au fil du montage via `LS4-C`), **10 %** transitions WebGL 2 / mouvements caméra 2.5D / composites multi-pistes, mix audio 3 bus (`Voiceover` + `Music` + `SFX` à `-14 LUFS`) **[K]** :

| Métrique | **Option 1** (PixiJS + WebCodecs CEF OSR) | **Option 2** (**Hybride Natif `NativeUnified` par Spans + `h264_qsv`**) | **Option 3 — PNG CDP** (100 % navigateur type `motion-craft-render`) | **Option 3 — BGRA Raw Pipe** (100 % navigateur OSR binaire optimisé) |
| :--- | :--- | :--- | :--- | :--- |
| **Export 20 min @ 1080p30** *(36 000 frames, à froid, LiveScenes cuites)* | **18 à 34 min** *(~18–33 fps, Baseline H.264)* | **4,0 à 5,5 min** *(~110–150 fps effectifs, High Profile QSV)* | **45 à 90 min** *(~7–13 fps, goulot PNG + seek `<video>`)* | **16 à 27 min** *(~22–37 fps, 298 Go de copies BGRA + seek `<video>`)* |
| **Export 30 min @ 1080p60** *(108 000 frames, à froid, LiveScenes cuites)* | **ÉCHEC (Timeout dur 30 min `l. 476`)** *(prendrait 55–95 min)* | **11 à 15 min** *(~120–160 fps effectifs)* | **2 h 15 à 4 h 15** *(inexploitable)* | **48 à 80 min** *(895 Go de copies BGRA)* |
| **Ré-export 20 min après retouche d'un titre ou d'une scène de 5 s** | **18 à 34 min** *(0 cache de segment : recalcule les 36 000 frames)* | **15 à 35 s** *(recalcule 1 seul span de 5 s + concat `-c:v copy` + mux audio)* | **45 à 90 min** | **16 à 27 min** |
| **Consommation RAM pic** | **1,8 à 2,8 Go** *(textures Pixi + `<video>` multiples + chunks H.264)* | **650 Mo à 1,1 Go** *(1 onglet OSR recyclé sans `<video>` sur Class B + 1 FFmpeg)* | **1,5 à 2,4 Go** | **1,6 à 3,0 Go** *(risque de dérive mémoire `<video>` après 50k seeks)* |
| **Charge CPU / GPU** | CPU 75–95 % (throttling thermique 15 W), GPU WebGL moyen | **QSV matériel actif**, CPU 100 % court sur spans OSR / audio (pas de throttling long) | CPU 100 % saturé en continu (compression/décompression PNG) | CPU 85–100 % en continu (décodage/seek Chromium + copie RAM 8,3 Mo/frame) |

### 4.3 Les 5 techniques concrètes pour ne jamais re-rendre un B-roll simple dans Chromium

1. **Partitionnement de la timeline en Spans Canoniques (`SpanCompiler` en Rust) :**
   - Projeter toutes les bornes temporelles (`start_us`, `end_us`, fenêtres de `ClipTransition`, plages de `StageCamera` actives) sur une liste triée d'intervalles disjoints `[t_k, t_{k+1})`, fusionnés lorsqu'ils partagent la même signature d'état.
   - Classer chaque span en :
     - **`Class A (Direct / PreBaked)` :** 1 seul clip visuel plein cadre (`LiveScene` *clean* déjà à `width × height × fps` ou B-roll sans overlay ni effet) → **0 frame navigateur** ; stream-copy direct si les paramètres H.264 correspondent au profil maître, sinon transcodage séquentiel `h264_qsv` à ~220 fps.
     - **`Class B (FFmpeg Base Media + Deduplicated OSR RGBA Overlay)` :** 1 plan B-roll/image/`LiveScene` (avec cadrage `contain`/`cover`/`blur`, variation `flip`/`crop`/`slow_zoom` ou grade `.cube` LUT 3D) surmonté d'overlays DOM/SVG (`TextClip`, sous-titres, `GraphicClip`/`VectorRig`, `QuizClip`). **Le rush vidéo n'entre JAMAIS dans Chromium :** FFmpeg le décode séquentiellement en C/D3D11VA pendant que CEF OSR ne rend que le calque transparent RGBA d'habillage.
     - **`Class C (Full CEF OSR WebGL 2 + DOM Composite)` :** réservé aux courtes fenêtres de transitions entre deux clips (`0,4–1,0 s`), aux mouvements de caméra 2.5D / DoF / Puppet multi-plans, aux `blend_modes` inter-pistes et aux scènes `CodeMotion` non pré-cuites.
2. **Déduplication RLE (*Keyframe-Hold*) des overlays RGBA en `Class B` :**
   - Sur une vidéo parlée de 20 minutes contenant 250 sous-titres (`TextClip`), un sous-titre standard est **statique pendant 2,5 à 4 secondes** (ou possède 10 frames d'entrée puis 80 frames fixes).
   - Le moteur `tc-scene-engine.js` sait statiquement si, entre `frame f` et `frame f+1`, une keyframe, une animation mot-à-mot, un `VectorRig` temporel ou un compteur `QuizClip` mute le DOM. Tant que l'état de l'overlay est invariant, **CEF OSR ne rend qu'UNE seule image RGBA** avec sa durée de maintien (`duration_frames`) ! Sur 20 min de sous-titres statiques, Chromium rend **~250 images RGBA (~2,5 secondes au total !)** au lieu de 36 000 images. **[K]**
3. **Élimination du PNG base64 au profit d'un flux binaire brut (`BGRA`/`RGBA` ou `WebCodecs` H.264 High) :**
   - Remplacer `Page.captureScreenshot({ format: 'png' })` base64 (utilisé aujourd'hui dans `studio-motion-craft-render.mjs:743-748`, où la compression PNG côté Chromium + décodage PNG côté FFmpeg consomme > 60 % du temps CPU !) par la récupération directe du buffer `OnPaint` BGRA de `CanvasRenderer` (`cef_osr`) envoyé en mémoire partagée / pipe binaire (`-f rawvideo -pix_fmt bgra`) directement à FFmpeg `h264_qsv` (y compris pour accélérer de **3×** la cuisson des `LiveScene` MotionCraft !).
4. **Sélection prioritaire de l'encodeur matériel vérifié au précontrôle :**
   - Sonder une vraie micro-frame `64×64` au démarrage du worker (car un encodeur peut être listé par `ffmpeg -encoders` sans pilote matériel actif) dans l'ordre : **`h264_qsv` (profil `high`, `-global_quality 20` / `-look_ahead 0`) → `h264_mf` → `libopenh264`**, avec **100 % des cœurs logiques (`-threads 0`)** alloués aux filtres FFmpeg.
5. **Cache disque de spans adressé par SHA-256 + Mixage Audio Maître 2-Passes `-14 LUFS` séparé :**
   - Chaque span produit un segment vidéo pur (`.mp4` / `.h264` GOP fermé aligné sur le début du span, clé = `SHA256(engine_version + span_ir + assets_sha256)`) dans `<composition_root>/.cache/spans/`.
   - L'assemblage final exécute `ffmpeg -f concat -safe 0 -i spans.txt -i master_audio_minus14lufs.m4a -c:v copy -c:a copy -movflags +faststart output.mp4` : **zéro perte de génération vidéo, mix audio continu sans clic aux raccords de spans, et ré-export quasi instantané après retouche locale**.

---

## 5. Recommandation tranchée unique (cap 2 ans)

### 5.1 Le choix d'architecte : **Option 2 (`NativeUnified` Hybride par Spans), exécutée directement sans jamais réintroduire PixiJS**

Pour les **2 prochaines années**, je recommande sans réserve **l'Option 2 attaquée directement (modalité 4B)** :
- Elle **aligne enfin la réalité du code sur la vision de `LOT-PERF4`** (Zéro PixiJS, Zéro CLI Node/HyperFrames externe, `NativeUnified` unique), mais en construisant **pour de vrai** les deux piliers qui avaient été simulés le 21/12 : **(1)** un **moteur de scène TS/WebGL2/DOM partagé à 100 %** entre `StudioPreviewStage` et `CanvasRenderer` (`cef_osr`), et **(2)** un **compilateur de spans Rust + FFmpeg/QSV** qui délègue à FFmpeg le travail lourd sur les rushs B-roll/LiveScene et l'audio `-14 LUFS`.
- Elle résout simultanément le **paradoxe WYSIWYG vs Long-Format** que ni l'Option 1 (rapide nulle part, divergente partout) ni l'Option 3 pure (fidèle mais 5 à 10× trop lente sur 20–30 min) ne peuvent résoudre seules.

### 5.2 Décisions immédiates sur l'existant cassé ou orphelin

1. **Que faire immédiatement des 15 compositions en `pixi_webcodecs` (et de la 16e en `hyperframes`, + les 4 du worktree) ?**
   - **Migration transparente sans réécriture SQL destructive :** remplacer dans `src/editing_studio/composition.rs:124-129, 747` l'enum `CompositionRenderEngine::{PixiWebcodecs, Hyperframes}` par l'unique moteur canonique **`NativeUnified`** (sérialisé `"native_unified"`, désérialisant silencieusement `"pixi_webcodecs"`, `"pixi"`, `"hyperframes"` et `""` vers `NativeUnified`, en réutilisant exactement le serde déjà écrit dans `crates/tc-studio/src/editing_studio/native_motion_scene.rs:13-39`).
   - Les 16 compositions SQLite s'ouvrent ainsi **immédiatement sans erreur, sans perte de `revision`, ni invalidation d'historique/checkpoints**. Retirer de l'UI v2 tout sélecteur de moteur (`resources/ui-v2/src/lib/catalog.ts:556`, `InspectorProjectDetails.svelte`, `TextCreativeSystemSection.svelte`) : l'utilisateur clique simplement sur **Exporter MP4**.
2. **Que faire immédiatement de `tools/studio-hyperframes-*.mjs` (et `tools/studio-composition-render*.mjs`) ?**
   - **Extraire d'abord les 2 seules logiques métier utiles** encore logées dans `tools/studio-hyperframes-*.mjs` vers le nouveau `resources/ui-v2/src/lib/scene-engine/` :
     1. Le rendu complet animé de `QuizClip` (`quizVideoTiming` + `quizMarkup` + `updateQuiz` de `tools/studio-hyperframes-scene.mjs:434-500, 1228-1236`) et les 13 `MOTION_PATTERNS` SVG (`motionPrimitiveMarkup`, `l. 43-286`, utilisés par la composition `de77dfcf`) — ce qui répare au passage l'aperçu UI v2 de `QuizClip` et des motifs procéduraux !
     2. La projection des 7 layouts `ImageSequencer` (`tools/studio-hyperframes-image-sequencer.mjs`, utilisée par `de77dfcf`).
   - **Puis supprimer définitivement** :
     - `tools/studio-hyperframes-composition-render.mjs`, `tools/studio-hyperframes-scene.mjs`, `tools/studio-hyperframes-audio.mjs`, `tools/hyperframes-native-runner.mjs` (et purger `native/track-content-desktop/runtime/hyperframes/` du packaging Desktop : ~180 Mo économisés) ;
     - `tools/studio-composition-render.mjs`, `tools/studio-composition-render-browser.mjs`, `tools/studio-composition-render-client.js`, `tools/studio-composition-render-page.html` et `src/editing_studio/creative-motion-renderer.js`.
   - *Note de gouvernance documentaire :* mettre à jour `memory/agents/08-remotion-hyperframes.md` pour acter officiellement le remplacement du duo historique `PixiJS 8 + HyperFrames CLI 0.8.41` par `NativeUnified (Chromium Stage + WebGL 2 + FFmpeg/QSV)` (tout en conservant les skills de conception créative `.agents/skills/motion-design` et la compatibilité `[data-start][data-duration]` + GSAP 3.14.2 dans `LiveScene`).
3. **Que faire immédiatement des tests cassés (`studio-composition-render.test.mjs`, `canvas-osr-render-smoke.mjs`) et des tests factices ?**
   - **`tools/studio-composition-render.test.mjs` (1 915 l., 8 tests en échec `ENOENT` sur `composition-renderer.js`) :** extraire vers `tests/native-export-contracts.test.mjs` les tests purs toujours pertinents (calculs de dimensions paires `render-dimensions.mjs`, découpage temporel, validation de non-chevauchement vidéo, graphe audio envelopes/ducking FFmpeg, parsing `ebur128`, Annex B / FFprobe) et **supprimer** tous les tests mockant `window.PIXIStudio` / `TCCompositionRenderer`.
   - **`native/track-content-desktop/tests/canvas-osr-render-smoke.mjs` (1 541 l.) :** **conserver intacte** la preuve générique `smokeGenericCanvasWebCodecs` (`l. 705-822`) qui qualifie le bail OSR, l'encodage sous fenêtre minimisée et le retour au slot caché `about:blank#track-content-offscreen-renderer-v1` ; **mettre à jour** la première moitié (`studio_osr`, `l. 1039-1340`) pour qu'elle exerce un export/preview `NativeUnified` réel (vérifiant toujours le pixel vert `#00FF00` entre `t = 0 s` et `t = 1 s`, FFprobe et `ffmpeg -xerror`).
   - **Supprimer les 4 tests factices `include_str!`** (`composition.rs:3981-4020`, `visual_fx_ir.rs:790-816`, `stage_puppet.rs:347-367`, `tests/composition-renderer-text-spacing.test.mjs`) et les remplacer par des tests d'exécution réels du `SpanCompiler` et de parité pixel SSIM.

---

## 6. Plan d'exécution concret (découpage en 4 lots, fichiers exacts, tests E2E & anti-priorités)

> **Rappel d'exécution permanent :** conformément à `AGENTS.md` et `memory/agents/02-budget-automatisation.md`, tous les builds/tests Cargo et validations FFmpeg tourneront à **100 % des cœurs logiques** (zéro `--jobs 2` / `-Jobs 2`, builds `release` de validation débridés via `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`, `CARGO_PROFILE_RELEASE_LTO=off`, `CARGO_PROFILE_RELEASE_INCREMENTAL=true`), et chaque nouveau module respectera la limite de modularité (`09-modularite.md`).

### Lot 1 (`LOT-EXP-1`, ~3 jours) — Fondation `NativeUnified`, Assembleur Maître Rust/FFmpeg (`h264_qsv` + Audio `-14 LUFS`) & Overlays OSR Dédupliqués *(Débloque 100 % des exports MP4 existants)*

- **Objectif :** restaurer immédiatement un export MP4 complet, rapide et fidèle pour les 16 compositions locales sur la **vraie architecture cible** (zéro PixiJS).
- **Fichiers exacts à créer / modifier :**
  - `src/editing_studio/composition.rs` : basculer `CompositionRenderEngine` sur `NativeUnified` avec alias serde rétro-compatibles (`"pixi_webcodecs"`, `"hyperframes"`, `"native_unified"`) ; supprimer le blocage obsolète `motion_elements` de `workspace/composition_render/limits.rs:64-71`.
  - `crates/tc-core/src/runtime_paths.rs` & `src/editing_studio/workspace/composition_render.rs` : résoudre proprement `runtime_dir` vers `root.join("runtime")` **ou** `root.join("native/track-content-desktop/runtime")` (corrigeant le bug `ENOENT` en mode dev).
  - **Nouveaux modules modulaires sous `src/editing_studio/native_export/` :**
    - `mod.rs` : point d'entrée `execute_native_unified_render(job, cancel, progress_cb)` branché dans `composition_render.rs::supervise_render` et `composition_bake.rs`.
    - `encoder_probe.rs` : détection et micro-sonde réelle `64×64` des encodeurs H.264 (`h264_qsv` High Profile → `h264_mf` → `libopenh264`), `-threads 0`.
    - `span_compiler.rs` : découpage de `Composition` en `SpanPlan` (`ClassA::DirectMedia`, `ClassB::MediaWithRgbaOverlay`, `ClassC::FullOsrComposite`) + génération de LUT 3D `.cube` (`33³`) exacte depuis `VisualFxIrV1`.
    - `audio_master.rs` : graphe audio complet (gains, fondus, `video_playback_rates` `atempo`, enveloppes `text_audio.audio`, `ducking` voix, `source_audio_muted_clip_ids`, `disabled_clip_ids`) + **normalisation 2-passes linéaire `loudnorm=I=-14:TP=-1.0:LRA=11`** vers AAC 48 kHz 192 kbps.
    - `ffmpeg_assembler.rs` : encodage des spans `Class A`/`Class B` (cadrage `contain`/`cover`/`blur`/`solid`, variations, `lut3d`, superposition des overlays RGBA dédupliqués RLE), concaténation CFR BT.709 `+faststart` et sonde de validation `ffprobe` + décodage complet `-xerror`.
  - `resources/ui-v2/src/lib/scene-engine/` (`stageEval.ts`, `domOverlayMarkup.ts`) + `resources/motion-runtimes/tc-osr-overlay-worker.mjs` : rendu OSR/headless à coordonnées natives fixes `comp.width × comp.height` des overlays `TextClip` (`treatments` + mot-à-mot), `GraphicClip` (`VectorRig` + `MOTION_PATTERNS`), `QuizClip`, `ImageSequencer` et `StageWorld`/`StageLights`, avec déduplication RLE des frames statiques.

### Lot 2 (`LOT-EXP-2`, ~3 jours) — Vrai `WebGL2Compositor` Partagé 1:1 (Aperçu WebView2 ↔ Export `Class C` CEF OSR) & Coordonnées Logiques Fixes

- **Objectif :** éliminer les 6 divergences WYSIWYG identifiées au §3.1 et supporter en 1-pass GPU les transitions WebGL 2, l'étalonnage temps réel, la caméra 2.5D + DoF, Puppet et les masques doux.
- **Fichiers exacts à créer / modifier :**
  - `resources/ui-v2/src/lib/studio/webgl2Compositor.ts` & `visualFxWebgl2.ts` : fusionner les shaders `VISUAL_FX_WEBGL2_FRAGMENT_SHADER` dans `WebGL2Compositor` (support multi-calques Z-order, les 8 transitions dual-texture de `VisualFxIrV1`, les 9 paramètres `ColorGradeSpec` + `AdjustmentLayerClip`, flou DoF gaussien 2.5D, masques SDF `rectangle`/`rounded_rect`/`ellipse` avec `feather_px` et `invert`, `blendMode` réel `normal`/`screen`/`multiply`/`add`).
  - `resources/ui-v2/src/components/studio/preview/PreviewCanvasLayers.svelte`, `StudioPreviewStage.svelte`, `previewHelpers.ts`, `previewMediaSync.ts` :
    - monter enfin `<canvas bind:this={webglCanvasEl}>` pour le plan visuel/effets/transitions ;
    - passer le conteneur DOM d'overlays (`TextClip`, `VectorRig`, `QuizClip` complet animé, `LiveScene`, `StageLights`) en **coordonnées logiques natives `comp.width × comp.height`** avec `transform: scale(stageScale)` unique sur le parent (suppression des `* stageScale` enfants et de `renderCompositeFrameToPng` Canvas 2D).
  - `src/editing_studio/native_export/osr_composite.rs` + `resources/motion-runtimes/tc-osr-stage.html` : exécuter exactement ce même bundle `WebGL2Compositor + StageDOM` dans `CanvasRenderer` (`cef_osr`) pour les spans `Class C`.

### Lot 3 (`LOT-EXP-3`, ~2 jours) — Transport Binaire OSR `BGRA` Sans PNG (Accélération 3× `LiveScene` & `Class C`) + Cache Disque de Spans SHA-256

- **Objectif :** atteindre les cibles long-format (`< 5,5 min` à froid sur 20 min 1080p30, `< 35 s` en ré-export incrémental) et accélérer aussi la cuisson `LiveScene`.
- **Fichiers exacts à créer / modifier :**
  - `browser-runtime/src/host.rs` & `protocol.rs` (ou worker OSR existant) + `src/editing_studio/native_export/osr_pipe.rs` : exposer la capture frame-exacte du tampon `OnPaint` BGRA de `CanvasRenderer` vers un pipe `ffmpeg -f rawvideo -pix_fmt bgra` (ou WebCodecs `avc1.640028` High Profile quand le span est 100 % `<canvas>` sans DOM), éliminant 100 % de l'encodage/décodage PNG base64.
  - `resources/motion-runtimes/studio-motion-craft-render.mjs` & `src/editing_studio/motion_craft.rs` : basculer l'encodeur prioritaire sur `h264_qsv` (`detectH264Codec` : `['h264_qsv', 'h264_mf', 'libx264', 'libopenh264']`) et supporter le transport rapide hors PNG.
  - `src/editing_studio/native_export/span_cache.rs` : cache adressé par contenu `<composition_root>/.cache/spans/<sha256>.mp4` avec verrou atomique `.lock`, reçu vérifié et intégration à `code_artifacts_scanner.rs` (pour que `project:artifacts` protège les spans actifs et purge proprement les anciens).

### Lot 4 (`LOT-EXP-4`, ~2 jours) — Purge du Code Mort Legacy, Mise à Jour Packaging/Docs & Gate E2E SSIM + LUFS

- **Fichiers à supprimer :** `tools/studio-composition-render.mjs`, `tools/studio-composition-render-browser.mjs`, `tools/studio-composition-render-client.js`, `tools/studio-composition-render-page.html`, `tools/studio-hyperframes-composition-render.mjs`, `tools/studio-hyperframes-scene.mjs`, `tools/studio-hyperframes-audio.mjs`, `tools/hyperframes-native-runner.mjs`, `src/editing_studio/creative-motion-renderer.js`, `tests/composition-renderer-text-spacing.test.mjs`.
- **Fichiers à mettre à jour :** `packaging/Prepare-DesktopRuntime.ps1`, `packaging/Build-DesktopPackage.ps1`, `packaging/Invoke-MaintenanceGate.ps1`, `resources/ui-v2/src/lib/catalog.ts`, `memory/agents/08-remotion-hyperframes.md`.
- **Batterie de tests E2E et d'export réels exigés avant clôture :**
  1. **`tests/native-export-parity-e2e.mjs` (Gate bloquant WYSIWYG & Audio) :**
     - Construit une composition synthétique de 12 s (1920×1080@30fps) combinant : B-roll vidéo vitesse `1.25x`, `ImageSequencer`, `LiveScene` avec `sceneOverrides` humains, `TextClip` avec contour/ombre/cadre et animation mot-à-mot, `GraphicClip` `VectorRig` trim-path, `QuizClip`, transition `cross_dissolve` + `wipe_left`, LUT `teal_orange` + `AdjustmentLayer`, caméra 2.5D + `StageLight`, voix + musique duckée + SFX.
     - Exporte le MP4 final, vérifie par `ffprobe` (`h264`, `yuv420p`, `bt709`, `360` frames exactes, `aac` 48 kHz stéréo), décode intégralement via `ffmpeg -xerror`, vérifie que la sonie intégrée vaut **`-14,0 ± 0,5 LUFS`** (`TP <= -1,0 dBTP`), et compare 10 frames clés aux captures `StudioPreviewStage` (`stageScale = 1.0`) avec **`SSIM >= 0.995`**.
  2. **Qualification réelle sur les 2 compositions pilotes de production (`a5d280a4` *EP01 BenchLab* 9m19s & `1d522a55` *EP01 ASML* 8m24s) :**
     - Export complet de bout en bout réussi, mesure du débit réel (`fps` effectif à froid et temps de ré-export incrémental `< 35 s` après modification d'un `TextClip`).
  3. **`tests/canvas-osr-render-smoke.mjs` mis à jour (24/24 contrôles verts) :**
     - Rendu `NativeUnified` sous fenêtre Desktop minimisée, pixel vert `#00FF00` vérifié à `t = 1 s`, libération propre du bail OSR et retour au slot vide caché.

### 6.5 Sept anti-priorités à rejeter fermement

1. **Rejeter toute réintroduction de PixiJS (`pixi-studio.bundle.js` / `composition-renderer.js`)**, même présentée comme « temporaire » : c'est une dette morte qui casse le WYSIWYG des projets actuels.
2. **Rejeter toute réintroduction de `packaging/hyperframes-runtime/` et d'un 3e binaire Chromium (`chrome-headless-shell.exe`, ~180 Mo)** alors que Track Content possède déjà WebView2 + `CanvasRenderer` (`cef_osr`) + Edge système isolé.
3. **Rejeter l'écriture d'un moteur de rendu texte / SVG / layout custom en Rust pur (`wgpu` / `tiny-skia` / `cosmic-text`)** : il est impossible de reproduire à l'identique en Rust le layout CSS Flexbox/Grid, `paint-order: stroke fill`, les filtres SVG et GSAP 3.14.2 de WebView2 — ce serait recréer le piège de divergence de PixiJS en pire.
4. **Rejeter le rendu 100 % navigateur image par image des plans B-roll longs** (ne jamais décoder ni seeker un rush 4K de 20 minutes dans une balise `<video>` Chromium pour l'export final).
5. **Rejeter les captures `Page.captureScreenshot` PNG base64** dans toute boucle vidéo d'export long-format.
6. **Rejeter le maintien d'un sélecteur de moteur de rendu dans l'UI ou pour les agents** : le choix `Class A` / `Class B` / `Class C` est une optimisation interne déterministe du compilateur de spans, jamais une charge mentale pour l'utilisateur.
7. **Rejeter définitivement tout test de parité à base de `include_str!(...).contains(...)`** : un moteur vidéo ne se qualifie que sur des pixels décodés (`SSIM`), des sondes `ffprobe` et des mesures `ebur128` réelles.
