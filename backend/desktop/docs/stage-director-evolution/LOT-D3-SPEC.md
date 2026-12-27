# LOT-D3-SPEC — Micro-Rig Personnage (Puppet 2D), Commande Atomique `compose-shot` & Passerelle 1-Clic `Montage vidéo → Plateau`

> **Destinataire :** Agent d'implémentation local.  
> **Date :** 2026-12-10  
> **Plan parent :** `native/track-content-desktop/docs/stage-director-evolution/MASTER-PLAN.md`  
> **Socle vérifié :** Lots D1 & D2 100 % validés (`1 343` tests PASS, `0` warning Clippy, `0` erreur UI v2, `StudioPreviewStage.svelte` = `44 599` o).  
> **Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/stage-director-evolution/LOT-D3-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET AJOUTÉ)
- `native/track-content-desktop/Cargo.toml` (3 346 o)
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` (44 995 o)
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` (31 917 o)
- **`native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`** (`44 599` o — **STRICTEMENT INTERDIT DE LE MODIFIER** : l'overlay Puppet se monte dans `MotionStageAtmosphereOverlay.svelte` branche `layer === 'handles'`, et le rendu Puppet s'exécute dans `motionStageHelpers.ts::applyStageVisualEvaluation` déjà branché).

### Nouveaux fichiers à créer (4)
1. `native/track-content-desktop/src/editing_studio/stage_puppet.rs` *(modèle SSOT `CharacterBodyRig`, `PuppetTransformDelta`, `validate_character_rig`, `compute_rig_from_alpha_grid`, `auto_fit_rig_for_clip`, `evaluate_puppet_action_delta` et tests unitaires + test de parité PixiJS/HyperFrames — < 18 Ko)*
2. `native/track-content-desktop/src/ui_bridge/studio_stage_compose.rs` *(modèle `ComposeShotRequest`, transaction atomique `apply_compose_shot_to_comp` avec rollback & `--dry-run`, handlers RPC `handle_rig_set`, `handle_rig_auto_fit`, `handle_compose_shot` et tests unitaires — < 22 Ko)*
3. `native/track-content-desktop/schemas/stage-compose-shot.v1.schema.json` *(schéma JSON Draft 2020-12 strict pour `editing-studio stage compose-shot`)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionStageRigOverlay.svelte` *(overlay SVG/DOM des 3 repères draggables Tête / Épaules / Bassin à 60 fps monté par `MotionStageAtmosphereOverlay.svelte` — < 10 Ko)*

### Fichiers existants à modifier (18)
1. `native/track-content-desktop/src/editing_studio/mod.rs` *(exposer `pub mod stage_puppet;`)*
2. `native/track-content-desktop/src/editing_studio/stage_director.rs` *(ajouter `body_rig: Option<CharacterBodyRig>` en `#[serde(default, skip_serializing_if = "Option::is_none")]` sur `ClipStageMeta`, ajouter les 4 variants `HeadTilt`, `Breathing`, `SubtleNod`, `LeanIn` à `StageActionKind`, valider `body_rig` dans `validate_stage_director`, et relayer vers `stage_puppet` sans casser la signature de `evaluate_stage_clip_delta`)*
3. `native/track-content-desktop/src/ui_bridge/mod.rs` *(déclarer `pub mod studio_stage_compose;`)*
4. `native/track-content-desktop/src/ui_bridge/studio_stage_ops.rs` *(router `studio.stage.rig_set`, `studio.stage.rig_auto_fit`, `studio.stage.compose_shot` vers `super::studio_stage_compose::*` et rendre `ensure_clip_track_unlocked` `pub(crate)`)*
5. `native/track-content-desktop/src/agent_cli/editing_studio/stage_director.rs` *(ajouter `rig-set <request.json>`, `rig-auto-fit <request.json>` et `compose-shot <request.json> [--dry-run]`, enrichir `stage show` avec `puppet_delta`)*
6. `native/track-content-desktop/src/agent_cli/editing_studio.rs` *(ajouter les 3 routes dans `COMMANDS`)*
7. `native/track-content-desktop/src/agent_cli.rs` *(documenter brièvement les 3 routes dans `print_help()`, garder le fichier **< 69 632 o**)*
8. `native/track-content-desktop/src/agent_cli/schemas.rs` *(embarquer `"stage-compose-shot.v1"` dans `SCHEMAS`)*
9. `native/track-content-desktop/schemas/stage-director-patch.v1.schema.json` *(ajouter les 4 nouvelles actions Puppet et le champ optionnel `body_rig` sur `clip_stage_meta`)*
10. `native/track-content-desktop/src/agent_registry/catalog_cli_stage.rs` *(enregistrer `cli.editing_studio.stage.rig_set`, `cli.editing_studio.stage.rig_auto_fit`, `cli.editing_studio.stage.compose_shot` avec `ui_rpc_equivalents` et `schema_id: Some("stage-compose-shot.v1")` sur `compose_shot` -> **13 commandes**)*
11. `native/track-content-desktop/src/agent_registry/tests.rs` *(vérifier les 13 commandes `cli.editing_studio.stage.*` dans `agent_full_coverage_contract`)*
12. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrer les 4 nouveaux fichiers dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*
13. `native/track-content-desktop/src/editing_studio/composition-renderer.js` & `tools/studio-hyperframes-scene.mjs` *(parité de rendu Puppet 2D `head_tilt`, `breathing`, `subtle_nod`, `lean_in` + `body_rig` pivot)*
14. `native/track-content-desktop/resources/ui-v2/src/lib/types.ts` *(ajouter `CharacterBodyRig`, `body_rig?` sur `ClipStageMeta`, et les 4 `StageActionKind`)*
15. `native/track-content-desktop/resources/ui-v2/src/lib/motionWorkspace.svelte.ts` *(ajouter `rigEditClipId`, `setStageRig`, `autoFitStageRig`, `composeStageShot` et `openSelectionInStage`)*
16. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/motionStageHelpers.ts`, `MotionStageAtmosphereOverlay.svelte`, `MotionStageInspector.svelte` *(catalogue + évaluateur Puppet exact aligné Rust dans `applyStageVisualEvaluation`, montage de `MotionStageRigOverlay` en `layer === 'handles'`, et carte **Mouvement du personnage (Puppet)** dans l'inspecteur)*
17. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineContextMenu.svelte` & `StudioInspector.svelte` *(passerelle 1-clic **`Mettre en scène (Plateau)`** / **`Ouvrir en Plateau`**)*
18. `native/track-content-desktop/resources/ui-v2/src/styles/studio-stage-director.css` *(styles des repères Puppet 100 % `tokens.css`)*

### Règles de qualité non négociables
- **0 `#[allow(dead_code)]` ajouté.**
- **0 warning `cargo clippy --all-targets -- -D warnings`.**
- **0 erreur `pnpm check`**, **0 occurrence de mojibake UTF-8** (`ðŸ`, `Ã©`, etc.), **100 % `tokens.css`** (Clair & Sombre).
- **0 fichier UI v2 > 45 Ko (`46 080` o)** ; `StudioPreviewStage.svelte` intact à **`44 599` o** ; **0 fichier Rust > 200 Ko** (hors `storage.rs`) ; `composition.rs` **intouché**.

---

## Étape 1 — Micro-Rig Personnage Rust (`src/editing_studio/stage_puppet.rs` & `stage_director.rs`)

### 1.1 Modèle `CharacterBodyRig` et validation (`stage_puppet.rs`)
```rust
fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CharacterBodyRig {
    /// Coordonnées normalisées dans la boîte du calque : 0.0..=100.0 %
    pub head: [f32; 2],
    pub shoulders: [f32; 2],
    pub pelvis: [f32; 2],
    #[serde(default)]
    pub auto_fitted: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Default for CharacterBodyRig {
    fn default() -> Self {
        Self {
            head: [50.0, 18.0],
            shoulders: [50.0, 34.0],
            pelvis: [50.0, 62.0],
            auto_fitted: false,
            enabled: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PuppetTransformDelta {
    pub dx_px: f64,
    pub dy_px: f64,
    pub rot_deg: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub origin_x_pct: f32,
    pub origin_y_pct: f32,
    pub has_puppet: bool,
}
```
- `validate_character_rig(clip_id: &str, rig: &CharacterBodyRig) -> Result<(), String>` : vérifier que les 6 coordonnées (`head[0..2]`, `shoulders[0..2]`, `pelvis[0..2]`) sont finies et dans `0.0..=100.0`.
- `compute_rig_from_alpha_grid(width: u32, height: u32, alpha: &[u8]) -> Option<CharacterBodyRig>` :
  - Vérifie `width > 0 && height > 0 && alpha.len() == (width as usize).saturating_mul(height as usize)`.
  - Calcule `(min_x, max_x, min_y, max_y)` des pixels ayant `a > 16`. Si aucun pixel opaque, retourne `None`.
  - Calcule :
    - `cx = ((min_x + max_x) as f32 * 0.5 / width as f32 * 100.0).clamp(5.0, 95.0)`
    - `span_h = ((max_y - min_y + 1) as f32).max(1.0)`
    - `y_at = |frac: f32| (((min_y as f32 + span_h * frac) / height as f32) * 100.0).clamp(2.0, 98.0)`
    - `head = [cx, y_at(0.14)]`, `shoulders = [cx, y_at(0.30)]`, `pelvis = [cx, y_at(0.58)]`, `auto_fitted: true`, `enabled: true`.
- `auto_fit_rig_for_clip(comp: &Composition, clip_id: &str) -> Result<CharacterBodyRig, String>` :
  - Vérifie `comp.clip_exists(clip_id)`.
  - Si le clip est un `ImageClip` dont l'asset local existe et que le crate `image` est déjà présent dans `Cargo.toml`, décode l'image en RGBA8 et appelle `compute_rig_from_alpha_grid` (uniquement si certains pixels ont `a <= 16`, i.e. silhouette détourée ; si 100 % opaque ou non-PNG/non-image, retourne `CharacterBodyRig { auto_fitted: true, ..Default::default() }`). **Ne jamais ajouter de dépendance dans `Cargo.toml`.**

### 1.2 Les 4 nouvelles actions Puppet (`StageActionKind` dans `stage_director.rs` + évaluateur dans `stage_puppet.rs`)
Ajouter à `StageActionKind` (`#[serde(rename_all = "snake_case")]`) :
- `HeadTilt` (`head_tilt`)
- `Breathing` (`breathing`)
- `SubtleNod` (`subtle_nod`)
- `LeanIn` (`lean_in`)

Dans `stage_puppet.rs`, implémenter `pub fn evaluate_puppet_action_delta(actions: &[StageActionClip], clip_id: &str, rig: Option<&CharacterBodyRig>, playhead_us: i64, comp_width: u32, comp_height: u32) -> PuppetTransformDelta` :
- Résoudre `eff_rig = rig.filter(|r| r.enabled).cloned().unwrap_or_default()`.
- Accumuler les actions sur `clip_id` (en gardant `origin_x_pct = eff_rig.pelvis[0]`, `origin_y_pct = eff_rig.pelvis[1]` par défaut, basculé sur `eff_rig.shoulders` dès que `HeadTilt` ou `SubtleNod` est actif) :
  1. **`HeadTilt`** (actif sur `[start_us, end_us]` uniquement) :
     - `phase = (raw_t * std::f64::consts::TAU).sin()` (vaut `0` aux bornes -> zéro saut)
     - `rot_deg += 4.5 * intensity * phase`
     - `dx_px += w * 0.004 * intensity * phase`
     - `origin = eff_rig.shoulders`
  2. **`Breathing`** (actif sur `[start_us, end_us]` uniquement) :
     - `cycle = 0.5 * (1.0 - (raw_t * std::f64::consts::TAU).cos())` (vaut `0` aux bornes, `1` au milieu)
     - `scale_y *= 1.0 + 0.018 * intensity * cycle`
     - `scale_x *= 1.0 - 0.006 * intensity * cycle`
     - `dy_px -= h * 0.004 * intensity * cycle`
     - `origin = eff_rig.pelvis`
  3. **`SubtleNod`** (actif sur `[start_us, end_us]` uniquement) :
     - `pulse = (raw_t * std::f64::consts::TAU * 2.0).sin().max(0.0)`
     - `dy_px += h * 0.009 * intensity * pulse`
     - `rot_deg += 1.8 * intensity * pulse`
     - `origin = eff_rig.shoulders`
  4. **`LeanIn`** (continuité post-fin comme `ZoomPush` : `playhead_us < start_us` -> skip, `playhead_us > end_us` -> `raw_t = 1.0`) :
     - `eased = action.easing.eval_eased(raw_t)`
     - `scale_x *= 1.0 + 0.06 * intensity * eased`
     - `scale_y *= 1.0 + 0.06 * intensity * eased`
     - `rot_deg += 2.0 * intensity * eased`
     - `dy_px -= h * 0.012 * intensity * eased`
     - `origin = eff_rig.pelvis`
- Dans `stage_director.rs::evaluate_stage_clip_delta`, ne rien casser : les 4 variants Puppet y sont ignorés (retournent 0 delta) afin que `evaluate_stage_clip_delta` reste pur sur les 7 actions de base et que `evaluate_puppet_action_delta` gère les 4 actions Puppet (y compris `rot_deg`, `scale_x`/`scale_y` anisotropes et `transform-origin`).

---

## Étape 2 — Commande Atomique `compose-shot`, RPC, CLI, Schéma v1 & Registre SSOT (13 routes)

### 2.1 Schéma `native/track-content-desktop/schemas/stage-compose-shot.v1.schema.json`
Définir le schéma JSON Draft 2020-12 strict (`additionalProperties: false` au niveau racine) pour :
- `schema_version`: const `"stage-compose-shot.v1"`
- `shot_start_us`: integer `>= 0`
- `duration_us`: integer `>= 100000`
- `world?`: `{ world_id: string | null, include_default_lights?: boolean, clear_lights?: boolean, overrides?: object }`
- `group_as_null?`: `{ enabled: boolean, name?: string }`
- `layers` (`minItems: 1`, `maxItems: 16`): tableau d'objets :
  - `ref`: string non vide unique dans le shot
  - `clip_id?`: string *(réutilise un clip existant)*
  - `kind?`: `"image" | "video" | "text" | "graphic"` *(requis si `clip_id` absent)*
  - `asset_id?`, `text?`, `label?`, `style_preset?` (`"default" | "main_title" | "highlight_yellow" | "accent_badge" | "framed_callout"`), `x_percent?`, `y_percent?`, `color_hex?`
  - `role?`: `"background" | "prop" | "character" | "title"`
  - `z_depth?`: number `-1.0..=1.0`, `ground_offset_y?`: number `-100.0..=100.0`, `behind_characters?`: boolean
  - `auto_fit_rig?`: boolean, `body_rig?`: `CharacterBodyRig`
  - `actions?`: tableau `{ kind: StageActionKind, offset_us: integer >= 0, duration_us: integer >= 50000, easing?: StageUnifiedEasing, intensity?: number 0.1..=3.0 }`
- `camera?`: `{ focus_on_ref?: string, focus_mode?: StageFocusMode, aperture?: number 0..=1, unified_easing?: StageUnifiedEasing, clear_existing_keys?: boolean, poses?: [{ offset_us: integer >= 0, pan_x: number, pan_y: number, zoom?: number 0.25..=4.0, tilt_deg?: number }] }`
- `lights?`: tableau `{ light_id?, name?, preset?, color_hex?, intensity?, radius_percent?, softness?, blend_mode?, unified_easing?, poses?: [{ offset_us: integer >= 0, x_percent: number, y_percent: number, intensity?: number, radius_percent?: number }] }`

Enregistrer `"stage-compose-shot.v1"` dans `src/agent_cli/schemas.rs::SCHEMAS`.

### 2.2 Transaction atomique & Handlers RPC (`src/ui_bridge/studio_stage_compose.rs`)
1. **`pub(crate) fn apply_compose_shot_to_comp(comp: &mut Composition, req: &ComposeShotRequest, dry_run: bool) -> Result<Value, String>` :**
   - Travaille sur `let mut draft = comp.clone();` pour garantir un **rollback total en cas d'erreur** et un `--dry-run` 100 % sans effet de bord.
   - Valide `schema_version`, bornes de temps, unicité des `ref`, existence des `asset_id` / `clip_id`, et déverrouillage des pistes ciblées.
   - Pour chaque couche sans `clip_id` : alloue une piste libre (sans chevauchement temporel sur `[shot_start_us, shot_start_us + duration_us]`, ou crée une nouvelle `CompositionTrack` nommée `Plateau · <ref>`) et insère le clip correspondant (`ImageClip`, `VideoClip`, `TextClip` avec preset, ou `GraphicClip`) en générant un `clip_id` unique `shot_<uuid_short>`.
   - Applique `ClipStageMeta` (via `apply_set_clip_meta`), `body_rig` (`auto_fit_rig_for_clip` ou rig explicite), les `actions` (via `apply_upsert_action`), la `camera` (résolution de `focus_on_ref` via `HashMap<ref, clip_id>` — erreur explicite si alias inconnu — et conversion `offset_us` -> `frame` avec `fps = comp.fps_num / comp.fps_den`), les `lights` (via `apply_light_upsert_value`), et le groupe Null (`ClipTransformGroup`) si `group_as_null.enabled`.
   - Exécute `draft.prune_stale_stage_refs(); draft.validate()?;`.
   - Si `!dry_run`, remplace `*comp = draft;`.
   - Retourne `{ dry_run, shot_start_us, duration_us, resolved_refs, created_clip_ids, created_track_ids, actions_added, camera_keys_added, lights_added, group_id }`.
2. **3 nouveaux RPC routés depuis `studio_stage_ops::dispatch` (codes d'erreur en `snake_case`) :**
   - **`studio.stage.rig_set`** : `{ compositionId, clipId, bodyRig: CharacterBodyRig | null }` -> vérifie existence & piste déverrouillée, met à jour `clip_stage_meta[clipId].body_rig` (et force `role = Character` si absent), retourne `meta`.
   - **`studio.stage.rig_auto_fit`** : `{ compositionId, clipId }` -> vérifie existence & piste déverrouillée, calcule via `auto_fit_rig_for_clip`, enregistre dans `clip_stage_meta[clipId].body_rig`, retourne `{ meta, bodyRig }`.
   - **`studio.stage.compose_shot`** : `{ compositionId, shot: ComposeShotRequest, dryRun?: boolean }` :
     - Si `dryRun == true` : lit la composition en **lecture seule** (`StudioStore::open()`, sans jamais incrémenter `revision`), appelle `apply_compose_shot_to_comp(&mut comp, &shot, true)` et retourne `{ dryRun: true, summary }`.
     - Sinon : exécute dans `mutate_composition` avec `dry_run = false` et ajoute `summary` à la réponse.

### 2.3 CLI & Registre Agent (`13` commandes `cli.editing_studio.stage.*`)
- Dans `src/agent_cli/editing_studio/stage_director.rs`, ajouter :
  - `editing-studio stage rig-set <request.json>` (`project_id`, `composition_id`, `expected_revision`, `clip_id`, `body_rig`)
  - `editing-studio stage rig-auto-fit <request.json>` (`project_id`, `composition_id`, `expected_revision`, `clip_id`)
  - `editing-studio stage compose-shot <request.json> [--dry-run]` (`project_id`, `composition_id`, `expected_revision`, `shot`, `dry_run?` ou flag CLI `--dry-run` qui ne modifie pas SQLite et ne notifie pas)
- Mettre à jour `src/agent_cli/editing_studio.rs::COMMANDS`, `src/agent_cli.rs::print_help()` (< 69 632 o), `src/agent_registry/catalog_cli_stage.rs` (3 nouvelles entrées avec `ui_rpc_equivalents` + `Some("stage-compose-shot.v1")` sur `compose_shot`) et `src/agent_registry/tests.rs` (13 commandes vérifiées).

---

## Étape 3 — Parité Rendu 3-Moteurs (Preview, HyperFrames & PixiJS)

1. **Preview UI v2 (`motionStageHelpers.ts`) :**
   - Ajouter les 4 actions Puppet dans `STAGE_ACTION_CATALOG` :
     - `head_tilt` (*Inclinaison tête*, `#12b886`, `1_800_000`)
     - `breathing` (*Respiration*, `#4dabf7`, `2_600_000`)
     - `subtle_nod` (*Hochement subtil*, `#9775fa`, `1_400_000`)
     - `lean_in` (*Avancée*, `#ffa94d`, `1_200_000`)
   - Implémenter `evaluateStagePuppetDelta(actions, clipId, bodyRig, playheadUs, compWidth, compHeight)` en parité mathématique exacte avec `stage_puppet.rs`.
   - Dans `applyStageVisualEvaluation(...)` : combiner le delta Puppet (`dx`, `dy`, `rotDeg`, `scaleX`, `scaleY`, `originXPct`, `originYPct`) avec la caméra et les actions de base :
     - `camTx = (cam.panX * parallax + delta.dx + puppet.dx) * stageScale`
     - `camTy = (cam.panY * parallax + delta.dy + puppet.dy) * stageScale`
     - `scale: ${(camScale * puppet.scaleX).toFixed(4)} ${(camScale * puppet.scaleY).toFixed(4)}`
     - `rotate: ${(cam.tiltDeg + puppet.rotDeg).toFixed(2)}deg`
     - Si `puppet.hasPuppet`, ajouter `transform-origin: ${puppet.originXPct.toFixed(1)}% ${puppet.originYPct.toFixed(1)}%`.
   - **0 octet modifié dans `StudioPreviewStage.svelte`.**
2. **Export Vidéo (`src/editing_studio/composition-renderer.js` & `tools/studio-hyperframes-scene.mjs`) :**
   - Gérer les 4 actions Puppet (`head_tilt`, `breathing`, `subtle_nod`, `lean_in`) et le point pivot `body_rig` (`shoulders` / `pelvis`) lors de l'évaluation des calques Plateau.
   - Ajouter un test unitaire dans `src/editing_studio/stage_puppet.rs` (`stage_puppet_parity_between_pixi_and_hyperframes`) vérifiant que `composition-renderer.js` ET `tools/studio-hyperframes-scene.mjs` contiennent tous deux `"head_tilt"`, `"breathing"`, `"subtle_nod"`, `"lean_in"` et `"body_rig"`.

---

## Étape 4 — Interface UX/UI (Repères Puppet 60 fps, Inspecteur Personnage & Passerelle 1-Clic `Montage vidéo → Plateau`)

### 4.1 Store `motionWorkspace.svelte.ts`
- Ajouter `rigEditClipId = $state<string | null>(null)` (remis à `null` dans `syncCompositionContext`).
- Ajouter les méthodes :
  - `setStageRig(clipId: string, bodyRig: CharacterBodyRig | null)` -> `studio.mutate('studio.stage.rig_set', { clipId, bodyRig })`
  - `autoFitStageRig(clipId: string)` -> `studio.mutate('studio.stage.rig_auto_fit', { clipId })`
  - `composeStageShot(shot: Record<string, unknown>, dryRun = false)` -> `dryRun ? bridge.call('studio.stage.compose_shot', { projectId, compositionId, shot, dryRun: true }) : studio.mutate('studio.stage.compose_shot', { shot, dryRun: false })`
  - **`openSelectionInStage(clipIds?: string[])` :**
    - Résout les clips cibles (`clipIds?.length ? clipIds : studio.selectedClipIds.length ? studio.selectedClipIds : studio.selectedClipId ? [studio.selectedClipId] : []`).
    - Si des clips cibles existent dans `studio.activeComp`, calcule leur intervalle de recouvrement `[maxStart, minEnd]` (ou `[start_us, start_us + duration_us]` du 1er clip si disjoints) ; si `studio.playheadUs` est hors de cet intervalle, appelle `studio.seek(targetStart)`.
    - Conserve la sélection (`studio.selectClip(targetIds[0])`), vide `selectedStageLightId = null`, active `this.setWorkspaceMode('stage')`, puis appelle `app.openStudioView('timeline')`.

### 4.2 Overlay des 3 repères Puppet (`MotionStageRigOverlay.svelte`)
- Monté dans `MotionStageAtmosphereOverlay.svelte` dans la branche `{:else if layer === 'handles' && interactiveStageLights}` juste après les poignées lumineuses (`z-index: 92`) lorsque `motionWorkspace.rigEditClipId` correspond à un clip actif sur le canevas.
- Affiche 3 poignées colorées draggables (**Tête**, **Épaules**, **Bassin**) reliées par une ligne SVG discrète (`.stage-rig-spine`), positionnées par rapport à la boîte du clip ciblé dans `stageFrameEl` (via `stageFrameEl.querySelector('[data-clip-id="..."]')?.getBoundingClientRect()` relatif à `stageFrameEl.getBoundingClientRect()`, avec repli sur le cadre entier si introuvable).
- Drag fluide 60 fps (`localRigDraft`), `e.button === 0`, `touch-action: none`, `onclick={(e) => e.stopPropagation()}`, `ondblclick={(e) => e.stopPropagation()}`, commit unique `motionWorkspace.setStageRig(...)` au `pointerup`, annulation propre sur `pointercancel` / `blur`.

### 4.3 Carte Puppet dans `MotionStageInspector.svelte`
- Quand `selectedId` est sélectionné et `(selectedMeta?.role ?? 'prop') === 'character'` :
  - Afficher une carte `.stage-card` intitulée **`Mouvement du personnage (Puppet)`** (avec badge `Calibré` si `selectedMeta?.body_rig?.auto_fitted`) :
    - 2 boutons en ligne : **`Ajuster au corps`** (appelle `motionWorkspace.autoFitStageRig(selectedId)`) et **`Éditer les repères`** (`class:is-primary={motionWorkspace.rigEditClipId === selectedId}`, bascule `motionWorkspace.rigEditClipId`).
    - Grille 2×2 des 4 boutons Puppet : **`Inclinaison tête`** (`head_tilt`), **`Respiration`** (`breathing`), **`Hochement`** (`subtle_nod`), **`Avancée`** (`lean_in`), chacun appelant `addQuickAction(...)`.
  - Lorsque `selectedId` change et ne correspond plus à `motionWorkspace.rigEditClipId`, remettre `motionWorkspace.rigEditClipId = null`.

### 4.4 Passerelle 1-Clic `Montage vidéo → Plateau`
1. **`TimelineContextMenu.svelte`** (bloc `ctxMenu.kind === 'clip'`) :
   - Pour tout clip non-audio (`targetClip.kind !== 'audio'`), ajouter en tête du menu (juste sous le titre) un bouton :
     ```svelte
     <button
       class="tl-ctx-item"
       onclick={() => {
         const ids = studio.selectedClipIds.includes(targetClip.clipId)
           ? studio.selectedClipIds
           : [targetClip.clipId];
         motionWorkspace.openSelectionInStage(ids);
         ctxMenu = null;
       }}
     >
       <span>Mettre en scène (Plateau)</span>
     </button>
     ```
2. **`StudioInspector.svelte`** :
   - Dans l'en-tête de l'inspecteur (quand au moins un clip visuel/texte/graphique est sélectionné et qu'on est en vue `Montage vidéo` / `app.studioView === 'montage_video'`), ajouter un bouton compact **`Ouvrir en Plateau`** appelant `motionWorkspace.openSelectionInStage()`.

---

## Étape 5 — Portes de Validation Obligatoires (Séquentielles)

Exécuter dans cet ordre exact et consigner tous les résultats, sorties réelles et tailles exactes en octets dans **`native/track-content-desktop/docs/stage-director-evolution/LOT-D3-REPORT.md`** :

1. **Contrôle UTF-8, fichiers protégés & tailles :**
   - `0` occurrence de mojibake (`ðŸ`, `Ã©`, `Ã¨`, `â€™`, `ï¿½`) dans `native/track-content-desktop/resources/ui-v2/src/`.
   - Fichiers protégés **strictement intacts** : `Cargo.toml` (`3 346` o), `Cargo.lock`, `studio.svelte.ts` (`44 995` o), `state.svelte.ts` (`31 917` o), et **`StudioPreviewStage.svelte` (`44 599` o — 0 octet modifié)**.
   - **0 fichier UI v2 > 45 Ko** (`46 080` o) ; **0 fichier Rust > 200 Ko** (hors `storage.rs`) ; `src/agent_cli.rs` **< 69 632 o**.
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build`** -> code `0` (`dist/index.html` synchronisé).
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`** -> code `0`.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings`** -> code `0` (`0` warning, `0` `#[allow(dead_code)]`).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`** -> code `0` (incluant `stage_puppet::tests`, `studio_stage_compose::tests`, `agent_full_coverage_contract`, `registry_schema_refs_exist_in_embedded_schemas`, `parity_contract_tests`).
6. **Smoke tests CLI réels (coller les sorties exactes dans `LOT-D3-REPORT.md`) :**
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent schema stage-compose-shot.v1` -> retourne le schéma JSON v1 valide.
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent search "stage compose shot rig" --limit 6` -> retourne `cli.editing_studio.stage.compose_shot`, `cli.editing_studio.stage.rig_set`, `cli.editing_studio.stage.rig_auto_fit`.
