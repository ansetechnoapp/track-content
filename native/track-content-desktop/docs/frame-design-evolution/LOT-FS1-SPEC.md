# LOT-FS1-SPEC — Socle Rust `frame_studio` (0 € · Zéro IA Locale : Pur Rust + Pont Google Flow CEF + Import Calques), `inspect --parallax-test-grid` & Matérialisation 2.5D (Vague Code-Only 1)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-19 (Révision v3 — **0 € · Zéro IA Locale · API Gemini Free Vision + Google Flow CEF**)  
**Plan parent :** `native/track-content-desktop/docs/frame-design-evolution/MASTER-PLAN.md`  
**Règle d'exécution (Vague Code-Only) :** Ne lancer **aucune** commande `cargo` ni `pnpm` à la fin de FS1. Enchaîner directement sur `LOT-FS2-SPEC.md` → `LOT-FS3-SPEC.md` → `LOT-FS4-SPEC.md`, puis exécuter l'unique passe de vérification définie en fin de `LOT-FS4-SPEC.md`.

> **Nettoyage préalable obligatoire (si un début de passe v1 existe déjà sur le disque) :**
> 1. **Supprimer immédiatement `tools/frame-decompose-onnx.py`** s'il a été créé.
> 2. Purger de `src/editing_studio/frame_studio/*` toute référence à Python, ONNX, `lama_fp32.onnx`, `u2netp.onnx`, `depth_anything_v2` ou `local_lama`. Le module `frame_studio` doit être **100 % pur Rust + API Gemini Free Tier Vision (FS3) + Pont Google Flow CEF**, avec **0 IA locale**.

---

## 0. Inventaire Exact des Fichiers (Vague 1 — FS1)

### Fichiers protégés (NE PAS TOUCHER)
Voir `MASTER-PLAN.md` §3 (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `studio.svelte.ts`, `state.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`).

### Nouveaux fichiers à créer (14 — 0 fichier Python/ONNX)
1. `native/track-content-desktop/src/editing_studio/frame_studio/mod.rs` *(< 14 Ko — types SSOT `FrameCanvasDocument`, `FrameLayer`, `FrameCameraPreview`, `OverscanReport`, validation & exports)*
2. `native/track-content-desktop/src/editing_studio/frame_studio/store.rs` *(< 12 Ko — table SQLite auto-initialisée `studio_frame_documents`, CRUD par `project_id`/`doc_id`/`timecode_us`, résolution dossiers médias)*
3. `native/track-content-desktop/src/editing_studio/frame_studio/decompose.rs` *(< 18 Ko — `probe_frame_studio_runtime()` 0 € / Zéro IA Locale, moteur algorithmique pur Rust : baguette chroma, masque boîte/polygone, diffusion multi-échelle clean plate & gomme sans trou noir, export pack `flow-handoff-prompt.json` pour Google Flow CEF, et `import_layers_into_document()`)*
4. `native/track-content-desktop/src/editing_studio/frame_studio/ops.rs` *(< 18 Ko — `open_frame_document_at()`, `apply_frame_patch()` typé avec positionnement par ancres sémantiques relatives, `chroma_cutout_layer`, `remove_zone_inpaint` pur Rust & `--dry-run`)*
5. `native/track-content-desktop/src/editing_studio/frame_studio/inspect.rs` *(< 16 Ko — rendu composite pur Rust `image` + `resvg`, planche 3 angles `--parallax-test-grid` Gauche/Centre/Droite, calcul d'overscan & contrôle contraste)*
6. `native/track-content-desktop/src/editing_studio/frame_studio/materialize.rs` *(< 18 Ko — matérialisation atomique vers `Composition` SQLite avec `ClipStageMeta`, `behind_characters`, overscan garanti, caméra `stage_director` et sous-projet optionnel `subprojects.rs`)*
7. `native/track-content-desktop/src/editing_studio/frame_studio/tests.rs` *(< 18 Ko — minimum 11 tests unitaires hors-ligne 100 % pur Rust)*
8. `native/track-content-desktop/src/agent_cli/editing_studio/frame_studio.rs` *(< 15 Ko — dispatcher CLI `editing-studio frame-studio probe|open|get|list|decompose|import-layers|patch|inspect|materialize`)*
9. `native/track-content-desktop/src/ui_bridge/studio_frame_studio.rs` *(< 15 Ko — dispatcher JSON-RPC `studio.frame_studio.*` + émission WebSocket `studio.frame_studio.updated` & `studio.composition.updated`)*
10. `native/track-content-desktop/src/agent_registry/catalog_cli_frame_studio.rs` *(< 15 Ko — 9 entrées SSOT complètes avec mots-clés FR/EN, `ui_rpc_equivalents`, `schema_id` et `typical_next`)*
11. `native/track-content-desktop/schemas/frame-studio-decompose.v1.schema.json` *(Draft 2020-12 strict)*
12. `native/track-content-desktop/schemas/frame-studio-import-layers.v1.schema.json` *(Draft 2020-12 strict)*
13. `native/track-content-desktop/schemas/frame-studio-patch.v1.schema.json` *(Draft 2020-12 strict)*
14. `native/track-content-desktop/schemas/frame-studio-materialize.v1.schema.json` *(Draft 2020-12 strict)*

### Fichiers existants à modifier (9 — modifications chirurgicales)
1. `native/track-content-desktop/src/editing_studio/mod.rs` *(ajouter `pub mod frame_studio;`)*
2. `native/track-content-desktop/src/ui_bridge/mod.rs` *(ajouter `pub mod studio_frame_studio;`)*
3. `native/track-content-desktop/src/ui_bridge/studio_frame_review.rs` *(**correctif bug latent** : dans `handle_thumbnail_export`, lire `cutout_subject: opt_bool(params, "cutoutSubject", "cutout_subject").unwrap_or(false)` et `cutout_outline_hex: opt_str(params, "cutoutOutlineHex", "cutout_outline_hex")` au lieu de coder `false`/`None` en dur)*
4. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` *(ajouter la branche `m if m.starts_with("studio.frame_studio.") => ...`)*
5. `native/track-content-desktop/src/agent_cli/editing_studio.rs` *(ajouter `pub mod frame_studio;` et documenter les routes dans `COMMANDS`)*
6. `native/track-content-desktop/src/agent_cli.rs` *(ajouter 1 seule branche `[command, group, sub, rest @ ..] if command == "editing-studio" && group == "frame-studio" => editing_studio::frame_studio::run(sub, rest)` + 1 ligne synthétique dans `print_help()`, garder `< 78 000` o)*
7. `native/track-content-desktop/src/agent_cli/schemas.rs` *(embarquer les 4 nouveaux schémas `frame-studio-*.v1.schema.json`)*
8. `native/track-content-desktop/src/workspace_leases/guard.rs` *(ajouter `"studio.frame_studio.probe"`, `"studio.frame_studio.get"`, `"studio.frame_studio.list"`, `"studio.frame_studio.inspect"`, `"studio.frame_studio.components"` dans `READ_METHODS`)*
9. `native/track-content-desktop/src/agent_registry/catalog_cli.rs` *(déclarer `mod catalog_cli_frame_studio;` et étendre `cli_commands()` avec `catalog_cli_frame_studio::cli_frame_studio_commands()`)*

---

## 1. Modèle de Données SSOT (`frame_studio/mod.rs`) & Persistance (`store.rs`)

### 1.1 `FrameCanvasDocument` (`schema_version: "frame-canvas-document.v1"`)
Champs sérialisés en `camelCase` (`#[serde(rename_all = "camelCase")]`) :
- `schema_version: String` (`"frame-canvas-document.v1"`)
- `doc_id: String` (`"fdoc_<uuid_simple>"`)
- `project_id: String`, `composition_id: String`, `timecode_us: i64`
- `width: u32` *(défaut `1920`)*, `height: u32` *(défaut `1080`)*, `title: String`
- `source_frame_path: String` *(capture PNG de l'instant `t`)*
- `clean_plate_path: Option<String>`
- `flow_handoff_path: Option<String>` *(chemin du fichier `flow-handoff-prompt.json` prêt pour Google Flow CEF / Nano Banana 3)*
- `vision_analysis_summary: Option<String>` *(résumé structuré retourné par Gemini Vision Free Tier en FS3)*
- `strategy_used: String` (`"native_rust"` | `"gemini_vision_free"` | `"google_flow_cef"` | `"gemini_image_paid"` | `"imported_layers"`)
- `layers: Vec<FrameLayer>` *(ordre du bas vers le haut, index 0 = fond)*
- `camera_preview: FrameCameraPreview` (`pan_x: f64`, `pan_y: f64`, `zoom: f64`, `tilt_deg: f64`, `aperture: f32`, `focus_layer_id: Option<String>`, `camera_preset: String`)
- `overscan: OverscanReport` (`required_scale: f32`, `applied_background_scale: f32`, `overscan_safe: bool`, `max_parallax_shift_px: f32`)
- `parallax_grid_verified: bool` *(mis à `true` par `inspect --parallax-test-grid` quand `overscan_safe == true` et `exposed_border_ratio <= 0.005`, remis à `false` à chaque mutation structurelle)*
- `last_inspect_path: Option<String>`
- `materialized_clip_ids: Vec<String>`, `materialized_subproject_id: Option<String>`
- `revision: u64`, `created_at_ms: i64`, `updated_at_ms: i64`

### 1.2 `FrameLayer`
- `layer_id: String`, `name: String`
- `kind: FrameLayerKind` (`BackgroundCleanPlate` | `SubjectCutout` | `MidgroundCutout` | `ImageLayer` | `VectorShape` | `TextLayer` | `CalloutComponent` | `AdjustmentLayer`)
- `role: StageSemanticRole` (`Background` | `Prop` | `Character` | `Title`)
- `z_depth: f32` *(`-1.0..=1.0`)*, `visible: bool`, `locked: bool`, `opacity: f32` *(`0.0..=1.0`)*
- `blend_mode: String` (`"normal"` | `"multiply"` | `"screen"` | `"overlay"` | `"soft_light"`)
- `clip_to_below: bool`, `behind_characters: bool`
- `x_norm: f32`, `y_norm: f32`, `w_norm: f32`, `h_norm: f32`, `scale_x: f32`, `scale_y: f32`, `rotation_deg: f32`
- `asset_path: Option<String>`, `mask_path: Option<String>`
- `text: Option<FrameTextSpec>`, `vector: Option<FrameVectorSpec>`, `component: Option<FrameComponentSpec>`, `grade: FrameLayerGrade`

### 1.3 Table SQLite Auto-Initialisée (`store.rs`)
```sql
CREATE TABLE IF NOT EXISTS studio_frame_documents (
  doc_id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL,
  composition_id TEXT NOT NULL,
  timecode_us INTEGER NOT NULL,
  title TEXT NOT NULL,
  parallax_grid_verified INTEGER NOT NULL DEFAULT 0,
  overscan_safe INTEGER NOT NULL DEFAULT 0,
  materialized_count INTEGER NOT NULL DEFAULT 0,
  document_json TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_frame_docs_project ON studio_frame_documents(project_id, updated_at_ms DESC);
```

---

## 2. Moteur 0 € & Zéro IA Locale (`decompose.rs`) : Pur Rust + Pont Google Flow CEF + Import Calques

### 2.1 Sonde Honnête (`probe_frame_studio_runtime()`)
Retourne `FrameStudioRuntimeProbe` (0 sonde Python/ONNX) :
- `zero_local_ai: true`
- `zero_cost_policy: true`
- `native_rust_ready: true` *(baguette chroma, masque boîte/polygone, gomme diffusion pur Rust)*
- `google_flow_cef_ready: true` *(Nano Banana 3 gratuit dans le Navigateur CEF intégré + `flow-handoff-prompt.json` + `import-layers`)*
- `gemini_vision_free_ready: bool` *(true si clé `GEMINI_API_KEY` ou Windows Keyring `TrackContentDesktop` présente — analyse spatiale & prompts gratuits via `gemini-3.8-flash` / `gemini-3.5-flash-lite`)*
- `gemini_image_api_free_tier_available: false` *(information honnête vérifiée déc. 2026 : l'API Gemini Image Nano Banana 3 n'a pas de Free Tier — réservée à `allow_paid_image_api: true`)*
- `cloud_layered_endpoint_ready: bool` *(true si `FRAME_STUDIO_LAYERED_API_URL` configuré)*
- `recommended_free_strategy: String` (`"gemini_vision_free"` si clé Gemini présente, sinon `"google_flow_cef"`).

### 2.2 Décomposition & Outils Sans IA Locale (`decompose_frame_document`)
Stratégies acceptées par `frame-studio-decompose.v1.schema.json` :
1. **`native_rust` (hors-ligne · 0 € · 0 Mo · < 150 ms) :**
   - Sous-modes (`native_mode`) : `"chroma_wand"` (distance euclidienne RGB + `tolerance` + `feather_px` + diffusion clean plate 0 trou noir), `"mask_box"` (`subject_bbox_norm: [x, y, w, h]` + bords adoucis + diffusion clean plate), `"polygon"` (`polygon_norm: Vec<[f32; 2]>` + ray-casting + feather + diffusion clean plate).
   - Crée `layer_bg_clean` (`z_depth = -0.65`, échelle `>= required_scale`) et `layer_subject` (`z_depth = +0.55`).
2. **`google_flow_cef` (Nano Banana 3 GRATUIT dans le Navigateur CEF intégré) :**
   - Génère `<project_dir>/media/frame_studio/<doc_id>/flow-handoff-prompt.json` avec `source_frame_path`, `doc_id`, `target_import_dir`, `flow_url: "https://labs.google/fx/tools/flow"`, prompts Nano Banana 3 précis (Prompt 1 : *Clean plate fond reconstruit sans sujet* ; Prompt 2 : *Sujet détouré PNG transparent RGBA / fond chroma*), et commande exacte `editing-studio frame-studio import-layers`.
   - Si `allow_native_preview != false` (défaut `true`), produit en plus un premier découpage `native_rust` provisoire.
3. **`gemini_vision_free` & `gemini_image_paid` (câblés en FS3 via `cloud.rs`) :**
   - En FS1, préparent le contrat et retombent proprement sur `google_flow_cef` + `native_rust` avec `fallback_reason` explicite (en FS3, `gemini_vision_free` appelle l'API Gemini gratuite pour guider le découpage + enrichir le pack Google Flow CEF, tandis que `gemini_image_paid` applique le verrou `BILLING_REQUIRED_BLOCKED` si `allow_paid_image_api != true`).

### 2.3 Import Chirurgical de Calques Externes (`import_layers_into_document`)
Commande **`editing-studio frame-studio import-layers <request.json>`** ↔ **`studio.frame_studio.import_layers`** (`frame-studio-import-layers.v1.schema.json`) :
- Réimporte en 1 clic les calques PNG RGBA + `clean_plate_path` sortis de **Google Flow CEF (Nano Banana 3)**, Figma ou Photoshop ; nettoie optionnellement un fond chroma (`auto_chroma_key`), calcule la boîte englobante alpha, l'overscan et émet `studio.frame_studio.updated`.

### 2.4 Gomme Algorithmique Pur Rust (`inpaint_zone_native_rust`)
- Prend une image RGBA + `boxes_norm` et/ou `mask_png_base64`, dilate de `dilate_px` (défaut `4`), remplit par diffusion multi-passes pur Rust (< 120 ms en 1080p) en préservant 100 % des pixels hors masque et écrit `<doc_dir>/layer_<id>_v<rev>.png`.

---

## 3. Opérations Chirurgicales (`ops.rs`), Inspection 3 Angles (`inspect.rs`) & Matérialisation (`materialize.rs`)

- **`open_frame_document_at`** (`--project`, `--composition`, `--timecode`, `--source` optionnel) : fige l'instant `t` via `preview_capture` et persiste `FrameCanvasDocument`.
- **`apply_frame_patch`** (`frame-studio-patch.v1.schema.json`, `--dry-run`) : `add_layer` (avec **ancres sémantiques relatives** `behind_subject`, `top_right_safe`, etc.), `update_layer`, `remove_layer`, `reorder_layers`, `chroma_cutout_layer`, `remove_zone_inpaint`, `set_camera_preview`, `apply_niche_tokens`.
- **`compute_required_overscan` & `inspect [--parallax-test-grid]`** : calcul déterministe d'échelle anti-bords noirs (`1.06..=1.35`), rendu PNG composite (`image` + `resvg`), et planche 3 angles (**Caméra Gauche · Centre · Droite**) vérifiant `exposed_border_ratio <= 0.005` + `min_text_contrast_ratio` et mettant à jour `parallax_grid_verified` en SQLite.
- **`materialize`** (`frame-studio-materialize.v1.schema.json`, `--dry-run`) : injecte pistes ordonnées (`FD · Décor`, `FD · Plan moyen`, `FD · Sujet`, `FD · Titres/Callouts`), `ClipStageMeta` (`role`, `z_depth`, `behind_characters`), overscan garanti sur le fond, keyframes `StageCameraKey` (`parallax_push_in`, `parallax_drift_lr`, `rack_focus_subject`, `dramatic_reveal`, `static_clean`), sous-projet optionnel `subprojects::create_subproject_in_conn`, sauvegarde `Composition` (`revision += 1`) et émet `studio.composition.updated`.

---

## 4. Parité CLI / RPC / SSOT (9 Commandes en FS1, 10 avec FS3)

| Commande CLI (`editing-studio frame-studio ...`) | RPC UI v2 (`studio.frame_studio.*`) | `workspace_leases` | Schéma JSON v1 |
| :--- | :--- | :--- | :--- |
| `frame-studio probe` | `studio.frame_studio.probe` | `READ_METHODS` | — |
| `frame-studio list [--project <id>]` | `studio.frame_studio.list` | `READ_METHODS` | — |
| `frame-studio get <doc-id>` | `studio.frame_studio.get` | `READ_METHODS` | — |
| `frame-studio open [--timecode <sec>] [--source <path>]` | `studio.frame_studio.open` | Write | — |
| `frame-studio decompose <request.json>` | `studio.frame_studio.decompose` | Write | `frame-studio-decompose.v1` |
| `frame-studio import-layers <request.json>` | `studio.frame_studio.import_layers` | Write | `frame-studio-import-layers.v1` |
| `frame-studio patch <request.json> [--dry-run]` | `studio.frame_studio.patch` | Write | `frame-studio-patch.v1` |
| `frame-studio inspect <doc-id> [--parallax-test-grid] [--out <png>]` | `studio.frame_studio.inspect` | `READ_METHODS` | — |
| `frame-studio materialize <request.json> [--dry-run]` | `studio.frame_studio.materialize` | Write | `frame-studio-materialize.v1` |

*(En FS3 s'ajoute `frame-studio components` ↔ `studio.frame_studio.components`, déjà classé `READ_METHODS`.)*

---

## 5. Tests Unitaires Hors-Ligne Obligatoires (`frame_studio/tests.rs` — >= 11 tests, 100 % pur Rust)

1. `probe_confirms_zero_local_ai_zero_cost_policy_and_flow_cef_ready`
2. `store_crud_persists_and_lists_documents_by_project`
3. `open_captures_frame_from_composition_and_creates_base_layer`
4. `decompose_native_chroma_wand_separates_subject_and_clean_plate_without_holes`
5. `decompose_google_flow_cef_writes_handoff_prompt_json`
6. `import_layers_ingests_external_rgba_pngs_and_computes_overscan`
7. `patch_semantic_anchor_behind_subject_places_title_below_character`
8. `patch_dry_run_validates_without_persisting_revision`
9. `patch_remove_zone_inpaint_native_rust_preserves_original`
10. `inspect_parallax_test_grid_writes_3_view_png_and_marks_verified`
11. `materialize_injects_layered_25d_clips_camera_and_subproject`
