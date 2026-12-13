# LOT-R2-SPEC — Plan Éditorial de Chaîne (`src/channel_plan/`) & Lancement Atomique `channel-plan launch`

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-13  
**Plan parent :** `native/track-content-desktop/docs/unified-plan-skills-architecture/MASTER-PLAN.md`  
**Prérequis validé :** Lot R1 (`LOT-R1-REPORT.md` + `LOT-R1-AUDIT.md` — 5/5 correctifs validés, 10/10 portes PASS).  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R2-REPORT.md`

---

## 0. Inventaire Exact des Fichiers & Garde-fous Stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs` *(203 436 o — 0 octet ajouté)*
- `native/track-content-desktop/resources/ui-v2/` *(aucune modification frontend dans Lot R2 — réservé au Lot R3)*
- `native/track-content-desktop/src/active_planner/tests.rs` *(30 874 o — intact)*
- `scripts/bridge-watch.ps1`

### Plafonds de modularité obligatoires
- **0 fichier Rust > 200 Ko** (`204 800` octets).
- Chaque nouveau fichier Rust créé dans R2 **< 28 000 octets** :
  - `src/channel_plan/mod.rs` < 16 000 o
  - `src/channel_plan/store.rs` < 24 000 o
  - `src/channel_plan/store_items.rs` < 26 000 o
  - `src/channel_plan/launch.rs` < 20 000 o
  - `src/channel_plan/tests.rs` < 28 000 o
  - `src/agent_cli/channel_plan.rs` < 14 000 o
  - `src/ui_bridge/channel_plan.rs` < 16 000 o
  - `src/agent_registry/catalog_cli_channel_plan.rs` < 16 000 o
- `src/agent_cli.rs` **< 69 632 octets** *(actuellement 69 124 o — ajouter uniquement `mod channel_plan;`, 1 bras de dispatch et 1 ligne dans `print_help()`)*
- `src/ui_bridge/handlers.rs` **< 25 000 octets** *(actuellement 23 773 o — 1 bras `m if m.starts_with("channel_plan.")`)*
- `src/active_planner/store_ops.rs` **< 29 000 octets** ; `src/active_planner/plan_evolution.rs` **< 18 500 octets**.
- **Zéro `#[allow(dead_code)]` ajouté.**
- **Zéro exception ajoutée** dans `ALLOWED_UNMAPPED_RPCS` (`agent_full_coverage_contract`).
- **Zéro régression** sur l'ensemble des tests existants (`active_planner`, `niche_forge`, `autopilot`, `creators_radar`, `capability_lab`, `workspace_hub`, `agent_registry`, `schemas`, `parity_contract_tests`).

### Nouveaux fichiers à créer (12 fichiers)
1. `native/track-content-desktop/src/channel_plan/mod.rs`
2. `native/track-content-desktop/src/channel_plan/store.rs`
3. `native/track-content-desktop/src/channel_plan/store_items.rs`
4. `native/track-content-desktop/src/channel_plan/launch.rs`
5. `native/track-content-desktop/src/channel_plan/tests.rs`
6. `native/track-content-desktop/src/agent_cli/channel_plan.rs`
7. `native/track-content-desktop/src/ui_bridge/channel_plan.rs`
8. `native/track-content-desktop/src/agent_registry/catalog_cli_channel_plan.rs`
9. `native/track-content-desktop/schemas/channel-plan-pillar-request.v1.schema.json`
10. `native/track-content-desktop/schemas/channel-plan-item-request.v1.schema.json`
11. `native/track-content-desktop/schemas/channel-plan-reorder-request.v1.schema.json`
12. `native/track-content-desktop/schemas/channel-plan-launch-request.v1.schema.json`

### Fichiers existants à modifier (11 fichiers — modifications chirurgicales)
1. `native/track-content-desktop/src/desktop_main.rs` *(déclarer `pub mod channel_plan;` par ordre alphabétique)*
2. `native/track-content-desktop/src/agent_cli.rs` *(déclarer `mod channel_plan;`, router `[command, rest @ ..] if command == "channel-plan" => channel_plan::dispatch(rest)`, documenter 1 ligne dans `print_help()`)*
3. `native/track-content-desktop/src/ui_bridge/mod.rs` *(déclarer `pub mod channel_plan;`)*
4. `native/track-content-desktop/src/ui_bridge/handlers.rs` *(router `m if m.starts_with("channel_plan.")` vers `super::channel_plan::dispatch`)*
5. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer les 4 nouveaux schémas v1 dans `SCHEMAS`)*
6. `native/track-content-desktop/src/agent_registry/mod.rs` *(déclarer `pub mod catalog_cli_channel_plan;` et appeler `all.extend(catalog_cli_channel_plan::cli_channel_plan_commands());`)*
7. `native/track-content-desktop/src/active_planner/store_ops.rs` *(synchroniser sans dépendance circulaire `channel_plan_items.status = 'ready_to_publish'` lorsqu'un plan projet passe `completed`)*
8. `native/track-content-desktop/src/active_planner/plan_evolution.rs` *(synchroniser sans dépendance circulaire `channel_plan_items.status = 'in_production'` lorsqu'un plan `completed` est réactivé par `reopen_step`)*
9. `native/track-content-desktop/src/agent_cli/active_planner.rs` *(émettre `"channel_plan.updated"` si `complete`, `skip` ou `reopen-step` change le statut d'un sujet lié)*
10. `native/track-content-desktop/src/ui_bridge/active_planner.rs` *(émettre `PushEvent::new("channel_plan.updated", ...)` si `complete`, `skip` ou `reopen_step` change le statut d'un sujet lié)*
11. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrer les 12 nouveaux fichiers R2 dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

---

## Étape 1 — Modèle Métier & Constantes (`src/channel_plan/mod.rs` < 16 Ko)

### 1.1 Constantes métier
```rust
pub const PILLAR_FORMATS: [&str; 5] = [
    "deep_dive",
    "case_study",
    "breakdown",
    "narrative",
    "comparison",
];

pub const ITEM_STATUSES: [&str; 8] = [
    "idea",
    "proposed",
    "approved",
    "scheduled",
    "in_production",
    "ready_to_publish",
    "published",
    "dropped",
];

pub const ITEM_CREATED_BY: [&str; 2] = ["agent", "human"];
pub const MAX_PILLARS_PER_CHANNEL: usize = 12;
pub const MAX_ITEMS_PER_CHANNEL: usize = 200;
```

### 1.2 Structures de données (`#[serde(rename_all = "camelCase")]`)
1. **`TopicSkillSeed`** (`#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]`, `#[serde(default, rename_all = "camelCase", deny_unknown_fields)]`) :
   - `title: String` *(0..=100 car. ; défaut `"Brief sujet"` si vide lors du launch)*
   - `objective: String` *(0..=300 car.)*
   - `rules_add: Vec<String>` *(0..=10 règles, 1..=240 car. chacune)*
   - `parameters_override: Value` *(défaut `{}`, objet JSON <= 4 096 octets)*
   - `allowed_commands_add: Vec<String>` *(0..=6 commandes, 1..=240 car. chacune)*
   - `auto_checks_override: Vec<AutoCheckSpec>` *(0..=8 checks validés via `crate::active_planner::verifier` ou validation identique aux 10 `AUTO_CHECK_KINDS`)*
   - Méthode `pub fn is_empty(&self) -> bool` : `true` ssi `rules_add`, `allowed_commands_add`, `auto_checks_override` sont vides et `parameters_override` est un objet vide.
2. **`ChannelPillarRecord`** :
   - `pillar_id: String`, `account_id: String`, `channel_id: String`, `slug: String`, `title: String`, `description: String`, `target_share_pct: u32`, `default_format: String`, `priority: u32`, `archived: bool`, `item_count: usize` *(calculé à la lecture)*, `created_at_ms: i64`, `updated_at_ms: i64`.
3. **`ChannelPlanItemRecord`** :
   - `item_id: String`, `account_id: String`, `channel_id: String`, `pillar_id: Option<String>`
   - `title: String`, `angle: String`, `hook_seed: String`, `target_audience_promise: String`, `thumbnail_concept: String`
   - `target_duration_sec: u32`
   - `source_video_ids: Vec<String>`, `source_gap_ids: Vec<String>`
   - `project_skill_seed: TopicSkillSeed`
   - `priority: u32`, `status: String`, `planned_publish_date: Option<String>`
   - `linked_project_id: Option<String>`, `linked_decision_id: Option<String>`
   - `created_by: String`, `notes: String`, `created_at_ms: i64`, `updated_at_ms: i64`.
4. **`ChannelPlanStatusCounts`** :
   - `idea`, `proposed`, `approved`, `scheduled`, `in_production`, `ready_to_publish`, `published`, `dropped` (tous `usize`).
5. **`ChannelPlanSummary`** :
   - `account_id`, `channel_id`, `channel_name`, `pillar_count`, `total_items`, `open_gaps_count`, `status_counts: ChannelPlanStatusCounts`, `next_ready_item: Option<ChannelPlanItemRecord>`.
6. **`ChannelPlanGapBrief`** :
   - `gap_id`, `title`, `severity`, `layer`, `status` (résumé compact des `software_gaps` ouverts de la chaîne, max 10).
7. **`ChannelPlanBoard`** :
   - `summary: ChannelPlanSummary`, `pillars: Vec<ChannelPillarRecord>`, `items: Vec<ChannelPlanItemRecord>`, `open_gaps: Vec<ChannelPlanGapBrief>`.
8. **`LaunchItemReport`** :
   - `item: ChannelPlanItemRecord`
   - `project_id: String`
   - `folder_id: Option<String>`
   - `created_new_project: bool`
   - `plan: crate::active_planner::ActivePlanRecord`
   - `step_count: usize`
   - `contextualized_steps: Vec<String>`
   - `topic_seed_skill: Option<crate::active_planner::ProjectSkillRecord>`
9. **`PlanError` / `PlanResult<T>`** + helpers `normalize_keys` *(préserve les clés libres dans `"parametersOverride"` et `"value"`)*, `split_channel_id`, `parse_payload`, `validate_slug`, `text_between`, `text_list`, `validate_iso_date` (`YYYY-MM-DD`, 10 chars ASCII valides).

---

## Étape 2 — Schéma SQLite & Store Piliers (`src/channel_plan/store.rs` < 24 Ko)

### 2.1 Tables SQLite auto-initialisées (**0 octet dans `src/storage.rs`**)
```sql
CREATE TABLE IF NOT EXISTS channel_pillars (
    pillar_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    slug TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    target_share_pct INTEGER NOT NULL DEFAULT 0,
    default_format TEXT NOT NULL DEFAULT 'deep_dive',
    priority INTEGER NOT NULL DEFAULT 50,
    archived INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE(channel_id, slug)
);
CREATE INDEX IF NOT EXISTS idx_channel_pillars_channel
    ON channel_pillars(account_id, channel_id, archived, priority DESC, slug ASC);

CREATE TABLE IF NOT EXISTS channel_plan_items (
    item_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    pillar_id TEXT,
    title TEXT NOT NULL,
    angle TEXT NOT NULL DEFAULT '',
    hook_seed TEXT NOT NULL DEFAULT '',
    target_audience_promise TEXT NOT NULL DEFAULT '',
    thumbnail_concept TEXT NOT NULL DEFAULT '',
    target_duration_sec INTEGER NOT NULL DEFAULT 600,
    source_video_ids_json TEXT NOT NULL DEFAULT '[]',
    source_gap_ids_json TEXT NOT NULL DEFAULT '[]',
    project_skill_seed_json TEXT NOT NULL DEFAULT '{}',
    priority INTEGER NOT NULL DEFAULT 50,
    status TEXT NOT NULL DEFAULT 'idea',
    planned_publish_date TEXT,
    linked_project_id TEXT UNIQUE,
    linked_decision_id TEXT,
    created_by TEXT NOT NULL DEFAULT 'agent',
    notes TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_channel_plan_items_channel
    ON channel_plan_items(account_id, channel_id, status, priority DESC, updated_at_ms DESC);
CREATE INDEX IF NOT EXISTS idx_channel_plan_items_project
    ON channel_plan_items(linked_project_id);
```

### 2.2 Construction & isolation du `ChannelPlanStore`
```rust
pub struct ChannelPlanStore {
    pub(crate) database: Database,
    pub(crate) hub: WorkspaceHubStore,
    pub(crate) creators: CreatorsRadarStore,
    pub(crate) capability_lab: CapabilityLabStore,
    pub(crate) planner: ActivePlannerStore,
}
```
- `pub fn open() -> PlanResult<Self>` : ouvre chaque store avec `busy_timeout(Duration::from_secs(2))` et exécute `SCHEMA_SQL`.
- `#[cfg(test)] pub(crate) fn from_path(path: &std::path::Path) -> PlanResult<Self>` : ouvre chaque store sur `Database::open_at(path)` (strictement isolé, zéro accès à la vraie base utilisateur).
- Helpers `active_context(&self, channel_id: Option<&str>)` (vérifie que `channel_id` appartient au compte actif, sinon `channel_not_found`) et `ensure_unlocked(&self)` (renvoie `account_locked` si compte verrouillé par PIN).

### 2.3 Opérations de `store.rs`
1. **`summary(&self, channel_id: Option<&str>) -> PlanResult<ChannelPlanSummary>`** + `summary_json(channel_id)`.
   - Compte les piliers actifs (`archived = 0`), les items par statut, les `software_gaps` ouverts (`status = "open"` via `self.capability_lab.list_gaps(Some(&context.channel_id), Some("open"), None, None)`), et sélectionne `next_ready_item` (premier item de statut `scheduled` ou `approved` trié par `priority DESC, planned_publish_date ASC NULLS LAST, updated_at_ms ASC`).
2. **`board(&self, channel_id: Option<&str>, pillar_id: Option<&str>, status: Option<&str>) -> PlanResult<ChannelPlanBoard>`**
   - Retourne `summary`, `pillars` (avec `item_count` calculé par pilier), `items` (filtrés) et `open_gaps` (jusqu'à 10 gaps ouverts de la chaîne).
3. **`list_pillars(&self, channel_id: Option<&str>, include_archived: bool) -> PlanResult<Vec<ChannelPillarRecord>>`**
4. **`upsert_pillar(&mut self, channel_id: Option<&str>, payload: &Value) -> PlanResult<ChannelPillarRecord>`**
   - `PillarUpsertRequest` (`#[serde(default, rename_all = "camelCase", deny_unknown_fields)]`) : `slug` (2..=64 `[a-z0-9_-]`), `title` (1..=100), `description` (0..=500), `target_share_pct` (0..=100, défaut 0), `default_format` (dans `PILLAR_FORMATS`, défaut `"deep_dive"`), `priority` (1..=100, défaut 50), `archived` (bool, défaut false).
   - Upsert idempotent par `(channel_id, slug)`. Si création nouvelle, vérifier `count < MAX_PILLARS_PER_CHANNEL` (sinon `pillar_limit_reached`). Rejeter tout conflit sur un autre compte/chaîne avec `channel_scope_mismatch`.
5. **`delete_pillar(&mut self, channel_id: Option<&str>, pillar_id_or_slug: &str) -> PlanResult<Value>`**
   - Transactionnel : détache d'abord `UPDATE channel_plan_items SET pillar_id=NULL, updated_at_ms=?1 WHERE account_id=?2 AND channel_id=?3 AND pillar_id=?4`, puis supprime le pilier. Retourne `{ deleted: true, pillarId, slug, detachedItems }`.

---

## Étape 3 — CRUD des Sujets Vidéo, Réordonnancement & Pont `CreatorsRadar` (`src/channel_plan/store_items.rs` < 26 Ko)

Toutes les opérations vérifient l'isolation stricte `(account_id, channel_id)` et `ensure_unlocked()?` sur chaque mutation.

1. **`list_items(&self, channel_id: Option<&str>, pillar_id: Option<&str>, status: Option<&str>) -> PlanResult<Vec<ChannelPlanItemRecord>>`**
   - Si `status` fourni, vérifier `ITEM_STATUSES.contains(&status)` (ou `"all"`).
   - Tri : `ORDER BY CASE status WHEN 'in_production' THEN 0 WHEN 'scheduled' THEN 1 WHEN 'approved' THEN 2 WHEN 'proposed' THEN 3 WHEN 'idea' THEN 4 WHEN 'ready_to_publish' THEN 5 WHEN 'published' THEN 6 ELSE 7 END, priority DESC, updated_at_ms DESC, item_id ASC`.
2. **`get_item(&self, channel_id: Option<&str>, item_id: &str) -> PlanResult<ChannelPlanItemRecord>`**
   - Retourne `item_not_found` si absent du `(account_id, channel_id)` courant (jamais de fuite inter-chaînes).
3. **`upsert_item(&mut self, channel_id: Option<&str>, payload: &Value) -> PlanResult<ChannelPlanItemRecord>`**
   - `ItemUpsertRequest` (`#[serde(default, rename_all = "camelCase", deny_unknown_fields)]`) :
     - `item_id: Option<String>` (si fourni → mise à jour dans la chaîne active, sinon création `cpi_<uuid>`)
     - `pillar_id: Option<String>` (optionnel ; si fourni non vide, vérifier que le pilier existe dans `(account_id, channel_id)`, accepte `pillar_id` ou `slug` et normalise vers `pillar_id`)
     - `clear_pillar: bool` (si true sur update → met `pillar_id = NULL`)
     - `title: String` (1..=140 car.)
     - `angle: String` (0..=600 car.)
     - `hook_seed: String` (0..=400 car.)
     - `target_audience_promise: String` (0..=400 car.)
     - `thumbnail_concept: String` (0..=400 car.)
     - `target_duration_sec: Option<u32>` (défaut `600`, compris entre `30` et `7200`)
     - `source_video_ids: Vec<String>` (0..=10 IDs, 1..=128 car., dédupliqués)
     - `source_gap_ids: Vec<String>` (0..=10 IDs, 1..=128 car., dédupliqués)
     - `project_skill_seed: Option<TopicSkillSeed>` (validé : règles 0..=10 <= 240 car., commandes 0..=6 <= 240 car., `parametersOverride` objet <= 4 096 o, `autoChecksOverride` 0..=8 checks validés)
     - `priority: Option<u32>` (1..=100, défaut `50`)
     - `status: Option<String>` (défaut `"idea"` à la création ; interdit de forcer directement `"in_production"` sans `linked_project_id`, renvoyer `invalid_status_transition` demandant d'utiliser `channel-plan launch`)
     - `planned_publish_date: Option<String>` (`YYYY-MM-DD` valide ou vide → `None`)
     - `created_by: Option<String>` (`"agent" | "human"`, défaut `"agent"`)
     - `notes: String` (0..=2000 car.)
   - Plafond à la création : `count < MAX_ITEMS_PER_CHANNEL` (sinon `item_limit_reached`).
4. **`set_item_status(&mut self, channel_id: Option<&str>, item_id: &str, status: &str, note: Option<&str>) -> PlanResult<ChannelPlanItemRecord>`**
   - Vérifie `ITEM_STATUSES.contains(&status)`.
   - Garde-fous d'intégrité :
     - Passage à `"in_production"` refusé si `item.linked_project_id.is_none()` (`use_launch_required` : « Utilisez `channel-plan launch` pour lancer ce sujet en production. »).
     - Passage à `"ready_to_publish"` ou `"published"` refusé si `item.linked_project_id.is_none()` (`project_required_for_publish`).
     - Si `note` est fourni (<= 1000 car.), le consigne dans `notes` (en préfixant ou remplaçant proprement si vide).
5. **`reorder_items(&mut self, channel_id: Option<&str>, payload: &Value) -> PlanResult<Vec<ChannelPlanItemRecord>>`**
   - `ReorderItemsRequest` (`#[serde(rename_all = "camelCase", deny_unknown_fields)]`) : `item_ids: Vec<String>` (1..=100 IDs uniques).
   - Vérifie dans une transaction SQLite que **tous** les `item_ids` appartiennent à `(account_id, channel_id)` (sinon rollback + `item_not_found`).
   - Affecte des priorités décroissantes déterministes dans `1..=100` (ex. `priority = 100 - min(index, 99)` ou réparties dans l'ordre exact soumis) et retourne la liste mise à jour.
6. **`delete_item(&mut self, channel_id: Option<&str>, item_id: &str) -> PlanResult<Value>`**
   - Refuse si `item.status == "in_production"` avec `Err("item_in_production")` (protège un montage en cours).
   - Supprime sinon et retourne `{ deleted: true, itemId }`.
7. **`create_item_from_video(&mut self, channel_id: Option<&str>, video_id: &str, pillar_id: Option<&str>) -> PlanResult<ChannelPlanItemRecord>`**
   - Recherche `video_id` dans `self.creators.list_videos(Some(&context.channel_id), "all", None, false, 500)` (ou requête directe scopée `(account_id, channel_id)` sur `radar_videos`). Retourne `video_not_found` si absente de la chaîne active.
   - Récupère ses patterns horodatés via `self.creators.list_patterns(Some(&context.channel_id), &video.video_id)`.
   - Construit un item prêt à travailler (`status: "idea"`, `created_by: "agent"`, `title: clip(&format!("Angle inspiré : {}", video.title), 140)`, `angle` résumant l'outlier ratio + les titres des patterns repérés, `target_duration_sec: video.duration_sec.clamp(60, 3600)`, `source_video_ids: vec![video.video_id]`, `pillar_id`).
   - Si des patterns existent, pré-remplit jusqu'à 3 `rules_add` dans `project_skill_seed` issues des techniques observées sur cette vidéo étalon !

---

## Étape 4 — Transaction Atomique `launch_item` (`src/channel_plan/launch.rs` < 20 Ko) & Retour Auto `active_planner`

### 4.1 `launch_item` (`channel-plan launch <item-id> [<request.json>]`)
Requête `LaunchItemRequest` (`#[derive(Default, Deserialize)]`, `#[serde(default, rename_all = "camelCase", deny_unknown_fields)]`) :
- `project_id: Option<String>` *(optionnel : relie un projet existant au lieu d'invoquer `project_coordinator::run`)*
- `project_title: Option<String>` *(optionnel, 1..=120 car. ; défaut = `clip(&item.title, 120)`)*
- `force: bool` *(défaut `false` : permet de lancer même depuis `idea` ou `proposed` sans passer par `approved`)*
- `agent_id: Option<String>` *(0..=120 car.)*
- `max_attempts_per_step: Option<u32>` *(1..=6)*

Séquence exacte dans `launch_item_inner` (partagée entre `pub fn launch_item` qui utilise `crate::project_coordinator::run` et `#[cfg(test)] pub(crate) fn launch_item_with_creator` qui accepte un créateur de projet injecté pour les tests 100 % hors-ligne sans Bun) :

1. `self.ensure_unlocked()?` + `let context = self.active_context(channel_id)?;`.
2. Charge `item = self.get_item(Some(&context.channel_id), item_id)?`.
3. Vérifie que `item.linked_project_id.is_none()` et `!matches!(item.status.as_str(), "in_production" | "ready_to_publish" | "published")` (sinon `Err("item_already_launched")`).
4. Vérifie que `item.status == "dropped"` est toujours rejeté (`Err("item_dropped")`), et que si `!request.force && !matches!(item.status.as_str(), "approved" | "scheduled")`, retourne `Err("item_not_approved")`.
5. **Résolution / Création du projet Desktop :**
   - Si `request.project_id` est `Some(pid)` : valide `pid`, vérifie que le projet n'est pas déjà lié à un autre item de `channel_plan_items` (`project_already_linked`), et l'assigne à la chaîne active via `self.hub.assign_project(&pid, &context.channel_id, "production")` (`created_new_project = false`, `folder_id = None`).
   - Sinon : crée le projet via `creator(&project_title)` (`project_coordinator::run(&project_title, false)`), extrait `projectId` et `folderId`, l'assigne via `self.hub.assign_project(&project_id, &context.channel_id, "production")`, et enregistre `active_project_id` dans `settings` (`created_new_project = true`).
6. **Initialisation du Plan Projet contextualisé (`ActivePlannerStore::init_plan`) :**
   - Construit `goal_summary` compact à partir de `item.title`, `item.angle`, `item.target_audience_promise`, `item.hook_seed` et `item.target_duration_sec` (borné <= 2 000 car.).
   - Appelle `self.planner.init_plan(&project_id, Some(&init_payload))`.
7. **Contextualisation automatique des premières étapes (`contextualized_steps`) :**
   - Si `!item.angle.is_empty()` et qu'une étape `project_brief_lock` (ou à défaut la 1ʳᵉ étape `ideation`) existe et est `active`/`pending`, appelle `self.planner.update_step(&project_id, &step_key, &json!({ "objective": clip(..., 300), "note": "Contextualisé depuis le Plan Éditorial de Chaîne." }))`.
   - Si `!item.hook_seed.is_empty()` et qu'une étape `hook_draft` existe et est `active`/`pending`, appelle `self.planner.update_step(&project_id, "hook_draft", &json!({ "objective": clip(..., 300), "note": "Idée de hook injectée depuis le Plan Chaîne." }))`.
   - Si `!item.thumbnail_concept.is_empty()` et qu'une étape `thumbnail_variants_creation` existe et est `active`/`pending`, enrichit son objectif de la même façon.
8. **Injection du Skill Projet initial (`origin = "topic_seed"`) :**
   - Si `!item.project_skill_seed.is_empty()`, appelle `self.planner.upsert_project_skill(&project_id, &seed_payload)` avec `slug: "topic-seed"`, `scopeKind: "project"`, `origin: "topic_seed"`, `priority: 75`, `enabled: true`.
   - Conserve `topic_seed_skill = Some(skill)`.
9. **Verrouillage de l'item dans `channel_plan_items` :**
   - `UPDATE channel_plan_items SET status='in_production', linked_project_id=?1, updated_at_ms=?2 WHERE item_id=?3 AND account_id=?4 AND channel_id=?5`.
10. Retourne `LaunchItemReport`.

### 4.2 Boucle de retour automatique `active_planner → channel_plan_items` (Zéro Cycle !)
1. Dans `src/active_planner/store_ops.rs` :
   - Ajouter une méthode privée `fn sync_channel_plan_item_status(&self, plan: &ActivePlanRecord, from_status: &str, to_status: &str, now: i64) -> PlannerResult<bool>` :
     - Vérifie l'existence de la table : `SELECT 1 FROM sqlite_master WHERE type='table' AND name='channel_plan_items'`. Si absente, retourne `Ok(false)`.
     - Sinon exécute :
       ```sql
       UPDATE channel_plan_items
       SET status = ?1, updated_at_ms = ?2
       WHERE account_id = ?3 AND channel_id = ?4 AND linked_project_id = ?5 AND status = ?6
       ```
     - Retourne `Ok(rows_changed > 0)`.
   - Appeler `self.sync_channel_plan_item_status(plan, "in_production", "ready_to_publish", now)?` lorsque `activate_following_step` ou `skip_step` passe `plan.status` à `"completed"`.
2. Dans `src/active_planner/plan_evolution.rs` (`reopen_step`) :
   - Si `plan.status == "completed"` avant réouverture, une fois le `commit()` fait, exécuter la même mise à jour douce (`ready_to_publish` → `in_production`) sur `channel_plan_items` si la table existe.
3. Dans `src/ui_bridge/active_planner.rs` et `src/agent_cli/active_planner.rs` :
   - Après `complete`, `skip` ou `reopen_step`, si le plan est `completed` ou vient d'être rouvert, notifier `"channel_plan.updated"` via `ChannelPlanStore::open().and_then(|s| s.summary_json(None))` (en mode non-bloquant `if let Ok(...)`).

---

## Étape 5 — Parité 100 % Agent-First : 13 CLI ↔ 13 RPC ↔ 13 SSOT & 4 Schémas JSON v1

### 5.1 Quatre nouveaux schémas Draft 2020-12 (`additionalProperties: false`, enregistrés dans `src/agent_cli/schemas.rs`)
1. `schemas/channel-plan-pillar-request.v1.schema.json` (`$id: "channel-plan-pillar-request.v1"`, `required: ["slug", "title"]`, propriétés `channelId`, `slug`, `title`, `description`, `targetSharePct`, `defaultFormat`, `priority`, `archived`).
2. `schemas/channel-plan-item-request.v1.schema.json` (`$id: "channel-plan-item-request.v1"`, `required: ["title"]`, toutes les propriétés de `ItemUpsertRequest` + `$defs/topicSkillSeed` + `$defs/autoCheck`).
3. `schemas/channel-plan-reorder-request.v1.schema.json` (`$id: "channel-plan-reorder-request.v1"`, `required: ["itemIds"]`, `itemIds`: array 1..=100 strings, `channelId` optionnel).
4. `schemas/channel-plan-launch-request.v1.schema.json` (`$id: "channel-plan-launch-request.v1"`, propriétés optionnelles `channelId`, `projectId`, `projectTitle`, `force`, `agentId`, `maxAttemptsPerStep`).

### 5.2 Treize routes CLI (`src/agent_cli/channel_plan.rs`) ↔ 13 RPC (`src/ui_bridge/channel_plan.rs`)

| Route CLI (`channel-plan ...`) | Méthode JSON-RPC | Schéma v1 | Événements push |
| :--- | :--- | :--- | :--- |
| `channel-plan summary [--channel-id <id>]` | `channel_plan.summary` | — | — |
| `channel-plan board [--channel-id <id>] [--pillar-id <id>] [--status <st>]` | `channel_plan.board` | — | — |
| `channel-plan pillars list [--channel-id <id>] [--include-archived]` | `channel_plan.pillars.list` | — | — |
| `channel-plan pillars upsert <request.json>` | `channel_plan.pillars.upsert` | `channel-plan-pillar-request.v1` | `channel_plan.updated` |
| `channel-plan pillars delete <pillar-id-or-slug>` | `channel_plan.pillars.delete` | — | `channel_plan.updated` |
| `channel-plan items list [--channel-id <id>] [--pillar-id <id>] [--status <st>]` | `channel_plan.items.list` | — | — |
| `channel-plan items get <item-id>` | `channel_plan.items.get` | — | — |
| `channel-plan items upsert <request.json>` | `channel_plan.items.upsert` | `channel-plan-item-request.v1` | `channel_plan.updated` |
| `channel-plan items set-status <item-id> <status> [--note <text>]` | `channel_plan.items.set_status` | — | `channel_plan.updated` |
| `channel-plan items reorder <request.json>` | `channel_plan.items.reorder` | `channel-plan-reorder-request.v1` | `channel_plan.updated` |
| `channel-plan items delete <item-id>` | `channel_plan.items.delete` | — | `channel_plan.updated` |
| `channel-plan items from-video <video-id> [--pillar-id <id>]` | `channel_plan.items.from_video` | — | `channel_plan.updated` |
| `channel-plan launch <item-id> [<request.json>]` | `channel_plan.launch` | `channel-plan-launch-request.v1` | `channel_plan.updated`, `active_planner.updated`, `autopilot.updated`, `workspace.changed`, `projects.updated` *(si nouveau projet)* |

**Règle critique sur `src/ui_bridge/channel_plan.rs::request_payload` :**
- `channel_plan.pillars.upsert` : préserve `slug`, `title`, etc. ; retire uniquement `channelId`/`channel_id`/`accountId`/`account_id`.
- `channel_plan.items.upsert` : préserve `itemId`, `pillarId`, `title`, `status`, etc. ; retire uniquement `channelId`/`channel_id`/`accountId`/`account_id`.
- `channel_plan.items.reorder` : préserve `itemIds` ; retire uniquement `channelId`/`channel_id`/`accountId`/`account_id`.
- `channel_plan.launch` : retire `itemId`/`item_id`/`channelId`/`channel_id`/`accountId`/`account_id` (et **préserve** `projectId`/`project_id`, `projectTitle`, `force`, `agentId`, `maxAttemptsPerStep` !).
- **Test unitaire obligatoire** dans `src/ui_bridge/channel_plan.rs::tests` vérifiant `request_payload` sur ces 4 méthodes en flat RPC.
- **Synchronisation session dans `ui_bridge/channel_plan.rs` lors de `channel_plan.launch` :** si un projet est lancé, mettre à jour `context.session` (`active_project_id`, `active_folder_id`, `active_project_title`), appeler `context.notify_host_wakeup()` et émettre `project.changed` / `projects.updated` si nouveau projet.

### 5.3 Registre SSOT (`src/agent_registry/catalog_cli_channel_plan.rs`)
- Enregistrer exactement les **13 commandes** `cli.channel_plan.*` (`Domain::Runs`) avec `ui_rpc_equivalents` 1:1, `supports_dry_run = false` sur toutes les mutations, `idempotent = true` uniquement sur les `R::Read` (et `false` sur les `R::Write`), et les 4 `schema_id` v1.
- Inclure **2 tests unitaires** dans `catalog_cli_channel_plan.rs::tests` vérifiant la parité 13 CLI ↔ 13 RPC et les 4 schémas v1.

---

## Étape 6 — Suite de Tests Obligatoire (`src/channel_plan/tests.rs`, min. 12 tests hors-ligne)

Écrire au minimum **12 tests unitaires & intégrés 100 % hors-ligne** (bases SQLite temporaires isolées, nettoyées après chaque test, **sans jamais appeler Bun ni le réseau**) :
1. `pillars_crud_cap_and_safe_delete_detaches_items` *(CRUD idempotent par slug, plafond 12 piliers `pillar_limit_reached`, suppression détachant `pillar_id = NULL` sur les sujets)*.
2. `items_crud_scoping_and_validation_guards` *(création, mise à jour par `item_id`, liaison par slug de pilier, isolation stricte inter-chaînes, refus de forcer `in_production` sans `launch`)*.
3. `items_status_transitions_and_delete_guard_for_in_production` *(transitions valides, refus `use_launch_required` / `project_required_for_publish`, refus `item_in_production` sur `delete_item`)*.
4. `reorder_items_updates_priorities_atomically_and_rejects_foreign_ids` *(ordre exact après reorder + rollback si un ID n'appartient pas à la chaîne)*.
5. `create_item_from_video_imports_outlier_and_patterns_into_topic_seed` *(insère une vidéo + pattern dans `radar_videos` / `radar_video_patterns`, appelle `create_item_from_video`, vérifie `source_video_ids`, `target_duration_sec`, `angle` et `project_skill_seed.rules_add`)*.
6. `board_aggregates_pillars_status_counts_and_open_capability_gaps` *(insère un `software_gap` ouvert via `capability_lab`, vérifie `board.open_gaps` et `summary.open_gaps_count` + `next_ready_item`)*.
7. `launch_item_enforces_approval_and_prevents_double_launch` *(refus `item_not_approved` sur `idea` sans `force`, refus `item_dropped`, puis refus `item_already_launched` au second appel)*.
8. `launch_item_atomically_creates_plan_contextualizes_steps_and_seeds_topic_skill` *(lance via `launch_item_with_creator` avec `project_skill_seed`, vérifie `workspace_channel_projects.role == "production"`, `active_plan` 18 étapes initialisé, `project_brief_lock` et `hook_draft` contextualisés, `topic-seed` présent en `project_skills`, et `active_planner.next_mission` sous `<= 6 000` octets contenant la règle `topic-seed`)*.
9. `completing_launched_plan_auto_marks_channel_plan_item_ready_to_publish` *(termine toutes les étapes du plan lancé → l'item passe automatiquement à `ready_to_publish`)*.
10. `reopening_completed_plan_reverts_item_to_in_production_then_ready_again` *(appelle `reopen_step` sur le plan terminé → item repasse `in_production`, puis re-clôture → item repasse `ready_to_publish`)*.
11. `pin_lock_and_cross_channel_isolation_guard_all_mutations` *(compte verrouillé PIN → `account_locked` sur `upsert_pillar`, `upsert_item`, `reorder_items`, `launch_item` ; bascule sur Chaîne B → `item_not_found` / `pillar_not_found`)*.
12. `r2_v1_schemas_validate_real_and_reject_invalid_payloads` *(valide les 4 nouveaux schémas R2 avec `jsonschema::validator_for`)*.

---

## Étape 7 — Portes de Validation Séquentielles & Rapport Obligatoire

Exécuter **dans l'ordre strict** (séquentiel, `--jobs 2`) et consigner les résultats exacts dans `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R2-REPORT.md` :

1. Vérifier les fichiers protégés (`git diff --stat` + SHA-256 inchangés pour `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `src/active_planner/tests.rs`, `resources/ui-v2/`, `scripts/bridge-watch.ps1`).
2. Vérifier les tailles exactes sur disque de tous les fichiers créés/modifiés (`0` fichier Rust > 204 800 o, `src/agent_cli.rs` < 69 632 o, `0 #[allow(dead_code)]` ajouté).
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning / 0 error**.
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop channel_plan --jobs 2`
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_bridge::channel_plan --jobs 2`
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop active_planner --jobs 2`
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop niche_forge --jobs 2`
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2`
9. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas --jobs 2`
10. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2`
11. Rédiger `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R2-REPORT.md` avec : intégrité des fichiers protégés (SHA-256), tableau des fichiers créés/modifiés + octets exacts, preuve de `0 #[allow(dead_code)]`, et résultats exacts des 10 portes séquentielles.
