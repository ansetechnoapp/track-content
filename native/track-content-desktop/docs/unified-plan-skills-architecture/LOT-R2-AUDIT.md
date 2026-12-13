# LOT-R2-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Obligatoires Post-R2

Date : 2026-12-13  
Périmètre audité : **19 fichiers** (100 % des 12 nouveaux fichiers R2 + 7 fichiers modifiés cœur + `LOT-R2-REPORT.md` + contrôles `git-status`, `rg "dead_code"`, `stat`)  
Verdict : **NON VALIDÉ — 5 correctifs chirurgicaux obligatoires (3 bloquants, 1 haut, 1 tests) avant validation officielle du Lot R2 et lancement du Lot R3 (Cockpit UI v2 3 Modes).**

---

## Garde-fous absolus pendant les corrections
- **Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :** `Cargo.toml`, `Cargo.lock`, `src/storage.rs` (203 436 o), `src/active_planner/tests.rs` (30 874 o), `resources/ui-v2/`, `scripts/bridge-watch.ps1`.
- **Plafonds stricts :** 0 fichier Rust > `204 800` o ; `src/channel_plan/mod.rs` < `16 000` o ; `store.rs` < `24 000` o ; `store_items.rs` < `26 000` o ; `launch.rs` < `20 000` o ; `tests.rs` < `28 000` o ; `src/agent_cli.rs` < `69 632` o ; `src/ui_bridge/handlers.rs` < `25 000` o.
- **Zéro code mort :** `0 #[allow(dead_code)]` ajouté, `0 warning` Clippy (`--bins --tests -- -D warnings`).
- **Note positive validée :** l'écart documenté de 3 lignes dans `src/active_planner/mission.rs` (usage du premier slug de `applied_project_skill_slugs` quand aucun skill de niche n'est résolu) est **approuvé et conservé**.

---

## Correctif 1 (BLOQUANT — `channelId` dans les fichiers JSON CLI / wrapper RPC rejeté par `deny_unknown_fields`)

### Défaut constaté
Les 4 schémas JSON v1 (`channel-plan-pillar-request.v1`, `channel-plan-item-request.v1`, `channel-plan-reorder-request.v1`, `channel-plan-launch-request.v1`) déclarent tous `"channelId"` dans `properties`. Or :
- `src/agent_cli/channel_plan.rs` lit le fichier JSON et passe directement `&request` à `upsert_pillar(None, &request)`, `upsert_item(None, &request)`, `reorder_items(None, &request)` et `launch_item(None, item_id, request.as_ref())` **sans extraire ni retirer `channelId`**.
- Les 4 structs de requête Rust (`PillarUpsertRequest`, `ItemUpsertRequest`, `ReorderItemsRequest`, `LaunchItemRequest`) portent `#[serde(deny_unknown_fields)]` sans champ `channel_id`.
- Conséquence : **tout payload JSON valide conforme aux 4 schémas v1 contenant `"channelId"` (ou `"channel_id"`) échoue immédiatement avec `unknown field 'channelId'`** en CLI (et en RPC si encapsulé dans `request`/`payload`).

### Correction exacte
1. Dans `src/channel_plan/mod.rs`, ajouter un helper public inspiré de `niche_forge::split_channel_id` :
   ```rust
   pub fn extract_channel_id(payload: &Value) -> PlanResult<(Option<String>, Value)>
   ```
   - Normalise via `normalize_keys(payload)`.
   - Vérifie que c'est un `Value::Object`, retire `"channelId"` (si `Some(Value::String(id))` -> `split_channel_id(Some(&id))`, si `None | Some(Value::Null)` -> `None`, sinon `PlanError::invalid("channelId doit être une chaîne.")`), et renvoie `(extracted_channel, normalized_body)`.
2. Dans `src/agent_cli/channel_plan.rs`, utiliser `extract_channel_id(&request)` dans `pillars upsert`, `items upsert`, `items reorder` et `launch` pour passer `(extracted.as_deref(), &body)` au store (et transmettre ce `channelId` à `notify`).
3. Dans `src/ui_bridge/channel_plan.rs`, lorsque `params` contient `request`/`payload`, appliquer également `extract_channel_id` pour ne jamais laisser fuiter `channelId` vers `deny_unknown_fields` et privilégier `scope.as_deref().or(channel.as_deref())`.

---

## Correctif 2 (BLOQUANT — Collision globale inter-chaînes des slugs de piliers dans `src/channel_plan/store.rs`)

### Défaut constaté
Dans `src/channel_plan/store.rs::upsert_pillar` :
```rust
SELECT pillar_id,account_id,channel_id FROM channel_pillars WHERE slug=?1
```
Le schéma SQLite définit bien `UNIQUE(channel_id, slug)` (unicité **par chaîne**), mais cette requête cherche `slug` **globalement sans filtrer par `channel_id`**. Résultat : si la Chaîne A possède un pilier `"enquetes"`, la Chaîne B ne peut pas créer son propre pilier `"enquetes"` et reçoit `channel_scope_mismatch` (rupture d'isolation multi-chaînes).

### Correction exacte
Dans `src/channel_plan/store.rs::upsert_pillar`, remplacer la requête par :
```rust
SELECT pillar_id,account_id FROM channel_pillars WHERE channel_id=?1 AND slug=?2
```
avec `params![context.channel_id, slug]`. Ne renvoyer `channel_scope_mismatch` que si `account_id != context.account_id`. Ainsi, Chaîne A et Chaîne B peuvent chacune posséder un pilier `"enquetes"` en toute indépendance.

---

## Correctif 3 (BLOQUANT — Cohérence multi-chaînes & payloads d'événements push sur `channel_plan.launch`)

### Défauts constatés
1. **`src/channel_plan/launch.rs` (désynchronisation multi-chaînes) :** `launch_item_inner` permet de lancer un sujet d'une chaîne non active (`channel_id != active_channel_id`). Or `self.planner.init_plan(...)`, `update_step(...)` et `upsert_project_skill(...)` opèrent toujours sur la **chaîne active** du `WorkspaceHubStore`, ce qui crée un projet assigné à la Chaîne B avec un `active_plan` et un `project_skill` créés sous la Chaîne A !
2. **`src/channel_plan/launch.rs` (cohérence `active_project_id`) :** quand `request.project_id` est fourni (`created_new_project == false`), `active_project_id` n'est pas mis à jour dans SQLite alors que `ui_bridge/channel_plan.rs` bascule `context.session.active_project_id`.
3. **`src/ui_bridge/channel_plan.rs` (format push UI v2 incompatible) :**
   - `projects.updated` envoie `{ "projectId", "folderId" }` au lieu du bootstrap complet attendu par UI v2 (`shell_handlers::build_bootstrap_payload(context)` comme dans `projects_handlers.rs`).
   - `project.changed` envoie `{ "projectId", "folderId" }` au lieu de `{ "activeProject": { "projectId", "folderId", "title", "draftId": "" }, "driveProjectState": null }` attendu par `shellPushHandlers.ts`.
   - `workspace.changed` et `project.changed` ne sont pas émis quand `created_new_project == false` (liaison d'un projet existant), alors que `assign_project` modifie `workspace_channel_projects` et que le projet actif change.
4. **`src/agent_cli/channel_plan.rs` (format push `active_planner.updated`) :** envoie `&report.plan` (`ActivePlanRecord`) au lieu de `store.planner.status(Some(&report.project_id))` (`ActivePlannerSummary`), et n'émet `workspace.changed` que si `created_new_project == true`.

### Corrections exactes
1. Dans `src/channel_plan/launch.rs::launch_item_inner` :
   - Juste après `let context = self.active_context(channel_id)?;`, vérifier que `context.channel_id == self.hub.bootstrap_summary().map_err(from_hub)?.active_channel.channel_id` ; sinon renvoyer `Err(PlanError::new("channel_not_active", "Activez cette chaîne avant de lancer un sujet en production."))`.
   - Dans les deux branches (`project_id` existant ET nouveau projet), persister `active_project_id` via `self.database.set_setting_text("active_project_id", &project_id)` (identique à `projects_handlers.rs`).
2. Dans `src/ui_bridge/handlers.rs` : réexporter `pub(super) use shell_handlers::build_bootstrap_payload;` (1 ligne, reste `< 24 300 o`).
3. Dans `src/ui_bridge/channel_plan.rs` (`channel_plan.launch`) :
   - Émettre systématiquement `workspace.changed` (car `assign_project` écrit toujours dans `workspace_channel_projects`) et `project.changed` au format canonique `{ "activeProject": { "projectId", "folderId", "title", "draftId": "" }, "driveProjectState": null }`.
   - Si `report.created_new_project`, émettre `projects.updated` avec `super::handlers::build_bootstrap_payload(context)` (en mode non-bloquant `if let Ok(bootstrap) = ...`).
4. Dans `src/agent_cli/channel_plan.rs` (`launch`) :
   - Émettre `active_planner.updated` avec `store.planner.status(Some(&report.project_id))` (`ActivePlannerSummary`, avec `channelId` à la racine) au lieu de `&report.plan`.
   - Émettre `workspace.changed` dans les deux cas (nouveau projet ou projet existant assigné).

---

## Correctif 4 (HAUT — Préservation des mises à jour partielles `upsert_item`, garde `ready_to_publish/published`, `validate_iso_date`, et enveloppe `"id"` sur `launch`)

### Défauts constatés
1. **`src/channel_plan/store_items.rs::upsert_item` (effacement silencieux sur update partiel) :** `angle`, `hook_seed`, `target_audience_promise`, `thumbnail_concept`, `notes`, `target_duration_sec`, `source_video_ids`, `source_gap_ids`, `project_skill_seed`, `priority` et `planned_publish_date` écrasent toujours les valeurs existantes par des chaînes vides / défauts lorsqu'un appelant met à jour un item existant (`itemId` fourni) sans répéter tous les champs.
2. **`src/channel_plan/store_items.rs::upsert_item` (trou de validation statut) :** empêche `status == "in_production"` sans `linked_project_id`, mais autorise `status == "ready_to_publish"` ou `"published"` sans `linked_project_id` (incohérent avec `set_item_status`).
3. **`src/channel_plan/mod.rs::validate_iso_date` :** accepte des dates impossibles comme `"2026-99-99"`.
4. **`src/ui_bridge/channel_plan.rs::request_payload` :** `channel_plan.launch` accepte `"id"` dans `required_string(params, &["itemId", "item_id", "id"])`, mais `request_payload` ne retire pas `"id"` de l'enveloppe (`deny_unknown_fields` échoue sur `{ "id": "cpi_1", "force": true }`).
5. **`schemas/channel-plan-item-request.v1.schema.json` :** harmoniser `"value": true` en `"value": {}` dans `$defs.autoCheck` (cohérence avec tous les autres schémas du dépôt).

### Corrections exactes
1. Dans `src/channel_plan/store_items.rs::ItemUpsertRequest`, passer les champs optionnels en `Option<...>` (`angle`, `hook_seed`, `target_audience_promise`, `thumbnail_concept`, `notes`, `source_video_ids`, `source_gap_ids`, `project_skill_seed`, `planned_publish_date`, `target_duration_sec`, `priority`) :
   - Sur `existing = Some(prev)` : conserver `prev.<champ>` pour tout champ `None` (et si `planned_publish_date` est `Some("")`, vider à `None`).
   - Sur `existing = None` : appliquer les valeurs par défaut (`""`, `[]`, `TopicSkillSeed::default()`, `600`, `50`, `None`).
   - Ajouter la garde : `if matches!(status.as_str(), "ready_to_publish" | "published") && linked_project_id.is_none() { return Err(PlanError::new("project_required_for_publish", ...)); }`.
2. Dans `src/channel_plan/mod.rs::validate_iso_date`, parser `year`, `month`, `day` et vérifier `(1..=12).contains(&month)` et `(1..=max_day_for_month(year, month)).contains(&day)`.
3. Dans `src/ui_bridge/channel_plan.rs::request_payload`, ajouter `"id"` dans l'enveloppe de `"channel_plan.launch"`.
4. Dans `schemas/channel-plan-item-request.v1.schema.json`, remplacer `"value": true` par `"value": {}`.

---

## Correctif 5 (HAUT — Durcissement des tests hors-ligne `src/channel_plan/tests.rs` & `ui_bridge/channel_plan.rs`)

Compléter les tests (en restant strictement sous `28 000` octets dans `src/channel_plan/tests.rs`) :
1. **`pillars_crud_cap_and_safe_delete_detaches_items` :** créer une Chaîne B et vérifier qu'elle peut créer un pilier avec le **même slug** (`"serie-1"`) que la Chaîne A sans erreur `channel_scope_mismatch`.
2. **`items_crud_scoping_and_validation_guards` :**
   - Vérifier qu'un `upsert_item` partiel (`{ itemId, title, pillarId }`) **préserve** `angle` (`"Angle A"`) et `source_video_ids` (`["video-1"]`) existants.
   - Vérifier que `upsert_item` avec `status: "published"` sans projet lié échoue avec `project_required_for_publish`.
   - Vérifier que `plannedPublishDate: "2026-13-40"` échoue avec `invalid_payload`.
3. **`launch_item_enforces_approval_and_prevents_double_launch` :**
   - Vérifier que `extract_channel_id(&json!({ "channelId": "c1", "force": true }))` retire `"channelId"` et laisse `{ "force": true }`.
   - Vérifier qu'un `launch_item_with_creator` visant une chaîne non active renvoie `channel_not_active`.
4. **`src/ui_bridge/channel_plan.rs::tests` :** vérifier que `request_payload("channel_plan.launch", &json!({ "id": "cpi_1", "force": true }))` retire `"id"` et conserve `"force"`.

---

## Revalidation Séquentielle Obligatoire (toutes à code retour 0, `--jobs 2`)

Exécuter **dans cet ordre** après les 5 correctifs, puis ajouter une section `## 6. Revalidation post-audit R2` dans `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R2-REPORT.md` :

1. Vérifier les fichiers protégés (0 modification) + tailles exactes sur disque de tous les fichiers R2 + `0 #[allow(dead_code)]`.
2. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings`
3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop channel_plan --jobs 2`
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_bridge::channel_plan --jobs 2`
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop active_planner --jobs 2`
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop niche_forge --jobs 2`
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2`
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas --jobs 2`
9. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2`
