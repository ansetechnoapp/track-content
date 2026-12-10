# LOT-D2-SPEC — Catalogue d'Ambiances (« Worlds »), Lumières Dynamiques Draggables & Parité 3-Moteurs

> **Destinataire :** Agent d'implémentation local.  
> **Date :** 2026-12-10  
> **Plan parent :** `native/track-content-desktop/docs/stage-director-evolution/MASTER-PLAN.md`  
> **Socle vérifié :** Lot D1 100 % clôturé (Audit + 4/4 micro-finitions validés).  
> **Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/stage-director-evolution/LOT-D2-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` (44 995 o)
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` (31 917 o)

### Plafond critique sur `StudioPreviewStage.svelte`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` pèse actuellement **43 947 octets**.
- Toute la logique visuelle et d'interaction des *Worlds* et des *Lumières* réside dans `MotionStageAtmosphereOverlay.svelte` et `motionStageWorldsHelpers.ts`.
- Les ajouts dans `StudioPreviewStage.svelte` ne doivent pas dépasser **8 lignes** afin que le fichier reste **strictement < 44 800 octets**.

### Nouveaux fichiers à créer (4)
1. `native/track-content-desktop/src/editing_studio/stage_worlds.rs` *(modèle SSOT `StageWorldConfig`, `StageLight`, catalogue des 8 Worlds procéduraux, validation, évaluateur `evaluate_stage_light_at` et tests unitaires — < 22 Ko)*
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/motionStageWorldsHelpers.ts` *(catalogue presets lumières, évaluateur JS strictement aligné sur Rust, générateurs CSS/SVG de textures procédurales et filtres — < 12 Ko)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionStageAtmosphereOverlay.svelte` *(calques `backdrop` et `lights` + poignées solaires draggables 60 fps couplées à `● REC` — < 14 Ko)*
4. `native/track-content-desktop/resources/ui-v2/src/components/motion/MotionWorldsView.svelte` *(3e onglet « Ambiances (Worlds) » dans `Bibliothèque Motion` avec filtres, mini-scènes live et bouton « Appliquer au montage actif » — < 14 Ko)*

### Fichiers existants à modifier (19)
1. `native/track-content-desktop/src/editing_studio/mod.rs` *(exposer `pub mod stage_worlds;`)*
2. `native/track-content-desktop/src/editing_studio/composition.rs` *(ajouter `stage_world` et `stage_lights` en `#[serde(default)]`, valider via `validate_stage_worlds_and_lights`, et ajouter le test de parité PixiJS ↔ HyperFrames)*
3. `native/track-content-desktop/src/editing_studio/stage_director.rs` *(ajouter `stage_world` et `stage_lights` optionnels sur `StageDirectorPatch`)*
4. `native/track-content-desktop/src/ui_bridge/studio_stage_ops.rs` *(ajouter `studio.stage.world_list`, `world_apply`, `light_upsert`, `light_delete` + mettre à jour `apply_stage_patch_to_comp` et `handle_export_patch`)*
5. `native/track-content-desktop/src/ui_bridge/motion.rs` *(accepter `mode = "worlds"` dans `motion.set_mode` et exposer `worldCatalog` dans `state_payload`)*
6. `native/track-content-desktop/src/agent_cli/editing_studio/stage_director.rs` *(ajouter `world-list`, `world-apply`, `light-upsert`, `light-delete` et enrichir `show` avec `stage_world`, `stage_lights` et `lights_at_0`)*
7. `native/track-content-desktop/src/agent_cli/editing_studio.rs` *(ajouter les 4 routes `editing-studio stage world-list|world-apply|light-upsert|light-delete` dans `COMMANDS`)*
8. `native/track-content-desktop/src/agent_cli.rs` *(documenter les 4 routes dans `print_help()`)*
9. `native/track-content-desktop/schemas/stage-director-patch.v1.schema.json` *(ajouter `stage_world` et `stage_lights` optionnels)*
10. `native/track-content-desktop/src/agent_registry/catalog_cli_stage.rs` *(enregistrer les 4 nouvelles commandes avec `ui_rpc_equivalents` -> total 10 commandes `cli.editing_studio.stage.*`)*
11. `native/track-content-desktop/src/agent_registry/tests.rs` *(vérifier les 10 commandes `cli.editing_studio.stage.*` dans `agent_full_coverage_contract`)*
12. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrer les 4 nouveaux fichiers dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*
13. `native/track-content-desktop/resources/ui-v2/src/lib/types.ts` *(ajouter les types TS Worlds/Lights et `stage_world?` / `stage_lights?` sur `Composition`)*
14. `native/track-content-desktop/resources/ui-v2/src/lib/motion.svelte.ts` *(étendre `mode` à `'sequences' | 'templates' | 'worlds'` et `worldCatalog`)*
15. `native/track-content-desktop/resources/ui-v2/src/lib/motionWorkspace.svelte.ts` *(ajouter `selectedStageLightId`, `worldCatalog`, `loadStageWorldCatalog`, `applyStageWorld`, `upsertStageLight`, `deleteStageLight`, `recordLightPoseAtPlayhead` via `studio.mutate`)*
16. `native/track-content-desktop/resources/ui-v2/src/components/motion/MotionScreen.svelte` *(ajouter le 3e onglet `Ambiances (Worlds) · 8` montant `MotionWorldsView`)*
17. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(monter `MotionStageAtmosphereOverlay` en `backdrop` et `lights`, <= 8 lignes, **< 44 800 o**)*
18. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionStageCastPanel.svelte`, `MotionStageInspector.svelte`, `MotionActionBarsTimeline.svelte`, `resources/ui-v2/src/styles/studio-stage-director.css` *(sélecteur World, section Lumières + bouton `+ Lumière`, cartes inspecteur Ambiance & Lumière, pistes Lumières dans la timeline Actions)*
19. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewHelpers.ts`, `previewStageModel.ts`, `native/track-content-desktop/src/editing_studio/composition-renderer.js` et `tools/studio-hyperframes-scene.mjs` *(parité de rendu Capture PNG, PixiJS et HyperFrames)*

### Règles de qualité non négociables
- **0 `#[allow(dead_code)]` ajouté.**
- **0 warning `cargo clippy --all-targets -- -D warnings`.**
- **0 erreur `pnpm check`**, **0 occurrence de mojibake UTF-8 (`ðŸ`)**, **100 % `tokens.css`** (Clair & Sombre).
- **0 fichier UI v2 > 45 Ko (`46 080` o)** ; `StudioPreviewStage.svelte` **strictement < 44 800 o** ; **0 fichier Rust > 200 Ko** (hors `storage.rs`).

---

## Étape 1 — Modèle SSOT Rust & Catalogue des 8 Worlds (`src/editing_studio/stage_worlds.rs`)

### 1.1 Types & énumérations (`#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]`)

```rust
pub const MAX_STAGE_LIGHTS: usize = 8;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum StageTextureKind {
    #[default]
    None,
    PaperGrain,
    FilmGrain,
    SubtleGrid,
    Halftone,
    Scanlines,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum StageLightPreset {
    #[default]
    WarmKey,
    CoolRim,
    DramaticSpot,
    AmbientPaper,
    NeonAccent,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum StageLightBlendMode {
    #[default]
    Screen,
    Overlay,
    SoftLight,
    Add,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageLightKey {
    pub frame: u32,
    pub x_percent: f32,
    pub y_percent: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intensity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_percent: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageLight {
    pub light_id: String,
    pub name: String,
    #[serde(default)]
    pub preset: StageLightPreset,
    pub color_hex: String,
    #[serde(default = "default_light_intensity")] // 0.65
    pub intensity: f32,
    #[serde(default = "default_light_radius")] // 46.0
    pub radius_percent: f32,
    #[serde(default = "default_light_softness")] // 0.72
    pub softness: f32,
    #[serde(default)]
    pub blend_mode: StageLightBlendMode,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub unified_easing: super::stage_director::StageUnifiedEasing,
    #[serde(default)]
    pub keyframes: Vec<StageLightKey>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageWorldConfig {
    pub world_id: String,
    pub background_hex: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient_hex: Option<String>,
    #[serde(default)]
    pub texture_kind: StageTextureKind,
    #[serde(default)]
    pub texture_opacity: f32,
    #[serde(default)]
    pub blend_with_original: f32,
    #[serde(default)]
    pub warmth: f32,
    #[serde(default)]
    pub contrast: f32,
    #[serde(default)]
    pub saturation: f32,
    #[serde(default)]
    pub vignette: f32,
    #[serde(default)]
    pub grain: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageWorldPresetInfo {
    pub world_id: String,
    pub title: String,
    pub category: String,
    pub summary: String,
    pub config: StageWorldConfig,
    pub default_lights: Vec<StageLight>,
}
```

### 1.2 Catalogue des 8 Worlds (`stage_world_catalog() -> Vec<StageWorldPresetInfo>`)
Implémenter exactement ces **8 identifiants canoniques** (tous 100 % procéduraux, hors-ligne) :
1. `doc_old_paper` — **Documentaire Papier Ancien** (`Documentaire`) : `#efe6d5` → `#dfd2b8`, `PaperGrain` (`texture_opacity: 0.32`), `warmth: 0.28`, `vignette: 0.35`, `grain: 0.24`, 1 lumière `WarmKey` (`#ffcf87`, x `76%`, y `24%`, intensity `0.55`).
2. `noir_investigation` — **Enquête Noir** (`Cinéma`) : `#0e1116` → `#171c24`, `FilmGrain` (`0.26`), `contrast: 0.22`, `saturation: -0.45`, `vignette: 0.55`, `grain: 0.30`, 1 lumière `DramaticSpot` (`#dbeafe`, x `52%`, y `26%`, intensity `0.68`, radius `38.0`).
3. `tech_neon` — **Tech Néon** (`Tech`) : `#090e1a` → `#111b33`, `SubtleGrid` (`0.24`), `contrast: 0.16`, `vignette: 0.28`, `grain: 0.08`, 2 lumières : `CoolRim` (`#22d3ee`, x `20%`, y `28%`) + `NeonAccent` (`#818cf8`, x `82%`, y `74%`).
4. `press_archive` — **Archive Presse** (`Documentaire`) : `#e5dfd0` → `#d4cbb6`, `Halftone` (`0.28`), `warmth: 0.18`, `saturation: -0.30`, `vignette: 0.40`, `grain: 0.32`, 1 lumière `AmbientPaper` (`#fef3c7`, x `50%`, y `42%`, intensity `0.42`, radius `68.0`).
5. `warm_cinema` — **Cinéma Chaud** (`Cinéma`) : `#14100d` → `#241912`, `FilmGrain` (`0.20`), `warmth: 0.35`, `contrast: 0.15`, `vignette: 0.42`, `grain: 0.16`, 2 lumières : `WarmKey` (`#ffb366`, x `72%`, y `24%`) + `CoolRim` (`#38bdf8`, x `18%`, y `65%`, intensity `0.38`).
6. `clean_studio` — **Studio Épuré** (`Studio`) : `#181c24` → `#202632`, `None` (`0.0`), `contrast: 0.06`, `vignette: 0.14`, `grain: 0.0`, 1 lumière `AmbientPaper` (`#f8fafc`, x `50%`, y `30%`, intensity `0.35`, radius `64.0`).
7. `cartoon_pop` — **Cartoon Pop** (`Stylisé`) : `#fff3d6` → `#ffe2a8`, `Halftone` (`0.18`), `saturation: 0.28`, `contrast: 0.12`, `vignette: 0.10`, `grain: 0.04`, 1 lumière `WarmKey` (`#fde047`, x `78%`, y `22%`, intensity `0.48`).
8. `pixel_retro` — **Pixel Rétro** (`Stylisé`) : `#101322` → `#1b1433`, `Scanlines` (`0.30`), `saturation: 0.18`, `vignette: 0.35`, `grain: 0.18`, 1 lumière `NeonAccent` (`#f472b6`, x `28%`, y `32%`, intensity `0.60`).

### 1.3 Validation & évaluation déterministe
- `pub fn find_stage_world_preset(world_id: &str) -> Option<StageWorldPresetInfo>`
- `pub fn validate_stage_worlds_and_lights(comp: &Composition) -> Result<(), String>` :
  - Si `comp.stage_world` est `Some(w)` : vérifier que `find_stage_world_preset(&w.world_id).is_some()`, que `parse_color(&w.background_hex).is_some()` (et `gradient_hex` si présent), et que toutes les bornes flottantes sont finies et valides (`texture_opacity`/`blend_with_original`/`vignette`/`grain` dans `[0.0, 1.0]`, `warmth`/`saturation` dans `[-1.0, 1.0]`, `contrast` dans `[-0.5, 0.5]`).
  - Sur `comp.stage_lights` : `len() <= MAX_STAGE_LIGHTS` (8), `light_id` non vide et unique (`HashSet`), `name` non vide (<= 80 car.), `parse_color(&l.color_hex).is_some()`, `intensity` fini dans `[0.0, 1.5]`, `radius_percent` fini dans `[8.0, 120.0]`, `softness` fini dans `[0.0, 1.0]`, et pour chaque clé `k` : `x_percent`/`y_percent` finis dans `[-20.0, 120.0]`, `intensity` optionnelle dans `[0.0, 1.5]`, `radius_percent` optionnel dans `[8.0, 120.0]`.
- `pub fn evaluate_stage_light_at(light: &StageLight, frame: u32) -> (f32, f32, f32, f32)` :
  - Si `keyframes` vide -> `(50.0, 35.0, light.intensity, light.radius_percent)`.
  - Trie les clés par `frame`, clamp avant la 1re / après la dernière, et interpole `(x, y, intensity, radius)` avec `light.unified_easing.eval_eased(raw_t)`.

### 1.4 Raccordement `Composition` & `StageDirectorPatch`
- Dans `src/editing_studio/composition.rs`, ajouter en `#[serde(default)]` (sans toucher `COMPOSITION_SCHEMA_VERSION = 13`) :
  ```rust
  #[serde(default)]
  pub stage_world: Option<super::stage_worlds::StageWorldConfig>,
  #[serde(default)]
  pub stage_lights: Vec<super::stage_worlds::StageLight>,
  ```
- Appeler `super::stage_worlds::validate_stage_worlds_and_lights(self)?;` dans `Composition::validate(&self)`.
- Dans `src/editing_studio/stage_director.rs::StageDirectorPatch`, ajouter `#[serde(default)] pub stage_world: Option<StageWorldConfig>` et `#[serde(default)] pub stage_lights: Option<Vec<StageLight>>`.

---

## Étape 2 — RPC `studio.stage.*`, CLI `editing-studio stage *`, Schéma v1 & Registre Agent (10 routes)

### 2.1 Handlers RPC dans `src/ui_bridge/studio_stage_ops.rs` (tous codes d'erreur en `snake_case`)
1. **`studio.stage.world_list`** : retourne `{ "worlds": stage_world_catalog() }`.
2. **`studio.stage.world_apply`** : `{ compositionId, worldId: string | null, includeDefaultLights?: boolean, clearLights?: boolean, overrides?: { backgroundHex?, gradientHex?, textureKind?, textureOpacity?, blendWithOriginal?, warmth?, contrast?, saturation?, vignette?, grain? } }` :
   - Si `worldId` est `null` ou `""` : efface `comp.stage_world = None` (et `comp.stage_lights.clear()` si `clearLights == true`).
   - Sinon : résout le preset via `find_stage_world_preset`, applique les éventuels `overrides` (support camelCase & snake_case), et si `includeDefaultLights == true` (défaut `true` lors d'un changement de `world_id`), remplace ou injecte `preset.default_lights`.
3. **`studio.stage.light_upsert`** : `{ compositionId, lightId?, name?, preset?, colorHex?, intensity?, radiusPercent?, softness?, blendMode?, enabled?, unifiedEasing?, keyframes?, upsertKey?, clearKeys? }` :
   - Crée (si `lightId` absent ou inconnu, en vérifiant `len < MAX_STAGE_LIGHTS`) ou met à jour la lumière ; supporte `clearKeys`, `keyframes` et `upsertKey` (trié par `frame`) ; retourne `lightId`.
4. **`studio.stage.light_delete`** : `{ compositionId, lightId }` -> supprime la lumière (erreur `"not_found"` si absente).
5. Mettre à jour `apply_stage_patch_to_comp` et `handle_export_patch` pour inclure `stage_world` et `stage_lights`.
6. Dans `src/ui_bridge/motion.rs` : accepter `"worlds"` dans `motion.set_mode` et exposer `"worldCatalog": crate::editing_studio::stage_worlds::stage_world_catalog()` dans `state_payload`.

### 2.2 Routes CLI (`src/agent_cli/editing_studio/stage_director.rs`) & Registre (`catalog_cli_stage.rs`)
- Ajouter les 4 sous-commandes CLI (contrôle `expected_revision` + `save_and_notify` sur les 3 écritures) :
  - `editing-studio stage world-list`
  - `editing-studio stage world-apply <request.json>`
  - `editing-studio stage light-upsert <request.json>`
  - `editing-studio stage light-delete <request.json>`
- Dans `stage show`, inclure `stage_world`, `stage_lights` et `preview_eval.lights_at_0` (évalué via `evaluate_stage_light_at(light, 0)`).
- Ajouter ces 4 routes dans `src/agent_cli/editing_studio.rs::COMMANDS`, `src/agent_cli.rs::print_help()`, `schemas/stage-director-patch.v1.schema.json`, `src/agent_registry/catalog_cli_stage.rs` (avec leurs `ui_rpc_equivalents`) et `src/agent_registry/tests.rs` (`agent_full_coverage_contract` vérifie les 10 IDs `cli.editing_studio.stage.*`).

---

## Étape 3 — Parité Rendu 3-Moteurs (Capture PNG, HyperFrames & PixiJS)

1. **Capture PNG (`previewStageModel.ts` + `previewHelpers.ts`) :**
   - Dans `previewStageModel.ts::captureStageFramePng`, passer `stageWorld: comp.stage_world ?? null`, `stageLights: comp.stage_lights ?? []`, et `playheadFrame` à `renderCompositeFrameToPng` (aucune ligne à ajouter dans `StudioPreviewStage.svelte`).
   - Dans `previewHelpers.ts::renderCompositeFrameToPng` :
     - Si `stageWorld` est défini : peindre son fond dégradé (`background_hex` → `gradient_hex`) avant les calques visuels (avec alpha `1 - blend_with_original`), appliquer son vignettage cumulé (`Math.max(vignetteIntensity, stageWorld.vignette)`).
     - Pour chaque `StageLight` activée : évaluer `(x, y, intensity, radius)` à `playheadFrame` via `evaluateStageLightAt`, puis peindre un `createRadialGradient` coloré (`color_hex`) avec `globalCompositeOperation` correspondant à `blend_mode` (`screen` / `overlay` / `soft-light` / `lighter` pour `add`).
2. **Export Vidéo (`tools/studio-hyperframes-scene.mjs` & `src/editing_studio/composition-renderer.js`) :**
   - Lire `composition.stage_world` et `composition.stage_lights` depuis le manifeste de composition :
     - Rendre le fond + texture procédurale (`paper_grain`, `film_grain`, `subtle_grid`, `halftone`, `scanlines`) + grade (`warmth`/`contrast`/`saturation`) + vignette du World.
     - Rendre chaque lumière activée interpolée au temps de la frame courante avec sa courbe unifiée et son mode de fusion.
   - Ajouter un test unitaire dans `src/editing_studio/composition.rs` vérifiant que `composition-renderer.js` ET `tools/studio-hyperframes-scene.mjs` contiennent tous deux les tokens `"stage_world"`, `"stage_lights"`, `"doc_old_paper"` et `"tech_neon"`.

---

## Étape 4 — Interface UX/UI (Bibliothèque Motion + Mode Plateau + Lumières Draggables 60 fps)

### 4.1 Types, Stores & Helpers
- `types.ts` : ajouter `StageTextureKind`, `StageLightPreset`, `StageLightBlendMode`, `StageLightKey`, `StageLight`, `StageWorldConfig`, `StageWorldPresetInfo`, et `stage_world?: StageWorldConfig | null` / `stage_lights?: StageLight[]` sur `Composition`.
- `motion.svelte.ts` : étendre `mode` à `'sequences' | 'templates' | 'worlds'` et ajouter `worldCatalog?: StageWorldPresetInfo[]`.
- `motionWorkspace.svelte.ts` :
  - Ajouter `selectedStageLightId = $state<string | null>(null)` et `worldCatalog = $state<StageWorldPresetInfo[]>([])`.
  - Ajouter `loadStageWorldCatalog()` (appelle `bridge.call('studio.stage.world_list', {})` une fois).
  - Ajouter `applyStageWorld(...)`, `upsertStageLight(...)`, `deleteStageLight(...)`, `recordLightPoseAtPlayhead(lightId, xPercent, yPercent)` — **toutes les mutations passent impérativement par `studio.mutate('studio.stage.*', ...)`**.
- `motionStageWorldsHelpers.ts` (< 12 Ko) :
  - `STAGE_LIGHT_PRESETS` (5 presets FR avec couleur, intensité, rayon, douceur, fusion par défaut).
  - `evaluateStageLightAt(light, frame)` strictement aligné sur `stage_worlds.rs`.
  - `buildWorldBackgroundCss(world)`, `buildWorldGradeFilterCss(world)`, `buildWorldTextureDataUri(kind)` (textures SVG/CSS 100 % autonomes hors-ligne).

### 4.2 Onglet « Ambiances (Worlds) · 8 » dans `Bibliothèque Motion`
- Dans `MotionScreen.svelte` : ajouter le 3e bouton d'onglet `Ambiances (Worlds) · {motion.data?.worldCatalog?.length ?? 8}` et monter `<MotionWorldsView ... />` quand `motion.data.mode === 'worlds'`.
- Dans `MotionWorldsView.svelte` (< 14 Ko) :
  - Barre de filtres (`Tous`, `Documentaire`, `Cinéma`, `Tech`, `Stylisé`).
  - Grille responsive de cartes : chaque carte affiche un **aperçu live 16:9 miniature** (fond dégradé + texture + halos lumineux par défaut + pastilles couleurs), le titre, la catégorie, le résumé et le bouton **`Appliquer au montage actif`** (si une composition active existe, appelle `studio.stage.world_apply` via `motionWorkspace.applyStageWorld` puis ouvre `Motion & Vector` en mode `Plateau` via `app.openStudioView('timeline')` et `motionWorkspace.setWorkspaceMode('stage')`).

### 4.3 Overlay Atmosphère & Poignées Lumineuses 60 fps (`MotionStageAtmosphereOverlay.svelte`)
- Props : `layer: 'backdrop' | 'lights'`, `comp`, `playheadUs`, `stageFrameEl`, `interactiveStageLights: boolean`.
- En `layer === 'backdrop'` : div `z-index: 0; pointer-events: none;` peignant le fond du World (avec opacité `1 - blend_with_original`) et la texture procédurale.
- En `layer === 'lights'` :
  - Rend chaque `StageLight` activée (`mix-blend-mode` + `radial-gradient` centré sur `(x, y)` évalué à `playheadUs`, ou sur `liveLightDraft` pendant le glissement) + overlay vignettage du World.
  - Quand `interactiveStageLights` est vrai (`motionWorkspaceMode && motionWorkspace.workspaceMode === 'stage'`) : affiche pour chaque lumière activée une **poignée solaire interactive** (`.stage-light-handle`) :
    - Clic = sélectionne `motionWorkspace.selectedStageLightId = light.light_id` (et `studio.selectClip(null)` pour afficher la carte Lumière dans l'inspecteur).
    - Glisser (`pointerdown` → `pointermove` local 60 fps → `pointerup` commit unique, annulation propre sur `pointercancel`/`blur`) :
      - Si `motionWorkspace.cameraRecordArmed` est actif → appelle `recordLightPoseAtPlayhead(light.light_id, x, y)` (animation de la lumière en 2 temps).
      - Sinon → met à jour la clé à frame 0 (ou remplace la clé la plus proche) via `upsertStageLight`.
- Dans `StudioPreviewStage.svelte` (<= 8 lignes ajoutées, **< 44 800 o**) :
  - Importer `MotionStageAtmosphereOverlay`.
  - Monter `<MotionStageAtmosphereOverlay layer="backdrop" {comp} playheadUs={studio.playheadUs} {stageFrameEl} interactiveStageLights={false} />` au début de `.stage-clip-mask`, et `<MotionStageAtmosphereOverlay layer="lights" {comp} playheadUs={studio.playheadUs} {stageFrameEl} interactiveStageLights={motionWorkspaceMode && interactiveCanvas && motionWorkspace.workspaceMode === 'stage'} />` juste avant `<PreviewGuidesOverlay ... />`.

### 4.4 Panneaux Mode Plateau (`MotionStageCastPanel`, `MotionStageInspector`, `MotionActionBarsTimeline`)
1. **`MotionStageCastPanel.svelte` :**
   - En tête sous le titre : sélecteur compact **`Ambiance (World)`** listant *Aucune* + les 8 Worlds (avec pastille de couleur du World actif) + bouton discret *Catalogue* ouvrant `Bibliothèque Motion → Worlds`.
   - Dans la liste Distribution : section **`Lumières (N)`** listant `comp.stage_lights` (clic = sélectionne la lumière, bouton œil = toggle `enabled`).
   - En pied de panneau : 3 boutons compacts **`+ Texte`**, **`+ Média`**, **`+ Lumière`** (crée immédiatement une lumière `WarmKey` à `(70%, 28%)` et la sélectionne).
2. **`MotionStageInspector.svelte` :**
   - **Carte « Ambiance (World) » :** sélecteur 1-clic du World, case *Inclure les lumières par défaut*, 4 curseurs directs (*Fusion fond*, *Grain*, *Vignettage*, *Chaleur*), sélecteur de texture et bouton *Retirer* (visible quand un World est actif).
   - **Carte « Lumière sélectionnée »** (affichée dès que `motionWorkspace.selectedStageLightId` correspond à une lumière de `comp.stage_lights`) : 5 boutons Presets (*Chaude ciné*, *Contre-jour*, *Spot dramatique*, *Papier doux*, *Néon*), sélecteur couleur `#RRGGBB`, curseurs *Intensité*, *Rayon*, *Douceur*, sélecteurs *Mode de fusion* et *Courbe unifiée*, boutons **`● Poser clé ici`** et **`Supprimer`**.
3. **`MotionActionBarsTimeline.svelte` :**
   - Juste sous la piste `Caméra`, afficher une piste par lumière (`Lumière · {light.name}`) avec un losange cliquable (seek) pour chaque `StageLightKey` et un trait de liaison entre la 1re et la dernière clé.

---

## Étape 5 — Portes de Validation Obligatoires (Séquentielles)

Exécuter dans cet ordre exact et consigner tous les résultats et tailles exactes en octets dans **`native/track-content-desktop/docs/stage-director-evolution/LOT-D2-REPORT.md`** :

1. **Contrôle UTF-8, fichiers protégés & tailles :**
   - `0` occurrence de `ðŸ` dans `native/track-content-desktop/resources/ui-v2/src/`.
   - `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` (44 995 o) et `state.svelte.ts` (31 917 o) intacts.
   - `StudioPreviewStage.svelte` **strictement < 44 800 octets** ; **0 fichier UI v2 > 45 Ko** ; **0 fichier Rust > 200 Ko** (hors `storage.rs`).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build`** -> code `0` (`dist/index.html` synchronisé).
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`** -> code `0`.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings`** -> code `0` (`0` warning, `0` `#[allow(dead_code)]`).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`** -> code `0` (inclure `stage_worlds::tests`, `studio_stage_ops::tests`, `agent_full_coverage_contract`, `parity_contract_tests` et le test de parité PixiJS/HyperFrames Worlds & Lights).
6. **Smoke tests CLI réels :**
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact editing-studio stage world-list` -> retourne les 8 Worlds.
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent search "stage world light" --limit 6` -> retourne `cli.editing_studio.stage.world_apply`, `cli.editing_studio.stage.world_list`, `cli.editing_studio.stage.light_upsert` et `cli.editing_studio.stage.light_delete`.
