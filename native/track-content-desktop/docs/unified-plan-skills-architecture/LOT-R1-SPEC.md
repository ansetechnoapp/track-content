# LOT-R1-SPEC (v2) — Cascade Skills 3 Niveaux (`Global → Chaîne → Projet`), Plan Projet Vivant (`update / reopen / promote`), Résolveur Rust (`<= 6 Ko`) & Auto-Sync ADN

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-13  
**Plan parent :** `native/track-content-desktop/docs/unified-plan-skills-architecture/MASTER-PLAN.md`  
**Prérequis validés :** Lots N1–N4 & F1–F4 (`git HEAD 43499b07`, 1 442 tests PASS, `Invoke-MaintenanceGate.ps1` 6/6 PASS).  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R1-REPORT.md`

---

## 0. Inventaire Exact des Fichiers & Garde-fous Stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs` *(203 436 o — 0 octet ajouté)*
- `native/track-content-desktop/resources/ui-v2/` *(aucune modification frontend dans Lot R1 — réservé au Lot R3)*
- `native/track-content-desktop/src/active_planner/tests.rs` *(préserver intact ; isoler tous les nouveaux tests R1 dans `src/active_planner/project_skills_tests.rs`)*
- `scripts/bridge-watch.ps1`

### Plafonds de modularité obligatoires
- **0 fichier Rust > 200 Ko** (`204 800` octets).
- Chaque nouveau fichier Rust créé dans R1 **< 28 000 octets**.
- `src/active_planner/mod.rs` < 18 000 o ; `store.rs` < 32 000 o ; `store_ops.rs` < 29 000 o ; `mission.rs` < 16 000 o.
- **Zéro `#[allow(dead_code)]` ajouté.**
- **Zéro exception ajoutée** dans `ALLOWED_UNMAPPED_RPCS` (`agent_full_coverage_contract`).
- **Zéro régression** sur les 1 442 tests existants.

### Nouveaux fichiers à créer (9 fichiers)
1. `native/track-content-desktop/src/active_planner/project_skills.rs` *(CRUD `project_skills`, capture depuis décision humaine ◆, promotion `Projet → Chaîne` — < 24 Ko)*
2. `native/track-content-desktop/src/active_planner/skill_resolver.rs` *(résolveur déterministe `Global → Chaîne → Projet (project → phase → step)` produisant `EffectiveStepSkill` — < 18 Ko)*
3. `native/track-content-desktop/src/active_planner/plan_evolution.rs` *(moteur **Plan Projet Vivant** : `update_step`, `reopen_step`, `promote_step_to_template` avec conservation complète des reçus — < 18 Ko)*
4. `native/track-content-desktop/src/active_planner/project_skills_tests.rs` *(min. 14 tests unitaires & intégrés hors-ligne couvrant Skills 3 Niveaux + Plan Projet Vivant + plafond 6 Ko + auto-sync ADN — < 28 Ko)*
5. `native/track-content-desktop/schemas/active-planner-project-skill-request.v1.schema.json`
6. `native/track-content-desktop/schemas/active-planner-promote-skill-request.v1.schema.json`
7. `native/track-content-desktop/schemas/active-planner-update-step-request.v1.schema.json`
8. `native/track-content-desktop/schemas/active-planner-reopen-step-request.v1.schema.json`
9. `native/track-content-desktop/schemas/active-planner-promote-step-request.v1.schema.json`

### Fichiers existants à modifier (16 fichiers — modifications chirurgicales)
1. `native/track-content-desktop/src/editing_studio/skill_catalog.rs` *(exposer `GlobalSkillHint` + `find_global_skill_hint(id)` en lecture seule)*
2. `native/track-content-desktop/src/niche_forge/mod.rs` *(ajouter `extends_global_skills: Vec<String>` sur `NicheSkillRecord`)*
3. `native/track-content-desktop/src/niche_forge/store.rs` *(colonne `extends_global_skills_json` + migration douce `PRAGMA table_info`/`ALTER TABLE`, extraire `pub(super) fn sync_dna_for_context`)*
4. `native/track-content-desktop/src/niche_forge/store_skills.rs` *(valider/persister `extends_global_skills` + appeler `sync_dna_for_context` automatiquement à la fin de `save_style`, `upsert_skill` et `delete_skill`)*
5. `native/track-content-desktop/src/niche_forge/compiler.rs` *(ajouter `pub fn upsert_template_step(&mut self, channel_id: Option<&str>, step: PlanTemplateStep, after_step_key: Option<&str>) -> ForgeResult<(NichePlanTemplate, bool)>`)*
6. `native/track-content-desktop/schemas/niche-forge-skill-request.v1.schema.json` *(ajouter `extendsGlobalSkills`)*
7. `native/track-content-desktop/src/agent_cli/niche_forge.rs` & `src/ui_bridge/niche_forge.rs` *(émettre `workspace.changed` après `style save`, `skills upsert` et `skills delete`)*
8. `native/track-content-desktop/src/autopilot/mod.rs` & `store_decisions.rs` *(ajouter `ProjectSkillCandidate`, `save_as_project_skill`, `project_skill_scope`, `project_skill_saved`)*
9. `native/track-content-desktop/schemas/autopilot-resolve-request.v1.schema.json` *(ajouter `save_as_project_skill` / `saveAsProjectSkill` et `project_skill_scope` / `projectSkillScope`)*
10. `native/track-content-desktop/src/agent_cli/autopilot.rs` & `src/ui_bridge/autopilot.rs` *(câbler `project_skill_candidate` → `ActivePlannerStore::capture_project_skill_from_decision` + notifier `active_planner.updated`, sans dépendance circulaire)*
11. `native/track-content-desktop/src/active_planner/mod.rs`, `store.rs`, `mission.rs`, `store_ops.rs` *(table `project_skills`, DTOs, cascade dans `next_mission_with_sync` sous `<= 6 000 o`, évaluation des `auto_checks` effectifs dans `complete_step`)*
12. `native/track-content-desktop/src/agent_cli/active_planner.rs` & `src/ui_bridge/active_planner.rs` *(8 nouvelles routes CLI + 8 RPC 1:1)*
13. `native/track-content-desktop/src/agent_cli/schemas.rs` & `src/agent_registry/catalog_cli_active_planner.rs` *(indexer les 5 nouveaux schémas v1 et enregistrer les 8 nouvelles commandes SSOT : 10 → 18)*
14. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrer tous les nouveaux fichiers Rust et schémas R1 dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

---

## Étape 1 — Pont Lecture Seule vers les 25 Skills Outils Globaux (`src/editing_studio/skill_catalog.rs`)

1. Définir `GlobalSkillHint` (`#[serde(rename_all = "camelCase")]`) :
   ```rust
   #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
   #[serde(rename_all = "camelCase")]
   pub struct GlobalSkillHint {
       pub id: String,
       pub section: String,
       pub name_fr: String,
       pub summary_fr: String,
       pub use_when_fr: String,
   }
   ```
2. Implémenter `pub(crate) fn find_global_skill_hint(skill_id: &str) -> Option<GlobalSkillHint>` :
   - Nettoie `needle = skill_id.trim()` (`None` si vide).
   - Charge `let state = load_skill_catalogs().unwrap_or_default();` (jamais d'erreur en test isolé).
   - Parcourt dans l'ordre : `(TextMotion, "text_motion", motion_skills_catalog())`, `(VideoMontage, "video_montage", video_montage_skills_catalog())`, `(Audio, "audio", audio_skills_catalog())`, `(VisualResearch, "visual_research", visual_research_skills_catalog())`.
   - Cherche `item.id.eq_ignore_ascii_case(needle)` dans `state.merge(section, base)` et retourne `Some(GlobalSkillHint { ... })`.
3. Ajouter 1 test unitaire dans `skill_catalog.rs::tests` vérifiant `"broll_insert"` (`video_montage`), `"audio_normalization_lufs"` (`audio`) et `"inexistant"` (`None`).

---

## Étape 2 — Héritage `extendsGlobalSkills`, Auto-Sync ADN & Upsert d'Étape Gabarit (`src/niche_forge/`)

### 2.1 Migration SQLite douce & `extendsGlobalSkills` (`mod.rs`, `store.rs`, `store_skills.rs`, schéma JSON)
1. Ajouter `extends_global_skills_json TEXT NOT NULL DEFAULT '[]'` dans `niche_skills` (`SCHEMA_SQL` dans `store.rs`).
2. Dans `NicheForgeStore::initialize(&self)`, appeler `self.ensure_niche_skills_columns()?` : inspecte `PRAGMA table_info(niche_skills)` et exécute `ALTER TABLE niche_skills ADD COLUMN extends_global_skills_json TEXT NOT NULL DEFAULT '[]'` uniquement si absente.
3. Ajouter `#[serde(default)] pub extends_global_skills: Vec<String>` sur `NicheSkillRecord` (`mod.rs`) et `SkillRequest` (`store_skills.rs`).
4. Valider dans `upsert_skill` : max **4** éléments, chacun validé via `validate_slug(&raw, "extendsGlobalSkills")?`, dédupliqué en préservant l'ordre, lu/écrit via `SKILL_COLUMNS` (colonne 16).
5. Ajouter `"extendsGlobalSkills"` (`array`, `maxItems: 4`, pattern `^[A-Za-z0-9_-]{2,64}$`) dans `schemas/niche-forge-skill-request.v1.schema.json`.

### 2.2 Auto-Sync `Style / Skills → ChannelDna` (Source de vérité unique)
1. Extraire `pub(super) fn sync_dna_for_context(&mut self, context: &ForgeContext) -> ForgeResult<Option<SyncDnaReport>>` dans `src/niche_forge/store.rs` (retourne `Ok(None)` si aucun style n'existe encore ; sinon met à jour `workspace_channels.dna`).
2. Conserver `pub fn sync_dna(&mut self, channel_id: Option<&str>) -> ForgeResult<SyncDnaReport>` strictement rétrocompatible (erreur `style_not_found` si `None`).
3. Appeler `let _ = self.sync_dna_for_context(&context)?;` à la fin de `save_style`, `upsert_skill` et `delete_skill` dans `store_skills.rs`.
4. Dans `src/ui_bridge/niche_forge.rs` et `src/agent_cli/niche_forge.rs`, émettre `"workspace.changed"` (en plus de `"niche_forge.updated"`) après `style.save`, `skills.upsert` et `skills.delete`.

### 2.3 Promotion d'une étape vers le Gabarit de Chaîne (`src/niche_forge/compiler.rs`)
Ajouter sur `NicheForgeStore` :
```rust
pub fn upsert_template_step(
    &mut self,
    channel_id: Option<&str>,
    step: PlanTemplateStep,
    after_step_key: Option<&str>,
) -> ForgeResult<(NichePlanTemplate, bool)>
```
Comportement exact :
1. Vérifie `self.ensure_unlocked()?` et résout `context = self.active_context(channel_id)?`.
2. Valide `step` avec les mêmes règles strictes que `validate_custom` (`step_key` via `validate_slug`, `validate_phase`, `title` 1..=100, `objective` 0..=300, `decision_kind`, `skill_slug`, `allowed_commands` <= 10, `validate_checks`).
3. Charge le gabarit existant via `self.template_for(&context)?` ; s'il est `None`, appelle `self.compile_template(Some(&context.channel_id), None)?` afin de partir du gabarit 18 étapes valide.
4. Si `template.steps` contient déjà `step.step_key` : remplace cette étape en conservant sa position (`created = false`).
5. Sinon : vérifie `template.steps.len() < 32` (sinon `ForgeError::new("template_step_limit_reached", "Un gabarit de niche ne peut dépasser 32 étapes.")`). Détermine la position d'insertion :
   - si `after_step_key` est `Some(anchor)` et présent → `index + 1` ;
   - si `after_step_key` est `Some(anchor)` mais absent → erreur `step_not_found` ;
   - sinon → juste après la dernière étape de la même `phase` (ou en fin de liste si la phase est nouvelle).
   Insère et marque `created = true`.
6. Renumérote `order_index` de `1..=steps.len()`, met à jour `niche_plan_templates` (`version = version + 1`, `steps_json`, `updated_at_ms`) et retourne `(updated_template, created)`.

---

## Étape 3 — Table SQLite & Store `project_skills` (`src/active_planner/project_skills.rs`)

### 3.1 Schéma SQLite dans `src/active_planner/store.rs` (0 octet dans `src/storage.rs`)
```sql
CREATE TABLE IF NOT EXISTS project_skills (
    project_skill_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    slug TEXT NOT NULL,
    scope_kind TEXT NOT NULL DEFAULT 'project',
    scope_value TEXT NOT NULL DEFAULT '',
    base_niche_skill_slug TEXT,
    title TEXT NOT NULL,
    objective TEXT NOT NULL DEFAULT '',
    rules_add_json TEXT NOT NULL DEFAULT '[]',
    rules_replace_json TEXT NOT NULL DEFAULT '[]',
    parameters_override_json TEXT NOT NULL DEFAULT '{}',
    allowed_commands_add_json TEXT NOT NULL DEFAULT '[]',
    auto_checks_override_json TEXT NOT NULL DEFAULT '[]',
    origin TEXT NOT NULL DEFAULT 'agent_discovered',
    origin_decision_id TEXT,
    promoted_to_niche_skill_id TEXT,
    priority INTEGER NOT NULL DEFAULT 60,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE(project_id, slug)
);

CREATE INDEX IF NOT EXISTS idx_project_skills_scope
    ON project_skills(account_id, channel_id, project_id, enabled, scope_kind, priority DESC);
```

### 3.2 DTOs publics dans `src/active_planner/mod.rs`
Déclarer `pub mod plan_evolution;`, `pub mod project_skills;`, `pub mod skill_resolver;` (et `#[cfg(test)] mod project_skills_tests;`).
Ajouter :
- Constantes : `PROJECT_SKILL_SCOPES = ["project", "phase", "step"]`, `PROJECT_SKILL_ORIGINS = ["topic_seed", "agent_discovered", "human_decision"]`, `MAX_PROJECT_SKILLS_PER_PROJECT = 24`.
- `ProjectSkillRecord` (`#[serde(rename_all = "camelCase")]`, 22 champs).
- `EffectiveRuleItem { text: String, source: String, source_id: String }` (`source` ∈ `"global" | "niche" | "project" | "human_decision"`).
- `GlobalSkillHintDigest { id: String, section: String, title: String, summary: String, use_when: String }`.
- `EffectiveStepSkill` (`project_id`, `step_id`, `step_key`, `phase`, `base_niche_skill_slug`, `base_niche_skill_title`, `objective`, `global_hints`, `rules`, `parameters`, `allowed_commands`, `auto_checks`, `applied_project_skill_ids`, `applied_project_skill_slugs`).
- `PromoteSkillReport { project_skill: ProjectSkillRecord, niche_skill: NicheSkillRecord, created_new_niche_skill: bool }`.
- `PromoteStepReport { step: ActivePlanStepRecord, template: NichePlanTemplate, created_new_template_step: bool }`.
- Sur `MissionPacket`, ajouter :
  - `pub global_skill_hints: Vec<GlobalSkillHintDigest>`
  - `pub applied_project_skill_ids: Vec<String>`

### 3.3 Opérations dans `src/active_planner/project_skills.rs` (< 24 Ko)
1. `list_project_skills(&self, project_id: &str, phase: Option<&str>, enabled_only: bool) -> PlannerResult<Vec<ProjectSkillRecord>>`
2. `upsert_project_skill(&mut self, project_id: &str, payload: &Value) -> PlannerResult<ProjectSkillRecord>` :
   - Validation stricte : `slug` `[a-z0-9_-]{2,64}`, `scope_kind` dans `PROJECT_SKILL_SCOPES`, `scope_value` (`""` si `project`, dans `AUTOPILOT_STAGES` si `phase`, 1..=80 chars si `step`), `title` 1..=100, `objective` 0..=300, `rules_add` 0..=10 (1..=240 chars), `rules_replace` 0..=10 (1..=240 chars), `parameters_override` objet JSON <= 4 096 o, `allowed_commands_add` 0..=6 (1..=240 chars), `auto_checks_override` 0..=8 validés via `verifier::validate_checks`, `origin` dans `PROJECT_SKILL_ORIGINS`, `priority` 1..=100 (défaut 60), `enabled` (défaut `true`).
   - Exiger au moins une surcharge non vide (`rules_add`, `rules_replace`, `parameters_override`, `allowed_commands_add`, ou `auto_checks_override`).
   - Isolation `(account_id, channel_id)`, verrou PIN (`ensure_unlocked`), plafond `MAX_PROJECT_SKILLS_PER_PROJECT` (24).
3. `delete_project_skill(&mut self, project_id: &str, skill_id_or_slug: &str) -> PlannerResult<Value>`
4. `promote_project_skill_to_niche(&mut self, project_id: &str, skill_id_or_slug: &str, payload: Option<&Value>) -> PlannerResult<PromoteSkillReport>` :
   - Si le `NicheSkill` cible existe → fusionne règles (`rules_replace` sinon ajout dédupliqué <= 12), paramètres clé par clé, commandes (<= 10), `auto_checks` par `kind` (<= 10), `extends_global_skills`, puis appelle `self.forge.upsert_skill(...)` (`created_new_niche_skill = false`).
   - Si absent → déduit `phase` (`request.phase` sinon `scope_value` si `phase`, sinon phase du step dans le plan actif, sinon erreur `invalid_payload`), crée le `NicheSkill` via `self.forge.upsert_skill(...)` (`created_new_niche_skill = true`).
   - Marque `promoted_to_niche_skill_id = Some(niche_skill.skill_id)`.
5. `capture_project_skill_from_decision(&mut self, candidate: &crate::autopilot::ProjectSkillCandidate) -> PlannerResult<ProjectSkillRecord>` :
   - Génère un slug déterministe valide `decision-<suffix>` (<= 48 chars) et enregistre un `project_skill` avec `origin = "human_decision"`, `origin_decision_id = Some(candidate.decision_id)`, `priority = 90`, `rules_add = [candidate.directive_text]`.

---

## Étape 4 — Résolveur Déterministe (`skill_resolver.rs`) & Intégration `mission.rs` + `complete_step`

### 4.1 `src/active_planner/skill_resolver.rs` (< 18 Ko)
Exposer `resolve_effective_skill(&mut self, project_id: &str, step_reference: &str) -> PlannerResult<EffectiveStepSkill>` et `pub(crate) fn resolve_for_step(&self, plan: &ActivePlanRecord, step: &ActivePlanStepRecord) -> PlannerResult<EffectiveStepSkill>` :
1. **Couche 1 (Chaîne) :** `step.skill_slug` sinon meilleur `NicheSkill` actif de `step.phase`.
2. **Couche 0 (Global) :** pour chaque ID de `base_niche.extends_global_skills` (max 4), lookup via `skill_catalog::find_global_skill_hint(id)` -> `GlobalSkillHintDigest` borné (`title <= 80`, `summary <= 160`, `use_when <= 140`).
3. **Couche 2 (Projet) :** tous les `project_skills` actifs du projet matchant `step` :
   - `scope_kind == "project"` (`specificity = 1`)
   - `scope_kind == "phase" && scope_value == step.phase` (`specificity = 2`)
   - `scope_kind == "step" && scope_value == step.step_key` (`specificity = 3`)
4. **Fusion déterministe :**
   - `parameters` : `base_niche.parameters` ← écrasé clé par clé en ordre `(specificity ASC, priority ASC, updated_at_ms ASC, slug ASC)`.
   - `rules` : `rules_add` des overlays en ordre décroissant (`human_decision` en tête, puis `specificity DESC`, `priority DESC`), suivis de la base (`rules_replace` du plus spécifique si présent, sinon `base_niche.rules`), dédupliquées insensible à la casse, max 12 règles (240 chars max).
   - `allowed_commands` : union dédupliquée `step.allowed_commands ∪ base_niche.allowed_commands ∪ overlay.allowed_commands_add` (max 12).
   - `auto_checks` : démarre sur `step.auto_checks`, puis chaque `overlay.auto_checks_override` (ordre croissant) remplace le check du même `kind` ou s'ajoute (max 12).

### 4.2 Intégration `mission.rs` (Plafond Strict `<= 6 000` octets) & `store_ops.rs`
1. **`mission.rs` (`next_mission_with_sync`) :**
   - Résout `let effective = self.resolve_for_step(&plan, step)?;`.
   - Alimente `packet.niche_skill` (présent dès qu'il y a un `NicheSkill` OU un `ProjectSkill` appliqué), `packet.allowed_commands`, `packet.auto_checks`, `packet.global_skill_hints`, `packet.applied_project_skill_ids`.
   - Dans `fit_budget`, dépiler **`packet.global_skill_hints.pop()` EN PREMIER** avant `parameters` / `previous_step_summary` / `avoid_rules` / `rules.pop()`. Comme les règles `human_decision` et `project` sont en tête de `rules`, elles survivent en dernier tout en garantissant `serialized.len() <= 6_000`.
2. **`store_ops.rs` (`complete_step`) :**
   - Résout `let effective = self.resolve_for_step(&plan, &step)?;`, applique `effective.auto_checks` sur un clone `evaluated_step`, et passe `&evaluated_step` à `verifier::evaluate`.

---

## Étape 5 — Moteur « Plan Projet Vivant » (`src/active_planner/plan_evolution.rs` < 18 Ko)

Objectif : permettre à l'agent (et à l'utilisateur en Lot R3) d'**affiner les étapes à venir**, de **rouvrir une étape déjà terminée pour l'améliorer**, et de **promouvoir une étape gagnante dans le Gabarit de la Chaîne**, tout en préservant une traçabilité 100 % non destructive dans `active_plan_receipts`.

### 5.1 `update_step(&mut self, project_id: &str, step_reference: &str, payload: &Value) -> PlannerResult<ActivePlanDetail>`
- **Contrat `active-planner-update-step-request.v1` (`deny_unknown_fields`) :**
  - Tous les champs sont optionnels, mais **au moins un champ de mutation** doit être fourni (sinon `invalid_payload`) :
  - `title: Option<String>` (1..=100 chars)
  - `objective: Option<String>` (0..=300 chars)
  - `skill_slug: Option<Option<String>>` *(ou champ `skillSlug` string non vide 2..=64 chars + `clearSkillSlug: bool` pour éviter l'ambiguïté JSON `null`)*
  - `allowed_commands: Option<Vec<String>>` (remplace la liste, 0..=10 commandes, 1..=240 chars)
  - `auto_checks: Option<Vec<AutoCheckSpec>>` (remplace la liste, validé par `verifier::validate_checks`, 0..=12 checks)
  - `requires_human_gate: Option<bool>`
  - `decision_kind: Option<String>` (dans `DECISION_KINDS`)
  - `preview_meta: Option<Value>` (mêmes règles strictes que `validate_complete_request` : uniquement `kind`, `thumbnailPath`, `studioView`, `timecodeSec`)
  - `note: Option<String>` (0..=500 chars, motif d'affinage consigné dans le reçu)
  - `agent_id: Option<String>` (0..=120 chars)
- **Garde-fous :**
  - Vérifie `ensure_unlocked()`, `plan_in_scope`, `step_in_plan`.
  - Refus `step_already_final` si `step.status` est `"done"` ou `"skipped"` (l'agent doit d'abord appeler `reopen-step` pour reprendre une étape clôturée).
  - Sauvegarde `step`, met à jour `plan.updated_at_ms` et `plan.last_note` (si `note` fourni), et enregistre un reçu dans `active_plan_receipts` avec `outcome = "refined"`, `attempt_number = step.attempt_count`, `summary = note` (ou `"Étape affinée en cours de montage."`).
  - Retourne `self.show_plan(project_id)`.

### 5.2 `reopen_step(&mut self, project_id: &str, step_reference: &str, payload: &Value) -> PlannerResult<ActivePlanDetail>`
- **Contrat `active-planner-reopen-step-request.v1` (`deny_unknown_fields`) :**
  - `reason: String` (**obligatoire**, 1..=1000 chars — pourquoi on reprend cette étape, ex. `"Hook trop lent entre 00:08 et 00:18"`)
  - `objective: Option<String>` (0..=300 chars — permet de préciser directement le nouvel objectif de reprise)
  - `agent_id: Option<String>` (0..=120 chars)
  - `clear_linked_decision: bool` (défaut `false` — si `true`, efface `linked_decision_id` pour exiger une nouvelle validation humaine ◆ sur cette passe)
- **Machine à états transactionnelle exacte (SQLite) :**
  1. Vérifie `ensure_unlocked()`, `plan_in_scope`, `step_in_plan`.
  2. Refuse avec `step_not_reopenable` si `step.status` n'est pas dans `["done", "skipped", "blocked"]`.
  3. Dans une transaction SQLite :
     - Si une **autre** étape du plan est actuellement `status == "active"`, la repasse proprement à `status = "pending"` (sans effacer ses `started_at_ms` ni ses reçus). Ainsi, une seule étape reste `active` à la fois, et dès que l'étape rouverte sera re-validée via `complete_step`, `activate_following_step` reprendra automatiquement sur cette étape `pending` (plus petit `order_index` en attente) !
     - Sur l'étape rouverte :
       - `status = "active"`
       - `attempt_count = 0` *(budget d'essais propre pour la nouvelle passe)*
       - `completed_at_ms = None`
       - `last_error = clip(&request.reason, 2000)` *(immédiatement visible dans `MissionStep.last_error` lors du prochain `active-planner next` !)*
       - si `request.objective` est fourni → met à jour `step.objective`
       - si `request.clear_linked_decision` → `step.linked_decision_id = None`
       - `updated_at_ms = now`
     - Sur le plan :
       - `status = "active"` *(même si le plan était `"completed"` ou `"paused"`)*
       - `current_step_id = Some(step.step_id.clone())`
       - `last_note = clip(&format!("Reprise {} : {}", step.step_key, request.reason), 500)`
       - recalcule `completed_steps` (`COUNT(*) WHERE status IN ('done','skipped')`).
  4. Enregistre un reçu d'audit dans `active_plan_receipts` avec `outcome = "reopened"`, `attempt_number = 0`, `summary = request.reason`, sans jamais supprimer les reçus antérieurs de l'étape !
  5. Retourne `self.show_plan(project_id)`.

### 5.3 `promote_step_to_template(&mut self, project_id: &str, step_reference: &str, payload: Option<&Value>) -> PlannerResult<PromoteStepReport>`
- **Contrat `active-planner-promote-step-request.v1` (`deny_unknown_fields`) :**
  - `target_step_key: Option<String>` (défaut = `step.step_key`)
  - `after_step_key: Option<String>` (position souhaitée si création dans le gabarit)
  - `title: Option<String>` (défaut = `step.title`)
  - `objective: Option<String>` (défaut = `step.objective`)
  - `use_effective_checks: Option<bool>` (défaut `true` — si `true`, utilise les `auto_checks` et `allowed_commands` résolus via `resolve_for_step`, plafonnés aux 10 max du gabarit)
- Construit un `PlanTemplateStep` propre, appelle `self.forge.upsert_template_step(Some(&context.channel_id), template_step, after_step_key.as_deref())`, et retourne `PromoteStepReport { step, template, created_new_template_step }`.

---

## Étape 6 — Pont Sans Cycle `Décision Humaine ◆ → Skill Projet` (`src/autopilot/` + Orchestrateurs)

1. Dans `src/autopilot/mod.rs`, définir `ProjectSkillCandidate { project_id, decision_id, stage, scope_kind, scope_value, directive_text }`.
2. Dans `src/autopilot/store_decisions.rs` :
   - Étendre `ResolveRequest` avec `save_as_project_skill: bool` et `project_skill_scope: String` (`"" | "phase" | "project"`).
   - Étendre `DecisionResolution` avec `project_skill_saved: bool` et `project_skill_candidate: Option<ProjectSkillCandidate>`.
   - Mettre à jour `schemas/autopilot-resolve-request.v1.schema.json`.
3. Dans `src/ui_bridge/autopilot.rs` et `src/agent_cli/autopilot.rs` (`decisions.resolve` / `decisions resolve`) :
   - Si `resolution.project_skill_candidate` est `Some(candidate)` → ouvre `ActivePlannerStore::open()`, appelle `capture_project_skill_from_decision(candidate)`, passe `resolution.project_skill_saved = true` et émet `"active_planner.updated"`. **Zéro dépendance circulaire.**

---

## Étape 7 — Parité 100 % Agent-First : 8 CLI ↔ 8 RPC ↔ 8 SSOT & 5 Schémas JSON v1

### 7.1 Cinq nouveaux schémas Draft 2020-12 (`additionalProperties: false`, indexés dans `src/agent_cli/schemas.rs`)
1. `schemas/active-planner-project-skill-request.v1.schema.json`
2. `schemas/active-planner-promote-skill-request.v1.schema.json`
3. `schemas/active-planner-update-step-request.v1.schema.json`
4. `schemas/active-planner-reopen-step-request.v1.schema.json`
5. `schemas/active-planner-promote-step-request.v1.schema.json`

### 7.2 Huit nouvelles routes CLI (`src/agent_cli/active_planner.rs`) & 8 RPC 1:1 (`src/ui_bridge/active_planner.rs`)

| # | Route CLI (`active-planner ...`) | Méthode JSON-RPC | Schéma v1 | Événements push émis |
|---:| :--- | :--- | :--- | :--- |
| 1 | `project-skills list <project-id> [--phase <p>] [--enabled-only]` | `active_planner.project_skills.list` | — | — |
| 2 | `project-skills upsert <project-id> <request.json>` | `active_planner.project_skills.upsert` | `active-planner-project-skill-request.v1` | `active_planner.updated` |
| 3 | `project-skills delete <project-id> <skill-id-or-slug>` | `active_planner.project_skills.delete` | — | `active_planner.updated` |
| 4 | `project-skills promote <project-id> <skill-id-or-slug> [<request.json>]` | `active_planner.project_skills.promote` | `active-planner-promote-skill-request.v1` | `active_planner.updated`, `niche_forge.updated`, `workspace.changed` |
| 5 | `effective-skill <project-id> <step-id-or-key>` | `active_planner.effective_skill` | — | — |
| 6 | `update-step <project-id> <step-id-or-key> <request.json>` | `active_planner.update_step` | `active-planner-update-step-request.v1` | `active_planner.updated` |
| 7 | `reopen-step <project-id> <step-id-or-key> <request.json>` | `active_planner.reopen_step` | `active-planner-reopen-step-request.v1` | `active_planner.updated` |
| 8 | `promote-step <project-id> <step-id-or-key> [<request.json>]` | `active_planner.promote_step` | `active-planner-promote-step-request.v1` | `active_planner.updated`, `niche_forge.updated` |

### 7.3 Registre SSOT (`src/agent_registry/catalog_cli_active_planner.rs`) & Contrat de présence (`parity_contract_tests.rs`)
- Enregistrer les 8 nouvelles commandes dans `cli_active_planner_commands()` (10 → **18 commandes** sous `Domain::Runs`, parité RPC 1:1 exacte, **0 exception** ajoutée à `ALLOWED_UNMAPPED_RPCS`).
- Mettre à jour les 2 tests unitaires de `catalog_cli_active_planner.rs` (18 commandes + **9 schémas v1**).
- Enregistrer les 8 nouveaux fichiers (`project_skills.rs`, `skill_resolver.rs`, `plan_evolution.rs` + les 5 nouveaux schémas `.v1.schema.json`) dans `src/ui_bridge/parity_contract_tests.rs`.

---

## Étape 8 — Suite de Tests Obligatoire (`src/active_planner/project_skills_tests.rs`, min. 14 tests hors-ligne)

Tous les tests tournent sur bases SQLite temporaires isolées, nettoyées en fin de test :
1. `niche_forge_auto_syncs_channel_dna_on_save_style_and_skill_mutations`
2. `niche_skills_migration_and_extends_global_skills_roundtrip`
3. `project_skills_crud_scoping_and_pin_lock_guard`
4. `skill_resolver_merges_global_niche_and_project_layers_in_specificity_order`
5. `skill_resolver_rules_replace_overrides_niche_rules_cleanly`
6. `next_mission_embeds_effective_skill_and_stays_under_6000_bytes`
7. `complete_step_enforces_project_skill_auto_check_override`
8. `human_decision_resolution_captures_project_skill_for_following_steps`
9. `promote_project_skill_merges_into_existing_niche_skill_and_auto_syncs_dna`
10. `promote_project_skill_creates_new_niche_skill_when_target_absent`
11. `update_step_refines_upcoming_step_records_receipt_and_rejects_done_step` *(vérifie l'affinage d'une étape `pending`/`active`, le reçu `refined`, et le rejet `step_already_final` sur une étape `done`)*
12. `reopen_step_demotes_current_active_preserves_receipts_and_resumes_cleanly` *(simule un montage arrivé à l'étape 5, rouvre l'étape 2 avec un motif d'amélioration → vérifie que l'étape 5 repasse `pending`, l'étape 2 devient `active` avec `last_error` = motif et reçu `reopened`, les reçus antérieurs de l'étape 2 restent intacts, et après nouvelle clôture réussie de l'étape 2, `next_mission` saute automatiquement sur l'étape 5 !)*
13. `reopen_step_on_completed_plan_reactivates_plan_and_completes_again` *(plan 100 % `completed` → rouvre l'avant-dernière étape → plan repasse `active` → re-clôt → plan repasse `completed`)*
14. `promote_step_to_template_updates_or_inserts_into_channel_template_for_next_project` *(promeut une étape insérée/affinée d'un projet vers `niche_plan_templates` → `version` incrémentée → un 2ᵉ projet initialisé via `init_plan` hérite automatiquement de cette nouvelle étape !)*

---

## Étape 9 — Portes de Validation Séquentielles & Rapport Obligatoire

Exécuter **dans l'ordre strict** (séquentiel, `--jobs 2`) et consigner les résultats exacts dans `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R1-REPORT.md` :

1. Vérification des fichiers protégés (`git diff --stat` + SHA-256 inchangés pour `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `src/active_planner/tests.rs`, `resources/ui-v2/`, `scripts/bridge-watch.ps1`).
2. Vérification des tailles exactes sur disque de tous les fichiers créés/modifiés (`0` fichier Rust > 204 800 o, `0` `#[allow(dead_code)]` ajouté).
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning / 0 error**.
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop skill_catalog --jobs 2`
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop niche_forge --jobs 2`
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop autopilot --jobs 2`
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop active_planner --jobs 2`
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2`
9. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas --jobs 2`
10. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2`
11. Rédiger `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R1-REPORT.md` avec : tableau des fichiers créés/modifiés + octets exacts, résultats exacts des 10 portes, preuve de 0 `#[allow(dead_code)]`, et confirmation de l'intégrité des fichiers protégés.
