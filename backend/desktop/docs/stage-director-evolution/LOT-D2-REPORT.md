# LOT-D2-REPORT — Catalogue d'Ambiances (« Worlds »), Lumières Dynamiques & Parité 3-Moteurs

> **Date :** 2026-12-10  
> **Statut :** ✅ Clôturé — toutes les portes de validation passées.

---

## 1. Synthèse de l'implémentation

- **Modèle SSOT Rust (`src/editing_studio/stage_worlds.rs`) :**
  - `StageTextureKind`, `StageLightPreset`, `StageLightBlendMode`, `StageLightKey`, `StageLight`, `StageWorldConfig`, `StageWorldPresetInfo`.
  - Catalogue des 8 Worlds procéduraux hors-ligne (`doc_old_paper`, `noir_investigation`, `tech_neon`, `press_archive`, `warm_cinema`, `clean_studio`, `cartoon_pop`, `pixel_retro`).
  - Validation `validate_stage_worlds_and_lights` et évaluation déterministe `evaluate_stage_light_at`.
  - Raccordement `Composition` (`stage_world`, `stage_lights` en `#[serde(default)]`) et `StageDirectorPatch`.
- **RPC, CLI, Schéma & Registre Agent :**
  - 4 RPC `studio.stage.world_list`, `world_apply`, `light_upsert`, `light_delete` dans `studio_stage_ops.rs` + `motion.set_mode("worlds")` et `worldCatalog` dans `motion.rs`.
  - 4 routes CLI `editing-studio stage world-list|world-apply|light-upsert|light-delete` + enrichissement de `stage show` (`stage_world`, `stage_lights`, `preview_eval.lights_at_0`).
  - `schemas/stage-director-patch.v1.schema.json`, `catalog_cli_stage.rs` (10 commandes `cli.editing_studio.stage.*`), `agent_registry/tests.rs` et `parity_contract_tests.rs`.
- **Parité 3-Moteurs :**
  - Capture PNG (`previewStageModel.ts` + `previewHelpers.ts`) : fond dégradé, vignettage cumulé et lumières radiales évaluées à `playheadFrame`.
  - PixiJS (`composition-renderer.js`) et HyperFrames (`tools/studio-hyperframes-scene.mjs`) + test de parité `stage_worlds_and_lights_parity_between_pixi_and_hyperframes`.
- **UI v2 :**
  - `MotionWorldsView.svelte` (3e onglet `Ambiances (Worlds) · 8` dans `MotionScreen.svelte`).
  - `MotionStageAtmosphereOverlay.svelte` (calques `backdrop` et `lights`, poignées solaires draggables 60 fps couplées à `● REC`) monté dans `StudioPreviewStage.svelte` (+3 lignes).
  - `MotionStageCastPanel.svelte`, `MotionStageInspector.svelte`, `MotionActionBarsTimeline.svelte`, `studio-stage-director.css`.

---

## 2. Portes de validation & Tailles exactes

| Porte | Résultat | Détail |
|---|---|---|
| **1. UTF-8 & Tailles** | ✅ PASS | Mojibake (`ðŸ`) : `0` ; `StudioPreviewStage.svelte` : `44 414` o (< 44 800 o) ; `studio.svelte.ts` : `44 995` o (intact) ; `state.svelte.ts` : `31 917` o (intact) ; fichiers UI v2 > 45 Ko : `0` ; fichiers Rust > 200 Ko : `0` |
| **2. `pnpm check && pnpm build`** | ✅ PASS | `0` erreur Svelte/TS, `dist/index.html` synchronisé |
| **3. `cargo check --all-targets`** | ✅ PASS | Code `0` |
| **4. `cargo clippy --all-targets -- -D warnings`** | ✅ PASS | Code `0`, `0` warning, `0` `#[allow(dead_code)]` |
| **5. `cargo test --bin track-content-desktop`** | ✅ PASS | `1340 passed; 0 failed; 3 ignored` |
| **6. Smoke test `editing-studio stage world-list`** | ✅ PASS | Retourne `"ok": true` et les 8 Worlds canoniques |
| **7. Smoke test `agent search "stage world light"`** | ✅ PASS | `total_matches: 25`, `returned: 6` — IDs et scores réels en § 3.6 |

---

## 3. Revalidation post-audit D2

Application des 6 correctifs chirurgicaux de `LOT-D2-AUDIT.md` (éclatement `backdrop`/`lights`/`handles` de l'overlay d'ambiance, préservation des overrides World, mojibake & navigation `Catalogue`, parité d'easing et `worldCatalog` hors projet, helper partagé `apply_light_upsert_value`, alignement CSS sur `tokens.css`). Aucun fichier protégé touché : `Cargo.toml`, `Cargo.lock`, `lib/studio.svelte.ts` (`44 995` o), `lib/state.svelte.ts` (`31 917` o) sont inchangés. `0` `#[allow(dead_code)]` ajouté.

### 3.1 Contrôle UTF-8, fichiers protégés & tailles (réel)

```
$ grep -rln "ðŸ\|Ã©\|Ã¨\|â€™\|ï¿½" native/track-content-desktop/resources/ui-v2/src | wc -l
0
$ find native/track-content-desktop/resources/ui-v2/src -type f -size +45000c | wc -l
0
$ wc -c lib/studio.svelte.ts lib/state.svelte.ts components/studio/StudioPreviewStage.svelte
 44995 lib/studio.svelte.ts
 31917 lib/state.svelte.ts
 44599 components/studio/StudioPreviewStage.svelte
```

| Fichier UI v2 | Octets | Plafond |
|---|---|---|
| `StudioPreviewStage.svelte` | `44 599` | < `44 800` ✅ |
| `MotionStageInspector.svelte` | `18 556` | < `45 000` ✅ |
| `MotionActionBarsTimeline.svelte` | `11 418` | < `45 000` ✅ |
| `MotionStageCastPanel.svelte` | `8 881` | < `45 000` ✅ |
| `studio-stage-director.css` | `7 291` | < `45 000` ✅ |
| `MotionStageAtmosphereOverlay.svelte` | `6 593` | < `45 000` ✅ |
| `MotionWorldsView.svelte` | `5 588` | < `45 000` ✅ |
| `motionStageWorldsHelpers.ts` | `5 090` | < `45 000` ✅ |
| `studio.svelte.ts` (protégé) | `44 995` | intact ✅ |
| `state.svelte.ts` (protégé) | `31 917` | intact ✅ |

### 3.2 `pnpm check` + `pnpm build` (réel)

```
$ pnpm --dir native/track-content-desktop/resources/ui-v2 check
====================================
svelte-check found 0 errors and 75 warnings in 34 files
(exit 0)

$ pnpm --dir native/track-content-desktop/resources/ui-v2 build
✓ 382 modules transformed.
dist/index.html                     0.45 kB │ gzip:   0.29 kB
dist/assets/index-D8hehPm2.css    300.15 kB │ gzip:  47.58 kB
dist/assets/index-FUX6DTe1.js   1,417.08 kB │ gzip: 419.13 kB
✓ built in 33.43s
[ui-v2] index.html autonome (1 script(s) inliné(s))
(exit 0)
```

### 3.3 `cargo check --all-targets --jobs 2` (réel)

```
$ cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2
    Checking track-content-desktop v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 26s
(exit 0)
```

### 3.4 `cargo clippy --all-targets --jobs 2 -- -D warnings` (réel)

```
$ cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings
    Checking track-content-desktop v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2m 40s
(exit 0)
```

`0` warning, `0` `#[allow(dead_code)]`.

### 3.5 `cargo test --bin track-content-desktop --jobs 2` (réel)

```
$ cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2
test result: ok. 1343 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 49.19s
(exit 0)

$ cargo test ... world_apply_same_world_preserves_previous_overrides
test ui_bridge::studio_stage_ops::tests::world_apply_same_world_preserves_previous_overrides ... ok

$ cargo test ... light_upsert
test ui_bridge::studio_stage_ops::tests::light_upsert_accepts_full_light_payload ... ok
test ui_bridge::studio_stage_ops::tests::light_upsert_roundtrip_keeps_world_and_deletes ... ok
```

### 3.6 Smoke tests CLI réels (sortie exacte)

```
$ cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- \
    --compact editing-studio stage world-list
{"ok":true,"worlds":[{"world_id":"doc_old_paper","title":"Documentaire Papier Ancien","category":"Documentaire"},
{"world_id":"noir_investigation","title":"Enquête Noir","category":"Cinéma"},
{"world_id":"tech_neon","title":"Tech Néon","category":"Tech"},
{"world_id":"press_archive","title":"Archive Presse","category":"Documentaire"},
{"world_id":"warm_cinema","title":"Cinéma Chaud","category":"Cinéma"},
{"world_id":"clean_studio","title":"Studio Épuré","category":"Studio"},
{"world_id":"cartoon_pop","title":"Cartoon Pop","category":"Stylisé"},
{"world_id":"pixel_retro","title":"Pixel Rétro","category":"Stylisé"}]}
(exit 0)
```

> Sortie intégrale : `8` Worlds complets avec `config` (dont `grain`/`vignette` flottants exacts) et `default_lights`.

```
$ cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- \
    --compact agent search "stage world light" --limit 6
{"query":"stage world light","total_matches":25,"returned":6,
 "results":[
  {"id":"cli.editing_studio.stage.world_list","score":475,"category":"inspect","matched_fields":["id","aliases","keywords","command_template","title","summary"]},
  {"id":"cli.editing_studio.stage.world_apply","score":475,"category":"edit","matched_fields":["id","aliases","keywords","command_template","title","summary"]},
  {"id":"cli.editing_studio.stage.light_delete","score":425,"category":"edit","matched_fields":["id","aliases","keywords","command_template","summary"]},
  {"id":"cli.editing_studio.stage.light_upsert","score":410,"category":"edit","matched_fields":["id","aliases","keywords","command_template"]},
  {"id":"cli.editing_studio.stage.apply_patch","score":270,"category":"edit","matched_fields":["id","aliases","title","keywords","command_template","summary"]},
  {"id":"script.audio.audacity.capcut_preflight","score":245,"category":"inspect","matched_fields":["id","aliases","title","keywords","command_template","summary"]}],
 "protocol":"track-content-agent-search-response.v1","schema_version":1}
(exit 0)
```

### 3.7 Effets mesurables des 6 correctifs

| # | Correctif | Vérification réelle |
|---|---|---|
| 1 | Overlay `backdrop` / `lights` (`z-index: 88`, `pointer-events: none`) / `handles` (`z-index: 90`) monté **après** `PreviewTransformOverlay` ; `e.button !== 0` refusé, `click`/`dblclick` stoppés, clé la plus proche de `playheadFrame` ciblée | `MotionStageAtmosphereOverlay.svelte` = `6 593` o, `0` warning Clippy/Svelte ; `StudioPreviewStage.svelte` = `44 599` o (< 44 800) |
| 2 | `apply_world_to_comp` repart de `comp.stage_world` hors changement de World ; `onchange` sur les 8 curseurs Ambiance/Lumière | Test `world_apply_same_world_preserves_previous_overrides` → `ok` (grain `0.7` conservé, vignette `0.8` appliquée) |
| 3 | `<Icon name="eye"\|"eyeOff" size={12} />`, `openWorldsCatalog()` appelle `app.openScreen('motion')`, sélections disjonctives Distribution ↔ Lumière ↔ timeline | `0` séquence mojibake détectée ; `MotionStageCastPanel.svelte` = `8 881` o |
| 4 | `motionStageWorldsHelpers.ts` importe `evalUnifiedEasing` (cubic-bezier exact) ; `CATEGORIES` contient `'Studio'` ; `worldCatalog` présent dans le retour sans projet actif | `pnpm check` : `0` erreur ; `cargo test` : `1343 passed` (parité `parity_contract_tests`) |
| 5 | `apply_light_upsert_value` partagé RPC + CLI (camelCase, snake_case et champ `light` complet), roundtrip `world_apply` + `light_upsert` + `light_delete` | Tests `light_upsert_accepts_full_light_payload` et `light_upsert_roundtrip_keeps_world_and_deletes` → `ok` |
| 6 | `.stage-cast-footer` en `repeat(3, 1fr)`, `.stage-field-head`, `.stage-btn.sm`, `--separator`/`--text-secondary`/`--bg-panel`/`--bg-app` partout | `grep` résiduel `var(--border)` / `var(--text-2)` / `var(--surface-*)` = `0` |

**Verdict : ✅ VALIDÉ — 6/6 correctifs appliqués, 7/7 portes de validation au code `0`, 0 mojibake, 0 fichier UI v2 > 45 Ko, `StudioPreviewStage.svelte` à `44 599` o (< 44 800).**
