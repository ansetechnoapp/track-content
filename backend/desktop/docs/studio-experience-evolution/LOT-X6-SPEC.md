# LOT-X6-SPEC — Brique Unifiée `subject_mask` ONNX (0 Outil Isolé), Effets Sujet & `Behind People`, Détourage `Thumbnail Studio` & `Auto Reframe` 16:9 → 9:16

Date : 2026-12-17  
Plan directeur : `native/track-content-desktop/docs/studio-experience-evolution/MASTER-PLAN.md`  
Tâches couvertes : **T22** (Moteur `subject_mask.rs` + worker interne `tools/subject-mask-onnx.py` sur le runtime Python + `onnxruntime 1.31.1` + `tools/models/yolov8n.onnx` déjà packagé, zéro nouvelle dépendance) · **T23** (3 effets sujet dans `StudioCatalog`, `Behind People` 1-clic via `stage_director.rs` & détourage sujet dans `Thumbnail Studio`) · **T24** (`Auto Reframe` intelligent 16:9 → 9:16 non destructif pour déclinaison Shorts/Reels multi-chaînes).  
Principe directeur : **Aucun outil ni script isolé invisible des agents.** Le worker Python/ONNX est un pur détail d'implémentation interne appelé uniquement par Rust (`system_command::background_command`), tandis que **100 % des capacités métier sont exposées et auto-découvrables dans `agent_registry` SSOT** (`agent search`, `agent suggest` avec `typical_next`, `agent capabilities`, schémas JSON v1, CLI + JSON-RPC + `StudioCatalog`).

---

## 0. Garde-fous Absolus & Inventaire Exact

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/src/editing_studio/text_audio.rs`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`
- `scripts/bridge-watch.ps1`

### Contraintes transversales obligatoires
- **Zéro nouvelle dépendance externe & zéro subprocess non protégé :**
  - Réutiliser uniquement le runtime CPython + `onnxruntime` + `Pillow` + `numpy` + `tools/models/yolov8n.onnx` déjà validés par `Prepare-DesktopRuntime.ps1` / `Build-DesktopPackage.ps1` (plus détection optionnelle d'un modèle de segmentation pixel `models/u2netp.onnx`, `models/isnet-general-use.onnx` ou `SUBJECT_MASK_ONNX_PATH` sans jamais rien télécharger).
  - Tout lancement de Python passe par `crate::system_command::background_command(...)` et toute extraction de frame FFmpeg par `crate::worker::run_scheduled_media_command("ffmpeg", ...)`. **Interdiction absolue de `std::process::Command::new`.**
- **100 % `tokens.css` (Clair & Sombre) :** **0** nouvelle couleur hexadécimale ni `rgba(...)` codée en dur dans UI v2 (`color-mix(in srgb, var(...) X%, transparent)` autorisé).
- **Zéro warning & Zéro code mort :** `pnpm check` = `0 errors and 0 warnings`, `cargo clippy --bins --tests -- -D warnings` = `0 warning`, `0 #[allow(dead_code)]`.
- **Modularité stricte :**
  - `src/editing_studio/subject_mask.rs` : **`< 24 000` octets**
  - `src/editing_studio/subject_fx.rs` : **`< 18 000` octets**
  - `src/editing_studio/auto_reframe.rs` : **`< 20 000` octets**
  - `src/ui_bridge/studio_x6_ops.rs` : **`< 16 000` octets**
  - `src/agent_cli/editing_studio/subject_reframe.rs` : **`< 16 000` octets**
  - `tools/subject-mask-onnx.py` : **`< 14 000` octets**
  - `resources/ui-v2/src/lib/studio/studioX6.svelte.ts` : **`< 9 000` octets**
  - `resources/ui-v2/src/components/studio/StudioSubjectReframeBar.svelte` : **`< 10 000` octets**
  - `src/editing_studio/thumbnail_composer.rs` : **`< 28 000` octets** *(délégation légère vers `subject_mask`)*
  - `src/editing_studio/catalog.rs` : **`< 26 500` octets**
  - `src/editing_studio/catalog_sources.rs` : **`< 22 000` octets**
  - `0` fichier Rust `> 204 800 o`, `0` fichier UI v2 `> 46 080 o`.

### Nouveaux fichiers à créer (11 fichiers)
1. `tools/subject-mask-onnx.py` *(T22 worker ONNX interne, `< 14 000 o`)*
2. `native/track-content-desktop/src/editing_studio/subject_mask.rs` *(T22, `< 24 000 o`)*
3. `native/track-content-desktop/src/editing_studio/subject_fx.rs` *(T23, `< 18 000 o`)*
4. `native/track-content-desktop/src/editing_studio/auto_reframe.rs` *(T24, `< 20 000 o`)*
5. `native/track-content-desktop/src/ui_bridge/studio_x6_ops.rs` *(T22–T24 RPC, `< 16 000 o`)*
6. `native/track-content-desktop/src/agent_cli/editing_studio/subject_reframe.rs` *(T22–T24 CLI, `< 16 000 o`)*
7. `native/track-content-desktop/schemas/studio-subject-mask-request.v1.schema.json` *(T22)*
8. `native/track-content-desktop/schemas/studio-subject-fx-request.v1.schema.json` *(T23)*
9. `native/track-content-desktop/schemas/studio-auto-reframe-request.v1.schema.json` *(T24)*
10. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioX6.svelte.ts` *(T22–T24 store, `< 9 000 o`)*
11. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioSubjectReframeBar.svelte` *(T23–T24 barre compacte Studio, `< 10 000 o`)*

### Rapport de clôture obligatoire
- `native/track-content-desktop/docs/studio-experience-evolution/LOT-X6-REPORT.md`

---

## 1. Étape 1 (T22) — Moteur Unifié `subject_mask` ONNX Local & Cache (`src/editing_studio/subject_mask.rs` + `tools/subject-mask-onnx.py`)

### 1.1 Worker interne `tools/subject-mask-onnx.py` (`< 14 000 o`)
Script Python déterministe (ASCII propre, aucune impression parasite hors JSON final sur `stdout`), prenant `--input <image_path> --mask-out <mask.png> --cutout-out <cutout.png> [--seg-model <path>] [--det-model <path>]` :
1. **Mode 1 (`segmentation_onnx`) :** si `--seg-model` existe (`u2netp.onnx` ou `isnet-general-use.onnx`), exécute `onnxruntime.InferenceSession(..., providers=["CPUExecutionProvider"])` (normalisation ImageNet 320×320 ou taille d'entrée lue dynamiquement), redimensionne la carte de probabilité à la taille source, écrit un masque alpha 8-bit lissé (`mask.png`), compose `cutout.png` RGBA, et calcule la boîte englobante normalisée `(x, y, w, h)` du sujet (`alpha >= 128`).
2. **Mode 2 (`yolo_bbox_embedded` — actif immédiatement avec `tools/models/yolov8n.onnx`) :** si aucun modèle de segmentation pixel n'est fourni mais que `--det-model` existe, exécute `yolov8n.onnx` (640×640, `CPUExecutionProvider`), sélectionne la détection de classe `person` (classe 0) la plus proéminente (repli meilleur objet `conf >= 0.25`, repli zone centrale pondérée si scène abstraite sans personne), génère un masque alpha elliptique/arrondi doux centré sur la boîte englobante avec feathering propre (`mask.png`) + `cutout.png` RGBA, et retourne `{ ok: true, backend: "yolo_bbox_embedded", confidence, bboxNorm: { x, y, w, h }, subjectCenterX, subjectCenterY, width, height, maskPath, cutoutPath }`.

### 1.2 Module Rust `src/editing_studio/subject_mask.rs` (`< 24 000 o`, déclaré `pub mod subject_mask;` dans `src/editing_studio/mod.rs`)
- **Sonde honnête (`pub fn probe_subject_mask_runtime() -> SubjectMaskRuntimeProbe`) :**
  - Détecte sans jamais télécharger :
    - Python embarqué (`TRACK_CONTENT_PYTHON_BIN`, `<runtime>/python/python.exe`, ou `python` sur PATH si `onnxruntime` importable).
    - Script interne `tools/subject-mask-onnx.py`.
    - Modèle de segmentation pixel optionnel (`SUBJECT_MASK_ONNX_PATH`, `models/u2netp.onnx`, `models/isnet-general-use.onnx`).
    - Modèle YOLO embarqué (`tools/models/yolov8n.onnx`).
  - Retourne `SubjectMaskRuntimeProbe` (`#[serde(rename_all = "camelCase")]`) : `{ ready, activeBackend: "segmentation_onnx" | "yolo_bbox_embedded" | "fallback_geometric", pythonPath, workerPath, segModelPath, yoloModelPath, missing: Vec<String> }`.
- **Modèles & Cache contenu-adressé :**
  - `pub struct NormalizedBBox { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }`
  - `pub struct SubjectMaskResult` (`#[serde(rename_all = "camelCase")]`) : `{ ok, cacheHit, backend, confidence, sourcePath, timeUs, maskPath, cutoutPath, bboxNorm, subjectCenterX, subjectCenterY }`.
  - Clé de cache SHA-256 `(source_path_canonique, file_len, mtime_ms, time_ms, active_backend)` stockée sous `<project_dir>/media/subject_masks/<hash>.{mask.png,cutout.png,meta.json}` (repli `temp_dir()/tc_subject_masks` en test isolé).
- **Extraction (`pub fn extract_subject_mask(...)`) :**
  - Si le cache `meta.json` + PNG existent et sont valides → retourne immédiatement avec `cache_hit: true`.
  - Si la source est une vidéo (`.mp4`, `.mov`, `.webm`, `.mkv`), extrait la frame exacte à `time_us` dans un répertoire temporaire protégé par un garde RAII `Drop` via `crate::worker::run_scheduled_media_command("ffmpeg", ...)`.
  - Si `probe.ready` → appelle `tools/subject-mask-onnx.py` via `crate::system_command::background_command(&python_path)`.
  - Si Python/ONNX est indisponible en environnement headless minimal → fournit un repli géométrique déterministe honnête (`backend: "fallback_geometric"`, masque alpha PNG réel généré avec la crate `image` déjà dans `Cargo.toml`, `confidence: 0.35`, `bboxNorm: { x: 0.25, y: 0.12, w: 0.50, h: 0.78 }`) pour ne jamais crasher les tests ni bloquer un montage, tout en signalant explicitement `backend: "fallback_geometric"`.

---

## 2. Étape 2 (T23) — Effets Sujet, `Behind People` 1-Clic & Détourage `Thumbnail Studio` (`src/editing_studio/subject_fx.rs`)

Créer `native/track-content-desktop/src/editing_studio/subject_fx.rs` (`< 18 000 o`) et le déclarer `pub mod subject_fx;` dans `src/editing_studio/mod.rs`.

1. **Catalogue des 3 Effets Conscients du Sujet + `Behind People` (`pub enum SubjectFxKind`) :**
   - `HandDrawnOutline` (`"hand_drawn_outline"`, *"Dessin à la main"*) : extrait/réutilise le masque sujet du clip, attache un `CompositionClipMask` centré sur `bbox_norm` + ajoute un effet `Glow` / contour contrasté + métadonnée `ClipStageMeta { role: StageSemanticRole::Character, .. }`.
   - `EdgeSparkle` (`"edge_sparkle"`, *"Scintillement du bord"*) : extrait/réutilise le masque sujet, applique un `Glow` doux calibré (`intensity: 0.65`) + `ColorAdjust` sur le clip sujet + marque `StageSemanticRole::Character`.
   - `PolaroidPopout` (`"polaroid_popout"`, *"Polaroid pop-out"*) : cadre le sujet dans un masque rectangle arrondi (`corner_radius_px: 18.0`, centré sur `bbox_norm`) avec `DropShadow` cinéma + `Scale` léger animé en 2 `CompositionKeyframe` (`1.0 → 1.06`).
   - `BehindPeopleText` (`"behind_people"`, *"Texte derrière le sujet"*) : marque le clip visuel cible en `StageSemanticRole::Character` dans `comp.clip_stage_meta` ET bascule le `TextClip` sélectionné (ou crée un grand titre centré `"TITRE ARRIÈRE-PLAN"` si aucun `text_clip_id` n'est passé) avec **`behind_characters: true`** dans `comp.clip_stage_meta`, réutilisant directement le moteur Z-order déjà prouvé de `src/editing_studio/stage_director.rs`.
2. **Intégration dans `StudioCatalog` (`catalog.rs` & `catalog_sources.rs`) :**
   - Dans `collect_effects(favorites)` : ajouter les 4 entrées (`id: "subject:hand_drawn_outline"`, `"subject:edge_sparkle"`, `"subject:polaroid_popout"`, `"subject:behind_people"`, `domain: "effects"`, `category: "Sujet & Corps"`, `tags: ["sujet", "onnx", "masque", "detourage", "behind_people", ...]`).
   - Dans `catalog.rs::apply_catalog_item_to_composition` : gérer `if let Some(slug) = item_id.strip_prefix("subject:")` en déléguant à `subject_fx::apply_subject_fx_in_comp(...)`.
3. **Détourage `Thumbnail Studio` (`src/editing_studio/thumbnail_composer.rs` & `FrameReviewThumbnailComposer.svelte`) :**
   - Ajouter 2 champs rétrocompatibles `#[serde(default)]` sur `ThumbnailExportRequest` (`cutout_subject: bool`, `cutout_outline_hex: Option<String>`).
   - Quand `req.cutout_subject == true` en export headless/CLI, appeler `subject_mask::extract_subject_mask(...)` sur `source_image_path`, composer le sujet détouré au premier plan par-dessus le fond flouté/World, et tracer `subject_cutout_backend` dans le résultat.
   - Dans `FrameReviewThumbnailComposer.svelte` : ajouter une case/bouton **`Détourer le sujet (ONNX)`** qui appelle `studio.subject_mask.extract` et superpose le `cutoutPath` sur le fond flouté du canvas 1280×720.

---

## 3. Étape 3 (T24) — `Auto Reframe` Intelligent 16:9 → 9:16 Multi-Chaînes (`src/editing_studio/auto_reframe.rs`)

Créer `native/track-content-desktop/src/editing_studio/auto_reframe.rs` (`< 20 000 o`) et le déclarer `pub mod auto_reframe;` dans `src/editing_studio/mod.rs`.

### 3.1 Algorithme Déterministe & Lissage Anti-Tremblement (100 % testable hors-ligne)
- `pub struct SubjectSample { pub time_us: i64, pub center_x_norm: f32, pub confidence: f32 }`
- `pub fn compute_smoothed_reframe_pan_keyframes(clip_id: &str, clip_start_us: i64, clip_duration_us: i64, fps: f64, source_width: u32, source_height: u32, target_width: u32, target_height: u32, samples: &[SubjectSample]) -> Vec<CompositionKeyframe>` :
  - Calcule le débattement horizontal maximal sûr (`max_pan_px`) pour remplir un cadre `9:16` (`1080×1920`) à partir d'une source `16:9` en mode `MediaFitMode::Cover` sans jamais créer de bande noire latérale.
  - Applique un lissage EMA (`alpha = 0.35`) + deadzone (`< 0.04` normalisé) sur `center_x_norm` pour éliminer le micro-tremblement.
  - Émet des `CompositionKeyframe` (`AnimationProperty::PositionX`, interpolation `EaseInOut`) espacées d'au moins `0.5 s` sur les points de changement significatifs.
- `pub fn reframe_composition_to_9x16(source: &Composition, create_copy: bool, sample_fn: &dyn Fn(&str, i64) -> Option<SubjectSample>) -> Result<AutoReframeReport, String>` :
  - Si `create_copy == true` (défaut recommandé — **non destructif pour la vidéo 16:9 master**) : clone `source` avec un nouveau `composition_id`, nom `format!("{} · Shorts 9:16", source.name)`, et `revision = 1`.
  - Passe le format en `CompositionAspectRatio::Portrait9x16` (`1080×1920`) via `comp.set_aspect_ratio(CompositionAspectRatio::Portrait9x16)`.
  - Pour chaque `VideoClip` et `ImageClip` : définit `MediaFitMode::Cover` dans `comp.visual_fit_modes` / `comp.video_fit_modes`, échantillonne jusqu'à 5 timestamps par clip via `sample_fn`, génère les `CompositionKeyframe` `PositionX` lissés (en remplaçant d'éventuelles anciennes keyframes `PositionX` sur ce clip).
  - Pour chaque `TextClip` : ajuste `y_percent` dans la zone sûre Shorts/Reels (`22.0..=76.0`, évitant le titre/UI YouTube Shorts en bas et la barre en haut) et ajuste `font_size_px` proportionnellement (`<= 58.0`) afin qu'aucun sous-titre ne sorte des bords verticaux.
  - Retourne `AutoReframeReport` (`#[serde(rename_all = "camelCase")]`) : `{ ok, sourceCompositionId, targetCompositionId, createdCopy, aspectRatio: "9:16", reframedClipCount, keyframeCount, adjustedTextCount, composition }`.

---

## 4. Étape 4 — Zéro Outil Caché : Découvrabilité 100 % SSOT (`agent_registry`, `tool_catalog`, Schémas v1, RPC, CLI & Garde-Bail)

**Règle critique d'architecture :** un agent qui cherche à détourer un sujet, appliquer un effet corporel, mettre un texte derrière un personnage ou convertir une vidéo 16:9 en Short 9:16 DOIT tomber immédiatement sur les commandes natives de Track Content Desktop via `agent search`, `agent suggest` et `agent capabilities`.

1. **3 Schémas JSON v1 stricts (`additionalProperties: false`, Draft 2020-12, enregistrés dans `src/agent_cli/schemas.rs`) :**
   - `schemas/studio-subject-mask-request.v1.schema.json`
   - `schemas/studio-subject-fx-request.v1.schema.json`
   - `schemas/studio-auto-reframe-request.v1.schema.json`
2. **Handlers RPC (`src/ui_bridge/studio_x6_ops.rs`, `< 16 000 o` + dispatch dans `src/ui_bridge/handlers/studio_dispatch.rs`) :**
   - `studio.subject_mask.probe`
   - `studio.subject_mask.extract`
   - `studio.subject_fx.apply` *(émet `PushEvent("studio.composition.updated", { projectId, composition })` + retourne `"composition": saved`)*
   - `studio.auto_reframe.run` *(émet `PushEvent("studio.composition.updated", { projectId, composition })` + retourne `"composition": saved`)*
3. **Garde-bail (`src/workspace_leases/guard.rs`) :**
   - Ajouter `"studio.subject_mask.probe"` et `"studio.subject_mask.extract"` (lecture/cache sans mutation timeline) dans `READ_METHODS`.
4. **CLI (`src/agent_cli/editing_studio/subject_reframe.rs`, `< 16 000 o` + routage dans `src/agent_cli/editing_studio.rs` & `src/agent_cli.rs`) :**
   - `editing-studio subject-mask probe`
   - `editing-studio subject-mask extract --source <path> [--time-us <us>] [--project <id>]`
   - `editing-studio subject-fx apply --kind <hand_drawn_outline|edge_sparkle|polaroid_popout|behind_people> [--clip-id <id>] [--text-clip-id <id>] [--project <id>] [--composition <id>]`
   - `editing-studio auto-reframe run [--create-copy <true|false>] [--project <id>] [--composition <id>]`
   *(Résolution automatique de `active_project_id` lorsque `--project` est omis.)*
5. **Enregistrement SSOT complet (`src/agent_registry/catalog_cli_studio_ext.rs`) :**
   - Enregistrer les **4 actions CLI** (`cli.editing_studio.subject_mask.probe`, `cli.editing_studio.subject_mask.extract`, `cli.editing_studio.subject_fx.apply`, `cli.editing_studio.auto_reframe.run`) avec :
     - Mots-clés FR/EN riches : `["onnx", "subject", "sujet", "mask", "masque", "detourage", "cutout", "background", "remove", "behind", "people", "polaroid", "shorts", "reels", "9:16", "vertical", "reframe", "recadrage", "miniature", "thumbnail"]`.
     - Chaînage `typical_next` explicite (`subject_mask.probe` → `subject_mask.extract` / `subject_fx.apply` / `auto_reframe.run`, `subject_fx.apply` → `preview.capture`, `auto_reframe.run` → `preview.capture` / `timeline.show`) pour que `agent suggest` guide automatiquement les agents sans improvisation.
6. **Tests unitaires hors-ligne obligatoires (minimum 12 nouveaux tests) :**
   - `subject_mask.rs` (4 tests) : sonde honnête sans téléchargement, repli géométrique produisant de vrais PNG valides (`mask.png` + `cutout.png`), hit cache au 2e appel (`cache_hit == true`), et test d'intégration léger vérifiant la présence du worker `tools/subject-mask-onnx.py`.
   - `subject_fx.rs` (4 tests) : application des 3 effets sujet + `behind_people` (`behind_characters == true` + `StageSemanticRole::Character`), délégation via `apply_catalog_item_to_composition("subject:polaroid_popout", ...)`, erreur sur slug inconnu.
   - `auto_reframe.rs` (4 tests) : lissage EMA + deadzone anti-tremblement, bornage `max_pan_px` sans bande noire, copie non destructive `16:9 → 9:16` préservant la source, et recalage `TextClip` dans la zone sûre `22..=76 %`.
   - `agent_registry` : vérifier par test que `agent search` sur `"detourage"`, `"behind people"` et `"shorts 9:16"` remonte bien les commandes natives X6.

---

## 5. Étape 5 — UI v2 Compacte & 100 % `tokens.css`

1. **Store `resources/ui-v2/src/lib/studio/studioX6.svelte.ts` (`< 9 000 o`) :**
   - Méthodes : `probeSubjectMask()`, `extractSubjectMask(sourcePath, timeUs?)`, `applySubjectFx(kind, clipId?)`, `runAutoReframe(createCopy = true)`.
2. **Composant `StudioSubjectReframeBar.svelte` (`< 10 000 o`, `100 % tokens.css`) :**
   - Monté dans l'onglet **`Effets`** de `StudioMontageView.svelte` juste au-dessus de `<StudioCatalogBrowser domain="effects" ... />` (ou en barre supérieure compacte) :
     - Indicateur de statut runtime ONNX (`ONNX prêt` / `YOLO embarqué` / `Repli`).
     - Bouton 1-clic **`Behind People`** (pose le texte sélectionné derrière le sujet).
     - Bouton 1-clic **`Auto Reframe 9:16 (Shorts)`** (crée une nouvelle chronologie verticale suivie par le sujet et y bascule proprement).
3. **`FrameReviewThumbnailComposer.svelte` :**
   - Ajouter le bouton **`Détourer le sujet (ONNX)`** appelant `studioX6.extractSubjectMask(...)` et permettant d'activer le détourage premier plan dans le compositeur miniature 1280×720.
4. **Parité (`src/ui_bridge/parity_contract_tests.rs`) :**
   - Enregistrer les 10 nouveaux fichiers sous `native/track-content-desktop/` dans `expected_paths` (et vérifier `tools/subject-mask-onnx.py` depuis la racine repo dans `subject_mask.rs`).

---

## 6. Portes de Validation Séquentielles Obligatoires (8 cœurs logiques, TOUTES à code retour 0)

Exécuter dans cet ordre exact puis rédiger `native/track-content-desktop/docs/studio-experience-evolution/LOT-X6-REPORT.md` :

1. **Intégrité des 11 fichiers protégés, tailles exactes via `Get-Item` & hygiène CSS :**
   - Vérifier `0` modification sur les 11 fichiers protégés.
   - Vérifier tous les plafonds de taille de la Section 0, `0 #[allow(dead_code)]`, `0` nouvelle couleur hex/`rgba()` dans UI v2.
2. **Svelte Check strict :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   ```
   *(BLOQUANT : `0 errors and 0 warnings`.)*
3. **Build UI v2 multi-chunks :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 build
   ```
4. **Cargo Clippy strict :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings
   ```
5. **Suites de tests ciblées hors-ligne (`-- --test-threads=1`, toutes `0 failed`) :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop subject_mask -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop subject_fx -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop auto_reframe -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop thumbnail_composer -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop catalog -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop workspace_leases -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands -- --test-threads=1
   ```
6. **Porte Qualité Unifiée :**
   ```powershell
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -SkipTests
   ```
   *(BLOQUANT : `PASS`, `FAIL: 0`, `WARN: 0`.)*
7. **Build `debug` + Smoke Tests CLI & Découvrabilité Agent réels :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio subject-mask probe
   native/track-content-desktop/target/debug/track-content-desktop.exe agent search --query "detourage"
   native/track-content-desktop/target/debug/track-content-desktop.exe agent search --query "shorts 9:16"
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio catalog search --domain effects --query "Polaroid"
   ```
   Consigner toutes les tailles exactes (`Get-Item`), les sorties réelles des 7 portes et le contrôle des 11 fichiers protégés dans `native/track-content-desktop/docs/studio-experience-evolution/LOT-X6-REPORT.md`.
