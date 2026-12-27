# LOT-EXP-4.1-SPEC — Stabilisation Chirurgicale `NativeUnified` (WYSIWYG, Encodage, Cache & Micro-Fixes `cloud_stt`)

- **Plan parent :** `docs/native-export-unified/MASTER-PLAN.md`
- **Base vérifiée :** `main @ a8faf76a` (sur socle `NativeUnified` `351c0e5d` + `cloud_stt` `b8b1ecb3`)
- **Taille estimée :** S/M (10 correctifs chirurgicaux, aucune réarchitecture)
- **Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/native-export-unified/LOT-EXP-4.1-REPORT.md`

---

## 0. Règles Absolues d'Exécution (Code-Only First → Passe Unique & Isolation Git)

1. **PHASE A (100 % CODE-ONLY D'ABORD) :** écrire intégralement les **10 correctifs** ci-dessous et leurs tests unitaires / E2E **avant** de lancer `pnpm`, `cargo`, `clippy`, `test`, `build`, `Invoke-MaintenanceGate.ps1` ou `node --test`.
2. **PHASE B (PASSE UNIQUE FINALE à 100 % CPU) :** dérouler la Section 4 dans l'ordre exact, corriger d'un bloc les éventuels écarts, rédiger `LOT-EXP-4.1-REPORT.md` et commiter proprement.
3. **ISOLATION GIT IMPÉRATIVE (`asset_vault` / `LOT-FREE2`) :** l'arbre de travail peut contenir des fichiers non committés du chantier parallèle `LOT-FREE2` (`asset_vault/`, `studio_vault.rs`, `vault.rs`, `StudioVaultPanel.svelte`, `studioVault.svelte.ts`, `studio-vault-request.v1.schema.json`, `StudioCatalogBrowser.svelte`, `catalog.rs`, `catalog_sources.rs`). **NE PAS les modifier et NE PAS les inclure dans le commit `LOT-EXP-4.1`** (indexer uniquement les chemins de ce lot + `dist/` reconstruit proprement si nécessaire, ou vérifier sur un commit isolé).
4. **ANTI-PRIORITÉ EXPLICITE :** ne **pas** toucher dans ce lot à l'optimisation `ClassC` des `stage_camera` immobiles / JPEG temporaires `osr_composite.rs` (réservée à un lot `EXP-5` ultérieur).
5. **PLAFOND `native_export/mod.rs` :** `mod.rs` pèse déjà **24 534 o** ; toute nouvelle logique Rust doit aller dans `span_compiler.rs`, `span_job.rs`, `base_filters.rs`, `media_facts.rs`, `audio_master.rs`, `code_artifacts_scanner.rs` ou un petit helper dédié (ne pas dépasser `24 576 o` sur `mod.rs`).

---

## 1. Les 4 Correctifs WYSIWYG Haute Gravité

### Correctif #1 — `StageActionKind::LeanIn` persistant après `end_us`
- **Fichier :** `native/track-content-desktop/src/editing_studio/native_export/span_compiler.rs` (l. 305-315)
- **Bug vérifié :** dans `stageEval.ts`, `lean_in` reste maintenu après `endUs` (`playheadUs > endUs ? 1 : rawT`), exactement comme `zoom_push`. Dans `span_compiler.rs:309`, `StageActionKind::LeanIn` est classé dans `(action.start_us..=end).contains(&time_us)`, ce qui fait retomber le plan en FFmpeg nu dès la fin de l'action (saut brutal à l'échelle 1 / rotation 0°).
- **Correction exacte :**
  - Déplacer `StageActionKind::LeanIn` dans le bras `StageActionKind::ZoomPush | StageActionKind::LeanIn => time_us >= action.start_us`.
- **Test unitaire (`span_compiler_tests.rs`) :**
  - Ajouter `lean_in_keeps_class_c_after_action_end` : clip de `0..5 s` avec `StageActionKind::LeanIn` sur `0.5..1.5 s` → le segment `1.5..5.0 s` reste `SpanClass::ClassC`.

### Correctif #2 — `TransformGroup` désynchronisé sur les segments suivants
- **Fichiers :**
  - `native/track-content-desktop/src/editing_studio/composition.rs` (struct élément de `Composition.transform_groups`, garder `< 155 000 o`)
  - `native/track-content-desktop/src/editing_studio/native_export/span_job.rs` (l. 120-135)
  - `native/track-content-desktop/resources/ui-v2/src/lib/types.ts`
  - `native/track-content-desktop/resources/ui-v2/src/lib/scene-engine/stageEval.ts` (l. 160-182)
- **Bug vérifié :** `span_job.rs::span_composition` filtre les clips aux seuls clips chevauchant le segment courant ; `stageEval.ts` calcule ensuite `groupStartUs = Math.min(...allStarts)` uniquement sur les membres présents dans la composition réduite, ce qui réinitialise l'horloge du groupe à chaque segment suivant.
- **Correction exacte :**
  1. Sur la struct d'un `TransformGroup` dans `composition.rs`, ajouter :
     ```rust
     #[serde(default, skip_serializing_if = "Option::is_none")]
     pub origin_start_us: Option<i64>,
     ```
     (et `origin_start_us?: number;` sur l'interface correspondante dans `resources/ui-v2/src/lib/types.ts`).
  2. Dans `span_job.rs::span_composition`, lors du clonage des `transform_groups` retenus, renseigner `group.origin_start_us` si `None` en calculant le `min(start_us)` de **tous** les `member_clip_ids` présents dans `source` (vidéo, image, texte, graphique, quiz). **Ne pas copier** les clips hors-segment (préserve l'isolation du cache SHA-256).
  3. Dans `stageEval.ts::evaluateEffectiveClipTransform`, lire `group.origin_start_us` en priorité :
     ```ts
     const groupStartUs =
       typeof group.origin_start_us === 'number' && Number.isFinite(group.origin_start_us)
         ? group.origin_start_us
         : allStarts.length > 0
           ? Math.min(...allStarts)
           : 0;
     ```
- **Test unitaire (`span_job_tests.rs`) :**
  - Ajouter `transform_group_preserves_origin_start_us_across_segments` : groupe `{ Clip A (0..2 s), Clip B (3..5 s) }` → sur le segment `3..5 s`, Clip A est absent de `out`, mais `out.transform_groups[0].origin_start_us == Some(0)`.

### Correctif #3 — Alignement WYSIWYG quand un calque DOM s'intercale entre deux médias (`overlaySplitsMedia`)
- **Fichiers :**
  - `native/track-content-desktop/resources/ui-v2/src/lib/scene-engine/gpuFrame.ts`
  - `native/track-content-desktop/resources/ui-v2/src/lib/scene-engine/stageFrame.ts`
  - `native/track-content-desktop/resources/ui-v2/src/lib/scene-engine/stageRuntime.ts`
  - `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewCanvasLayers.svelte`
- **Bug vérifié :** dans `stageFrame.ts:60`, `gpu: frameNeedsGpu(...) && !overlaySplitsMedia(...)` coupe WebGL 2 sur toute la scène dès qu'un texte/overlay s'intercale entre deux médias (ex. fond vidéo étalonné + texte milieu + logo PNG haut). L'aperçu retombe alors sur `gradeSpecToCssFilter` (sans `fade`/`shadows`/`highlights`) et sur un flou global CSS pour `feather_px`, alors que l'export applique la LUT 3D exacte en Class B ou le shader en Class C.
- **Correction exacte (partitionnement par bandes Z contiguës de médias) :**
  1. Dans `gpuFrame.ts` & `stageFrame.ts`, remplacer le drapeau global unique `gpu: boolean` + `canvasZ: number` par une liste **`mediaPasses: MediaRenderPass[]`** (généralement 1 seule passe dans 98 % des frames, 2 passes lorsqu'un overlay DOM s'intercale entre des médias) :
     - Partitionner `media` (déjà trié du fond vers l'avant par `zIndex`) en sous-groupes contigus chaque fois qu'un nœud non-`decor` de `nodes` a un `zIndex` strictement compris entre le `zIndex` d'un média et celui du média suivant.
     - Pour chaque passe `{ id, media, gpu, canvasZ, canvasBlendMode }`, calculer indépendamment `gpu = frameNeedsGpu(comp, pass.media, timeUs, options.maskOverride)` et `canvasZ = gpuCanvasZIndex(comp, pass.media, timeUs)`.
  2. Dans `PreviewCanvasLayers.svelte` et `stageRuntime.ts` :
     - Rendre un `<canvas>` WebGL 2 par passe ayant `pass.gpu === true` (avec son propre `WebGL2Compositor` recyclé par index de passe et `z-index: {pass.canvasZ}`), et ne masquer (`opacity: 0`) que les `<video>`/`<img>` appartenant à une passe `gpu === true`.
     - Conséquence : sur `vidéo fond étalonnée + texte milieu + logo PNG haut`, la passe fond tourne en **vrai WebGL 2** sous le texte, et le logo PNG haut reste au-dessus du texte — **100 % WYSIWYG, 0 fallback CSS approximatif**, identique dans WebView2 et dans `tc-osr-stage.html`.

### Correctif #4 — Vidéo portrait tournée (`rotation: ±90°`) étirée 3× en Class A/B
- **Fichiers :**
  - `native/track-content-desktop/src/editing_studio/native_export/span_compiler.rs` (l. 342-356, `compile_span_plan`)
  - `native/track-content-desktop/src/editing_studio/native_export/mod.rs` (appel `compile_span_plan`)
  - `native/track-content-desktop/src/editing_studio/native_export/base_filters.rs` (l. 136-152)
- **Bug vérifié :** `span_compiler.rs::fills_canvas()` lit `asset.width / asset.height` du JSON (ex. `1920×1080` non tourné) sans consulter `MediaFacts` (qui connaît la vraie géométrie tournée `1080×1920`). Il classe donc à tort le clip en `Background::Covered`, puis `base_filters.rs:144` force `(fit_w.max(width), fit_h.max(height))` → étire `608×1080` en `1920×1080` (ratio 3× déformé).
- **Correction exacte :**
  1. Passer `&HashMap<String, MediaFacts>` (ou une struct légère `AssetProbeInfo` contenant `opaque`, `display_size: (u32, u32)`, `exif_rotated: bool`) à `compile_span_plan` et `Compiler`.
  2. Dans `Compiler::fills_canvas()`, résoudre `(width, height)` depuis `MediaFacts` en priorité quand `facts.width > 0 && facts.height > 0`, sinon fallback sur `(asset.width, asset.height)`.
  3. Dans `base_filters.rs:142-155`, durcir la sécurité :
     - Si `covers` est vrai → `(fit_w.max(width), fit_h.max(height))` (recadrage `crop` ensuite, aspect préservé).
     - Si `!covers && *background == Background::Covered` → n'arrondir vers `(width, height)` **que si** `width.abs_diff(fit_w) <= 2 && height.abs_diff(fit_h) <= 2` ; au-delà de 2 px, ne jamais déformer l'image (activer le `pad` centré avec `STAGE_BACKGROUND`).
- **Tests unitaires (`span_compiler_tests.rs` & `base_filters.rs`) :**
  - Vidéo JSON `1920×1080` avec `MediaFacts { width: 1080, height: 1920 }` sur canvas `1920×1080` en `Contain` → `fills_canvas() == false`, `Background::Solid`, filtre `scale=608:1080` + `pad=1920:1080` (jamais `scale=1920:1080`).

---

## 2. Les 3 Correctifs dans `webgl2Compositor.ts` (#5)

- **Fichier :** `native/track-content-desktop/resources/ui-v2/src/lib/studio/webgl2Compositor.ts` (garder `< 22 000 o`)
1. **(5a) Mise à l'échelle `pixelRatio` des filtres CSS dans `filtered()` (l. 295-305) :**
   - Ajouter un helper pur `scaleCssFilterPx(filter: string, ratio: number): string` qui, quand `Math.abs(ratio - 1) > 1e-4`, multiplie par `ratio` chaque longueur `(\d+(?:\.\d+)?)px` présente dans `layer.filter` (ex. `blur(18px)` → `blur(9px)` en `1/2`, `drop-shadow(0 12px 24px ...)` → `drop-shadow(0 6px 12px ...)`).
   - Appeler `ctx.filter = scaleCssFilterPx(layer.filter, ratio)` dans `filtered(layer, width, height, ratio)`.
2. **(5b) Clé de cache texture complète dans `upload()` (l. 308) :**
   - Inclure la taille cible et `mediaRect` dans la clé de version de texture :
     ```ts
     const version = layer.filter
       ? `${layer.version}|${layer.filter}|${width}x${height}|${layer.mediaRect.join(',')}`
       : layer.version;
     ```
   - Garantit qu'un changement `contain ↔ cover` ou `full ↔ 1/2 ↔ 1/4` sur une image filtrée recharge toujours la bonne texture.
3. **(5c) Préservation de `mix-blend-mode` contre le décor (`StageWorld`, fond uni ou fond flou) :**
   - Quand la passe GPU est en bas de pile (premier calque `layers[0]` ayant `blendMode !== 'normal'`) au-dessus d'un décor DOM (`backdrop` / fond uni / fond flou) :
     - Si `layers.length === 1` (cas le plus fréquent : 1 vidéo/image en `screen` ou `multiply` sur un fond `StageWorld`/flou/uni), exposer `canvasBlendMode = layers[0].blendMode` sur la `MediaRenderPass`, poser `mix-blend-mode: {pass.canvasBlendMode}` sur `<canvas>` dans `PreviewCanvasLayers.svelte` et `stageRuntime.ts`, et dessiner cette couche unique en `normal` dans `accum` (pour que Chromium la fusionne réellement contre le décor DOM en une passe, sans double-blending).
     - Si `layers.length > 1` et que seul un fond uni est dessous (sans `StageWorld` ni flou), passer `backdropColorRgba` dans `CompositorFrameState` pour initialiser `accum` avec la couleur du fond avant de fusionner `layers[0]`, au lieu de `clear(0,0,0,0)`.

---

## 3. Les 5 Correctifs de Gravité Moyenne (#6 → #10)

### Correctif #6 — Audio embarqué des `video_clips` coupé par `solo`
- **Fichier :** `native/track-content-desktop/src/editing_studio/native_export/audio_master.rs` (l. 96-101)
- **Correction exacte :** ajouter `|| any_solo` dans `muted` de `embedded` (`video_clips`).
- **Test unitaire (`audio_master_tests.rs`) :** 1 `audio_clip` en `solo: true` + 1 `video_clip` sonore → `collect_sources` ne retourne que l'`audio_clip` solo.

### Correctif #7 — Alignement bit-à-bit du profil H.264 `LiveScene` sur `encoder_probe.rs`
- **Fichier :** `native/track-content-desktop/resources/motion-runtimes/tc-browser-session.mjs` (l. 40-56)
- **Correction exacte :**
  - Aligner `H264_PROFILES` et `encoderArgs` exactement sur `src/editing_studio/native_export/encoder_probe.rs` :
    - `h264_qsv`: `['-pix_fmt', 'nv12', '-profile:v', 'high', '-global_quality', '16', '-look_ahead', '0', '-bf', '0']`
    - `h264_mf`: `['-pix_fmt', 'nv12', '-profile:v', 'high', '-rate_control', 'quality', '-quality', '80', '-bf', '0']`
    - `libx264`: `['-pix_fmt', 'yuv420p', '-preset', 'medium', '-crf', '18', '-profile:v', 'high', '-bf', '0']`
    - `libopenh264`: `['-pix_fmt', 'yuv420p', '-profile:v', 'high', '-b:v', '10M']`
    - Ajouter `-video_track_timescale` aligné sur `track_timescale(fps)` et retirer le `-pix_fmt yuv420p` global qui entrait en conflit avec `nv12` sur QSV/MF.
- **Test contractuel (`tests/native-export-contracts.test.mjs`) :** vérifier que `tc-browser-session.mjs` et `encoder_probe.rs` utilisent les mêmes profils (`global_quality 16`, `nv12` QSV/MF, `high` OpenH264).

### Correctif #8 — Orientation EXIF des photos JPEG respectée (jamais couchées à 90° en Class A/B)
- **Fichiers :** `src/editing_studio/native_export/media_facts.rs`, `span_compiler.rs`, `mod.rs`
- **Correction exacte :**
  - Dans `media_facts.rs`, ajouter `pub fn image_has_exif_rotation(path: &Path) -> bool` utilisant `image::ImageReader::open(path)` → `into_decoder()` → `decoder.orientation()` (`!= image::metadata::Orientation::NoTransforms`).
  - Dans `span_compiler.rs`, dès qu'un `ImageClip` actif possède une rotation EXIF (`image_has_exif_rotation`), le classer automatiquement en **`SpanClass::ClassC`** (où Chromium applique nativement l'orientation EXIF à 100 % à l'identique de l'aperçu WebView2).
- **Test unitaire (`media_facts.rs` & `span_compiler_tests.rs`) :** générer un JPEG minimal en mémoire/temp portant un en-tête EXIF `Orientation = 6` (90° CW), vérifier `image_has_exif_rotation == true` et `SpanClass::ClassC`.

### Correctif #9 — Purge complète des orphelins `.cache/spans` (`.receipt.json`, `.partial.*`, `.lock`)
- **Fichier :** `native/track-content-desktop/src/editing_studio/code_artifacts_scanner.rs` (l. 625-655 & test l. 1950)
- **Correction exacte :**
  - Dans `collect_orphan_spans` :
    - Pour tout fichier de `.cache/spans/` autre que `active.json` et `active.partial.json` :
      - Si le nom est `<key>.mp4`, `<key>.m4a` ou `<key>.receipt.json` et `!active.contains(key)` → collecter comme `ArtifactArea::SpanCache` (`protected: false`).
      - Si le nom est `<key>.partial.<ext>` ou `<key>.lock` et que son `mtime` est plus vieux que `10 minutes` (`STALE_LOCK_AFTER`) → collecter aussi comme `ArtifactArea::SpanCache` (`protected: false`) pour éliminer les résidus de crash.
- **Test unitaire (`code_artifacts_scanner.rs`) :** étendre `only_spans_unused_by_the_last_complete_export_can_be_purged` pour vérifier la collecte de `ancien.mp4`, `ancien.receipt.json` et d'un `crash.partial.mp4` / `stale.lock` périmé, tout en protégeant `utile.mp4`, `utile.receipt.json` et `active.json`.

### Correctif #10 — Couverture E2E réelle `PreviewCanvasLayers.svelte`, plancher CEF `< 320 px` & 2 micro-fixes `cloud_stt`
1. **(10a) Vrai contrôle WebView2 `PreviewCanvasLayers.svelte` dans le Gate de parité (`tests/native-export-parity-e2e.mjs`) :**
   - Ajouter un scénario E2E qui ouvre la vraie UI v2 (`PreviewCanvasLayers.svelte`) sur une composition de test combinant :
     - `overlaySplitsMedia` (vidéo fond étalonnée `teal_orange` + `TextClip` au milieu + image PNG au-dessus),
     - un effet `GaussianBlur` vérifié à qualité `1/2` (`pixelRatio = 0.5`),
     - un média en `blend_mode: "screen"` sur fond coloré.
   - Vérifier que WebGL 2 reste réellement actif (`canvas.stage-webgl-canvas` visible) et que la capture UI v2 correspond au MP4 exporté (`SSIM >= 0.995` et `MAX_COLOR_SHIFT <= 4`).
2. **(10b) Support des largeurs `< 320 px` dans `browser-runtime/src/offscreen_capture.rs` & `resources/motion-runtimes/tc-osr-stage.html` :**
   - Calculer la taille de cellule du marqueur 80 bits dynamiquement : `cell = if width >= 320 { 4 } else if width >= 160 { 2 } else { 1 }` (dans `offscreen_capture.rs::read_marker` et dans la fonction de tracé du marqueur de `tc-osr-stage.html`), et rejeter uniquement `< 80 px`. Ainsi un aperçu portrait basse résolution (`180×320` ou `270×480`) passe toujours en CEF BGRA sans repli silencieux vers Edge.
3. **(10c) Les 2 micro-fixes `cloud_stt` (commit séparé ou clairement documenté dans le rapport) :**
   - `src/editing_studio/cloud_stt/chunker.rs:330-356` :
     - Dans `merge_chunk_segments`, ajouter `const BOUNDARY_JITTER_US: i64 = 150_000;` et tester `start_us < boundary_us + BOUNDARY_JITTER_US` pour ne pas sauter la déduplication sur un jitter Ogg de quelques ms.
     - Construire `head` en filtrant les jetons vides après `normalized_word` tout en mémorisant l'indice original dans `words` (`Vec<(usize, String)>`) : si `repeated > 0`, couper `words` juste après le `repeated`-ième mot normalisé (ainsi `"- bonjour le monde"` déduplique proprement `"bonjour"` malgré le tiret initial).
   - `src/editing_studio/cloud_stt/providers.rs:488` :
     - Remplacer `body.contains("daily free allocation")` par `body.to_ascii_lowercase().contains("daily free allocation")`.
   - Ajouter 3 tests unitaires dans `src/editing_studio/cloud_stt/tests.rs` couvrant le tiret/guillemet initial, le jitter Ogg `+40 ms` et la casse `"Daily Free Allocation"`.

---

## 4. Passe Unique de Validation Finale (Phase B — Ordre Strict à 100 % CPU)

**Prérequis :** fermer toute instance de `track-content-desktop.exe`.

1. **Contrôle statique & isolation :**
   - 0 fichier protégé modifié ; 0 fichier `asset_vault` / `LOT-FREE2` touché ; `0 #[allow(dead_code)]` ; `0 std::process::Command::new` brut ; plafonds de taille respectés (`native_export/mod.rs <= 24 576 o`, `composition.rs < 155 000 o`, `webgl2Compositor.ts < 22 000 o`, `PreviewCanvasLayers.svelte < 24 000 o`).
2. **UI v2 (`pnpm`) :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**.
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → `dist/` et `resources/motion-runtimes/tc-scene-engine.js` régénérés.
3. **Rust Clippy, Tests & `browser-runtime` :**
   - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings` → **0 warning**.
   - Reconstruire `browser-runtime` si `offscreen_capture.rs` a été modifié (afin que `runtime/cef/154.0.34/track-content-browser.exe` reflète la cellule dynamique `< 320 px`).
   - Tests ciblés Rust : `native_export`, `code_artifacts_scanner`, `cloud_stt`, `no_unprotected_commands`, `parity_contract_tests`, `schemas`.
   - `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` → **6/6 PASS (`FAIL: 0, WARN: 0`)**.
4. **Builds binaires (`debug` + `release` débridé 100 % CPU) :**
   - `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`
   - Build `release` débridé (`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`, `CARGO_PROFILE_RELEASE_LTO=off`, `CARGO_INCREMENTAL=1`).
5. **Suites Navigateur & E2E :**
   - `node --test native/track-content-desktop/tests/native-export-contracts.test.mjs` → **100 % PASS** (inclut la parité `tc-browser-session.mjs` ↔ `encoder_probe.rs`).
   - `node --test native/track-content-desktop/tests/live-scene-engine-fidelity.test.mjs` → **8/8 PASS**.
   - `pnpm run desktop:e2e` → **100 % PASS**.
   - `node --test native/track-content-desktop/tests/native-export-parity-e2e.mjs` → **100 % PASS** (incluant le nouveau cas WebView2 `PreviewCanvasLayers.svelte` `overlaySplitsMedia` + filtre `1/2` + `blendMode`).
6. **Rapport & Commit propre :**
   - Rédiger `native/track-content-desktop/docs/native-export-unified/LOT-EXP-4.1-REPORT.md` (tableau des 10 correctifs avec preuves de tests, tailles exactes des fichiers, résultats des portes, et confirmation d'isolation totale vis-à-vis de `LOT-FREE2`).
   - Faire un commit propre sur `main` contenant uniquement `LOT-EXP-4.1` (sans jamais embarquer les fichiers `asset_vault` non committés).
