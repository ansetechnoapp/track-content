# Guide de Raccordement Chirurgical & Revue Critique Locale — Lots SB1 → SB4

- **Date :** 2026-12-28
- **Bundle appliqué :** `tc_v1.215.0_storyboard_agent_logic_lots_sb1_to_sb4.zip` (`code-only`, 29 fichiers livrés prêts à câbler)
- **Plan parent :** `backend/desktop/docs/storyboard-agent-logic/MASTER-PLAN.md`
- **Rapport de clôture attendu :** `backend/desktop/docs/storyboard-agent-logic/STORYBOARD-AGENT-LOGIC-ALL-LOTS-REPORT.md`

---

## 0. Mission de l'agent local (Revue + Câblage chirurgical + Correction + Preuves)

Le Cloud a écrit directement le code complet des **Lots SB1 → SB4** sur les 29 fichiers lus intégralement.
Ta mission comporte **4 étapes ordonnées** :
1. **Appliquer les 7 raccordements chirurgicaux ci-dessous** (uniquement sur les fichiers existants non inclus dans le bundle afin de ne rien écraser).
2. **Relire de façon critique** l'ensemble des fichiers livrés (frontières de crates `tc-studio` / `tc-agent-cli` / binaire `track-content-desktop`, tests existants, schémas JSON, Svelte 5, Clippy `-D warnings`) et **corriger toute erreur ou régression détectée**.
3. **Synchroniser les skills exportés** (`editing-studio skills sync-agent-standard`) et vérifier que le nombre de skills globaux reste exactement `40` (`skills_export.rs`).
4. **Exécuter toutes les portes de validation séquentielles** et consigner chaque résultat, correction effectuée et taille de fichier dans `STORYBOARD-AGENT-LOGIC-ALL-LOTS-REPORT.md` (**0 commit Git** tant que l'audit Cloud ligne par ligne n'est pas validé).

---

## 1. Les 7 raccordements chirurgicaux exacts (sur fichiers existants)

### Raccord 1 — `backend/desktop/src/niche_forge/store_skills.rs` (`ReviewPolicy`)
Autour de la ligne `940` (`pub struct ReviewPolicy`) :
1. Ajouter le champ :
   ```rust
   #[serde(default = "default_storyboard_pause_mode")]
   pub storyboard_pause_mode: String,
   ```
   avec `fn default_storyboard_pause_mode() -> String { "off".to_owned() }`.
2. Dans `impl Default for ReviewPolicy`, initialiser `storyboard_pause_mode: "off".to_owned()`.
3. Ajouter la méthode :
   ```rust
   pub fn has_storyboard_pause(&self) -> bool {
       self.storyboard_pause_mode != "off" || self.pause_after_storyboard
   }
   ```
4. Dans `ReviewPolicy::normalize(mut self)` : normaliser `storyboard_pause_mode` (`"off" | "hook_only" | "full_board"`). Règle de rétrocompatibilité exacte :
   - Si `storyboard_pause_mode` est vide ou `"off"` **et** `pause_after_storyboard == true` → promouvoir `storyboard_pause_mode = "full_board".to_owned()`.
   - Si `storyboard_pause_mode` vaut `"hook_only"` ou `"full_board"` → mettre `pause_after_storyboard = true`.
   - Si `storyboard_pause_mode` vaut `"off"` et `pause_after_storyboard == false` → rester `"off"` / `false`.
   - Si valeur inconnue → retourner `Err(ForgeError::invalid(...))`.
   *(Note : vérifier aussi tous les littéraux `ReviewPolicy { ... }` dans les tests Rust — ex. `review_policy.rs`, `niche_forge/tests.rs` — en ajoutant `..Default::default()` ou `storyboard_pause_mode: "off".to_owned()` si besoin.)*

### Raccord 2 — `backend/desktop/src/active_planner/verifier.rs` & `verifier/quality.rs`
1. Dans `backend/desktop/src/active_planner/verifier.rs` :
   - Déclarer `mod storyboard_checks;` à côté de `mod quality;`.
   - Mettre à jour le doc-comment ligne 1 (`26 AutoCheckSpec` au lieu de `10`).
   - Dans `validate_checks` (`~ligne 125`), ajouter `"storyboard_intention_ready" | "storyboard_illustrated_audited"` dans le bras booléen (`check.operator == "exists" || matches!(&check.value, Value::Bool(true))`).
   - Dans `evaluate` (`~ligne 160`), ajouter `"storyboard_intention_ready" | "storyboard_illustrated_audited"` dans la liste des checks qui chargent `composition`.
   - Dans `evaluate_check` (juste avant ou après `evaluate_quality_check`), appeler :
     ```rust
     if let Some(sb_result) =
         storyboard_checks::evaluate_storyboard_check(store, plan, request, composition, check)
     {
         return sb_result;
     }
     ```
2. Vérifier aussi dans `niche_forge/tests.rs`, `active_planner/tests.rs` et `benchmark_e2e_tests.rs` si des tests existants complètent `visual_shot_list` (09) ou `visual_coverage_check` (11) sans storyboard (ajuster proprement les fixtures de test ou vérifier que les tests unitaires passent tous).

### Raccord 3 — Parité des 6 schémas JSON (`AUTO_CHECK_KINDS` 24 → 26)
Ajouter `"storyboard_intention_ready"` et `"storyboard_illustrated_audited"` (dans cet ordre exact, en fin d'array `kind.enum`) dans les **6 schémas** vérifiés par `qrm1_schema_enum_parity_across_all_six_request_schemas` (`verifier/quality.rs:785-806`) :
1. `backend/desktop/schemas/niche-forge-skill-request.v1.schema.json`
2. `backend/desktop/schemas/niche-forge-template-request.v1.schema.json`
3. `backend/desktop/schemas/active-planner-project-skill-request.v1.schema.json`
4. `backend/desktop/schemas/active-planner-update-step-request.v1.schema.json`
5. `backend/desktop/schemas/active-planner-insert-step-request.v1.schema.json`
6. `backend/desktop/schemas/channel-plan-item-request.v1.schema.json`

### Raccord 4 — `backend/desktop/schemas/ui-rpc-methods.v1.json`
1. Sur `"studio.storyboard.reopen_comment"`, passer `"gate": "user_decision"`.
2. Sur `"studio.storyboard.set_pause_policy"`, ajouter `"storyboardPauseMode"` dans `"params"` (ordre alphabétique : `["pauseAfterStoryboard","projectId","storyboardPauseMode"]`).

### Raccord 5 — `backend/desktop/src/editing_studio/script_visuals_transfer.rs`
Aux 2 endroits juste après la vérification `candidate.is_working_card` (`~ligne 198` dans `validate_script_visual_transfer_request` et `~ligne 417` dans la transaction de transfert), appeler :
```rust
super::storyboard::transfer_guard::enforce_storyboard_transfer_guards(
    &request.project_id,
    &request.composition_id,
    &document,
    placement,
    None,
)?;
```
*(Note : passer `Some(&composition)` dans la transaction si la composition est déjà chargée à cet endroit ; sinon `None` suffit car `derive_plans_from_document` lit `document` + `StoryboardStore`.)*

### Raccord 6 — Warning non bloquant `STORYBOARD_BYPASS_DETECTED` côté CLI (`timeline.rs` & `motion_studio.rs`)
Dans les retours JSON des commandes CLI agent `timeline edit` (`agent_cli/editing_studio/timeline.rs`) et `motion craft-render` (`agent_cli/editing_studio/motion_studio.rs`), inclure de manière non bloquante un champ optionnel `"storyboardWarning": super::storyboard::storyboard_bypass_warning(&project_id)` lorsque `Some(...)` (ne jamais bloquer l'exécution, ne pas toucher aux RPC UI humaines).

### Raccord 7 — `backend/desktop/src/ui_bridge/parity_contract_tests.rs` & frontière `tc-agent-cli`
1. Enregistrer les 2 nouveaux fichiers Rust dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present` :
   - `"src/editing_studio/storyboard/transfer_guard.rs"`
   - `"src/active_planner/verifier/storyboard_checks.rs"`
2. Vérifier que le crate `tc-agent-cli` (`backend/desktop/crates/tc-agent-cli/`) compile sans erreur avec les nouveaux imports de `ui_bridge/studio_storyboard.rs` (`AutopilotStore` / `ActivePlannerStore` — si `tc-agent-cli` ne ré-exporte pas `autopilot` ou `active_planner`, ajuster proprement le module adaptateur ou conditionner/exposer le module dans `crates/tc-agent-cli/src/lib.rs` sans dupliquer de logique ni toucher `Cargo.toml`).

---

## 2. Garde-fous Invariants à Contrôler
- **0 octet modifié** sur : `backend/desktop/Cargo.toml`, `backend/desktop/Cargo.lock`, `frontend/desktop-ui/package.json`, `frontend/desktop-ui/pnpm-lock.yaml`, `backend/desktop/src/storage/mod.rs`, `scripts/bridge-watch.ps1`.
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new`**, **0 couleur hex/rgba** dans `studio-storyboard.css` et les composants Storyboard.
- **Tailles strictes :** 0 fichier Rust `> 204 800 o`, 0 fichier UI v2 `> 46 080 o`.

---

## 3. Portes de Validation Séquentielles Obligatoires
1. `editing-studio skills sync-agent-standard` (vérifier 40 skills exportés).
2. `pnpm --dir frontend/desktop-ui check` (**0 error**) et `pnpm --dir frontend/desktop-ui build`.
3. `cargo clippy --manifest-path backend/desktop/Cargo.toml --workspace --bins --tests -- -D warnings` (**0 warning**).
4. Suites tests complètes :
   - `storyboard`, `active_planner`, `niche_forge`, `script_visuals`, `skills_export`, `agent_registry`, `parity_contract`, `--test no_unprotected_commands`.
   - Vérifier explicitement le passage du test E2E preuve **`storyboard_agent_logic_e2e_proof_all_seven_invariants`**.
5. `Invoke-MaintenanceGate.ps1` (viser **6/6 PASS**).
6. Rédiger le compte-rendu complet dans `backend/desktop/docs/storyboard-agent-logic/STORYBOARD-AGENT-LOGIC-ALL-LOTS-REPORT.md` (anomalies trouvées lors de la revue du code Cloud, corrections appliquées, liste des fichiers + tailles exactes en octets, résultats exacts de chaque commande, **0 commit Git**).
