# LOT-QRM-HARDENING-SPEC — Mini-Lot Correctif des 4 Micro-Durcissements (+ 2 Bugs Runtime `review_batch.rs`)

Date : 2026-12-18  
Plan directeur : `native/track-content-desktop/docs/quality-retention-monetization/MASTER-PLAN.md`  
Périmètre : **4 micro-durcissements chirurgicaux + 2 bugs runtime critiques découverts à l'inspection de `review_batch.rs` + 4 tests unitaires C.4**  
Discipline d'exécution : **Code-Only (0 `cargo` / 0 `pnpm` pendant l'édition) → 1 SEULE passe finale (`pnpm check` + `cargo check --bins --tests` → 1 seul `Invoke-MaintenanceGate.ps1` 6/6 → 1 seul `cargo build` + smoke test)**  
Rapport obligatoire en fin de passe : `native/track-content-desktop/docs/quality-retention-monetization/LOT-QRM-HARDENING-REPORT.md`

---

## 0. Garde-Fous Absolus

1. **11 fichiers STRICTEMENT PROTÉGÉS (0 modification) :**
   `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/package.json`, `resources/ui-v2/pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `resources/ui-v2/src/lib/state.svelte.ts`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`, `resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
2. **Hygiène & modularité :** `0 #[allow(dead_code)]`, `0 std::process::Command::new`, `0` nouvelle couleur hex en UI v2, `0 <form>` sous `components/planner/`, `0` fichier Rust `> 200 Ko`, `0` fichier UI v2 `> 45 Ko`, `active-planner next <= 6 000` o.
3. **Desktop fermé** (`appRunning: false`) pour éviter tout verrou Windows `os error 5` sur `track-content-desktop.exe`.

---

## 1. Durcissement 1 — Commandes Post-Mortem dans `src/niche_forge/compiler.rs`

**Défaut constaté :** la branche `"episode_postmortem_skill_upgrade"` existe bien dans `default_commands(phase)` (lignes 165–170), mais `compile_auto()` appelle `default_commands(phase)` avec `phase == "benchmark_audit"` au lieu du `step_key` (`key`), donc cette branche ne se déclenche jamais.

**Correctif exact :**
- Remplacer la signature de `default_commands(phase: &str)` par `default_commands(step_key: &str, phase: &str) -> Vec<String>` :
  ```rust
  fn default_commands(step_key: &str, phase: &str) -> Vec<String> {
      if step_key == "episode_postmortem_skill_upgrade" {
          return [
              "active-planner receipts <project-id>",
              "active-planner project-skills upsert <project-id> <request.json>",
              "active-planner project-skills promote <project-id> <skill-id> <request.json>",
              "benchmark gaps upsert <request.json>",
          ]
          .iter()
          .map(|command| (*command).to_owned())
          .collect();
      }
      // ... match phase existant inchangé ...
  }
  ```
- Dans `compile_auto()`, appeler `default_commands(key, phase)`.
- **Test unitaire (`src/niche_forge/tests.rs`) :** asserter que l'étape `"episode_postmortem_skill_upgrade"` du gabarit compilé en mode `"auto"` (sans skill dédié) possède exactement ces 4 commandes autorisées.

---

## 2. Durcissement 2 — Verrou PIN & Isolation Multi-Compte dans `src/active_planner/review_policy.rs`

**Défauts constatés :**
- `set_review_policy` n'appelle pas `self.ensure_unlocked()?` (bypass du verrou PIN sur tous les scopes).
- `resolve_effective_policy` et `set_review_policy` (`scope == "channel"`) filtrent `niche_style_profiles` uniquement sur `WHERE channel_id=?` sans `account_id`.
- `get_review_policy` et `set_review_policy` (`scope == "project"`) utilisent `self.plan_for_project(pid)?` sans vérifier `self.plan_in_scope(pid, &context)?`.

**Correctif exact :**
1. Passer `account_id: &str` à `resolve_effective_policy(store, account_id, channel_id, explicit_override)` et filtrer :
   `SELECT review_policy_json FROM niche_style_profiles WHERE account_id=?1 AND channel_id=?2 LIMIT 1`
   *(Mettre à jour l'appel dans `src/active_planner/plan_init.rs` ligne 133 avec `&context.account_id` et dans `get_review_policy`.)*
2. Dans `get_review_policy` :
   - Résoudre `let context = self.active_context()?;`.
   - En `"channel"`, passer `&context.account_id` à `resolve_effective_policy`.
   - En `"project"`, utiliser `let plan = self.plan_in_scope(pid, &context)?;`.
3. Dans `set_review_policy` :
   - Appeler **`self.ensure_unlocked()?;`** tout en haut (avant toute mutation).
   - Résoudre `let context = self.active_context()?;`.
   - En `"channel"`, exécuter `UPDATE niche_style_profiles SET review_policy_json=?1, updated_at_ms=?2 WHERE account_id=?3 AND channel_id=?4`.
   - En `"project"`, utiliser `let plan = self.plan_in_scope(pid, &context)?;`.
4. **Tests unitaires C.4 (`src/active_planner/review_policy.rs::tests`) :**
   - `review_policy_three_level_cascade_and_pin_lock_guard` : prouve la cascade `global` → `channel` → `project`, l'isolation inter-chaînes (`project_scope_mismatch`) et le rejet `account_locked` sur `set_review_policy` quand le compte est verrouillé.
   - `review_policy_option1_vs_option2_preserves_qrm1_anti_slop_checks` : sur un plan compilé complet (19 étapes), prouve que `full_auto_end_review` + `fullAutoKeepInitialAngleGate: true` garde la porte `idea_angle_selection`, tandis que `false` la désactive, tout en conservant 100 % des `auto_checks` QG1/QRM1 (`min_retention_score`, `zero_copyright_blockers`, `min_monetization_score`, `max_static_span_sec`) et un `MissionPacket` `<= 6 000` octets.

---

## 3. Durcissement 3 — Suppression du Doublon `.vr-route-chips` dans `VideoReviewCommentsPanel.svelte`

Fichier : `native/track-content-desktop/resources/ui-v2/src/components/studio/video-review/VideoReviewCommentsPanel.svelte`.

- Supprimer le bloc `{#if comment.status === 'needs_correction'} <div class="vr-route-chips">...</div> {/if}` situé **à l'intérieur** de la branche `{#if editing && editing.commentId === comment.comment_id}` (juste sous `<textarea>`).
- Conserver uniquement l'exemplaire unique placé au-dessus de `<div class="vr-card-actions">`.
- Vérifier que `<footer class="vr-batch">` garde intact le bouton `Envoyer au Plan & Skills ({selectedCount})` et l'affichage de `planBatchSummary` (avec gestion d'erreur `catch`).

---

## 4. Durcissement 4 — Bugs Runtime Critiques & Isolation SQLite dans `src/active_planner/review_batch.rs` + Tests C.4

L'inspection directe de `project_skills.rs` et `schemas/capability-gap-request.v1.schema.json` a révélé **2 bugs runtime bloquants** dans `review_batch.rs` (les routes `project_skill`, `niche_skill` et `software_gap` auraient échoué à l'exécution) :

1. **Bug Runtime #1 (`project_skill` / `niche_skill` dans `review_batch.rs`) :**
   - `ProjectSkillUpsertRequest` (`src/active_planner/project_skills.rs`) a `#[serde(rename_all = "camelCase", deny_unknown_fields)]` et attend **`"scopeValue"`** (et **pas** `"phase"` !).
   - Vérifier également `PROJECT_SKILL_ORIGINS` dans `src/active_planner/mod.rs` et passer une valeur d'origine strictement valide (ex. `"human_decision"` si `"human_feedback"` n'est pas dans `PROJECT_SKILL_ORIGINS`).
   - Remplacer le payload envoyé à `self.upsert_project_skill(project_id, ...)` par :
     ```rust
     &json!({
         "slug": slug,
         "title": format!("Retour revue [{tc}]"),
         "scopeKind": "phase",
         "scopeValue": phase,
         "origin": "human_decision", // ou valeur exacte présente dans PROJECT_SKILL_ORIGINS
         "rulesAdd": [format!("[{tc}] {note_text}")],
     })
     ```
2. **Bug Runtime #2 (`software_gap` dans `review_batch.rs`) :**
   - `CapabilityLabStore::create_gap` valide contre `schemas/capability-gap-request.v1.schema.json` (`additionalProperties: false`, champs `snake_case`, requis : `title`, `layer`, `severity`, `symptom`).
   - Les clés actuelles `"description"`, `"category": "editing_studio"` et `"sourceProjectId"` sont **rejetées par le schéma** !
   - Remplacer par un payload 100 % conforme à `capability-gap-request.v1.schema.json` :
     ```rust
     let mut gap_body = json!({
         "title": format!("Revue [{tc}] : {}", note_text.chars().take(80).collect::<String>()),
         "layer": "workflow",
         "severity": "medium",
         "reference_timecode": tc,
         "symptom": format!("Projet {project_id} @ {tc} : {note_text}"),
     });
     if !comment.proof_path.trim().is_empty() {
         gap_body["evidence_path"] = json!(comment.proof_path.trim());
     }
     ```
3. **Isolation SQLite de `open_capability_lab_matching(store: &ActivePlannerStore)` :**
   - Utiliser `store.database.connection.path()` : si présent et non vide, ouvrir deux connexions `rusqlite::Connection::open(db_path)` encapsulées dans `crate::storage::Database { connection }` pour construire `WorkspaceHubStore::from_database(...)` puis `CapabilityLabStore::build(db, hub)` (qui est déjà `pub fn build` dans `src/capability_lab/store.rs` !), avec repli `CapabilityLabStore::open()`.
   - Garantit zéro écriture dans la vraie base utilisateur pendant les tests et respect exact de la base active.
4. **Tests unitaires C.4 à ajouter :**
   - **`src/active_planner/review_batch.rs` (`#[cfg(test)] mod tests`) :**
     `apply_review_batch_routes_all_four_targets_on_isolated_db` : initialise un `ActivePlannerStore::from_path(&dir)` isolé, crée un projet + rendu + version + **4 commentaires** dans `studio_comments` (avec `proof_path` renseigné), termine `timeline_rough_cut` puis exécute `apply_review_batch` avec les 4 routes (`timeline_fix`, `project_skill`, `niche_skill`, `software_gap`) et asserte : `reopened_steps == 1` (ou `inserted_steps >= 1`), `created_project_skills == 2`, `promoted_niche_skills == 1`, `logged_software_gaps == 1`, et vérifie que le gap existe réellement dans `capability_software_gaps` de cette base temporaire isolée (nettoyage `remove_dir_all(&dir)` garanti).
   - **`src/channel_plan/tests.rs` :**
     `monetization_plan_guards_hook_slot_and_seeds_launch_only_when_enabled` :
     1) rejette `adsense_plus_affiliate` avec `targetSlotSec: 30` (`< 45 s`) ;
     2) vérifie que `adsense_only` (défaut) n'injecte aucune règle affiliée au `launch` ;
     3) vérifie que `adsense_plus_affiliate` (`offerName: "ProtonVPN"`, `targetSlotSec: 90`) injecte dans `topic-seed` la règle `organic_affiliate_sponsor_slot`, la divulgation légale par défaut et la commande `"editing-studio skills show video_montage organic_affiliate_sponsor_slot"`.

---

## 5. Passe Unique de Validation (Règle 8 — Zéro Double Build)

Exécuter uniquement après avoir écrit **tous** les correctifs des §1 à §4 :

1. **Diagnostic rapide & fix groupé :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check`
   - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests`
2. **Contrôle intégrité & hygiène :** `0` modification sur les 11 fichiers protégés, `0 #[allow(dead_code)]`, `0 Command::new`.
3. **1 SEULE exécution de `Invoke-MaintenanceGate.ps1` complet (6/6 sans `-SkipTests`) :**
   `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1`
   → exiger **`Overall Status: PASS (FAIL: 0, WARN: 0)`** (`1 645+` tests PASS attendus).
4. **1 SEULE compilation binaire debug + 2 smoke tests CLI :**
   - `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`
   - `target/debug/track-content-desktop.exe --compact active-planner next` *(confirmer `<= 6 000` o)*
   - `target/debug/track-content-desktop.exe --compact active-planner review-policy get --scope global`
5. **Rédiger `native/track-content-desktop/docs/quality-retention-monetization/LOT-QRM-HARDENING-REPORT.md`** avec le bilan exact des 4 durcissements + 2 bugs runtime corrigés, les compteurs de tests, et le verdict 6/6 PASS.
