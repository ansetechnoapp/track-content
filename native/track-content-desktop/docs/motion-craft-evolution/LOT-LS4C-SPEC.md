# LOT-LS4C-SPEC — Cuisson Asynchrone Commune (UI + Agent), Vraie Planche Contact Décodée, Recalibrage Rétention & Matrice Agent (Clôture LS4)

- **Date :** 2026-12-24
- **Plan parent :** `native/track-content-desktop/docs/motion-craft-evolution/MASTER-PLAN.md`
- **Base Git vérifiée :** `main` @ `9ade0fcb` (`LS4-A`, `LS4-A.1` Edge 0 fuite, `LS4-B` recettes SSOT dans `Composition`, pilote `00000020` restauré rév. 188).
- **Taille estimée :** M (7 fichiers Rust + 1 doc agent `memory/agents/12-echelle-creative-agents.md`, **0 modification UI v2** -> 0 risque sur le plafond 45 Ko de `motionCraftLive.svelte.ts`).
- **Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/motion-craft-evolution/LOT-LS4C-REPORT.md`

---

## 0. Garde-fous Absolus & Fichiers Protégés

### 0.1 Fichiers STRICTEMENT INTERDITS à la modification (0 octet)
- **Socle & CI (y compris fichiers actifs de la session parallèle) :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `.github/workflows/ci.yml`, `src/storage/mod.rs`, `scripts/bridge-watch.ps1`, `tools/ui-v2-capture*`, `tests/ui-v2-screens.e2e.mjs`.
- **UI v2 (0 fichier Svelte/TS/HTML touché dans LS4-C) :** `resources/ui-v2/**` (notamment `resources/ui-v2/index.html`, `motionCraftLive.svelte.ts` à 44 970 o, `ipc.ts`).
- **Base SQLite utilisateur & pilote :** TOUJOURS définir `TRACK_CONTENT_DESKTOP_DATA_DIR` vers un dossier temporaire isolé avant tout `cargo test` !
- **Zéro `#[allow(dead_code)]`**, **zéro `std::process::Command::new` brut** (utiliser exclusivement `crate::system_command::background_command`), **zéro warning Clippy (`-D warnings`)**.
- **Cible Cargo exacte :** `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings` et `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio --lib ...` (puis tests binaires `render_controller` sur `track-content-desktop`).

### 0.2 Périmètre EXACT autorisé
1. `native/track-content-desktop/src/editing_studio/motion_craft.rs`
2. `native/track-content-desktop/src/ui_bridge/render_controller.rs`
3. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs`
4. `native/track-content-desktop/src/editing_studio/preview_capture.rs`
5. `native/track-content-desktop/src/editing_studio/retention_audit.rs`
6. `native/track-content-desktop/src/active_planner/verifier/quality.rs`
7. `native/track-content-desktop/src/editing_studio/code_motion.rs`
8. `memory/agents/12-echelle-creative-agents.md`
9. *(Rapport)* `native/track-content-desktop/docs/motion-craft-evolution/LOT-LS4C-REPORT.md`

---

## 1. Étape 1 — Cuisson LiveScene Annulable & Observable (`src/editing_studio/motion_craft.rs`)

### Constat vérifié (`motion_craft.rs:2089–2190`)
- `ensure_dirty_live_scenes_baked_for_composition(...)` cuit les scènes en boucle synchrone bloquante, ignore les `audit.warnings` retournés par `execute_headless_render` (l. 2166), n'expose ni progression scène par scène ni annulation, et ne sait pas tuer un rendu Edge/FFmpeg en cours.

### Spécification exacte
1. **Types structurés de rapport & progression :**
   ```rust
   #[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
   #[serde(rename_all = "camelCase")]
   pub struct LiveSceneBakeProgress {
       pub index: usize,
       pub total: usize,
       pub clip_id: String,
       pub component: String,
   }

   #[derive(Clone, Debug, Default, serde::Serialize)]
   #[serde(rename_all = "camelCase")]
   pub struct LiveSceneBakeSummary {
       pub baked_clip_ids: Vec<String>,
       pub warnings: Vec<Value>,
       pub cancelled: bool,
   }
   ```
2. **Détection rapide sans effet de bord (`find_dirty_live_scene_clip_ids`) :**
   - Ajouter `pub fn find_dirty_live_scene_clip_ids(project_id: &str, comp: &Composition, window_us: Option<(i64, i64)>) -> Result<Vec<String>, String>` qui parcourt les `video_clips` actifs (hors `disabled_clip_ids`, filtrés par `window_us`), résout la recette via `resolve_recipe_in_composition(comp, project_id, &clip_id)`, calcule `built = build_motion_craft_scene_with_mode(..., true)?`, et collecte les `clip_id` dont l'asset manque sur disque OU `existing.cache_key != built.cache_key`.
   - Permet à `render_controller.rs` de savoir en `< 5 ms` s'il y a 0 scène à recuire (démarrage FFmpeg immédiat) ou `N` scènes à recuire en tâche de fond.
3. **Exécution annulable de `execute_headless_render_cancellable` :**
   - Extraire une variante `fn execute_headless_render_cancellable(built: &BuiltMotionCraftScene, output_mp4: &Path, force_rerender: bool, cancel_flag: Option<&AtomicBool>) -> Result<(bool, Value), String>` :
     - Si `cancel_flag.is_some_and(|f| f.load(Ordering::Relaxed))` avant spawn → retourner `Err("Cuisson LiveScene annulée.".to_owned())`.
     - Lancer le sous-processus Node avec `.spawn()` (stdout/stderr capturés) et poller `child.try_wait()` toutes les `100 ms`.
     - Si `cancel_flag` passe à `true` pendant l'exécution : tuer proprement l'arbre de processus (sur Windows : `crate::system_command::background_command("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).output()` + `let _ = child.kill(); let _ = child.wait();`) et supprimer un éventuel MP4 partiel, puis retourner `Err("Cuisson LiveScene annulée.".to_owned())`.
     - `execute_headless_render(...)` délègue simplement à `execute_headless_render_cancellable(..., None)`.
4. **Fonction principale `ensure_dirty_live_scenes_baked_with_progress` :**
   ```rust
   pub fn ensure_dirty_live_scenes_baked_with_progress<F>(
       store: &mut StudioStore,
       project_id: &str,
       comp: &mut Composition,
       window_us: Option<(i64, i64)>,
       cancel_flag: Option<&std::sync::atomic::AtomicBool>,
       mut on_progress: F,
   ) -> Result<LiveSceneBakeSummary, String>
   where
       F: FnMut(LiveSceneBakeProgress),
   ```
   - Pré-filtre la liste des clips dirty pour connaître `total` exact dès la scène `1/total`.
   - Avant chaque clip : vérifie `cancel_flag` ; si `true`, sauvegarde tout ce qui a déjà été cuit (`if !baked_ids.is_empty()`), marque `summary.cancelled = true` et retourne `Ok(summary)`.
   - Appelle `on_progress(LiveSceneBakeProgress { index: i + 1, total, clip_id, component })`.
   - Récupère le `render_report` retourné par `execute_headless_render_cancellable` : si `render_report["audit"]["warnings"]` est un tableau non vide, pousse `{ "clipId": clip_id, "component": ..., "warnings": warnings }` dans `summary.warnings`.
   - Sauvegarde la `Composition` mise à jour (avec re-lecture + fusion sur conflit de révision jusqu'à 3 essais, comme LS4-B, afin qu'une petite édition parallèle n'échoue pas brutalement la cuisson).
   - Conserver la signature existante `ensure_dirty_live_scenes_baked_for_composition(...) -> Result<Vec<String>, String>` en simple wrapper qui appelle `ensure_dirty_live_scenes_baked_with_progress(..., None, |_| {})` et retourne `Ok(summary.baked_clip_ids)` (zéro casse sur `fast_preview.rs` et `studio_motion_craft.rs`).

---

## 2. Étape 2 — Cuisson Asynchrone Commune dans `render_controller.rs` & Retrait du Bloc Synchrone dans `studio_dispatch.rs`

### Constats vérifiés
- `src/ui_bridge/handlers/studio_dispatch.rs:170–194` cuit les LiveScenes de façon **synchrone** sur le thread RPC dans `"studio.composition.export"`.
- `src/ui_v2/agent_live_studio.rs:188–255` (`StartFullExport`) appelle `context.render_controller.start_render(project_id, &composition_id)` **sans cuire**, donc les agents exportent d'anciens MP4.
- `src/ui_bridge/render_controller.rs:170–195` attend `reply_rx.recv_timeout(Duration::from_secs(10))` : le démarrage dans `render_worker_loop` doit donc répondre immédiatement en `< 100 ms`.
- `handle_work_area_subrender` (`render_controller.rs:416–448`) émet `studio.work_area.subrender_requested` sans vérifier les LiveScenes dirty dans `[start_us, end_us]`.

### Spécification exacte
1. **`src/ui_bridge/handlers/studio_dispatch.rs` (lignes 167–197) :**
   - Dans `"studio.composition.export"`, **supprimer entièrement** le bloc synchrone `ensure_dirty_live_scenes_baked_for_composition(...)`.
   - Déléguer directement à `context.render_controller.start_render(pid, cid)` (retour immédiat, même chemin exact que `agent_live_studio.rs::StartFullExport`).
2. **`src/ui_bridge/render_controller.rs` :**
   - Ajouter un état interne `ActiveLiveBake` géré par `render_worker_loop` :
     ```rust
     enum BakeThreadMsg {
         Progress { index: usize, total: usize, component: String },
         Finished(Result<(Composition, LiveSceneBakeSummary), String>),
     }

     struct ActiveLiveBake {
         project_id: String,
         composition_id: String,
         run_id: String,
         cancel_flag: Arc<AtomicBool>,
         rx: mpsc::Receiver<BakeThreadMsg>,
         progress: f32,
         message: String,
     }
     ```
   - Ajouter aussi `last_live_scene_warnings: Vec<Value>` dans `render_worker_loop` (réinitialisé à chaque `Start`, inclus dans le JSON de statut sous `"liveSceneWarnings": [...]` — 100 % rétrocompatible avec `status_to_json`).
   - **Dans `RenderCommand::Start { project_id, composition_id, reply }` :**
     - Charger la composition cible (ou 1ʳᵉ composition du projet si `composition_id` est vide) via `StudioStore::open()`.
     - Appeler `find_dirty_live_scene_clip_ids(&project_id, &comp, None)`.
     - **Cas 0 scène dirty :** appeler directement `start_on_workspace(&mut workspace, &project_id, &comp.composition_id)` comme avant (aucun surcoût !).
     - **Cas `N >= 1` scènes dirty :**
       - Créer `cancel_flag = Arc::new(AtomicBool::new(false))` et `run_id = format!("bake_{}", uuid::Uuid::new_v4().simple())`.
       - Spawner un thread nommé `"ui-v2-livescene-bake"` qui exécute `ensure_dirty_live_scenes_baked_with_progress`, pousse `BakeThreadMsg::Progress` à chaque scène, puis `BakeThreadMsg::Finished(Ok((comp, summary)))` ou `Err(err)`.
       - Stocker `active_bake = Some(ActiveLiveBake { ... })`.
       - **Répondre immédiatement sur `reply`** (en `< 50 ms`) avec le JSON de statut `running: true, progress: 0.02, message: format!("Cuisson LiveScene (0/{N})…"), liveSceneWarnings: []`.
   - **Dans la boucle `render_worker_loop` (tick 160 ms quand `active_bake.is_some() || workspace.composition_render.running()`) :**
     - Si `RenderCommand::Cancel` arrive pendant `active_bake` : poser `bake.cancel_flag.store(true, Ordering::Relaxed)`, mettre `message = "Annulation de la cuisson LiveScene…"`, diffuser `studio.render.changed`.
     - Rafraîchir le bail `active_lease.heartbeat_if_due(...)` pendant la phase de cuisson (si le bail demande l'annulation, poser `bake.cancel_flag.store(true, Ordering::Relaxed)` !).
     - Drainer `bake.rx.try_recv()` :
       - `BakeThreadMsg::Progress { index, total, component }` → `bake.progress = 0.02 + 0.33 * ((index.saturating_sub(1)) as f32 / (total.max(1) as f32))`, `bake.message = format!("Cuisson LiveScene {index}/{total} · {component}…")`, mettre à jour `cached_status` et diffuser `studio.render.changed`.
       - `BakeThreadMsg::Finished(Ok((updated_comp, summary)))` →
         - Si `!summary.baked_clip_ids.is_empty()` et `hub` présent : diffuser `PushEvent::new("studio.composition.updated", json!({ "projectId": bake.project_id, "composition": updated_comp }))`.
         - Mémoriser `last_live_scene_warnings = summary.warnings`.
         - Retirer `active_bake = None`.
         - Si `summary.cancelled || bake.cancel_flag.load(Ordering::Relaxed)` : publier statut final `running: false, message: "Export annulé pendant la cuisson LiveScene.", error: None`, libérer `active_lease = None`.
         - Sinon : lancer automatiquement **Phase 2** (`start_on_workspace(&mut workspace, &pid, &cid)`), en mappant le `progress` FFmpeg sur `[0.35, 1.0]` tant que la cuisson a eu lieu !
       - `BakeThreadMsg::Finished(Err(err))` → retirer `active_bake = None`, publier statut final `running: false, error: Some(err), message: "Échec de la cuisson LiveScene"`, libérer `active_lease = None`.
   - **Dans `handle_work_area_subrender` (l. 416–448) :**
     - Avant d'émettre `studio.work_area.subrender_requested`, vérifier rapidement `find_dirty_live_scene_clip_ids(pid, &comp, Some((start_us, end_us)))` si `end_us > start_us` :
       - Si 0 scène dirty → comportement immédiat inchangé.
       - Si ≥ 1 scène dirty → spawner un thread `"ui-v2-subrender-bake"` qui cuit la fenêtre `Some((start_us, end_us))`, diffuse `studio.composition.updated` si cuit, puis diffuse `studio.work_area.subrender_requested` (ainsi un sous-rendu UI ou Agent ne lit plus jamais un vieux MP4 et ne bloque jamais le thread RPC).
   - Ajouter **2 tests unitaires** dans `render_controller.rs` (ou `tests` du binaire) vérifiant :
     1. Le statut JSON expose `liveSceneWarnings` et reste rétrocompatible avec `idle_status_json`.
     2. `find_dirty_live_scene_clip_ids` identifie précisément un clip LiveScene dont le `cache_key` ne correspond plus (ou dont le MP4 manque) et ignore les clips à jour ou hors fenêtre `window_us`.

---

## 3. Étape 3 — Vraie Planche Contact avec Frames Vidéo Décodées (`src/editing_studio/preview_capture.rs`)

### Constat vérifié (`preview_capture.rs:297–304` & `542–554`)
- `VisualLayer::Video(clip)` dessine uniquement un bandeau `VIDEO: {name}` via `overlay_video_placeholder`, laissant l'agent complètement aveugle aux vrais pixels des clips vidéo (et de toutes les scènes LiveScene !).

### Spécification exacte
1. **Décodeur de frame vidéo natif via FFmpeg protégé (`decode_video_frame_at`) :**
   - Ajouter une fonction privée `fn decode_video_frame_at(path: &Path, media_time_sec: f64, target_w: u32, target_h: u32) -> Option<RgbaImage>` dans `preview_capture.rs` :
     - Retourne `None` immédiatement si `!path.is_file()`.
     - Résout le binaire `ffmpeg` via le résolveur déjà utilisé dans `editing_studio` (ex. `super::media::resolve_ffmpeg_path()` ou `runtime/ffmpeg.exe` + fallback `"ffmpeg"`).
     - Exécute `crate::system_command::background_command(&ffmpeg_exe)` (JAMAIS `std::process::Command::new`) avec :
       ```text
       -hide_banner -loglevel error -ss <media_time_sec:.3> -i <path>
       -frames:v 1 -vf scale='min(W,iw)':'min(H,ih)':force_original_aspect_ratio=decrease
       -f image2pipe -vcodec png -
       ```
     - Si le `stdout` est un PNG valide (`status.success() && !stdout.is_empty()`), décode via `image::load_from_memory(&stdout).ok().map(|d| d.to_rgba8())`.
     - Si le seek `-ss` proche de la toute fin d'un clip retourne 0 octet (fréquent sur la dernière frame d'un MP4), faire un unique repli à `(media_time_sec - 0.15).max(0.0)` avant de renvoyer `None`.
2. **Intégration dans `render_frame_at` (l. 297–304) :**
   - Pour chaque `VisualLayer::Video(clip)` :
     - Calculer `let offset_us = (tc_us - clip.start_us).max(0);` et `let media_time_sec = (clip.source_in_us.max(0).saturating_add(offset_us)) as f64 / 1_000_000.0;`.
     - Si `let Some(frame) = decode_video_frame_at(Path::new(&asset.path), media_time_sec, w, h)` → `compose_fitted(&mut img, &frame);`.
     - Sinon : si `!Path::new(&asset.path).is_file()` → `missing_asset_paths.push(asset.path.clone()); overlay_missing_banner(&mut img, &asset.name);` ; sinon (fichier présent mais illisible / FFmpeg indisponible) → `video_placeholder_used = true; overlay_video_placeholder(&mut img, &asset.name);`.
3. **Observabilité anti-aveuglement dans `PreviewCaptureFrameInfo` & `PreviewCaptureReport` :**
   - Ajouter sur `PreviewCaptureFrameInfo` :
     - `#[serde(default)] pub decoded_video_clip_ids: Vec<String>`
     - `#[serde(default)] pub placeholder_video_clip_ids: Vec<String>`
   - Ajouter sur `PreviewCaptureReport` :
     - `#[serde(default)] pub decoded_video_frame_count: usize`
     - `#[serde(default)] pub placeholder_video_frame_count: usize`
     - `#[serde(default)] pub unbaked_live_scene_clip_ids: Vec<String>` (renseigné via `super::motion_craft::find_dirty_live_scene_clip_ids(...)` — permet à tout agent de savoir immédiatement si un clip LiveScene visible sur la planche contact n'a pas encore été recuit après une retouche !).
4. **Tests unitaires obligatoires dans `preview_capture.rs` :**
   - Ajouter `preview_capture_decodes_real_video_frame_instead_of_placeholder` : génère un vrai mini MP4 coloré (1 s, 160×90, vert vif `#00D040`, via `background_command(&ffmpeg_exe) -f lavfi -i color=c=0x00D040:s=160x90:d=1 ...` dans un dossier `temp_dir` nettoyé), l'insère dans une `Composition`, appelle `render_frame_at` à `t = 0.4 s`, et vérifie :
     - `info.decoded_video_clip_ids == vec!["v1"]` et `info.placeholder_video_clip_ids.is_empty()` ;
     - le pixel central de l'image générée est bien majoritairement vert (`g > r + 80 && g > b + 80`), prouvant que la vraie frame vidéo a été décodée et non le fond sombre + bandeau `"VIDEO:"` !
   - Vérifier aussi le cas d'un fichier vidéo manquant → `missing_asset_paths` renseigné sans panique.

---

## 4. Étape 4 — Recalibrage `retention_audit.rs` & Porte `quality.rs` (Fin du Plafond 96)

### Constat vérifié (`retention_audit.rs:535–580, 627` & `quality.rs:302`)
- `audio_score` plafonnait à **95** et `captions_score` à **92**, créant un plafond artificiel `(100 + 100 + 95 + 92) / 4 = 96` qui empêchait de distinguer un vrai montage sonore/visuel d'un montage minimal.
- De plus, `quality.rs` (`min_retention_score`) pouvait laisser passer un montage même lorsque `SLIDESHOW_HOOK_NO_MOTION` était présent si la moyenne restait au-dessus du seuil.

### Spécification exacte
1. **`src/editing_studio/retention_audit.rs` :**
   - **Recalibrage `audio_score` (plafond 100) :**
     - Compter les clips audio actifs :
       - `has_sfx_or_music = comp.audio_clips.iter().any(|c| !comp.disabled_clip_ids.contains(&c.clip_id) && (c.kind.eq_ignore_ascii_case("effect") || c.kind.eq_ignore_ascii_case("sfx") || c.kind.eq_ignore_ascii_case("music")))` (ou ≥ 2 pistes audio distinctes actives).
     - Si `comp.audio_clips.is_empty()` et `total_duration_sec > 20.0` → `35` (+ hotspot `MISSING_AUDIO_DYNAMICS`).
     - Si `comp.audio_clips.is_empty()` → `60`.
     - Si `has_sfx_or_music` → **`100`**.
     - Sinon (voix seule sans dynamique SFX/musique) → **`85`**.
   - **Recalibrage `captions_score` (plafond 100) :**
     - Légendes présentes OU (`is_landscape_16x9 && has_synced_passages`) → **`100`** (avant pénalité éventuelle `CAPTIONS_OCCLUDED_BY_VISUAL`).
     - Sinon → `40` (+ hotspot `MISSING_CAPTIONS`).
   - Mettre à jour les assertions de tests existants dans `retention_audit.rs` qui vérifiaient l'ancien chiffre `92` (ex. `landscape_16x9_with_passages_does_not_penalize_missing_burned_captions` → `assert_eq!(report.captions_score, 100)`) et ajouter un test `retention_score_distinguishes_rich_montage_from_voice_only_and_reaches_100`.
2. **`src/active_planner/verifier/quality.rs` (`"min_retention_score"`, vers l. 302) :**
   - En plus de comparer `report.retention_score >= expected`, vérifier `let has_slideshow_blocker = report.hotspots.iter().any(|h| h.code == "SLIDESHOW_HOOK_NO_MOTION");`.
   - Si `has_slideshow_blocker` est vrai → échouer le check `min_retention_score` avec un message explicite (`"Hook diaporama sans mouvement détecté (SLIDESHOW_HOOK_NO_MOTION) : remplacer les PNG fixes par des scènes LiveScene 30 fps ou clips animés."`) et exposer `"slideshowHookBlocker": has_slideshow_blocker` dans `measured`.
   - Ajouter 1 test unitaire dans `active_planner/tests.rs` ou `verifier` prouvant qu'un diaporama pur échoue `min_retention_score` même si son score numérique atteignait le seuil.

---

## 5. Étape 5 — Rationalisation des Moteurs (`12-echelle-creative-agents.md` & Gel `code_motion.rs`)

1. **`memory/agents/12-echelle-creative-agents.md` :**
   - Mettre à jour le tableau et la boucle de travail pour refléter la réalité 2026-12-24 :
     - **Niveau 1 · Natif :** montage timeline (`VideoClip`, `ImageClip`, `TextClip`, `GraphicClip`, keyframes, `clip_effects`, `clip_masks`, `stage_director` 2.5D).
     - **Niveau 2 · Vectoriel & Frame fixe :** `VectorRig v1` (`vector_rig`) et `Frame & Design` (`frame_studio`, images fixes + parallaxe 2.5D).
     - **Niveau 3 · LiveScene v1 (moteur par défaut pour toute scène animée, data-viz, schéma, UI zoom ou HTML/GSAP) :**
       - 8 composants structurés (`kinetic_stat_hero`, `proportional_bar_duel`, `workflow_pipeline_flow`, `ui_zoom_spotlight`, `clean_typo_punch`, `stacked_ui_cards`, `split_verdict_matrix`, `chapter_card_clean`) + 9ᵉ composant **`custom_html`** (HTML/CSS/SVG + GSAP 3.14.2 local avec contrat `data-tc-id` / `data-tc-label` / `data-tc-kind` / `data-tc-start` / `data-tc-duration`).
       - Recettes embarquées SSOT dans `Composition.motion_craft_recipes` ; surcharges humaines isolées dans `sceneOverrides` ; cuisson asynchrone commune sur export UI et Agent.
       - **Gel explicite de `CodeMotionSpec` (`code_motion.rs`) :** marqué *Legacy / Gelé — aucun nouvel usage* (remplacé par `LiveScene custom_html`).
       - **Gel explicite de `template_macro.rs` :** conservé pour les 15 manifestes existants / quiz, mais tout nouveau gabarit animé devient une recette LiveScene.
     - **Niveau 4 · Pipeline externe :** Google Flow (≤ 25 % plans héros impossibles à filmer) / GIMP / OpenToonz.
     - **Boucle de contrôle visuel obligatoire :** `editing-studio preview capture --contact-sheet` (désormais sur vraies frames vidéo décodées, vérifier `placeholderVideoFrameCount == 0` et `unbakedLiveSceneClipIds.isEmpty()`) + `editing-studio retention audit` + `editing-studio copyright audit`.
2. **`native/track-content-desktop/src/editing_studio/code_motion.rs` (l. 1–10) :**
   - Ajouter un bandeau de commentaire module `//! [GELÉ / LEGACY — Lot LS4-C]` redirigeant explicitement tout nouveau développement vers `motion_craft.rs` (`LiveScene custom_html`), sans modifier le comportement ni casser aucun test existant.

---

## 6. Passe Unique de Validation (Séquentielle, Base Isolée Obligatoire)

Exécuter **dans l'ordre exact**, avec `TRACK_CONTENT_DESKTOP_DATA_DIR` pointant vers un répertoire temporaire neuf (jamais la base SQLite utilisateur) et **0 fichier UI v2 modifié** :
1. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings` → **code 0, 0 warning**
2. `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio --lib motion_craft -- --test-threads=1` → **PASS (0 failed)**
3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio --lib preview_capture -- --test-threads=1` → **PASS (0 failed, incluant le test vrai décodage MP4)**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio --lib retention_audit -- --test-threads=1` → **PASS (0 failed)**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio --lib active_planner -- --test-threads=1` → **PASS (0 failed)**
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop render_controller -- --test-threads=1` → **PASS (0 failed)**
7. `node --test native/track-content-desktop/tests/live-scene-engine-fidelity.test.mjs` → **8/8 PASS** (code 0)
8. Contrôle `git diff --name-only` confirmant **0 fichier protégé touché** et **0 octet modifié dans `resources/ui-v2/`**.
9. Compiler **une seule fois** `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` (app fermée).
10. Rédiger **`native/track-content-desktop/docs/motion-craft-evolution/LOT-LS4C-REPORT.md`** avec toutes les sorties exactes, les tailles en octets, et le statut de chaque test. **Aucun commit Git avant audit Cloud.**
