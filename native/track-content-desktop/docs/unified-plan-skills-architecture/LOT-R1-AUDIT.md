# LOT-R1-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Obligatoires Post-R1

Date : 2026-12-13  
Périmètre audité : **33 fichiers** (100 % des fichiers créés/modifiés du Lot R1 v2 + `LOT-R1-REPORT.md` + contrôle `git-status` / `git-diff` / `rg dead_code` / `stat` fichiers protégés)  
Verdict : **NON VALIDÉ — 5 correctifs chirurgicaux obligatoires (3 bloquants/critiques, 2 hauts) avant validation officielle du Lot R1 et lancement du Lot R2 (`Plan Niveau Chaîne`).**

---

## Garde-fous absolus pendant les corrections
- **Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :** `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `src/active_planner/tests.rs`, `resources/ui-v2/`, `scripts/bridge-watch.ps1`.
- **Plafonds stricts :** 0 fichier Rust > `204 800` o ; `project_skills.rs` < `28 000` o ; `skill_resolver.rs` < `18 000` o ; `plan_evolution.rs` < `18 000` o ; `project_skills_tests.rs` < `28 000` o ; `mod.rs` < `18 000` o ; `store.rs` < `32 000` o ; `mission.rs` < `16 000` o.
- **Zéro code mort :** `0 #[allow(dead_code)]` ajouté, `0 warning` Clippy (`--bins --tests -- -D warnings`), `0 exception` ajoutée dans `ALLOWED_UNMAPPED_RPCS`.

---

## Correctif 1 (BLOQUANT — Isolation multi-compte / multi-niche rompue + filtrage `phase` sur `step`)

### Défauts constatés dans le code
1. **`src/active_planner/plan_evolution.rs` :** `update_step`, `reopen_step` et `promote_step_to_template` appellent `self.plan_for_project(project_id)?` **sans vérifier l'isolation** (`self.plan_in_scope(project_id, &context)?`). Un agent actif sur la Chaîne B peut modifier, rouvrir ou promouvoir une étape d'un plan appartenant à la Chaîne A ou à un autre compte.
2. **`src/active_planner/skill_resolver.rs` :** `resolve_effective_skill` fait `let _context = self.active_context()?; let plan = self.plan_for_project(project_id)?;` sans appeler `self.plan_in_scope(project_id, &context)?`, exposant les skills effectifs d'une autre niche/compte.
3. **`src/active_planner/project_skills.rs` :**
   - `list_project_skills`, `upsert_project_skill`, `delete_project_skill` et `promote_project_skill_to_niche` n'appellent pas `valid_project_id(project_id)?`.
   - `upsert_project_skill` ne vérifie pas `self.ensure_plan_scope(&plan, &context)?` lorsqu'un `active_plan` existe pour `project_id`, ni la présence d'un `(project_id, slug)` déjà créé dans un autre `(account_id, channel_id)` : comme la table SQLite a `UNIQUE(project_id, slug)`, l'insertion échoue avec une erreur SQLite brute `UNIQUE constraint failed` au lieu de `project_scope_mismatch`.
   - `list_project_skills(project_id, Some(phase), ...)` retourne **tous** les skills `scope_kind == "step"` sans filtrer ceux dont l'étape appartient réellement à `phase`.

### Corrections exactes
1. Dans `plan_evolution.rs` (`update_step`, `reopen_step`, `promote_step_to_template`) et `skill_resolver.rs` (`resolve_effective_skill`) :
   - Remplacer `self.plan_for_project(project_id)?.ok_or_else(...)` par **`let plan = self.plan_in_scope(project_id, &context)?;`** (qui valide aussi `valid_project_id(project_id)?` et `ensure_plan_scope(&plan, &context)?`).
   - Dans `plan_evolution.rs`, remplacer le helper privé `find_step_in_plan` par `self.step_in_plan(&plan.plan_id, step_reference)?` (déjà fourni par `store.rs`).
2. Dans `project_skills.rs` :
   - Valider `let project_id = valid_project_id(project_id)?;` dans `list_project_skills`, `upsert_project_skill`, `find_project_skill_by_ref`, `delete_project_skill`, `promote_project_skill_to_niche`.
   - Si `let Some(plan) = self.plan_for_project(project_id)?`, vérifier `self.ensure_plan_scope(&plan, &context)?;` dans `list_project_skills`, `upsert_project_skill`, `delete_project_skill` et `promote_project_skill_to_niche`.
   - Dans `upsert_project_skill`, vérifier si `(project_id, slug)` existe dans un autre `(account_id, channel_id)` : si oui, retourner `Err(PlannerError::new("project_scope_mismatch", "Ce projet possède déjà ce slug dans un autre compte ou une autre niche."))`.
   - Dans `list_project_skills` lorsque `phase_filter` est `Some(target)` : si un `active_plan` existe pour `project_id`, charger ses étapes et ne garder un skill `scope_kind == "step"` que si une étape de `plan` a `step.step_key == item.scope_value && step.phase == target`.

---

## Correctif 2 (BLOQUANT — Flat JSON-RPC cassé sur 4 routes + enum `decisionKind` inventé + normalisation `snake_case` / `extendsGlobalSkills`)

### Défauts constatés dans le code
1. **`src/ui_bridge/active_planner.rs::request_payload` :** les méthodes `active_planner.update_step`, `active_planner.reopen_step`, `active_planner.promote_step` et `active_planner.project_skills.promote` tombent dans la branche `_ =>` qui ne retire **ni** `stepId`/`step_id`/`stepKey`/`step_key`, **ni** `projectSkillId`/`project_skill_id`/`skillId`/`skill_id`/`slug`. Comme tous les structs de requête ont `#[serde(deny_unknown_fields)]`, **tout appel RPC plat depuis UI v2 échoue avec `unknown field`**.
2. **`schemas/active-planner-update-step-request.v1.schema.json` :** `decisionKind` déclare un enum fictif (`["editorial_direction", "voice_and_tone", "world_and_style", "asset_approval", "publish_gate", "custom_question"]`) au lieu du vrai `DECISION_KINDS` (`["choice", "review_segment", "provide_asset", "unlock_gate"]`) validé par Rust.
3. **`schemas/active-planner-promote-skill-request.v1.schema.json` & `src/active_planner/project_skills.rs` :** la propriété optionnelle `extendsGlobalSkills` (spécifiée dans LOT-R1-SPEC) est absente du schéma et de `PromoteSkillRequest`.
4. **Normalisation `snake_case` & validations (`mod.rs`, `project_skills.rs`, `plan_evolution.rs`) :**
   - `project_skills.rs` (`upsert_project_skill`, `promote_project_skill_to_niche`) et `plan_evolution.rs` (`update_step`, `reopen_step`, `promote_step_to_template`) font `serde_json::from_value(payload.clone())` au lieu de `super::parse_payload(...)`, rejetant les payloads `snake_case`.
   - Dans `src/active_planner/mod.rs::normalize_keys`, préserver les clés libres de `"parametersOverride"` en plus de `"parameters"`, `"flags"` et `"metrics"`.
   - Dans `project_skills.rs::ProjectSkillUpsertRequest`, donner `#[serde(default = "default_project_scope")]` (`"project"`) à `scope_kind` (et vérifier `origin_decision_id.len() <= 128`).
   - Dans `plan_evolution.rs::update_step` : normaliser `skill_slug` en minuscules (comme `niche_skills.slug`) et valider dans `validate_preview_meta` les types/bornes identiques à `store_ops.rs` (`kind <= 64`, `studioView <= 64`, `thumbnailPath <= 400`, `timecodeSec` nombre fini `>= 0.0`) ; aligner `thumbnailPath.maxLength` à `400` dans le schéma `active-planner-update-step-request.v1.schema.json`.

### Corrections exactes
1. Dans `src/ui_bridge/active_planner.rs::request_payload` :
   - Ajouter `"active_planner.update_step" | "active_planner.reopen_step" | "active_planner.promote_step"` dans le bras qui retire `"stepId", "step_id", "stepKey", "step_key"` (avec `projectId`, etc.).
   - Ajouter `"active_planner.project_skills.promote"` dans un bras dédié qui retire `"projectId", "project_id", "projectSkillId", "project_skill_id", "skillId", "skill_id", "slug", "channelId", "channel_id", "accountId", "account_id", "limit", "status"`.
   - Ajouter un test unitaire dans `src/ui_bridge/active_planner.rs::tests` vérifiant `request_payload` sur ces 4 nouvelles routes (et confirmant que `slug` est préservé sur `active_planner.project_skills.upsert`).
2. Corriger `schemas/active-planner-update-step-request.v1.schema.json` :
   - `"decisionKind": { "enum": ["choice", "review_segment", "provide_asset", "unlock_gate"] }`
   - `"thumbnailPath": { "type": "string", "maxLength": 400 }`
   - `"timecodeSec": { "type": "number", "minimum": 0 }`
3. Ajouter `"extendsGlobalSkills"` (`array`, `maxItems: 4`, `items: { "type": "string", "pattern": "^[A-Za-z0-9_-]{2,64}$" }`) dans `schemas/active-planner-promote-skill-request.v1.schema.json` et `PromoteSkillRequest`, et le transmettre à `self.forge.upsert_skill` dans les deux cas (fusion et création).
4. Passer `project_skills.rs` et `plan_evolution.rs` sur `super::parse_payload(...)`, protéger `"parametersOverride"` dans `mod.rs::normalize_keys`, mettre `scope_kind` par défaut à `"project"` (avec `"required": ["slug", "title"]` dans `active-planner-project-skill-request.v1.schema.json`), borner `origin_decision_id <= 128`, normaliser `skillSlug` en minuscules dans `update_step` et durcir `validate_preview_meta`.

---

## Correctif 3 (CRITIQUE — Capture Décision Humaine ◆ : alias `snake_case`, `directiveText`, validation `scope`, et payload push `active_planner.updated`)

### Défauts constatés dans le code
1. **`src/autopilot/store_decisions.rs::ResolveRequest` :** porte déjà `rename_all = "camelCase"`, mais déclare `#[serde(alias = "saveAsProjectSkill")]` et `#[serde(alias = "projectSkillScope")]` (alias vers lui-même !) au lieu de `#[serde(alias = "save_as_project_skill")]` et `#[serde(alias = "project_skill_scope")]`. Tout payload `snake_case` conforme au schéma échoue !
2. **`validate_resolve_request` :** ne valide pas `project_skill_scope`. Une valeur invalide comme `"global"` est silencieusement ignorée au lieu de renvoyer `invalid_payload`.
3. **`resolve_decision` :** quand `saveAsProjectSkill = true` et `rememberDirective = false`, `directive` est vide → `candidate_text` ignore complètement `request.directive_text` et ne tronque pas à 240 caractères.
4. **`src/agent_cli/autopilot.rs` & `src/ui_bridge/autopilot.rs` :** après `capture_project_skill_from_decision`, ils émettent `"active_planner.updated"` avec `planner.show_plan(&candidate.project_id)` (`ActivePlanDetail`, sans `channelId` à la racine) au lieu de `planner.status(None)` (`ActivePlannerSummary`, avec `channelId` à la racine). Or `activePlanner.svelte.ts::scheduleReload` filtre sur `payload.channelId` → **l'UI v2 ignore totalement la notification !**

### Corrections exactes
1. Dans `src/autopilot/store_decisions.rs` :
   - Corriger les attributs en `#[serde(alias = "save_as_project_skill")]` et `#[serde(alias = "project_skill_scope")]`.
   - Dans `validate_resolve_request`, rejeter tout `project_skill_scope.trim()` qui n'est pas dans `["", "phase", "project"]` avec `AutopilotError::new("invalid_payload", "projectSkillScope doit valoir phase ou project.")`.
   - Dans `resolve_decision`, calculer `candidate_text` indépendamment de `remember_directive` :
     ```rust
     let raw_candidate = if !request.directive_text.trim().is_empty() {
         request.directive_text.trim()
     } else {
         request.response_text.trim()
     };
     let candidate_text: String = raw_candidate.chars().take(240).collect();
     ```
2. Dans `src/agent_cli/autopilot.rs` et `src/ui_bridge/autopilot.rs` :
   - Émettre `"active_planner.updated"` avec `planner.status(None)` (comme `ui_bridge/active_planner.rs::emit_active_planner`), et non `planner.show_plan(...)`.

---

## Correctif 4 (HAUT — Métadonnées SSOT `catalog_cli_active_planner.rs`, `USAGE` CLI et déduplication `fit_budget`)

### Défauts constatés
1. **`src/agent_registry/catalog_cli_active_planner.rs` :** les 6 nouvelles commandes `R::Write` (`project_skills_upsert`, `project_skills_delete`, `project_skills_promote`, `update_step`, `reopen_step`, `promote_step`) sont déclarées avec `idempotent = true` et `supports_dry_run = true`, alors qu'aucune ne supporte `--dry-run` et que `delete`/`reopen_step` ne sont pas idempotentes.
2. **`src/agent_cli/active_planner.rs` :** `const USAGE` liste encore uniquement les 10 anciennes routes.
3. **`src/active_planner/mission.rs::fit_budget` :** la clause `if packet.global_skill_hints.pop().is_some() { continue; }` est dupliquée deux fois dans la boucle.

### Corrections exactes
1. Dans `catalog_cli_active_planner.rs`, passer `supports_dry_run = false` sur toutes les 6 nouvelles routes `R::Write` et `idempotent = false` sur `delete`, `promote`, `update_step`, `reopen_step`, `promote_step` (cohérent avec `init`, `complete`, `block`, `insert_step`, `skip`). Mettre aussi à jour le commentaire d'en-tête (`18 commandes CLI`) et les noms des 2 fonctions de test (18 commandes / 9 schémas v1).
2. Dans `src/agent_cli/active_planner.rs`, mettre à jour `const USAGE` pour inclure les 18 routes (`status, list, init, show, next, complete, block, insert-step, update-step, reopen-step, promote-step, skip, receipts, project-skills, effective-skill`).
3. Dans `src/active_planner/mission.rs::fit_budget`, supprimer le deuxième bloc dupliqué `if packet.global_skill_hints.pop().is_some() { continue; }`.

---

## Correctif 5 (HAUT — Durcissement des tests dans `project_skills_tests.rs`)

Compléter les tests dans `src/active_planner/project_skills_tests.rs` (en restant strictement **< 28 000 octets**) pour prouver réellement tous les invariants critiques :
1. **`project_skills_crud_scoping_and_pin_lock_guard` :** tester réellement :
   - isolation inter-chaînes : créer une 2ᵉ chaîne dans `hub`, basculer dessus et vérifier que `list_project_skills`, `upsert_project_skill` (sur le même `project_id`), `resolve_effective_skill`, `update_step`, `reopen_step` et `promote_step_to_template` renvoient `project_scope_mismatch` ;
   - verrou PIN : créer un PIN et verrouiller le compte, vérifier que `upsert_project_skill`, `update_step` et `reopen_step` renvoient `account_locked` ;
   - plafond 24 skills (`project_skill_limit_reached` au 25ᵉ).
2. **`next_mission_embeds_effective_skill_and_stays_under_6000_bytes` :** surcharger volontairement le colis (4 `extendsGlobalSkills` + règles longues + `parameters` volumineux) de sorte que la taille brute dépasse 6 000 o avant `fit_budget`, et vérifier que `packet.budget_bytes <= 6000`, que `global_skill_hints` a été tronqué en premier et que la règle `human_decision` en tête survit.
3. **`complete_step_enforces_project_skill_auto_check_override` :** vérifier d'abord l'échec (`wordCount: 20` -> `!report.passed`) **puis** la réussite après correction (`wordCount: 60` -> `report.passed`).
4. **`human_decision_resolution_captures_project_skill_for_following_steps` :** tester avec `rememberDirective: false` + `save_as_project_skill: true` + `project_skill_scope: "phase"` (en `snake_case` !) + `directive_text` renseigné, et vérifier le rejet d'un `project_skill_scope: "invalid"`.
5. **Ajouter un 15ᵉ test `r1_v1_schemas_validate_real_and_reject_invalid_payloads`** utilisant `jsonschema::validator_for` sur les **5 nouveaux schémas R1** + `autopilot-resolve-request.v1` + `niche-forge-skill-request.v1` (incluant `decisionKind: "choice"` valide et `decisionKind: "editorial_direction"` rejeté sur `update-step`).

---

## Revalidation Séquentielle Obligatoire (toutes à code retour 0, `--jobs 2`)

Exécuter **dans cet ordre** après les 5 correctifs, puis ajouter une section `## 4. Revalidation post-audit R1` dans `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R1-REPORT.md` :

1. Vérifier les fichiers protégés (0 modification) + tailles exactes de tous les fichiers R1 + 0 `#[allow(dead_code)]`.
2. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings`
3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop skill_catalog --jobs 2`
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop niche_forge --jobs 2`
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop autopilot --jobs 2`
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop active_planner --jobs 2`
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_bridge::active_planner --jobs 2`
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2`
9. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas --jobs 2`
10. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2`
