# LOT-X5-SPEC — Convergence WYSIWYG WebGL 2 (`visual_fx_ir.v1`), Transitions sur Jonctions, Filtres/LUTs & Calques d'Ajustement, Effets de Texte (`ART`)

Date : 2026-12-17  
Plan directeur : `native/track-content-desktop/docs/studio-experience-evolution/MASTER-PLAN.md`  
Tâches couvertes : **T18** (IR déclarative unique `visual_fx_ir.v1` + évaluateur WebGL 2 GLSL ES 3.00 partagé aperçu/export) · **T19** (8 transitions pro sur jonctions + clic/DnD + CLI/RPC) · **T20** (8 Filtres/LUTs + réglages couleur + Calques d'ajustement globaux + `StudioAdjustmentPanel.svelte`) · **T21** (10 Effets de texte `ART` + 6 Modèles éditoriaux visuels dans `StudioCatalog`).  
Objectif : **Garantir que transitions, filtres/LUTs, calques d'ajustement et styles texte `ART` s'évaluent depuis une seule IR déclarative (`visual_fx_ir.v1`) partagée entre l'aperçu temps réel UI v2 (WebGL 2 pur sans nouvelle dépendance npm/Cargo) et l'export MP4 (`composition-renderer.js`), avec parité 100 % Agent-First.**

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
- **Zéro dépendance externe ajoutée :** WebGL 2 natif navigateur (`GLSL ES 3.00`) uniquement côté frontend ; Rust pur côté backend ; bloc auto-contenu dans `composition-renderer.js` (aucun `require("./nouveau-fichier.js")` qui risquerait d'être oublié par `Build-DesktopPackage.ps1`).
- **100 % `tokens.css` (Clair & Sombre) :** **0** nouvelle couleur hexadécimale ni `rgba(...)` codée en dur dans UI v2 (`color-mix(in srgb, var(...) X%, transparent)` autorisé ; les couleurs de rendu vidéo/texte restent dans les données Rust `previewStyle` / `TextClip`).
- **Zéro warning & Zéro code mort :** `pnpm check` = `0 errors and 0 warnings`, `cargo clippy --bins --tests -- -D warnings` = `0 warning`, `0 #[allow(dead_code)]`, `0 std::process::Command::new` brut.
- **Modularité stricte :**
  - `src/editing_studio/visual_fx_ir.rs` : **`< 26 000` octets**
  - `src/editing_studio/text_art_presets.rs` : **`< 16 000` octets**
  - `src/ui_bridge/studio_x5_ops.rs` : **`< 16 000` octets**
  - `src/agent_cli/editing_studio/visual_fx.rs` : **`< 16 000` octets**
  - `src/editing_studio/catalog.rs` : **`< 26 000` octets** *(déléguer dans `visual_fx_ir.rs` et `text_art_presets.rs`)*
  - `src/editing_studio/catalog_sources.rs` : **`< 18 000` octets**
  - `src/editing_studio/composition.rs` : **`< 156 000` octets** *(+3 champs `#[serde(default)]` uniquement)*
  - `resources/ui-v2/src/lib/studio/visualFxWebgl2.ts` : **`< 15 000` octets**
  - `resources/ui-v2/src/lib/studio/studioX5.svelte.ts` : **`< 9 000` octets**
  - `resources/ui-v2/src/components/studio/StudioAdjustmentPanel.svelte` : **`< 12 000` octets**
  - `resources/ui-v2/src/components/studio/StudioMontageView.svelte` : **`< 21 000` octets**
  - `resources/ui-v2/src/components/studio/preview/previewMediaSync.ts` : **`< 9 500` octets**
  - `resources/ui-v2/src/components/studio/preview/previewHelpers.ts` : **`< 14 000` octets**
  - `0` fichier Rust `> 204 800 o`, `0` fichier UI v2 `> 46 080 o`.

### Nouveaux fichiers à créer (10 fichiers)
1. `native/track-content-desktop/src/editing_studio/visual_fx_ir.rs` *(T18 + T19 + T20, `< 26 000 o`)*
2. `native/track-content-desktop/src/editing_studio/text_art_presets.rs` *(T21, `< 16 000 o`)*
3. `native/track-content-desktop/src/ui_bridge/studio_x5_ops.rs` *(T18–T20 RPC, `< 16 000 o`)*
4. `native/track-content-desktop/src/agent_cli/editing_studio/visual_fx.rs` *(T18–T20 CLI, `< 16 000 o`)*
5. `native/track-content-desktop/schemas/visual-fx-ir.v1.schema.json` *(T18)*
6. `native/track-content-desktop/schemas/studio-transitions-request.v1.schema.json` *(T19)*
7. `native/track-content-desktop/schemas/studio-grade-request.v1.schema.json` *(T20)*
8. `native/track-content-desktop/resources/ui-v2/src/lib/studio/visualFxWebgl2.ts` *(T18 WebGL 2 GLSL ES 3.00 + évaluateur IR, `< 15 000 o`)*
9. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioX5.svelte.ts` *(T19 + T20 store, `< 9 000 o`)*
10. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioAdjustmentPanel.svelte` *(T20 panneau `Ajustement`, `< 12 000 o`)*

### Rapport de clôture obligatoire
- `native/track-content-desktop/docs/studio-experience-evolution/LOT-X5-REPORT.md`

---

## 1. Étape 1 (T18, T19, T20) — IR Déclarative `visual_fx_ir.v1`, Transitions & Grades (`src/editing_studio/visual_fx_ir.rs`)

Créer `native/track-content-desktop/src/editing_studio/visual_fx_ir.rs` (`< 26 000 o`) et le déclarer `pub mod visual_fx_ir;` dans `src/editing_studio/mod.rs`.

### 1.1 Types canoniques & rétrocompatibilité `Composition`
Dans `src/editing_studio/visual_fx_ir.rs` :
- `pub const VISUAL_FX_IR_SCHEMA_VERSION: u32 = 1;`
- `pub enum TransitionKind` (`#[serde(rename_all = "snake_case")]`) — exactement **8 transitions pro** :
  - `CrossDissolve` ("Fondu enchaîné", catégorie `"Fondus"`, `0.5 s`)
  - `DipToBlack` ("Fondu au noir", catégorie `"Fondus"`, `0.6 s`)
  - `DipToWhite` ("Fondu au blanc", catégorie `"Fondus"`, `0.5 s`)
  - `SlideLeft` ("Glissement gauche", catégorie `"Mouvement"`, `0.45 s`)
  - `SlideRight` ("Glissement droite", catégorie `"Mouvement"`, `0.45 s`)
  - `WipeLeft` ("Volet linéaire", catégorie `"Géométrie"`, `0.5 s`)
  - `ZoomIn` ("Zoom punch", catégorie `"Mouvement"`, `0.4 s`)
  - `BlurDissolve` ("Fondu flou", catégorie `"Fondus"`, `0.55 s`)
- `pub struct ClipTransition` (`#[serde(rename_all = "snake_case")]`) :
  - `pub transition_id: String`
  - `pub from_clip_id: String`
  - `pub to_clip_id: String`
  - `pub track_id: String`
  - `pub kind: TransitionKind`
  - `pub duration_us: i64` *(borné `200_000..=2_000_000`)*
- `pub enum ColorLutPreset` (`#[serde(rename_all = "snake_case")]`) — exactement **8 LUTs / grades** :
  - `DocNeutral` ("Doc Neutre", catégorie `"Documentaire"`)
  - `WarmCinema` ("Cinéma Chaud", catégorie `"Cinéma"`)
  - `ColdTech` ("Tech Froid", catégorie `"Tech & Data"`)
  - `NoirContrast` ("Noir Contraste", catégorie `"Enquête"`)
  - `TealOrange` ("Teal & Orange", catégorie `"Cinéma"`)
  - `VintagePress` ("Presse Archive", catégorie `"Archive"`)
  - `CleanBright` ("Lumineux Propre", catégorie `"Documentaire"`)
  - `BwArchive` ("Noir & Blanc Archive", catégorie `"Archive"`)
- `pub struct ColorGradeSpec` (`#[serde(rename_all = "snake_case", default)]`) :
  - `pub lut_preset: Option<ColorLutPreset>`
  - `pub exposure: f32` *(`-1.0..=1.0`, défaut `0.0`)*
  - `pub contrast: f32` *(`-1.0..=1.0`, défaut `0.0`)*
  - `pub saturation: f32` *(`-1.0..=1.0`, défaut `0.0`)*
  - `pub temperature: f32` *(`-1.0..=1.0`, défaut `0.0`)*
  - `pub highlights: f32` *(`-1.0..=1.0`, défaut `0.0`)*
  - `pub shadows: f32` *(`-1.0..=1.0`, défaut `0.0`)*
  - `pub vignette: f32` *(`0.0..=1.0`, défaut `0.0`)*
  - `pub fade: f32` *(`0.0..=1.0`, défaut `0.0`)*
  - `pub intensity: f32` *(`0.0..=1.0`, défaut `1.0`)*
  - Exposer `ColorGradeSpec::from_lut_preset(preset: ColorLutPreset) -> Self` et `ColorGradeSpec::sanitized(self) -> Self` (clamp de tous les champs).
- `pub struct AdjustmentLayerClip` (`#[serde(rename_all = "snake_case")]`) :
  - `pub layer_id: String`
  - `pub name: String`
  - `pub start_us: i64`
  - `pub duration_us: i64`
  - `pub enabled: bool`
  - `pub grade: ColorGradeSpec`
- Dans `src/editing_studio/composition.rs` : ajouter uniquement ces 3 champs rétrocompatibles `#[serde(default)]` sur `Composition` (sans changer `COMPOSITION_SCHEMA_VERSION`) :
  - `pub clip_transitions: Vec<super::visual_fx_ir::ClipTransition>,`
  - `pub clip_color_grades: BTreeMap<String, super::visual_fx_ir::ColorGradeSpec>,`
  - `pub adjustment_layers: Vec<super::visual_fx_ir::AdjustmentLayerClip>,`

### 1.2 Compilateur IR & Opérations Déterministes (`visual_fx_ir.rs`)
- `pub struct VisualFxIrV1` (`#[serde(rename_all = "camelCase")]`) : `{ schemaVersion: u32, compositionId: String, revision: u64, transitions: Vec<ClipTransition>, clipGrades: BTreeMap<String, ColorGradeSpec>, adjustmentLayers: Vec<AdjustmentLayerClip> }`.
- `pub fn compile_visual_fx_ir(comp: &Composition) -> VisualFxIrV1` : filtre les transitions dont les clips existent toujours, assainit chaque `ColorGradeSpec` (`sanitized()`), trie les calques par `start_us`.
- `pub fn resolve_cut_junction_for_transition(comp: &Composition, playhead_us: i64, clip_id: Option<&str>) -> Result<(String, String, String), String>` :
  - Collecte tous les clips visuels (`video_clips` + `image_clips`) regroupés par `track_id`, triés par `start_us`.
  - Si `clip_id` est fourni, cherche une paire contiguë `(from, to)` sur la même piste impliquant `clip_id` (écart `|from_end - to_start| <= 100_000 µs`).
  - Sinon, choisit la paire contiguë dont la jonction `from_end` est la plus proche de `playhead_us`.
  - Retourne `Err("Aucune jonction contiguë entre deux clips visuels sur une même piste.")` si aucune paire n'existe.
- `pub fn upsert_transition_in_comp(comp: &mut Composition, from_clip_id: Option<&str>, to_clip_id: Option<&str>, kind: TransitionKind, duration_us: i64, playhead_us: i64) -> Result<ClipTransition, String>` :
  - Remplace toute transition existante sur la même paire `(from_clip_id, to_clip_id)` ou en crée une nouvelle (`duration_us` clampé `200_000..=2_000_000`, et borné à la moitié du clip le plus court).
- `pub fn remove_transition_in_comp(comp: &mut Composition, transition_id: &str) -> Result<bool, String>`
- `pub fn apply_grade_in_comp(comp: &mut Composition, clip_id: Option<&str>, grade: ColorGradeSpec) -> Result<String, String>` : résout le clip cible (`clip_id` ou premier clip vidéo/image), insère `grade.sanitized()` dans `comp.clip_color_grades`.
- `pub fn clear_grade_in_comp(comp: &mut Composition, clip_id: &str) -> bool`
- `pub fn create_adjustment_layer_in_comp(comp: &mut Composition, name: &str, start_us: i64, duration_us: i64, grade: ColorGradeSpec) -> Result<AdjustmentLayerClip, String>`
- `pub fn delete_adjustment_layer_in_comp(comp: &mut Composition, layer_id: &str) -> bool`
- `pub fn evaluate_effective_grade_at_time(comp: &Composition, clip_id: &str, time_us: i64) -> Option<ColorGradeSpec>` : compose le grade du clip + les `adjustment_layers` actifs (`enabled && start_us <= time_us && time_us < start_us + duration_us`).

---

## 2. Étape 2 (T21) — 10 Effets de Texte `ART` & 6 Modèles Éditoriaux Visuels (`src/editing_studio/text_art_presets.rs`)

Créer `native/track-content-desktop/src/editing_studio/text_art_presets.rs` (`< 16 000 o`) et le déclarer `pub mod text_art_presets;` dans `src/editing_studio/mod.rs`.

1. **10 Styles `ART` (`pub fn text_art_catalog() -> &'static [TextArtPresetInfo]`) :**
   - `art_gold_cinema` ("Or Cinéma"), `art_cyan_neon` ("Néon Cyan"), `art_press_red` ("Flash Presse"), `art_editorial_serif` ("Éditorial Ivoire"), `art_highlight_marker` ("Surligneur Jaune"), `art_outline_bold` ("Contour Épais"), `art_glass_card` ("Verre Sombre"), `art_terminal_green` ("Terminal Code"), `art_amber_alert` ("Alerte Ambre"), `art_minimal_shadow` ("Minimal Ombre").
   - `pub fn apply_text_art_preset(comp: &mut Composition, slug: &str, start_us: i64) -> Result<String, String>` : pose un `TextClip` + `TextTreatment` complet (couleurs, contour, ombre, fond, cadre, rayon) sur piste `"Texte"`.
2. **6 Modèles Éditoriaux Visuels (`pub fn text_editorial_templates() -> &'static [EditorialTextTemplateInfo]`) :**
   - `tpl_chapter_card` ("Carton Chapitre" — badge numéro + titre), `tpl_pull_quote` ("Citation Presse" — citation + auteur), `tpl_key_metric` ("Chiffre Clé" — valeur géante + légende), `tpl_source_archive` ("Source & Archive" — bandeau date + source), `tpl_lower_third` ("Lower-Third Intervenant" — nom + rôle), `tpl_breaking_alert` ("Encadré Alerte" — badge + message).
   - `pub fn apply_editorial_text_template(comp: &mut Composition, slug: &str, start_us: i64) -> Result<Vec<String>, String>` : crée les 2 `TextClip` + `TextTreatment` coordonnés sur piste `"Texte"` et les regroupe dans une `CompositionSequence` nommée.
3. **Intégration `StudioCatalog` (`catalog.rs`, `catalog_sources.rs`, `studio-catalog-request.v1.schema.json`) :**
   - Ajouter `CatalogDomain::Transitions` (`"transitions"`) dans `catalog.rs` et `studio-catalog-request.v1.schema.json`.
   - Dans `catalog_sources.rs` :
     - `collect_transitions(favorites)` → expose les 8 transitions (`id: "transition:<slug>"`, `domain: "transitions"`).
     - Enrichir `collect_filters_worlds(favorites)` avec les 8 LUTs (`id: "lut:<slug>"`, catégorie `"Filtres & LUTs"`).
     - Enrichir `collect_text_styles(favorites)` avec les 10 `text_art:<slug>` (catégorie `"Effets ART"`) et les 6 `text_tpl:<slug>` (catégorie `"Modèles éditoriaux"`).
   - Dans `catalog.rs::apply_catalog_item_to_composition` : déléguer `transition:` → `visual_fx_ir::upsert_transition_in_comp`, `lut:` → `visual_fx_ir::apply_grade_in_comp`, `text_art:` → `text_art_presets::apply_text_art_preset`, `text_tpl:` → `text_art_presets::apply_editorial_text_template`.

---

## 3. Étape 3 — Parité Export MP4 (`composition-renderer.js`) & Évaluateur WebGL 2 UI v2 (`visualFxWebgl2.ts`)

### 3.1 Parité Export MP4 (`src/editing_studio/composition-renderer.js`)
- Ajouter un bloc auto-contenu **`// visual_fx_ir.v1`** dans `composition-renderer.js` (sans dépendance externe ni `require` relatif) :
  1. Lecture tolérante de `clipTransitions` / `clip_transitions`, `clipColorGrades` / `clip_color_grades`, et `adjustmentLayers` / `adjustment_layers` (défaut vide si absents — zéro casse sur les compositions existantes).
  2. Helper `evaluateVisualFxGradeAtTime(comp, clipId, timeUs)` combinant le grade clip + les calques d'ajustement actifs sur les mêmes coefficients que `visual_fx_ir.rs` et `visualFxWebgl2.ts`.
  3. Helper `evaluateVisualFxTransitionAtTime(comp, clipId, timeUs)` appliquant l'alpha/translation/scale/blur/clip-rect sur les 8 `TransitionKind` lors du rendu d'une frame à la jonction.
  4. Application du grade effectif sur le pipeline de filtres/matrice couleur du clip lors du rendu export.
- Dans les tests unitaires de `src/editing_studio/visual_fx_ir.rs` : ajouter un test contractuel `composition_renderer_supports_visual_fx_ir_v1_tokens` vérifiant via `include_str!("composition-renderer.js")` que les tokens `"visual_fx_ir.v1"`, `"clip_transitions"`, `"clip_color_grades"`, `"adjustment_layers"`, `"cross_dissolve"`, `"dip_to_black"`, `"teal_orange"` sont présents.

### 3.2 Évaluateur WebGL 2 Pur & Parité Aperçu (`resources/ui-v2/src/lib/studio/visualFxWebgl2.ts`, `< 15 000 o`)
- Exporter :
  - `export const VISUAL_FX_WEBGL2_FRAGMENT_SHADER: string` (shader GLSL ES 3.00 pur prenant `u_tex`, `u_exposure`, `u_contrast`, `u_saturation`, `u_temperature`, `u_highlights`, `u_shadows`, `u_vignette`, `u_fade`, `u_intensity`, `u_transitionKind`, `u_progress`).
  - `export function isWebgl2Available(): boolean` (détection sûre sans lever d'exception hors navigateur).
  - `export class VisualFxWebgl2Renderer` (compile le programme GLSL ES 3.00 à la demande, applique `renderFrame(source, grade, transition)`, libère proprement les ressources sur `dispose()` et gère `webglcontextlost`).
  - `export function evaluateEffectiveGradeAtTime(comp: ExtendedComposition | null, clipId: string, timeUs: number): ColorGradeSpec | null` (exact miroir TS de `visual_fx_ir::evaluate_effective_grade_at_time`).
  - `export function evaluateTransitionVisualAtTime(comp: ExtendedComposition | null, clipId: string, timeUs: number): { opacityMul: number; translateXPct: number; scaleMul: number; blurPx: number; clipPath: string; dipColor: string | null; dipOpacity: number } | null` (exact miroir des 8 transitions).
  - `export function gradeSpecToCssFilter(grade: ColorGradeSpec | null): { filter: string; vignetteIntensity: number }` (convertit `ColorGradeSpec` en filtre déterministe de parité).
- **Intégration dans `previewHelpers.ts` & `previewMediaSync.ts` :**
  - Dans `previewHelpers.ts` : ajouter le cas manquant `coloradjust` dans `computeClipEffectsStyle` (corrige la divergence existante sur `color_adjust`).
  - Dans `previewMediaSync.ts` : combiner dans `computeVisualLayerStyle` le résultat de `evaluateEffectiveGradeAtTime` (`gradeSpecToCssFilter`) et `evaluateTransitionVisualAtTime` (opacité, glissement, zoom, flou, `clip-path: inset(...)` pour `wipe_left`) afin que chaque transition, filtre LUT et calque d'ajustement soit **immédiatement visible en temps réel dans l'aperçu** sans alourdir `StudioPreviewStage.svelte`.

---

## 4. Étape 4 — Parité 100 % Agent-First (Schémas v1 + RPC + CLI + SSOT + Garde-Bail)

1. **Schémas JSON v1 (Draft 2020-12, `additionalProperties: false`, enregistrés dans `src/agent_cli/schemas.rs`) :**
   - `schemas/visual-fx-ir.v1.schema.json`
   - `schemas/studio-transitions-request.v1.schema.json`
   - `schemas/studio-grade-request.v1.schema.json`
   - Mettre à jour `schemas/studio-catalog-request.v1.schema.json` : ajouter `"transitions"` dans `domain.enum`.
2. **Handlers RPC (`src/ui_bridge/studio_x5_ops.rs`, `< 16 000 o` + dispatch dans `src/ui_bridge/handlers/studio_dispatch.rs`) :**
   - `studio.visual_fx_ir.compile`
   - `studio.transitions.list`
   - `studio.transitions.set` *(émet `PushEvent::new("studio.composition.updated", ...)`)*
   - `studio.transitions.remove` *(émet `PushEvent::new("studio.composition.updated", ...)`)*
   - `studio.grade.apply` *(émet `PushEvent::new("studio.composition.updated", ...)`)*
   - `studio.grade.clear` *(émet `PushEvent::new("studio.composition.updated", ...)`)*
   - `studio.adjustment_layer.list`
   - `studio.adjustment_layer.create` *(émet `PushEvent::new("studio.composition.updated", ...)`)*
   - `studio.adjustment_layer.delete` *(émet `PushEvent::new("studio.composition.updated", ...)`)*
3. **Garde-bail (`src/workspace_leases/guard.rs`) :**
   - Ajouter `"studio.visual_fx_ir.compile"`, `"studio.transitions.list"`, `"studio.adjustment_layer.list"` dans `READ_METHODS`.
4. **CLI (`src/agent_cli/editing_studio/visual_fx.rs`, `< 16 000 o` + routage dans `src/agent_cli/editing_studio.rs` & `src/agent_cli.rs`) :**
   - `editing-studio visual-fx ir [--project <id>] [--composition <id>]`
   - `editing-studio transitions list [--project <id>] [--composition <id>]`
   - `editing-studio transitions set --kind <slug> [--duration-ms <n>] [--from-clip <id>] [--to-clip <id>] [--playhead-us <us>] [--project <id>] [--composition <id>]`
   - `editing-studio transitions remove --id <transition_id> [--project <id>] [--composition <id>]`
   - `editing-studio grade apply [--lut <slug>] [--clip-id <id>] [--exposure <f>] [--contrast <f>] [--saturation <f>] [--temperature <f>] [--vignette <f>] [--intensity <f>] [--project <id>] [--composition <id>]`
   - `editing-studio grade clear --clip-id <id> [--project <id>] [--composition <id>]`
   - `editing-studio adjustment-layer list [--project <id>] [--composition <id>]`
   - `editing-studio adjustment-layer create --name <nom> [--lut <slug>] [--start-us <us>] [--duration-us <us>] [--project <id>] [--composition <id>]`
   - `editing-studio adjustment-layer delete --id <layer_id> [--project <id>] [--composition <id>]`
   *(Résolution automatique de `active_project_id` lorsque `--project` est omis.)*
5. **Registre SSOT (`src/agent_registry/catalog_cli_studio_ext.rs`) :**
   - Enregistrer les **8 actions CLI** (`cli.editing_studio.visual_fx.ir`, `cli.editing_studio.transitions.list`, `.set`, `.remove`, `cli.editing_studio.grade.apply`, `.clear`, `cli.editing_studio.adjustment_layer.list`, `.create`) avec leurs schémas, tags FR/EN et `rpc_method` correspondants.
6. **Tests unitaires hors-ligne obligatoires (minimum 12 nouveaux tests) :**
   - `visual_fx_ir.rs` (8 tests) : compilation IR, détection de jonction contiguë, upsert/suppression transition + bornage durée, presets LUT + clamp `sanitized()`, composition grade clip + calque d'ajustement actif à `time_us`, rejet si aucune jonction, et contrat `composition_renderer_supports_visual_fx_ir_v1_tokens`.
   - `text_art_presets.rs` (4 tests) : 10 styles ART distincts avec `TextTreatment`, 6 modèles éditoriaux créant 2 clips + `CompositionSequence`, erreur sur slug inconnu, et intégration via `apply_catalog_item_to_composition`.

---

## 5. Étape 5 — UI v2 (`Transitions`, `Filtres`, `Ajustement`, `Texte ART` & Drag-and-Drop, 100 % `tokens.css`)

1. **Store `resources/ui-v2/src/lib/studio/studioX5.svelte.ts` (`< 9 000 o`) :**
   - Méthodes : `setTransition(kind, durationMs?)`, `removeTransition(id)`, `applyGrade(grade, clipId?)`, `clearGrade(clipId)`, `createAdjustmentLayer(name, grade)`, `deleteAdjustmentLayer(layerId)`, `listTransitions()`, `listAdjustmentLayers()`.
2. **Composant `StudioAdjustmentPanel.svelte` (`< 12 000 o`, 100 % `tokens.css`) :**
   - Utilisé sur l'onglet **`Ajustement`** de `StudioMontageView.svelte`.
   - Section 1 : 8 boutons LUT 1-clic (`Doc Neutre`, `Cinéma Chaud`, `Tech Froid`, `Noir Contraste`, `Teal & Orange`, `Presse Archive`, `Lumineux Propre`, `N&B Archive`).
   - Section 2 : 6 curseurs fins (`Exposition`, `Contraste`, `Saturation`, `Température`, `Vignette`, `Intensité`) appliqués au clip sélectionné + bouton **`Appliquer au clip`** et **`Réinitialiser`**.
   - Section 3 : **`Calques d'ajustement globaux`** — champ nom + bouton **`+ Calque global (5 s)`** à la tête de lecture, et liste des calques existants avec suppression 1-clic.
3. **Câblage `StudioMontageView.svelte` (`< 21 000 o`), `StudioCatalogBrowser.svelte`, `timelineDrag.ts` & `timelineHelpers.ts` :**
   - Dans `StudioMontageView.svelte` :
     - Onglet `'Transitions'` → `<StudioCatalogBrowser domain="transitions" title="Transitions" subtitle="8 transitions pro posables sur les cuts" workshopView="timeline" workshopLabel="Atelier Motion & Vector" />`
     - Onglet `'Filtres'` → `<StudioCatalogBrowser domain="filters_worlds" title="Filtres, LUTs & Worlds" subtitle="8 LUTs cinéma et ambiances 2.5D" workshopView="timeline" workshopLabel="Mode Plateau 2.5D" />`
     - Onglet `'Ajustement'` → `<StudioAdjustmentPanel />`
     - Onglet `'Texte'` → inchangé sur `domain="text_styles"` (désormais automatiquement enrichi des 10 `Effets ART` et 6 `Modèles éditoriaux`).
   - Dans `StudioCatalogBrowser.svelte` : ajouter `application/x-tc-transition` (si `item.id.startsWith('transition:')`) et `application/x-tc-grade` (si `item.id.startsWith('lut:')`) dans `handleDragStart`.
   - Dans `timelineDrag.ts` & `timelineHelpers.ts` : accepter le dépôt de `application/x-tc-transition` sur une piste/jonction (appelle `studio.mutate('studio.transitions.set', ...)` ou `studioX5.setTransition(...)`) et `application/x-tc-grade` sur un clip.
4. **Parité (`src/ui_bridge/parity_contract_tests.rs`) :**
   - Ajouter les **10 nouveaux fichiers** dans `expected_paths`.

---

## 6. Portes de Validation Séquentielles Obligatoires (8 cœurs logiques, TOUTES à code retour 0)

Exécuter dans cet ordre exact puis rédiger `native/track-content-desktop/docs/studio-experience-evolution/LOT-X5-REPORT.md` :

1. **Intégrité des 11 fichiers protégés, tailles exactes & hygiène CSS :**
   - Vérifier `0` modification sur les 11 fichiers protégés (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`).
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
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop visual_fx_ir -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop text_art_presets -- --test-threads=1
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
7. **Build `debug` + Smoke Tests CLI réels & Rapport :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio visual-fx ir
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio catalog search --domain transitions
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio catalog search --domain text_styles
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio transitions list
   ```
   Consigner toutes les tailles en octets, les sorties exactes des 7 portes et le contrôle des 11 fichiers protégés dans `native/track-content-desktop/docs/studio-experience-evolution/LOT-X5-REPORT.md`.
