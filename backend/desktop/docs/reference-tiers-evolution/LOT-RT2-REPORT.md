# LOT-RT2-REPORT — Correctifs d'Audit RT1 & Expérience Visuelle Tri-Pôles UI v2

Date : 2026-12-15  
Spécification : [LOT-RT2-SPEC.md](LOT-RT2-SPEC.md)

---

## 1. Étape 0 — Preuve de Correction des 3 Défauts RT1 (Rust)

1. **Correctif 1 (CRITIQUE) — Support `"boolean"` dans `validate_schema_value`** :
   - `native/track-content-desktop/src/creators_radar/store.rs` : ajout de `"boolean" => value.is_boolean()` dans `validate_schema_value`.
   - `native/track-content-desktop/src/creators_radar/tests.rs` : ajout dans `update_creator_reclassifies_tier_and_recomputes_freshness_preserving_videos_and_patterns` de la mise à jour `{"cadenceTargetDays": 14}` puis `{"clearCadenceTarget": true}` avec assertions `Some(14)` et `is_none()`.
2. **Correctif 2 (HAUT) — Compteur `failedCount` exact dans `import_channels_batch`** :
   - `native/track-content-desktop/src/niche_forge/store.rs` : retrait du `existing += 1;` avant `if has_tier_update`, incrémentation de `existing += 1` uniquement dans `Ok(updated)` et `else`, et incrémentation de `failed += 1` dans `Err(error)`.
   - `native/track-content-desktop/src/niche_forge/tests.rs` : ajout dans `import_batch_applies_tier_on_new_and_existing_creators` d'un cas avec `referenceTier: "invalid_tier"` sur un créateur existant, asserter `failed_count == 1` et `existing_count == 0`.
3. **Correctif 3 (MOYEN) — Parité SSOT, cadence dynamique & alias `"tier"`** :
   - `native/track-content-desktop/src/agent_registry/catalog_cli_creators.rs` : enrichissement de `cli.creators.add`, `cli.creators.videos.list` et `cli.creators.discover`.
   - `native/track-content-desktop/src/agent_registry/catalog_cli_niche_forge.rs` : enrichissement de `cli.niche_forge.study_pack` (`--window-days <n>`) et `cli.niche_forge.channels.import_batch`.
   - `native/track-content-desktop/src/creators_radar/telemetry.rs` : utilisation dynamique de `creator.cadence_target_days.unwrap_or(7)` dans `slow_us_vanguard_creators`.
   - `native/track-content-desktop/src/ui_bridge/creators_radar.rs` : lecture de `referenceTier` étendue à `&["referenceTier", "reference_tier", "tier"]` dans `creators.videos.list`.

---

## 2. Fichiers Créés / Modifiés & Respect des Budgets

| Fichier | Rôle | Taille exacte (octets) | Budget | Statut |
|---|---|---|---|---|
| `resources/ui-v2/src/lib/referenceTiers.ts` | Module pur types & helpers FR Tri-Pôles | `5 124` | `< 6 000` | OK |
| `resources/ui-v2/src/lib/creatorsRadar.svelte.ts` | Store Hub Créateurs enrichi Tri-Pôles | `16 612` | `< 18 000` | OK |
| `resources/ui-v2/src/lib/activePlanner.svelte.ts` | Store Planificateur & Forge Tri-Pôles | `28 205` | `< 30 000` | OK |
| `resources/ui-v2/src/components/planner/PlannerReferenceTriTierBoard.svelte` | Tableau visuel 3 pôles & santé | `9 906` | `< 16 000` | OK |
| `resources/ui-v2/src/components/planner/PlannerNicheForgeView.svelte` | Zone express Tri-Pôles + intégration board | `11 917` | `< 16 000` | OK |
| `resources/ui-v2/src/styles/planner-niche-forge.css` | Styles Tri-Pôles 100 % `tokens.css` | `12 623` | `< 15 000` | OK |
| `resources/ui-v2/src/components/production/CreatorsRadarView.svelte` | Hub Créateurs enrichi Tri-Pôles | `30 435` | `< 34 000` | OK |

- **Fichiers protégés touchés** : `0` (aucun des 9 fichiers protégés n'a été modifié).
- **UI v2 > 45 Ko** : `0` | **Rust > 200 Ko** : `0`.
- **`<form>` sous `components/planner/`** : `0` (vérifié par `planner_canvas_and_niche_forge_ui_enforce_zero_form_tokens_css_and_size_budgets`).
- **Couleurs hexadécimales codées en dur** : `0` (100 % jetons `tokens.css`).
- **`#[allow(dead_code)]` ajoutés** : `0`.

---

## 3. Résultats des 10 Portes de Validation (`--jobs 2`)

| # | Porte | Commande | Résultat |
|---|---|---|---|
| 1 | `pnpm check` | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | **PASS** (`svelte-check found 0 errors and 0 warnings`) |
| 2 | `pnpm build` | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | **PASS** (`97 fichiers dans dist/assets/`) |
| 3 | `cargo clippy` | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | **PASS** (`0 warning`) |
| 4 | `creators_radar` | `cargo test ... creators_radar -- --test-threads=1` | **PASS** (`16 passed; 0 failed`) |
| 5 | `niche_forge` | `cargo test ... niche_forge -- --test-threads=1` | **PASS** (`16 passed; 0 failed`) |
| 6 | `agent_registry` | `cargo test ... agent_registry -- --test-threads=1` | **PASS** (`25 passed; 0 failed`) |
| 7 | `active_planner` | `cargo test ... active_planner -- --test-threads=1` | **PASS** (`40 passed; 0 failed`) |
| 8 | `parity_contract_tests` | `cargo test ... parity_contract_tests -- --test-threads=1` | **PASS** (`3 passed; 0 failed`) |
| 9 | `Invoke-MaintenanceGate.ps1` | `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | **PASS** (`Rust >200KB: 0`, `UI v2 >45KB: 0`, `0` errors) |
| 10 | `cargo build` | `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` | **PASS** (`Finished dev profile`) |

---

## 4. Finitions post-audit RT2

1. **Pleine largeur Tri-Pôles & badge Zone express (`PlannerNicheForgeView.svelte`, `planner-niche-forge.css`)** :
   - Ajout de `.pnf-island-wide { grid-column: 1 / -1; }` et application de `class="pnf-island pnf-island-wide"` sur la section contenant `<PlannerReferenceTriTierBoard {locked} />`.
   - Badge Zone express mis à jour pour afficher `Tri-Pôles à équilibrer` quand `!ready && creatorCount >= 2`.
2. **Cohérence du filtre par pôle (`CreatorsRadarView.svelte`)** :
   - Dérivation de `visibleCreators` filtré sur `creatorsRadar.selectedTierFilter` (quand non vide), utilisée dans le `<select>` *Filtrer par créateur* et dans la barre `.creator-strip`.
3. **Compteur `Non synchro` (`PlannerReferenceTriTierBoard.svelte`)** :
   - Affichage conditionnel de `<span class="pnf-pill">Non synchro · {health?.unknownCount}</span>` dans `.pnf-health-left` lorsque `(health?.unknownCount ?? 0) > 0`.
4. **Revalidation** :
   - `pnpm check` : `svelte-check found 0 errors and 0 warnings`
   - `pnpm build` : `97 fichiers dans dist/assets/`
   - `cargo test ... active_planner -- --test-threads=1` : `40 passed; 0 failed`
   - `cargo build --bin track-content-desktop --jobs 2` : `Finished dev profile`
