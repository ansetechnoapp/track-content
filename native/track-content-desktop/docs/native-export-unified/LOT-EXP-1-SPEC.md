# LOT-EXP-1-SPEC — Micro-Correctifs `4639846c`, Bascule `NativeUnified`, Assembleur Maître Rust/FFmpeg (`h264_qsv` + `-14 LUFS`) & Overlays RGBA Dédupliqués RLE

- **Plan parent :** `docs/native-export-unified/MASTER-PLAN.md`
- **Mode d'exécution :** **100 % Code-Only** (ne lancer aucun `pnpm` ni `cargo` à la fin de ce lot ; enchaîner directement sur `LOT-EXP-2-SPEC.md`).

---

## 0. Les 3 Micro-Correctifs Post-Audit `4639846c` (Assainissement Immédiat)

1. **Suppression de la boucle 60 Hz dans `resources/ui-v2/src/components/studio/preview/PreviewMotionCraftLiveLayer.svelte` (l. 65) :**
   - Dans le `$effect` qui appelle `motionCraftLive.loadClip(id, localTimeSec)`, lire `localTimeSec` **exclusivement via `untrack(() => localTimeSec)`** et déclencher l'effet uniquement sur changement de `clipId` ou de `studio.activeComp?.revision` (jamais à chaque tick 60 Hz de `playheadUs`).
2. **Complétude des 5 sections skills dans `resources/ui-v2/src/lib/agentControlHandler.ts` (l. 27) :**
   - Remplacer `const SKILL_SECTIONS = ['video_montage', 'text_motion', 'audio'] as const;` par les **5 sections réelles** :
     `const SKILL_SECTIONS = ['video_montage', 'text_motion', 'audio', 'visual_research', 'workflow_delivery'] as const;`
3. **Détection réelle des anciens clips `LiveScene` périmés (`src/editing_studio/motion_craft.rs` — `list_composition_live_scenes`) :**
   - Dans `list_composition_live_scenes`, ne pas exposer uniquement `rec.mp4_dirty` brut (qui vaut `false` par défaut pour les scènes déjà périmées avant l'introduction du drapeau) : marquer `mp4Dirty = true` si `rec.mp4_dirty` est vrai **OU** si le fichier MP4 pointé par l'asset du clip est absent/vide sur disque **OU** si `rec.cache_key.is_empty()` (en réutilisant au maximum le calcul léger sans lancer Edge).

---

## 1. Unification `CompositionRenderEngine::NativeUnified` & Résolution `runtime_paths.rs`

1. **Bascule canonique dans `src/editing_studio/composition.rs:122-130` :**
   - Remplacer les variantes `PixiWebcodecs` / `Hyperframes` par l'unique moteur canonique **`NativeUnified`** (identique à `crates/tc-studio/src/editing_studio/native_motion_scene.rs::RenderEngineKind`), en conservant une désérialisation serde rétrocompatible silencieuse :
     - `"native_unified"`, `"pixi_webcodecs"`, `"pixi"`, `"hyperframes"`, `""` → `CompositionRenderEngine::NativeUnified` ;
     - sérialisation systématique en `"native_unified"`.
   - Mettre à jour tous les `match` sur `CompositionRenderEngine` dans le workspace (notamment `composition_bake.rs`, `composition_render.rs`, `creative_system.rs`, `agent_cli/editing_studio/timeline.rs`, `ui_bridge/studio_data.rs`) pour router 100 % vers le pipeline `NativeUnified`.
2. **Suppression des blocages obsolètes dans `src/editing_studio/workspace/composition_render/limits.rs:48-75` :**
   - Retirer les 3 gardes obsolètes liées à `Hyperframes` (vitesse variable, plafond 48 clips audio) et à `PixiWebcodecs` (`motion_elements` bloqué), tout en conservant strictement les validations de résolution paire (`360..=3840` en final), de FPS (`1..=60`) et de durée.
3. **Correction du chemin `runtime/` en mode dev (`crates/tc-core/src/runtime_paths.rs`) :**
   - Ajouter `pub fn resolve_runtime_dir(distribution_root: &Path) -> Option<PathBuf>` testant dans l'ordre :
     1. `distribution_root.join("runtime")` (installation empaquetée),
     2. `distribution_root.join("native/track-content-desktop/runtime")` (arbre de développement).
   - Mettre à jour `runtime_search_path`, `composition_render.rs` et `composition_bake.rs` pour résoudre `ffmpeg.exe`, `ffprobe.exe` et `node.exe` via `resolve_runtime_dir` (corrigeant le bug `ENOENT` en dev).

---

## 2. Architecture du Module Rust `src/editing_studio/native_export/`

Créer un sous-module propre, modulaire (chaque fichier `< 24 Ko`, 0 `std::process::Command::new` brut, 0 `#[allow(dead_code)]`) :

### 2.1 `src/editing_studio/native_export/encoder_probe.rs`
- Struct `H264EncoderProfile { codec: &'static str, hardware: bool, extra_args: Vec<&'static str>, profile_label: &'static str }`.
- `probe_best_h264_encoder(ffmpeg_exe: &Path) -> H264EncoderProfile` (mis en cache via `OnceLock` par chemin `ffmpeg_exe`) :
  - Teste réellement une micro-frame synthétique `64×64` (`color=c=black:s=64x64:d=0.04` vers `-f null -`) dans l'ordre strict :
    1. **`h264_qsv`** (Intel Quick Sync matériel : `-profile:v high -global_quality 20 -look_ahead 0 -g <fps*2> -bf 0 -pix_fmt nv12` ou `yuv420p` vérifié à la sonde, métadonnées `bt709` / `tv`),
    2. **`h264_mf`** (Media Foundation matériel Windows : `-profile:v high -rate_control quality -quality 80`),
    3. **`libx264`** (si présent : `-preset medium -crf 18 -profile:v high`),
    4. **`libopenh264`** (repli universel : `-b:v 10M`).
  - Alloue toujours **`-threads 0`** (100 % des cœurs logiques).
  - Impose systématiquement les métadonnées colorimétriques uniformes sur tous les spans : `-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv -pix_fmt yuv420p`.

### 2.2 `src/editing_studio/native_export/span_compiler.rs`
- Compile une `Composition` (+ plage optionnelle `[start_us, end_us)`) en `SpanPlan { spans: Vec<ExportSpan>, width, height, fps_num, fps_den, total_frames }`.
- Projette toutes les bornes temporelles (clips vidéo, image, texte, graphique, quiz, `ImageSequencer`, fenêtres `ClipTransition`, `AdjustmentLayerClip`, `StageActionClip`, `StageCamera` / `StageWorld` / `StageLights`) sur des intervalles disjoints alignés sur la grille rationnelle exacte `frame_index * fps_den / fps_num`, puis fusionne les intervalles adjacents de signature identique.
- Classifie chaque `ExportSpan` en 3 classes déterministes :
  - **`SpanClass::ClassA` (Direct / PreBaked) :** 1 seul clip visuel plein cadre (`VideoClip`, `LiveScene` propre ou `ImageClip`) sans overlay, sans transition, sans caméra 2.5D/DoF/Puppet, sans `blend_mode != Normal` et sans grade/masque complexe.
  - **`SpanClass::ClassB` (FFmpeg Base Media + Deduplicated OSR RGBA Overlay) :** 1 plan de fond (`VideoClip` / `ImageClip` / `LiveScene` / fond uni, éventuellement avec cadrage `contain`/`cover`/`blur`/`solid`, variations `flip`/`crop`/`slow_zoom` et/ou étalonnage `ColorGradeSpec` appliqué via LUT 3D `.cube` 33³) surmonté d'overlays DOM/SVG (`TextClip`, sous-titres, `GraphicClip`/`VectorRig`, `QuizClip`, `ImageSequencer`, `StageWorld` vignette/fond statique).
  - **`SpanClass::ClassC` (Full OSR Composite) :** fenêtres de transitions `ClipTransition` entre deux clips, caméra 2.5D / parallaxe / DoF / Puppet multi-plans, `blend_mode != Normal` inter-pistes, masques animés, ou empilement vidéo multi-pistes (câblé en mode complet WebGL 2 + DOM au Lot 2 ; dès le Lot 1, un repli OSR fonctionnel rend déjà ces spans sans crasher).
- **Générateur de LUT 3D `.cube` (`33 × 33 × 33`) exact (`generate_cube_lut_33`) :**
  - Implémente l'équation **strictement isomorphe** aux lignes `47–65` de `VISUAL_FX_WEBGL2_FRAGMENT_SHADER` (`pow(2.0, exposure)`, `(col - 0.5) * (1.0 + contrast) + 0.5`, `temperature * 0.08`, `luma = dot(col, [0.2126, 0.7152, 0.0722])`, `smoothstep` `highlights` / `shadows`, `fade`, mix `intensity`) pour que `ffmpeg -vf lut3d=...` en `Class B` produise une colorimétrie mathématiquement identique au shader WebGL 2 de WebView2.

### 2.3 `src/editing_studio/native_export/audio_master.rs`
- Construit et exécute le mixage audio multipiste complet dans FFmpeg (indépendamment des spans vidéo, pour garantir **0 clic** aux raccords de spans) :
  - Prend en compte : pistes `Voiceover` / `Music` / `Effect`, pistes audio des `VideoClip` non mutés (`source_audio_muted_clip_ids`, pistes mutées/solo, `disabled_clip_ids`), gains de clip et de piste, fondus `fade_in` / `fade_out`, `video_playback_rates` (`atempo` chaîné pour `0.25x..4x`), enveloppes `text_audio.audio`, et ducking musique sous la voix.
  - Exécute une **normalisation 2-passes linéaire `loudnorm=I=-14:TP=-1.0:LRA=11`** (passe 1 mesure JSON `measured_I/TP/LRA/thresh/offset`, passe 2 `linear=true` encodée en **AAC 48 kHz stéréo 192 kbps**). Si la timeline est 100 % silencieuse, génère une piste silencieuse `anullsrc` propre.

### 2.4 `src/editing_studio/native_export/ffmpeg_assembler.rs` & `mod.rs`
- Orchestre l'exécution annulable (`cancel: &AtomicBool`) avec remontée fine de progression (`progress_cb`) vers `RenderController` :
  1. Sonde l'encodeur H.264 optimal via `encoder_probe.rs`.
  2. Compile le `SpanPlan` via `span_compiler.rs`.
  3. Lance en parallèle borné (ou en pipeline) le mix audio maître (`audio_master.rs`) et le rendu des spans :
     - `Class A` → FFmpeg séquentiel (stream-copy uniquement si codec/profil/résolution/fps/bt709 correspondent strictement au profil maître, sinon transcodage matériel `h264_qsv` CFR BT.709).
     - `Class B` → demande au worker `tc-osr-overlay-worker.mjs` les frames RGBA transparentes **dédupliquées RLE** (`{ startFrame, durationFrames, pngPath }` en Lot 1, remplacé par pipe binaire BGRA en Lot 3) puis FFmpeg compose le fond vidéo (`scale`/`pad`/`blur`/`lut3d`) + les overlays RGBA et encode en profil maître uniforme.
     - `Class C` → rendu composite via le worker OSR (complété par `WebGL2Compositor` en Lot 2).
  4. Assemble tous les spans via `ffmpeg -f concat -safe 0 -i spans.txt -i master_audio.m4a -c:v copy -c:a copy -movflags +faststart output.mp4`.
  5. Valide la sortie avec `ffprobe` (flux vidéo H.264 + durée + résolution) et remonte les erreurs explicites.
- Branche `execute_native_unified_render` dans `src/editing_studio/workspace/composition_render.rs::supervise_render` et `src/editing_studio/composition_bake.rs` (remplaçant le lancement mort de `tools/studio-composition-render.mjs`).

---

## 3. Noyau Partagé `scene-engine/` & Worker Overlays RGBA Dédupliqués RLE

1. Créer `resources/ui-v2/src/lib/scene-engine/` (TypeScript pur, **0 rune Svelte**, compilé aussi en bundle autonome `resources/motion-runtimes/tc-scene-engine.js` via `vite.config.ts` lors de `pnpm build`) :
   - `stageEval.ts` (< 16 Ko) : évaluateur unique des keyframes (`PositionX/Y`, `ScaleX/Y`, `Rotation`, `Opacity`, `CubicBezier`), `transform_groups`, variations (`slow_zoom` = `+8 %` partout), `StageCamera` 2.5D, `CharacterBodyRig` Puppet et détecteur statique d'invariance d'état d'overlay (`overlaySignatureAtFrame`) pour la déduplication RLE.
   - `domOverlayMarkup.ts` (< 20 Ko) : génération déterministe HTML/SVG à **coordonnées natives `comp.width × comp.height`** pour `TextClip` (`treatments` complets + `paint-order: stroke fill` + animations mot-à-mot `text_audio.animations`), `GraphicClip` (`VectorRig`), `StageWorld` / `StageLights`.
2. Créer `resources/motion-runtimes/tc-osr-overlay-worker.mjs` (< 16 Ko) :
   - Charge `tc-scene-engine.js` dans une page transparente `comp.width × comp.height` (Edge `--guest` isolé ou `CanvasRenderer` CEF OSR), **ne charge aucune balise `<video>`**, et pour chaque span `Class B` ne rasterise **qu'une seule image RGBA par palier statique RLE** (ex. 1 frame pour un sous-titre fixe de 3 s).
3. Ajouter dans `src/editing_studio/native_export/` au moins **8 tests unitaires hors-ligne** couvrant : alias serde legacy `CompositionRenderEngine`, `resolve_runtime_dir`, découpage `SpanCompiler` (`Class A/B/C`), LUT `.cube` 33³ (identité + exposure/contrast/temperature/highlights/shadows/fade), construction du graphe audio `-14 LUFS` / ducking / `atempo`, et vérification d'uniformité des arguments FFmpeg BT.709.
