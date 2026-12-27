# LOT-D4-SPEC — Studio Miniature YouTube 1280×720 (`Frame sélectionnée`) & Clôture Qualité 6/6

> **Destinataire :** Agent d'implémentation local.  
> **Date :** 2026-12-10  
> **Plan parent :** `native/track-content-desktop/docs/stage-director-evolution/MASTER-PLAN.md`  
> **Socle vérifié :** Lots D1, D2 & D3 **100 % VALIDÉS** (`1 350` tests PASS, `0` warning Clippy, `0` erreur UI v2, `StudioPreviewStage.svelte` intact à `44 599` o). Ce **Lot D4** est le **lot final de clôture** du Plan Directeur *Stage Director & Mode Plateau*.  
> **Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/stage-director-evolution/LOT-D4-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET AJOUTÉ)
- `native/track-content-desktop/Cargo.toml` (`3 346` o — **zéro nouvelle dépendance** ; `image`, `base64`, `sha2`, `serde_json` sont déjà présents)
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` (`44 995` o)
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` (`31 917` o)
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` (`44 599` o)
- `native/track-content-desktop/src/editing_studio/composition.rs` (`152 056` o)

### Nouveaux fichiers à créer (4)
1. `native/track-content-desktop/src/editing_studio/thumbnail_composer.rs` *(modèle SSOT `ThumbnailExportRequest` / `ThumbnailExportResult`, moteur de rendu/export 1280×720 PNG/JPG pur Rust sur `image` + support `image_data_base64` pour export haute fidélité depuis le Canvas UI v2 + `--dry-run`, handler CLI `handle_thumbnail_export_cli` et 4 tests unitaires — < 20 Ko)*
2. `native/track-content-desktop/schemas/frame-review-thumbnail-export.v1.schema.json` *(schéma JSON Draft 2020-12 strict pour `editing-studio frame-review thumbnail-export`)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-review/thumbnailComposerHelpers.ts` *(presets YouTube 1-clic `documentary_punch` / `tech_neon` / `editorial_clean`, rendu Canvas 2D déterministe `1280×720` réutilisant les Worlds/lumières Plateau + titre choc à contour/ombre + badge + overlay guide zone durée YouTube non exporté — < 11 Ko)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-review/FrameReviewThumbnailComposer.svelte` *(sous-mode « Studio Miniature 1280×720 » monté dans `StudioFrameReviewView.svelte`, 100 % variables `tokens.css` Clair & Sombre — < 18 Ko)*

### Fichiers existants à modifier (11)
1. `native/track-content-desktop/src/editing_studio/mod.rs` *(exposer `pub mod thumbnail_composer;`)*
2. `native/track-content-desktop/src/ui_bridge/studio_frame_review.rs` *(ajouter `pub fn handle_thumbnail_export(project_id: &str, params: &Value) -> RpcResult`)*
3. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` *(router `"studio.frame_review.thumbnail_export"` vers `studio_frame_review::handle_thumbnail_export`)*
4. `native/track-content-desktop/src/agent_cli/editing_studio.rs` *(ajouter la route `["frame-review", "thumbnail-export", request_path]` et `["frame-review", "thumbnail-export", request_path, "--dry-run"]` + entrée dans `COMMANDS`)*
5. `native/track-content-desktop/src/agent_cli.rs` *(documenter brièvement `editing-studio frame-review thumbnail-export <request.json> [--dry-run]` dans `print_help()`, garder **strictement < 69 632 o**)*
6. `native/track-content-desktop/src/agent_cli/schemas.rs` *(embarquer `schema!("frame-review-thumbnail-export.v1.schema.json")` dans `SCHEMAS`)*
7. `native/track-content-desktop/src/agent_registry/catalog_cli_stage.rs` *(ajouter `cli.editing_studio.frame_review.thumbnail_export` avec `ui_rpc_equivalents: ["studio.frame_review.thumbnail_export"]` et `schema_id: Some("frame-review-thumbnail-export.v1")`)*
8. `native/track-content-desktop/src/agent_registry/tests.rs` *(inclure `"cli.editing_studio.frame_review.thumbnail_export"` dans `agent_full_coverage_contract`)*
9. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrer les 4 nouveaux fichiers dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*
10. `native/track-content-desktop/resources/ui-v2/src/lib/frameReviewStore.svelte.ts` *(ajouter `thumbnailMode = $state(false)`, `lastThumbnailExport = $state<... | null>(null)` et méthode `exportThumbnail(...)` appelant `studio.frame_review.thumbnail_export`)*
11. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-review/StudioFrameReviewView.svelte` *(ajouter le bouton **`Composer miniature (1280×720)`** dans `.preview-toolbar` et monter `<FrameReviewThumbnailComposer />` quand `frameReview.thumbnailMode` est actif ; **garder `StudioFrameReviewView.svelte` < 38 000 o** et remplacer les résidus `var(--border)` touchés si nécessaire par `var(--separator)`)*

### Règles de qualité non négociables
- **Zéro 11e vue dans la Sidebar.**
- **0 `#[allow(dead_code)]` ajouté.**
- **0 warning `cargo clippy --all-targets -- -D warnings`.**
- **0 erreur `pnpm check`**, **0 occurrence de mojibake UTF-8** (`ðŸ`, `Ã©`, `Ã¨`, `â€™`, `ï¿½`).
- **0 fichier UI v2 > 45 Ko (`46 080` o)** ; **0 fichier Rust > 200 Ko** (hors `storage.rs`) ; **`src/agent_cli.rs` < 69 632 o**.
- **Porte de Maintenance Unifiée `Invoke-MaintenanceGate.ps1 -Jobs 2` -> 6/6 PASS (`FAIL: 0, WARN: 0`).**

---

## Étape 0 — Micro-finition parité Puppet PixiJS & HyperFrames (2 lignes issues de `LOT-D3-REPORT.md`)

Dans `LOT-D3-REPORT.md` (*Divergence résiduelle identifiée*), deux réaffectations d'origine `pelvis` subsistaient dans les moteurs JS lors d'une combinaison `head_tilt` + `breathing`/`lean_in` :
1. `native/track-content-desktop/src/editing_studio/composition-renderer.js` : retirer `ox = pelvis[0]; oy = pelvis[1];` dans les branches `breathing` et `lean_in` de `evaluatePuppetDelta`.
2. `tools/studio-hyperframes-scene.mjs` : retirer `ox=rig.pelvis[0];oy=rig.pelvis[1];` dans les branches `breathing` et `lean_in` du runtime injecté.

Résultat : les 3 moteurs (Preview UI v2, PixiJS et HyperFrames) suivent littéralement `stage_puppet.rs` (origine initialisée sur `pelvis`, déplacée sur `shoulders` par `head_tilt`/`subtle_nod`).

---

## Étape 1 — Moteur Rust & Contrat JSON (`src/editing_studio/thumbnail_composer.rs` & schéma v1)

### 1.1 Schéma `native/track-content-desktop/schemas/frame-review-thumbnail-export.v1.schema.json`
Schéma JSON Draft 2020-12 strict (`additionalProperties: false`) :
- `schema_version`: const `"frame-review-thumbnail-export.v1"`
- `project_id`: string `minLength: 1`
- `source_image_path?`: string *(chemin image locale — requis si `image_data_base64` absent)*
- `image_data_base64?`: string *(PNG/JPEG base64 brut ou `data:image/...;base64,...` issu du Canvas 1280×720 UI v2 — requis si `source_image_path` absent)*
- `output_name?`: string *(nom de fichier sans chemin, nettoyé `[A-Za-z0-9_-]`, défaut `thumbnail-youtube`)*
- `format?`: `"png" | "jpg"` *(défaut `"png"`)*
- `width?`: integer `320..=3840` *(défaut `1280`)*
- `height?`: integer `180..=2160` *(défaut `720`)*
- `preset?`: `"documentary_punch" | "tech_neon" | "editorial_clean" | "custom"`
- `world_id?`: string | null *(l'un des 8 Worlds Plateau optionnel)*
- `background_blur_px?`: number `0.0..=24.0` *(défaut `0.0`)*
- `contrast?`: number `0.5..=2.0` *(défaut `1.0`)*
- `saturation?`: number `0.0..=2.0` *(défaut `1.0`)*
- `vignette?`: number `0.0..=1.0` *(défaut `0.0`)*
- `light_color_hex?`: string *(ex. `#ffcf87`)*
- `light_x_percent?`: number `0.0..=100.0`
- `light_y_percent?`: number `0.0..=100.0`
- `light_intensity?`: number `0.0..=1.5`
- `light_radius_percent?`: number `8.0..=120.0`
- `headline?`: string *(max 120 caractères)*
- `badge?`: string *(max 40 caractères)*
- `accent_color_hex?`: string *(ex. `#facc15`)*
- `dry_run?`: boolean *(défaut `false`)*

### 1.2 Implémentation Rust (`src/editing_studio/thumbnail_composer.rs`)
1. **Résolution du dossier de sortie :**
   - Résoudre la racine du dossier projet de façon déterministe :
     - Si le projet existe dans le registre (`Database::open()` -> `list_project_registry`), résoudre `discover_canonical_project_root().join(&folder_id).join("thumbnails")` ;
     - Sinon (ou en environnement de test isolé sans dossier projet sur disque), utiliser un helper injectable `export_thumbnail_to_dir(req: &ThumbnailExportRequest, output_dir: &Path, dry_run: bool) -> Result<ThumbnailExportResult, String>` (avec repli runtime `desktop_data::local_root_os().join("TrackContent/Desktop/thumbnails").join(sanitize(&req.project_id))`).
   - **Sécurité chemin :** refuser tout `output_name` contenant `/`, `\`, `..` ou vide après sanitisation (`sanitize_slug`, max 64 chars).
   - **Sécurité base64 :** limiter la taille décodée de `image_data_base64` à **16 Mio** maximum.
2. **Validation stricte (`validate_thumbnail_request`) :**
   - `schema_version == "frame-review-thumbnail-export.v1"`
   - `project_id` non vide (validé via `validate_id`)
   - Au moins l'un de `source_image_path` ou `image_data_base64` fourni
   - `width` dans `320..=3840`, `height` dans `180..=2160`
   - `background_blur_px` fini dans `0.0..=24.0`, `contrast` dans `0.5..=2.0`, `saturation` dans `0.0..=2.0`, `vignette` dans `0.0..=1.0`, `light_intensity` dans `0.0..=1.5`, `light_radius_percent` dans `8.0..=120.0`.
   - Si `world_id` est `Some(wid)` non vide, vérifier `find_stage_world_preset(wid).is_some()`.
3. **Pipeline de rendu/export pur Rust (`export_thumbnail_to_dir`) :**
   - **Mode `image_data_base64` (issu du Canvas 1280×720 UI v2) :**
     - Supprimer le préfixe optionnel `data:image/...;base64,`, décoder via `base64::engine::general_purpose::STANDARD`, ouvrir avec `image::load_from_memory`.
     - Si les dimensions diffèrent de `(width, height)`, redimensionner en *cover* (`resize_to_fill(width, height, FilterType::Lanczos3)`).
   - **Mode `source_image_path` (CLI headless pur agent) :**
     - Vérifier que le fichier existe et est un fichier régulier, ouvrir avec `image::open(path)`, recadrer en *cover* `resize_to_fill(width, height, FilterType::Lanczos3)`.
     - Appliquer les traitements demandés :
       - Si `background_blur_px > 0.1` : `image::imageops::blur(&rgba, background_blur_px * 0.6)`.
       - Appliquer en une passe pixel par pixel : `contrast`, `saturation` (interpolation luminance Rec.709), teinte/vignettage (`vignette` + éventuel `world_id` via `find_stage_world_preset`), et halo lumineux radial additif/screen (`light_color_hex`, `light_x_percent`, `light_y_percent`, `light_intensity`, `light_radius_percent`).
       - Si `headline` est non vide : dessiner un léger bandeau dégradé sombre en bas (`bottom 22%`) + ligne d'accent colorée (`accent_color_hex`, 6 px) pour que la sortie headless reflète le cadrage miniature demandé.
   - **Mode `dry_run == true` :** exécute toute la validation + vérification d'existence de la source + calcul du chemin cible prévu, mais **n'écrit aucun dossier ni fichier sur disque** (`file_size_bytes: 0`, `sha256: ""`).
   - **Écriture atomique (`dry_run == false`) :**
     - `create_dir_all(output_dir)` ; encoder en PNG (`ImageFormat::Png`) ou JPEG qualité 92 (`JpegEncoder::new_with_quality(&mut buf, 92)`) en mémoire ; calculer `sha256` hex ; écrire les octets dans `<output_dir>/<slug>-<unix_ms>.(png|jpg)`.
     - Retourner `ThumbnailExportResult { ok: true, dry_run, output_path, width, height, format, file_size_bytes, sha256, preset, world_id }`.
4. **4 tests unitaires dans `thumbnail_composer.rs` :**
   - `thumbnail_request_validation_rejects_bad_schema_and_bounds`
   - `thumbnail_export_dry_run_creates_no_file`
   - `thumbnail_export_from_source_image_writes_1280x720_png_with_sha256`
   - `thumbnail_export_from_base64_writes_jpg_and_sanitizes_name`

---

## Étape 2 — RPC, CLI, Schéma embarqué & Registre SSOT

1. **RPC (`src/ui_bridge/studio_frame_review.rs` + `src/ui_bridge/handlers/studio_dispatch.rs`) :**
   - Ajouter `handle_thumbnail_export(project_id: &str, params: &Value) -> RpcResult` qui accepte les paramètres camelCase ou snake_case (`imageDataBase64`/`image_data_base64`, `sourceImagePath`/`source_image_path`, `outputName`/`output_name`, `format`, `width`, `height`, `preset`, `worldId`/`world_id`, `backgroundBlurPx`/`background_blur_px`, `contrast`, `saturation`, `vignette`, `headline`, `badge`, `accentColorHex`/`accent_color_hex`, `lightColorHex`/`light_color_hex`, `lightXPercent`/`light_x_percent`, `lightYPercent`/`light_y_percent`, `lightIntensity`/`light_intensity`, `dryRun`/`dry_run`), renseigne `schema_version = "frame-review-thumbnail-export.v1"` et `project_id`, et appelle `thumbnail_composer::export_project_thumbnail(&req, dry_run)`.
   - Router `"studio.frame_review.thumbnail_export"` dans `studio_dispatch.rs`.
2. **CLI (`src/agent_cli/editing_studio.rs` & `src/agent_cli.rs`) :**
   - Ajouter dans `handle_editing_studio_cli` :
     - `["frame-review", "thumbnail-export", request_path]`
     - `["frame-review", "thumbnail-export", request_path, "--dry-run"]`
   - Ajouter `"editing-studio frame-review thumbnail-export <request.json> [--dry-run]"` dans `COMMANDS` et dans `src/agent_cli.rs::print_help()` (**vérifier `src/agent_cli.rs < 69 632 o`**).
3. **Schéma & Registre Agent :**
   - Ajouter `schema!("frame-review-thumbnail-export.v1.schema.json")` dans `src/agent_cli/schemas.rs::SCHEMAS`.
   - Ajouter dans `src/agent_registry/catalog_cli_stage.rs` l'entrée `cli.editing_studio.frame_review.thumbnail_export` :
     - `domain: Domain::Motion` (ou `Domain::Review` si existant dans `Domain`), `category: Category::Generate`, `schema_id: Some("frame-review-thumbnail-export.v1")`, `ui_rpc_equivalents: &["studio.frame_review.thumbnail_export"]`, `aliases: &["thumbnail-export", "miniature youtube", "frame-review thumbnail"]`, `keywords: &["editing-studio", "frame-review", "thumbnail", "miniature", "1280x720", "youtube", "export"]`.
   - Ajouter `"cli.editing_studio.frame_review.thumbnail_export"` dans `src/agent_registry/tests.rs::agent_full_coverage_contract`.

---

## Étape 3 — Studio Miniature YouTube 1280×720 dans `Frame sélectionnée` (UI v2)

### 3.1 Helper pur de rendu Canvas 1280×720 (`thumbnailComposerHelpers.ts`)
- Définir `ThumbnailComposerState` et les **3 presets 1-clic** (`THUMBNAIL_PRESETS`) :
  1. `documentary_punch` (*Documentaire Choc*) : `worldId: 'doc_old_paper'`, `backgroundBlurPx: 2.5`, `contrast: 1.18`, `saturation: 1.12`, `vignette: 0.55`, `headlineColor: '#facc15'`, `strokeColor: '#09090b'`, `accentColor: '#ef4444'`, `headlineTiltDeg: -2.5`, `lightColor: '#ffcf87'`, `lightIntensity: 0.45`.
  2. `tech_neon` (*Tech Néon*) : `worldId: 'tech_neon'`, `backgroundBlurPx: 3.0`, `contrast: 1.24`, `saturation: 1.28`, `vignette: 0.48`, `headlineColor: '#f8fafc'`, `strokeColor: '#020617'`, `accentColor: '#38bdf8'`, `headlineTiltDeg: 0`, `lightColor: '#38bdf8'`, `lightIntensity: 0.62`.
  3. `editorial_clean` (*Éditorial Épuré*) : `worldId: 'clean_studio'`, `backgroundBlurPx: 1.5`, `contrast: 1.10`, `saturation: 1.05`, `vignette: 0.25`, `headlineColor: '#ffffff'`, `strokeColor: '#111827'`, `accentColor: '#f97316'`, `headlineTiltDeg: 0`, `lightColor: '#fef3c7'`, `lightIntensity: 0.30`.
- Implémenter `renderThumbnailToCanvas(ctx: CanvasRenderingContext2D, sourceImg: HTMLImageElement | null, state: ThumbnailComposerState, world: StageWorldConfig | null, includeYoutubeSafeGuides: boolean)`:
  1. Remplit le fond `1280×720` avec le dégradé du `world` actif (ou `#0f172a` par défaut).
  2. Dessine `sourceImg` en mode *cover* 16:9 avec `ctx.filter = blur(...) contrast(...) saturate(...)` (remis à `'none'` ensuite).
  3. Dessine le halo lumineux radial (`lightX`, `lightY`, `lightRadius`, `lightColor`, `lightIntensity`) en `globalCompositeOperation = 'screen'`.
  4. Applique le vignettage radial (`vignette`).
  5. Si `state.headline.trim()` : dessine un dégradé de lisibilité discret derrière le texte, puis le texte multi-ligne (`max 2–3 lignes`, police bold `Impact, 'Segoe UI', system-ui, sans-serif`, `lineJoin = 'round'`, contour épais `strokeText` + ombre + `fillText`, avec inclinaison `headlineTiltDeg` et option `highlightBox` surligné jaune/accent).
  6. Si `state.badge.trim()` : dessine la pastille badge en haut à gauche (`accentColor` + texte gras majuscules).
  7. Si `includeYoutubeSafeGuides === true` (aperçu uniquement, **jamais** lors de l'export `toDataURL`) : dessine un discret rectangle pointillé en bas à droite (`1280 - 190, 720 - 76, 166, 52`, libellé `00:00 YouTube`) pour éviter que le badge de durée YouTube masque le titre.

### 3.2 Composant `FrameReviewThumbnailComposer.svelte` & intégration dans `StudioFrameReviewView.svelte`
- Dans `frameReviewStore.svelte.ts` :
  - Ajouter `thumbnailMode = $state(false)` et `lastThumbnailExport = $state<{ output_path: string; width: number; height: number; format: string; file_size_bytes: number } | null>(null)`.
  - Ajouter `exportThumbnail(payload: Record<string, unknown>)` appelant `bridge.call('studio.frame_review.thumbnail_export', { projectId: this.projectId, ...payload })`, qui met à jour `lastThumbnailExport` et affiche un toast `app.notify('success', ...)` (ou erreur).
- Dans `StudioFrameReviewView.svelte` (< 38 000 o) :
  - Dans `.preview-toolbar`, ajouter un bouton compact :
    ```svelte
    <button
      type="button"
      class="btn sm"
      class:primary={frameReview.thumbnailMode}
      onclick={() => (frameReview.thumbnailMode = !frameReview.thumbnailMode)}
    >
      {frameReview.thumbnailMode ? 'Retour révision' : 'Miniature 1280×720'}
    </button>
    ```
  - Quand `frameReview.thumbnailMode` est `true`, afficher `<FrameReviewThumbnailComposer />` à la place de `.frame-review-stage`, en lui passant `sourceImageUrl` résolu depuis la frame actuellement sélectionnée (`timeline_images` -> `selectedTimelineItem.asset_path`, `design_board` -> `selectedRevision.relative_path`, `video_captures` -> `captureFrames[selectedCaptureIndex].file_path`).
- Dans `FrameReviewThumbnailComposer.svelte` (< 18 Ko, 100 % variables `tokens.css`) :
  - Charge le catalogue des 8 Worlds via `motionWorkspace.loadStageWorldCatalog()`.
  - Hérite au montage des réglages Plateau actifs (`studio.activeComp?.stage_world`, `stage_lights[0]`, et premier `text_clips[0]?.text` si disponible).
  - **Gauche :** `<canvas width="1280" height="720">` responsive (ratio `16/9`), case `Repère durée YouTube`, bouton `Capturer le montage actif` (via `studio.capturePreviewPngBase64()`), et bandeau du dernier export avec bouton `Copier chemin`.
  - **Droite :** sélecteur de 3 presets 1-clic, champ `Titre choc` + taille/position Y/inclinaison/surlignage, champ `Badge`, sélecteur `Ambiance (World)`, curseurs `Flou fond (DoF)`, `Contraste`, `Saturation`, `Vignettage`, bloc `Lumière d'accent` (couleur + X/Y + intensité), nom de fichier + format (`PNG` / `JPG`) + bouton primaire **`Exporter miniature 1280×720`**.
  - Lors de l'export : re-rend sur un canvas hors-écran (`includeYoutubeSafeGuides = false`), extrait `canvas.toDataURL(...)`, et appelle `frameReview.exportThumbnail(...)`.

---

## Étape 4 — Portes de Validation Finale & Clôture Qualité 6/6 (TOUTES à code retour 0)

Fermer d'abord toute instance de `track-content-desktop.exe`, puis exécuter **séquentiellement** dans cet ordre exact et consigner toutes les sorties réelles et tailles exactes dans **`native/track-content-desktop/docs/stage-director-evolution/LOT-D4-REPORT.md`** :

1. **Contrôle UTF-8, fichiers protégés & tailles :**
   - `0` occurrence de mojibake (`ðŸ`, `Ã©`, `Ã¨`, `â€™`, `ï¿½`) dans `native/track-content-desktop/resources/ui-v2/src/`.
   - **6 fichiers protégés strictement intacts :** `Cargo.toml` (`3 346` o), `Cargo.lock`, `studio.svelte.ts` (`44 995` o), `state.svelte.ts` (`31 917` o), `StudioPreviewStage.svelte` (`44 599` o), `composition.rs` (`152 056` o).
   - **0 fichier UI v2 > 45 Ko (`46 080` o)** ; `StudioFrameReviewView.svelte` < `38 000` o ; `FrameReviewThumbnailComposer.svelte` < `18 432` o ; `src/agent_cli.rs` < `69 632` o ; **0 fichier Rust > 200 Ko** (hors `storage.rs`).
   - **0 `#[allow(dead_code)]` ajouté.**
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build`** -> code `0` (`0` erreur, `dist/index.html` synchronisé).
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`** -> code `0`.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings`** -> code `0` (`0` warning).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`** -> code `0` (`0` échec, incluant les 4 tests `thumbnail_composer::tests`, `agent_full_coverage_contract`, `registry_schema_refs_exist_in_embedded_schemas`, `parity_contract_tests`).
6. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2`** -> code `0`.
7. **Smoke tests CLI réels (coller les sorties exactes dans `LOT-D4-REPORT.md`) :**
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent schema frame-review-thumbnail-export.v1` -> code `0`.
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent search "thumbnail miniature 1280" --limit 5` -> retourne `cli.editing_studio.frame_review.thumbnail_export` en tête.
8. **Porte de Maintenance Unifiée (BLOQUANT CLÔTURE DU PLAN D1–D4) :**
   ```powershell
   powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2
   ```
   -> **6/6 PASS (`FAIL: 0, WARN: 0`)**.
