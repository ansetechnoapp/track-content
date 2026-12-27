# Spécification d'implémentation — Lot M4 : Superpouvoirs Studio (Audio-Réactivité sur `peak_profile.rs`, Caméra 2.5D virtuelle & Contrats Agent-First)

> **Destinataire :** Agent d'implémentation local.
> **Objectif :** Finaliser l'atelier **Motion & Vector** (`Vues du Studio → Timeline`) avec 3 capacités avancées qui s'appuient à 100 % sur le modèle `Composition` natif (aucune rupture de schéma SQLite, parité complète entre aperçu UI v2, `egui`, PixiJS et export MP4 HyperFrames) :
> 1. **Liaisons Audio-Réactives (`studio.composition.bake_audio_reactive`) :** lit le profil de crêtes réelles d'un `AudioClip` via `crate::editing_studio::peak_profile::load_or_build`, applique seuil + lissage exponentiel (EMA) + amplitude, et génère en 1 transaction atomique des `CompositionKeyframe` éditables dans le Dope Sheet / Graph Editor (pour `ScaleX`, `ScaleY`, `ScaleXY`, `PositionX`, `PositionY`, `RotationDegrees` ou `Opacity`).
> 2. **Caméra 2.5D virtuelle & Parallaxe (`studio.composition.apply_camera_25d` + aperçu live 60 fps) :** permet d'attribuer une profondeur Z (`-1.0` arrière-plan .. `0.0` plan principal .. `+1.0` avant-plan) par piste, de prévisualiser le mouvement caméra 2.5D en temps réel sur le lecteur (`liveCamera25d`), puis de cuire (bake) en 1 transaction atomique des clés `CubicBezier` parallaxes sur tous les calques actifs.
> 3. **Contrats JSON Agent-First (`motion-scene-patch.v1`) :** schéma JSON versionné (`schemas/motion-scene-patch.v1.schema.json`), 2 RPC atomiques (`export_motion_scene_json` / `apply_motion_scene_json`), mise à jour de `agent_cli/editing_studio/motion_studio.rs::capabilities()` et panneau dédié dans le 3e onglet de l'inspecteur droit (`Superpouvoirs`).
> **Rapport obligatoire à générer en fin de tâche :** `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M4-REPORT.md`

---

## 0. Inventaire exact des fichiers à créer / modifier

### Nouveaux fichiers à créer
1. `native/track-content-desktop/schemas/motion-scene-patch.v1.schema.json` *(schéma JSON officiel du contrat Agent-First `motion-scene-patch.v1`)*
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/motionSuperpowersHelpers.ts` *(fonctions pures : calcul parallaxe 2.5D live `applyCamera25dTransform`, préréglages caméra 2.5D, validation légère JSON patch côté UI)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionSuperpowersCard.svelte` *(panneau unifié Audio-Réactivité, Caméra 2.5D virtuelle + Parallaxe par piste, et Export/Import JSON Agent-First)*

### Fichiers Rust existants à modifier
1. `native/track-content-desktop/src/ui_bridge/studio_motion_ops.rs` *(4 nouveaux RPC atomiques `bake_audio_reactive`, `apply_camera_25d`, `export_motion_scene_json`, `apply_motion_scene_json` + fonctions pures `apply_*` + **5 nouveaux tests unitaires en mémoire pure** → total **20 tests**)*
2. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` *(router les 4 nouvelles méthodes `studio.composition.*`)*
3. `native/track-content-desktop/src/agent_cli/editing_studio/motion_studio.rs` *(enrichir `capabilities()` avec les contrats M2–M4 : `motion-scene-patch.v1`, `bake_audio_reactive`, `apply_camera_25d`, `import_svg_graphic`, `combine_graphics`)*
4. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter `motionSuperpowersHelpers.ts`, `MotionSuperpowersCard.svelte` et `schemas/motion-scene-patch.v1.schema.json` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

### Fichiers UI v2 existants à modifier
1. `native/track-content-desktop/resources/ui-v2/src/lib/motionWorkspace.svelte.ts` *(élargir `MotionInspectorTab` à `'design' | 'layers' | 'superpowers'`, ajouter état `liveCamera25d` + `trackDepthZ` + 4 actions RPC `bakeAudioReactive`, `applyCamera25d`, `exportMotionSceneJson`, `applyMotionSceneJson`)*
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionRightInspector.svelte` *(ajouter le 3e onglet **`Studio+`** (`'superpowers'`) rendant `<MotionSuperpowersCard />`)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(ajouter prop optionnel `liveCamera25d` et appliquer `applyCamera25dTransform(...)` dans `layerTransformStyle` et `overlayKeyframeStyle` ; **rester strictement ≤ 44 Ko**)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` *(passer `liveCamera25d={motionWorkspace.liveCamera25d}` à `<StudioPreviewStage>`)*
5. `native/track-content-desktop/resources/ui-v2/src/styles/studio-motion-workspace.css` *(styles compacts pour les sliders Z, boutons presets caméra 2.5D et éditeur JSON Agent-First)*

### Garde-fous stricts
* **Zéro dépendance Cargo nouvelle** (ne pas toucher à `Cargo.toml`).
* **Budget de modularité strict :** **0 fichier UI v2 > 45 Ko** (`46 080` octets) et **0 fichier `.rs` > 200 Ko** (`204 800` octets). Ne PAS modifier `studio.svelte.ts`.
* **Svelte 5 Runes :** toujours envelopper dans `$state.snapshot(...)` avant tout `structuredClone(...)`.
* **Sécurité & intégrité :** respecter le verrouillage des pistes (`track.locked`) sur les 4 nouveaux RPC, valider chaque `VectorRigSpec` (`validate_vector_rig`), chaque `CompositionClipMask` (`mask.validate()`), et appeler `comp.validate()` en fin de mutation.

---

## 1. Backend Rust (`src/ui_bridge/studio_motion_ops.rs` + `studio_dispatch.rs`)

### 1.1 Audio-Réactivité sur `peak_profile.rs` (`studio.composition.bake_audio_reactive`)
* **Paramètres RPC :**
  `{ projectId, compositionId, targetClipId, audioClipId, property: "ScaleXY" | "ScaleX" | "ScaleY" | "PositionX" | "PositionY" | "RotationDegrees" | "Opacity", baseValue?: number, amplitude?: number, threshold?: number, smoothing?: number, stepFrames?: number, replaceExisting?: boolean }`
* **Structure & fonction pure testable en mémoire :**
  ```rust
  pub(crate) struct AudioReactiveBakeOptions {
      pub property: String,
      pub base_value: Option<f64>,
      pub amplitude: f64,
      pub threshold: f64,
      pub smoothing: f64,
      pub step_frames: u32,
      pub replace_existing: bool,
  }

  pub(crate) fn apply_bake_audio_reactive(
      comp: &mut Composition,
      target_clip_id: &str,
      audio_clip_id: &str,
      profile: &crate::editing_studio::peak_profile::PeakProfile,
      opts: &AudioReactiveBakeOptions,
  ) -> Result<usize, String>
  ```
* **Algorithme exact :**
  1. Vérifier que `target_clip_id` existe (clip visuel ou `transform_group`) et qu'aucune piste cible/membre n'est verrouillée (`track.locked`). Résoudre `(target_start_us, target_duration_us)`.
  2. Trouver `audio_clip` dans `comp.audio_clips` (`clip_id == audio_clip_id`). Retourner `Err("Clip audio introuvable dans cette composition.")` s'il est absent.
  3. Résoudre les propriétés cibles : si `opts.property.eq_ignore_ascii_case("scalexy") || opts.property.eq_ignore_ascii_case("scale_xy")` → `vec![AnimationProperty::ScaleX, AnimationProperty::ScaleY]` ; sinon `vec![parse_animation_property(&opts.property)?]`.
  4. Clamper `threshold` dans `0.0..=0.95`, `smoothing` dans `0.0..=0.95`, `step_frames` dans `1..=30`.
  5. Si `opts.replace_existing` est vrai : supprimer les clés existantes sur `(target_clip_id, prop)` pour chacune des propriétés cibles.
  6. Calculer `max_frame = max_keyframe_frame(comp, target_duration_us)` et borner le nombre total d'échantillons à `600` (augmenter automatiquement `eff_step = step_frames.max(((max_frame / 600) + 1) as u32)` afin de ne jamais saturer SQLite sur les longs clips).
  7. Pour `frame` de `0` à `max_frame` par pas de `eff_step` (en incluant la dernière frame `max_frame`) :
     * `comp_t_us = target_start_us + frame_to_us(comp, frame)`.
     * `window_us = frame_to_us(comp, eff_step).max(10_000)`.
     * Si `comp_t_us >= audio_clip.start_us && comp_t_us < audio_clip.start_us + audio_clip.duration_us` :
       * `media_start_us = audio_clip.source_in_us + (comp_t_us - audio_clip.start_us)`.
       * `raw_peak = f64::from(profile.max_in_range(media_start_us, media_start_us + window_us).unwrap_or(0.0)) * f64::from(audio_clip.gain.max(0.0))`.
     * Sinon `raw_peak = 0.0`.
     * `gated = if raw_peak <= threshold { 0.0 } else { ((raw_peak - threshold) / (1.0 - threshold).max(0.05)).clamp(0.0, 1.5) }`.
     * Lissage EMA : `smoothed = smoothed * smoothing + gated * (1.0 - smoothing)`.
     * Pour chaque `prop` cible :
       * `base = opts.base_value.unwrap_or_else(|| prop.default_value())`.
       * `raw_val = base + smoothed * opts.amplitude`.
       * Clamper selon `prop` (`Opacity` dans `0.0..=1.0`, `ScaleX`/`ScaleY` dans `0.05..=20.0`, `PositionX` dans `[-w*4, w*4]`, `PositionY` dans `[-h*4, h*4]`, `RotationDegrees` dans `[-3600, 3600]`), arrondir à 3 décimales (`(val * 1000.0).round() / 1000.0`).
       * Upsert dans `comp.keyframes` avec `KeyframeInterpolation::Linear`.
  8. Appeler `comp.validate()?` et retourner `Ok(generated_count)`.
* **Handler RPC `handle_composition_bake_audio_reactive` :**
  * Lit `compositionId`, `targetClipId`, `audioClipId`, et les options.
  * Charge le profil en dehors du verrou ou avant mutation via `StudioStore::open()` (ou dans `mutate_composition` en résolvant l'`asset` correspondant à `audio_clip.asset_id` puis `peak_profile::load_or_build(Path::new(&asset.path), asset.duration_us)`).
  * Retourne `response` avec `response["generatedKeyframesCount"] = json!(count)`.

### 1.2 Caméra 2.5D virtuelle (`studio.composition.apply_camera_25d`)
* **Paramètres RPC :**
  `{ projectId, compositionId, startUs: number, durationUs: number, panX: number, panY: number, zoom: number, tiltDeg?: number, easing?: "linear" | "ease" | "ease_out_expo", trackDepths: Record<string, number>, clipIds?: string[] }`
* **Fonction pure testable en mémoire :**
  ```rust
  pub(crate) struct Camera25dOptions {
      pub start_us: i64,
      pub duration_us: i64,
      pub pan_x: f64,
      pub pan_y: f64,
      pub zoom: f64,
      pub tilt_deg: f64,
      pub easing: String,
      pub track_depths: std::collections::HashMap<String, f64>,
      pub clip_ids: Option<Vec<String>>,
  }

  pub(crate) fn apply_camera_25d(
      comp: &mut Composition,
      opts: &Camera25dOptions,
  ) -> Result<usize, String>
  ```
* **Algorithme exact :**
  1. Clamper `duration_us` dans `100_000..=120_000_000`, `zoom` dans `0.5..=2.5`, `pan_x`/`pan_y` dans `-1200.0..=1200.0`, `tilt_deg` dans `-35.0..=35.0`.
  2. Collecter tous les clips visuels (`video_clips`, `image_clips`, `text_clips`, `graphic_clips`, `quiz_clips`) non verrouillés (`!track.locked`), filtrés par `opts.clip_ids` si fourni, qui recouvrent l'intervalle `[opts.start_us, opts.start_us + opts.duration_us]`. Retourner `Err("Aucun calque visuel déverrouillé actif sur cette plage pour la caméra 2.5D.")` si vide.
  3. Choisir l'interpolation d'entrée :
     * `"linear"` → `KeyframeInterpolation::Linear`
     * `"ease_out_expo"` → `KeyframeInterpolation::CubicBezier { x1: 0.16, y1: 1.0, x2: 0.3, y2: 1.0 }`
     * défaut `"ease"` → `KeyframeInterpolation::CubicBezier { x1: 0.42, y1: 0.0, x2: 0.58, y2: 1.0 }`
  4. Pour chaque clip `(clip_id, track_id, clip_start_us, clip_duration_us)` :
     * `depth = opts.track_depths.get(&track_id).copied().unwrap_or(0.0).clamp(-1.0, 1.0)`.
     * `parallax_factor = 1.0 + depth * 0.65` (arrière-plan `-1.0` bouge à `0.35×`, plan principal `0.0` à `1.0×`, avant-plan `+1.0` à `1.65×`).
     * `zoom_factor = opts.zoom.powf(1.0 + depth * 0.35).clamp(0.25, 4.0)`.
     * `f_start = us_to_frame(comp, (opts.start_us - clip_start_us).max(0)).min(max_keyframe_frame(comp, clip_duration_us))`.
     * `f_end = us_to_frame(comp, (opts.start_us + opts.duration_us - clip_start_us).max(0)).min(max_keyframe_frame(comp, clip_duration_us))`.
     * Si `f_end <= f_start`, ignorer ce clip.
     * Évaluer les valeurs courantes à `f_start` (`evaluate_property`) pour `PositionX`, `PositionY`, `ScaleX`, `ScaleY`, `RotationDegrees` et poser la clé de départ à `f_start` (avec `interp`) puis la clé d'arrivée à `f_end` (`KeyframeInterpolation::Linear`) :
       * `end_px = start_px + opts.pan_x * parallax_factor`
       * `end_py = start_py + opts.pan_y * parallax_factor`
       * `end_sx = (start_sx * zoom_factor).clamp(0.05, 20.0)`
       * `end_sy = (start_sy * zoom_factor).clamp(0.05, 20.0)`
       * Si `opts.tilt_deg.abs() > 0.001` : `end_rot = start_rot + opts.tilt_deg * (1.0 + depth * 0.25)`.
  5. Appeler `comp.validate()?` et retourner `Ok(affected_clips)`.
* **Handler RPC `handle_composition_apply_camera_25d` :** retourne `response` avec `response["affectedClips"] = json!(count)`.

### 1.3 Contrats JSON Agent-First (`export_motion_scene_json` & `apply_motion_scene_json`)
* **Schéma `native/track-content-desktop/schemas/motion-scene-patch.v1.schema.json` :**
  * `schema_version`: `"motion-scene-patch.v1"`
  * `composition_meta` (optionnel en import, présent en export) : `{ composition_id, name, width, height, fps_num, fps_den }`
  * `graphics`: tableau d'opérations upsert `GraphicClip` (`{ clip_id?, track_id?, start_us, duration_us, label, color_hex, x_percent, y_percent, box_style }`)
  * `masks`: map `{ [clip_id]: CompositionClipMask | null }`
  * `transform_groups`: tableau `{ group_id?, name, member_clip_ids }`
  * `keyframes`: tableau `{ clip_id, remove?: [{ property, frame }], upsert?: [{ property, frame, value, interpolation, x1?, y1?, x2?, y2? }] }`
* **Fonctions pures dans `studio_motion_ops.rs` :**
  * `pub(crate) fn build_motion_scene_json(comp: &Composition) -> Value` : sérialise la scène Motion & Vector courante au format `motion-scene-patch.v1` (sans rien modifier).
  * `pub(crate) fn apply_motion_scene_json(comp: &mut Composition, patch: &Value) -> Result<Value, String>` :
    1. Vérifier `patch.get("schema_version").and_then(Value::as_str) == Some("motion-scene-patch.v1")`.
    2. Appliquer `graphics` (si `clip_id` existe déjà dans `comp.graphic_clips`, appeler `apply_update_graphic`; sinon créer via `apply_add_graphic` avec validation `validate_vector_rig` si présent).
    3. Appliquer `masks` via `apply_set_clip_mask`.
    4. Appliquer `transform_groups` via `apply_upsert_transform_group`.
    5. Appliquer `keyframes` via `apply_batch_update_keyframes`.
    6. Appeler `comp.validate()?` et retourner un résumé `{ graphicsApplied, masksApplied, groupsApplied, keyframesBatchesApplied }`.
* **Handlers RPC :**
  * `handle_composition_export_motion_scene_json(project_id, params)` (lecture seule via `StudioStore::open()`, retourne `{ scene: Value }`).
  * `handle_composition_apply_motion_scene_json(project_id, params)` (via `mutate_composition`, accepte `patch` en objet JSON ou chaîne JSON parsée, retourne `response` avec `response["appliedSummary"]`).

### 1.4 Routage, CLI & Tests Rust
* **`src/ui_bridge/handlers/studio_dispatch.rs` :** ajouter les 4 routes :
  * `"studio.composition.bake_audio_reactive"`
  * `"studio.composition.apply_camera_25d"`
  * `"studio.composition.export_motion_scene_json"`
  * `"studio.composition.apply_motion_scene_json"`
* **`src/agent_cli/editing_studio/motion_studio.rs` :** dans `capabilities()`, ajouter une clé `"motion_workspace_v2"` décrivant les RPC interactifs & contrats JSON (`motion-scene-patch.v1`, `import_svg_graphic`, `combine_graphics`, `bake_audio_reactive`, `apply_camera_25d`).
* **`studio_motion_ops.rs` :** ajouter **5 nouveaux tests unitaires en mémoire pure** (portant le total à **20 tests**) :
  1. `bake_audio_reactive_generates_smoothed_clamped_keyframes_from_peak_profile`
  2. `bake_audio_reactive_supports_scale_xy_and_rejects_locked_track`
  3. `apply_camera_25d_generates_parallax_keyframes_proportional_to_depth`
  4. `export_and_apply_motion_scene_json_roundtrips_vectors_masks_groups_and_keyframes`
  5. `apply_motion_scene_json_rejects_invalid_schema_or_locked_track`

---

## 2. Frontend UI v2 (`motionSuperpowersHelpers.ts`, `MotionSuperpowersCard.svelte`, `motionWorkspace.svelte.ts`, `MotionRightInspector.svelte`, `StudioPreviewStage.svelte`)

### 2.1 `motionSuperpowersHelpers.ts` (fonctions pures)
1. Types exportés :
   ```ts
   export interface LiveCamera25dPreview {
     enabled: boolean;
     panX: number;
     panY: number;
     zoom: number;
     tiltDeg: number;
     trackDepths: Record<string, number>;
   }
   ```
2. `CAMERA_25D_PRESETS` : 4 préréglages prêts à l'emploi (`dolly_in`: zoom 1.18, `pan_right`: panX -120 / zoom 1.08, `tilt_reveal`: panY -80 / tiltDeg 2.5 / zoom 1.1, `parallax_subtle`: panX -60 / zoom 1.06).
3. `applyCamera25dTransform(base: { posX: number; posY: number; scaleX: number; scaleY: number; rotationDeg: number }, trackId: string, cam: LiveCamera25dPreview | null)` :
   * Si `!cam || !cam.enabled`, retourne `base` inchangé.
   * Sinon applique exactement la même formule que Rust (`depth`, `parallax = 1 + depth * 0.65`, `zoomFactor = Math.pow(cam.zoom, 1 + depth * 0.35)`, `rot = base.rotationDeg + cam.tiltDeg * (1 + depth * 0.25)`).
4. `parseAndCheckMotionScenePatch(rawText: string): { ok: true; patch: Record<string, unknown> } | { ok: false; error: string }` : parse JSON et vérifie `schema_version === 'motion-scene-patch.v1'`.

### 2.2 `motionWorkspace.svelte.ts`
* Élargir `MotionInspectorTab` à `'design' | 'layers' | 'superpowers'`.
* Ajouter `$state` :
  * `liveCamera25d = $state<LiveCamera25dPreview | null>(null);`
  * `trackDepthZ = $state<Record<string, number>>({});`
  * (réinitialiser les deux dans `syncCompositionContext`).
* Ajouter 4 méthodes RPC :
  * `bakeAudioReactive(opts)` → `studio.mutate('studio.composition.bake_audio_reactive', opts)`
  * `applyCamera25d(opts)` → `studio.mutate('studio.composition.apply_camera_25d', opts)` (et remet `this.liveCamera25d = null` après commit)
  * `exportMotionSceneJson()` → appel `bridge.call('studio.composition.export_motion_scene_json', { projectId: studio.data?.projectId, compositionId: studio.activeComp?.composition_id })`
  * `applyMotionSceneJson(patch)` → `studio.mutate('studio.composition.apply_motion_scene_json', { patch })`

### 2.3 `MotionSuperpowersCard.svelte` & `MotionRightInspector.svelte`
* Dans `MotionRightInspector.svelte` : ajouter un 3e bouton d'onglet **`Studio+`** (`motionWorkspace.rightInspectorTab === 'superpowers'`) qui affiche `<MotionSuperpowersCard />`.
* Dans `MotionSuperpowersCard.svelte` (3 sections `.motion-card` propres) :
  1. **Audio-Réactivité (`peak_profile`) :**
     * Affiche la cible active (`motionWorkspace.selectedGroupId` ou `studio.selectedClip?.label`).
     * Sélecteur de clip audio (`comp.audio_clips`), sélecteur de propriété (`ScaleXY`, `ScaleX`, `ScaleY`, `PositionY`, `PositionX`, `RotationDegrees`, `Opacity`), champs `Amplitude`, `Seuil` (`0..0.95`), `Lissage` (`0..0.95`), `Pas (img)` (`1..30`) + bouton **`Générer les clés audio-réactives`** (affiche un toast de confirmation avec le nombre de clés générées).
  2. **Caméra 2.5D virtuelle & Parallaxe :**
     * 4 boutons de préréglages (`Dolly In`, `Travelling →`, `Élévation`, `Parallaxe`).
     * Sliders `Pan X`, `Pan Y`, `Zoom`, `Inclinaison °`, `Durée (s)`, sélecteur `Easing`, toggle **`Aperçu 2.5D en direct`** (pilote `motionWorkspace.liveCamera25d`).
     * Liste compacte des pistes visuelles avec slider individuel **Profondeur Z (`-1.0` fond .. `+1.0` avant)** (`motionWorkspace.trackDepthZ[track.track_id]`).
     * Boutons **`Appliquer Caméra 2.5D`** et **`Réinitialiser`** (avec nettoyage `liveCamera25d = null` dans `onDestroy`).
  3. **Co-édition JSON Agent-First (`motion-scene-patch.v1`) :**
     * Bouton **`Exporter JSON scène`** (remplit le `<textarea>` et copie dans le presse-papiers si disponible).
     * `<textarea class="motion-json-area">` + bouton **`Appliquer patch JSON`** (valide via `parseAndCheckMotionScenePatch` puis appelle `applyMotionSceneJson`).

### 2.4 `StudioPreviewStage.svelte` & `StudioMotionWorkspace.svelte`
* Dans `StudioPreviewStage.svelte` *(rester strictement ≤ 44 Ko)* :
  * Importer `applyCamera25dTransform` et `type LiveCamera25dPreview` depuis `./motion-workspace/motionSuperpowersHelpers`.
  * Ajouter prop `liveCamera25d?: LiveCamera25dPreview | null` (défaut `null`).
  * Dans `layerTransformStyle` et `overlayKeyframeStyle`, envelopper `eff` avec `const cam = liveCamera25d?.enabled ? applyCamera25dTransform(eff, trackId, liveCamera25d) : eff;` et lire `cam.posX / posY / scaleX / scaleY / rotationDeg`.
* Dans `StudioMotionWorkspace.svelte` : passer `liveCamera25d={motionWorkspace.liveCamera25d}` à `<StudioPreviewStage>`.

---

## 3. Validations séquentielles obligatoires (TOUTES à code retour 0)

Exécuter **séquentiellement** (une par une) et consigner tous les résultats exacts (codes retour, compteurs de tests, tailles exactes des fichiers clés dont `StudioPreviewStage.svelte` et `studio_motion_ops.rs`) dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M4-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **BLOQUANT : code 0 (`0 errors`)**.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **BLOQUANT : code 0**, `dist/index.html` régénéré.
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` → **BLOQUANT : code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **BLOQUANT : code 0 (0 warning)**.
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` → **BLOQUANT : 20 passed, 0 failed**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **BLOQUANT : 3 passed, 0 failed**.
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop motion_studio --jobs 2` → **BLOQUANT : code 0 (0 failed)**.
8. Vérifier les tailles exactes en octets : **0 fichier UI v2 > 46 080 octets** et **0 fichier `.rs` > 204 800 octets**.
