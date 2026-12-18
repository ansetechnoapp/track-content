# LOT-QRM-HARDENING-REPORT — 4 Micro-Durcissements & 2 Bugs Runtime `review_batch.rs`

Date : 2026-12-18  
Spécification : `native/track-content-desktop/docs/quality-retention-monetization/LOT-QRM-HARDENING-SPEC.md`

---

## 1. Bilan des 4 Durcissements + 2 Bugs Runtime Corrigés

1. **Durcissement 1 (`src/niche_forge/compiler.rs` + `tests.rs`) :**
   - `default_commands(step_key: &str, phase: &str)` appelé avec `(key, phase)` dans `compile_auto()` : `episode_postmortem_skill_upgrade` reçoit désormais exactement les 4 commandes post-mortem C.2.
2. **Durcissement 2 (`src/active_planner/review_policy.rs` + `plan_init.rs`) :**
   - `ensure_unlocked()?` ajouté dans `set_review_policy`.
   - `resolve_effective_policy` et `set_review_policy` (`scope == "channel"`) filtrent `niche_style_profiles` par `(account_id, channel_id)`.
   - `get_review_policy` et `set_review_policy` (`scope == "project"`) utilisent `plan_in_scope(pid, &context)?`.
   - Tests C.4 ajoutés : `review_policy_three_level_cascade_and_pin_lock_guard` et `review_policy_option1_vs_option2_preserves_qrm1_anti_slop_checks`.
3. **Durcissement 3 (`VideoReviewCommentsPanel.svelte`) :**
   - Doublon `.vr-route-chips` supprimé dans la branche d'édition (`{#if editing ...}`).
4. **Durcissement 4 (`src/active_planner/review_batch.rs` + `channel_plan/tests.rs`) :**
   - **Bug Runtime #1 :** `scopeValue: phase` et `origin: "human_decision"` (au lieu de `phase` / `human_feedback`).
   - **Bug Runtime #2 :** payload `create_gap` conforme à `capability-gap-request.v1.schema.json` (`title`, `layer: "workflow"`, `severity: "medium"`, `reference_timecode`, `symptom`, `evidence_path`).
   - Isolation SQLite dans `open_capability_lab_matching` via `store.database.connection.path()`.
   - Tests C.4 ajoutés : `apply_review_batch_routes_all_four_targets_on_isolated_db` et `monetization_plan_guards_hook_slot_and_seeds_launch_only_when_enabled`.

---

## 2. Résultats de la Passe Unique (§5)

1. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check`** : **PASS** (`0` erreur, `0` warning).
2. **`Invoke-MaintenanceGate.ps1` (6/6 sans `-SkipTests`, 8 cœurs logiques — `Overall Status: PASS (FAIL: 0, WARN: 0)`)** :
   - `[PASS]` 1. Workspace Hygiene (8.1s)
   - `[PASS]` 2. Modularity Budget (0.3s)
   - `[PASS]` 3. Cargo Check (0.0s)
   - `[PASS]` 4. Cargo Clippy (`-D warnings`) — 0 warning (94.6s)
   - `[PASS]` 5. Cargo Test — `1647 passed; 0 failed; 3 ignored` + `7 passed; 0 failed` (720.3s)
   - `[PASS]` 6. UI v2 (`pnpm check & build`) — 0 erreur, `dist` compilé (80.0s)
3. **`cargo build --bin track-content-desktop`** : **PASS** (`2m 06s`).
4. **2 smoke tests CLI** :
   - `active-planner review-policy get --scope global` : **PASS** (`mode: "every_5min"`, `intervalSec: 300`, `fullAutoKeepInitialAngleGate: true`).
   - `active-planner next` : **4 706 octets** (`<= 6 000` octets).
