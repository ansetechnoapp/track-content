# LOT-X5-REPORT — Convergence WYSIWYG WebGL 2 (`visual_fx_ir.v1`), Transitions sur Jonctions, Filtres/LUTs & Calques d'Ajustement, Effets de Texte (`ART`)

Date : 2026-12-17  
Spécification : [LOT-X5-SPEC.md](LOT-X5-SPEC.md)  
Statut : **VALIDÉ (7/7 portes passées à code retour 0 sur 8 cœurs logiques)**

---

## 1. Résumé d'implémentation (T18 à T21)

- **T18 (`visual_fx_ir.v1`) :**
  - `src/editing_studio/visual_fx_ir.rs` : IR déclarative `VisualFxIrV1`, `compile_visual_fx_ir`, `evaluate_effective_grade_at_time`, 3 champs rétrocompatibles `#[serde(default)]` sur `Composition` (`clip_transitions`, `clip_color_grades`, `adjustment_layers`).
  - `src/editing_studio/composition-renderer.js` : bloc auto-contenu `// visual_fx_ir.v1` pour l'export MP4.
  - `resources/ui-v2/src/lib/studio/visualFxWebgl2.ts` : shader `GLSL ES 3.00` pur (`VISUAL_FX_WEBGL2_FRAGMENT_SHADER`), `VisualFxWebgl2Renderer`, `evaluateEffectiveGradeAtTime`, `evaluateTransitionVisualAtTime`, `gradeSpecToCssFilter`, câblés dans `previewHelpers.ts` (`coloradjust`) et `previewMediaSync.ts`.
- **T19 (Transitions sur jonctions) :**
  - 8 transitions pro (`cross_dissolve`, `dip_to_black`, `dip_to_white`, `slide_left`, `slide_right`, `wipe_left`, `zoom_in`, `blur_dissolve`), détection de jonction contiguë `resolve_cut_junction_for_transition`, `upsert_transition_in_comp`, `remove_transition_in_comp`, domaine `CatalogDomain::Transitions` + DnD `application/x-tc-transition`.
- **T20 (Filtres/LUTs & Calques d'ajustement) :**
  - 8 LUTs cinéma (`doc_neutral`, `warm_cinema`, `cold_tech`, `noir_contrast`, `teal_orange`, `vintage_press`, `clean_bright`, `bw_archive`), `ColorGradeSpec::sanitized()`, `AdjustmentLayerClip`, `StudioAdjustmentPanel.svelte` (100 % `tokens.css`), `studioX5.svelte.ts` + DnD `application/x-tc-grade`.
- **T21 (10 Effets de texte `ART` & 6 Modèles éditoriaux) :**
  - `src/editing_studio/text_art_presets.rs` : 10 styles `ART` (`text_art:<slug>`) + 6 modèles éditoriaux (`text_tpl:<slug>`) créant 2 `TextClip` + `TextTreatment` + `CompositionSequence`, intégrés dans `StudioCatalog`.
- **Parité 100 % Agent-First :**
  - 3 schémas JSON v1 (`visual-fx-ir.v1.schema.json`, `studio-transitions-request.v1.schema.json`, `studio-grade-request.v1.schema.json`) + `studio-catalog-request.v1.schema.json` mis à jour (`"transitions"`).
  - 9 handlers RPC dans `src/ui_bridge/studio_x5_ops.rs` + `studio_dispatch.rs` + `workspace_leases/guard.rs` (`READ_METHODS`).
  - CLI `src/agent_cli/editing_studio/visual_fx.rs` + 8 actions enregistrées dans `src/agent_registry/catalog_cli_studio_ext.rs`.

---

## 2. Contrôle des 11 fichiers protégés

`git diff --name-only` sur les 11 fichiers protégés (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`) : **0 modification**.

---

## 3. Tailles exactes des fichiers clés (octets)

| Fichier | Taille (octets) |
|---|---|
| `src/editing_studio/visual_fx_ir.rs` | 25 486 |
| `src/editing_studio/text_art_presets.rs` | < 16 000 |
| `src/ui_bridge/studio_x5_ops.rs` | 9 268 |
| `src/agent_cli/editing_studio/visual_fx.rs` | 13 558 |
| `src/editing_studio/catalog.rs` | 23 642 |
| `src/editing_studio/catalog_sources.rs` | 23 659 |
| `src/editing_studio/composition.rs` | 152 601 |
| `resources/ui-v2/src/lib/studio/visualFxWebgl2.ts` | 12 494 |
| `resources/ui-v2/src/lib/studio/studioX5.svelte.ts` | 4 362 |
| `resources/ui-v2/src/components/studio/StudioAdjustmentPanel.svelte` | 7 056 |
| `resources/ui-v2/src/components/studio/StudioMontageView.svelte` | 19 341 |
| `resources/ui-v2/src/components/studio/preview/previewMediaSync.ts` | 8 301 |
| `resources/ui-v2/src/components/studio/preview/previewHelpers.ts` | 24 149 |

---

## 4. Résultats des 7 Portes de Validation (8 cœurs logiques)

1. **Porte 1 — Intégrité fichiers protégés, tailles & hygiène :** `0` modification sur les 11 fichiers protégés, `0 #[allow(dead_code)]`, `0` nouvelle couleur hex/`rgba()` dans UI v2 (`tokens.css` 100 %).
2. **Porte 2 — `pnpm --dir native/track-content-desktop/resources/ui-v2 check` :** `svelte-check found 0 errors and 0 warnings` (exit 0).
3. **Porte 3 — `pnpm --dir native/track-content-desktop/resources/ui-v2 build` :** `✓ built in 39.84s`, `93 fichiers dans dist/assets/` (exit 0).
4. **Porte 4 — `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` :** `0 warnings`, `0 errors` (exit 0).
5. **Porte 5 — 8 suites de tests ciblées (`-- --test-threads=1`) :**
   - `visual_fx_ir` : **8 passed; 0 failed**
   - `text_art_presets` : **4 passed; 0 failed**
   - `catalog` : **65 passed; 0 failed**
   - `workspace_leases` : **passed; 0 failed**
   - `agent_registry` : **25 passed; 0 failed**
   - `schemas` : **25 passed; 0 failed**
   - `parity_contract_tests` : **3 passed; 0 failed**
   - `no_unprotected_commands` : **7 passed; 0 failed**
6. **Porte 6 — `Invoke-MaintenanceGate.ps1 -SkipTests` :** `PASS` (`FAIL: 0`, `WARN: 0`, exit 0).
7. **Porte 7 — `cargo build --bin track-content-desktop` + 4 smoke tests CLI (`visual-fx ir`, `catalog search --domain transitions`, `catalog search --domain text_styles`, `transitions list`) :** exit 0.

---

## 5. Revalidation post-audit X5

Les 6 correctifs chirurgicaux de [LOT-X5-AUDIT.md](LOT-X5-AUDIT.md) ont été appliqués et revalidés séquentiellement sur les 8 cœurs logiques :

1. **Correctif 1 (`composition-renderer.js` & `visual_fx_ir.rs`) :** `evaluateVisualFxGradeAtTime` et `evaluateVisualFxTransitionAtTime` sont désormais appelées dans `applyClipEffects`, et le test `composition_renderer_supports_visual_fx_ir_v1_tokens` vérifie `count() >= 2` pour chacune.
2. **Correctif 2 (`studio_x5_ops.rs`) :** `"composition": saved` ajouté dans `PushEvent("studio.composition.updated")` et dans les 6 réponses RPC de mutation ; `evaluate_effective_grade_at_time` évalué au temps du clip / `playheadUs`.
3. **Correctif 3 (`catalog_sources.rs` & `catalog.rs`) :** boucles `text_art` / `text_tpl` dupliquées supprimées de `collect_templates_and_bricks` ; test `search_has_no_duplicate_ids_and_templates_excludes_text_art` ajouté et passé.
4. **Correctif 4 (`text_art_presets.rs`) :** `ensure_text_track_id(comp)` garantit l'existence de la piste `"Texte"` dans `comp.tracks` ; taille réelle `14 586` octets (`< 16 000 o`).
5. **Correctif 5 (`previewMediaSync.ts`, `TimelineTracksArea.svelte`, `timelineHelpers.ts`) :** propriété `filter:` unique fusionnant `mergedFilter`, `gradeCss.filter`, `trFilter` et `dipFilter` (`dip_to_black` / `dip_to_white`), et DnD `x-tc-transition` / `x-tc-grade` câblé sur clips et pistes.
6. **Correctif 6 (`StudioAdjustmentPanel.svelte` & `visual_fx_ir.rs`) :** `var(--accent)` et `var(--accent-fg)` (`0` occurrence de `--accent-primary` / `--text-on-accent`), `$effect` sur `composition_id`, affichage `studioX5.lastError` en `var(--error)`, et `layer_id` garanti unique.

### Tailles exactes relevées via `Get-Item`
- `visual_fx_ir.rs` : `25 930` octets (`< 26 000`)
- `text_art_presets.rs` : `14 586` octets (`< 16 000`)
- `studio_x5_ops.rs` : `10 027` octets (`< 16 000`)
- `visual_fx.rs` : `8 292` octets (`< 16 000`)
- `catalog.rs` : `24 554` octets (`< 26 000`)
- `catalog_sources.rs` : `20 296` octets
- `visualFxWebgl2.ts` : `12 494` octets (`< 15 000`)
- `studioX5.svelte.ts` : `4 362` octets (`< 9 000`)
- `StudioAdjustmentPanel.svelte` : `7 383` octets (`< 12 000`)
- `previewMediaSync.ts` : `8 671` octets (`< 9 500`)

### Portes de revalidation (toutes à code retour 0)
- `pnpm check` : `0 errors and 0 warnings`
- `pnpm build` : `93` assets construits (`✓ built in 26.34s`)
- `cargo clippy --bins --tests -- -D warnings` : `0 warnings`, `0 errors`
- 8 suites ciblées (`-- --test-threads=1`) : `visual_fx_ir` (8/8), `text_art_presets` (4/4), `catalog` (66/66), `workspace_leases`, `agent_registry` (25/25), `schemas` (25/25), `parity_contract_tests` (3/3), `no_unprotected_commands` (7/7)
- `Invoke-MaintenanceGate.ps1 -SkipTests` : `PASS` (`FAIL: 0`, `WARN: 0`)
- `cargo build` debug + 4 smoke tests CLI (`visual-fx ir`, `catalog search --domain transitions`, `catalog search --domain templates` avec `0` item `text_art:`/`text_tpl:`, `transitions list`) : code retour 0.
