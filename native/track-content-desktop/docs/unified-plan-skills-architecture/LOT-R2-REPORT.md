# LOT-R2-REPORT — Plan Éditorial de Chaîne (`src/channel_plan/`) & Lancement Atomique `channel-plan launch`

**Date :** 2026-12-13  
**Spec :** `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R2-SPEC.md`  
**Statut :** **PASS (10/10 portes de validation, code retour 0 sur chacune)**

---

## 1. Intégrité des Fichiers Protégés (0 modification)

`git diff --stat` sur les cibles protégées ne renvoie aucune ligne. Les SHA-256 sont identiques au rapport R1.

| Fichier protégé | Statut | SHA-256 vérifié |
|---|---|---|
| `native/track-content-desktop/Cargo.toml` | Intact (0 octet) | `42E1B821A26AD97F89A70E99B44D6D83D4C51F87390A2436FE2C65E4FF38AE5B` |
| `native/track-content-desktop/Cargo.lock` | Intact (0 octet) | `A77D0E2738BA3A932DCCE79CDA795F3748AF3119CC457EB9FA2E7F757E974A66` |
| `native/track-content-desktop/src/storage.rs` | Intact (0 octet) | `12BD6CE761EF85989BF569140294CF3C35BEACBD1D1EB74FBEB8627964BBD70A` |
| `native/track-content-desktop/src/active_planner/tests.rs` | Intact (0 octet) | `BF0243C9299FB83549B758CB12AB3A5956A73B10199CDF054AE41B7245F8AFF9` |
| `native/track-content-desktop/resources/ui-v2/` | Intact (0 fichier modifié) | — |
| `scripts/bridge-watch.ps1` | Intact (0 octet) | `7DA8D0DAFFACFA164B1D6CE9DF03A327609C02DE20C7B613F662AD6974755CB0` |

---

## 2. Tailles Exactes sur Disque & Garde-fous de Modularité

- **0 fichier Rust > 204 800 octets** (`find src -name '*.rs' -size +200k` : aucun résultat).
- **0 `#[allow(dead_code)]` ajouté** (`grep` sur les 12 fichiers R2 : aucun résultat).
- **0 exception ajoutée** dans `ALLOWED_UNMAPPED_RPCS` (aucune constante de ce nom n'existe dans le dépôt ; aucune exception n'a été créée).
- Aucun `#[allow(...)]` n'a été ajouté dans les fichiers R2.

### 2.1 Nouveaux fichiers (12)

| Fichier | Octets | Plafond | Statut |
|---|---:|---:|---|
| `src/channel_plan/mod.rs` | 10 654 | < 16 000 | PASS |
| `src/channel_plan/store.rs` | 23 536 | < 24 000 | PASS |
| `src/channel_plan/store_items.rs` | 22 681 | < 26 000 | PASS |
| `src/channel_plan/launch.rs` | 12 145 | < 20 000 | PASS |
| `src/channel_plan/tests.rs` | 19 554 | < 28 000 | PASS |
| `src/agent_cli/channel_plan.rs` | 9 209 | < 14 000 | PASS |
| `src/ui_bridge/channel_plan.rs` | 12 693 | < 16 000 | PASS |
| `src/agent_registry/catalog_cli_channel_plan.rs` | 13 071 | < 16 000 | PASS |
| `schemas/channel-plan-pillar-request.v1.schema.json` | 965 | — | PASS |
| `schemas/channel-plan-item-request.v1.schema.json` | 3 526 | — | PASS |
| `schemas/channel-plan-reorder-request.v1.schema.json` | 617 | — | PASS |
| `schemas/channel-plan-launch-request.v1.schema.json` | 712 | — | PASS |

### 2.2 Fichiers existants modifiés

| Fichier | Octets | Plafond | Statut |
|---|---:|---:|---|
| `src/agent_cli.rs` | 69 289 | < 69 632 | PASS |
| `src/ui_bridge/handlers.rs` | 24 178 | < 25 000 | PASS |
| `src/active_planner/store_ops.rs` | 28 803 | < 29 000 | PASS |
| `src/active_planner/plan_evolution.rs` | 17 158 | < 18 500 | PASS |
| `src/active_planner/mission.rs` | 12 646 | < 16 000 | PASS |
| `src/desktop_main.rs` | 9 821 | — | PASS |
| `src/ui_bridge/mod.rs` | 45 718 | — | PASS |
| `src/agent_registry/mod.rs` | 18 458 | — | PASS |
| `src/agent_cli/schemas.rs` | 40 549 | — | PASS |
| `src/agent_cli/active_planner.rs` | 12 322 | — | PASS |
| `src/ui_bridge/active_planner.rs` | 17 570 | — | PASS |
| `src/ui_bridge/parity_contract_tests.rs` | 15 356 | — | PASS |

**Note d'écart assumé :** `src/active_planner/mission.rs` a reçu une modification chirurgicale de 3 lignes non listée dans l'inventaire de la spec. Elle est nécessaire au test 8 (« `next_mission` contenant `topic-seed` ») : le digeste de skill de la mission utilise désormais le premier slug de `applied_project_skill_slugs` quand aucun skill de niche n'est résolu. Aucun autre comportement ne change.

---

## 3. Livrables Fonctionnels

- **Étape 1 :** constantes métier, `TopicSkillSeed`, `ChannelPillarRecord`, `ChannelPlanItemRecord`, `ChannelPlanStatusCounts`, `ChannelPlanSummary`, `ChannelPlanGapBrief`, `ChannelPlanBoard`, `LaunchItemReport`, `PlanError`, helpers (`normalize_keys`, `split_channel_id`, `parse_payload`, `validate_slug`, `text_between`, `text_list`, `validate_iso_date`).
- **Étape 2 :** schéma SQLite auto-initialisé (`0` octet dans `src/storage.rs`), `ChannelPlanStore` (`open`, `from_path` de test), isolation `(account_id, channel_id)` + `ensure_unlocked`, `summary`/`summary_json`, `board`, `list_pillars`, `upsert_pillar`, `delete_pillar`.
- **Étape 3 :** `list_items`, `get_item`, `upsert_item`, `set_item_status`, `reorder_items` (transaction + rollback), `delete_item`, `create_item_from_video` (outlier + patterns → `projectSkillSeed.rulesAdd`).
- **Étape 4 :** `launch_item` transactionnel (projet existant ou créé, binding `production`, `active_project_id`, plan contextualisé, skill `topic-seed`), boucle de retour SQL sans cycle (`store_ops`, `plan_evolution`), événements `channel_plan.updated`.
- **Étape 5 :** 13 CLI ↔ 13 RPC ↔ 13 SSOT, 4 schémas v1, `request_payload` testé sur les 4 méthodes, mise à jour de session `ui_bridge` au lancement.
- **Étape 6 :** 12 tests hors-ligne (SQLite temporaire, aucun Bun, aucun réseau).

---

## 4. Résultats Séquentiels des Portes de Validation (`--jobs 2`)

| # | Porte | Résultat | Détail exact |
|---:|---|---|---|
| 1 | Fichiers protégés (`git diff --stat` + SHA-256) | **PASS (rc=0)** | 0 ligne de diff, SHA-256 identiques |
| 2 | Tailles & `#[allow(dead_code)]` | **PASS (rc=0)** | Tous les plafonds respectés, 0 `#[allow(dead_code)]` |
| 3 | `cargo clippy --bins --tests --jobs 2 -- -D warnings` | **PASS (rc=0)** | `Finished dev profile` — 0 warning, 0 error |
| 4 | `cargo test ... channel_plan --jobs 2` | **PASS (rc=0)** | `16 passed; 0 failed` (12 tests plan + 2 registre + 2 RPC) |
| 5 | `cargo test ... ui_bridge::channel_plan --jobs 2` | **PASS (rc=0)** | `2 passed; 0 failed` |
| 6 | `cargo test ... active_planner --jobs 2` | **PASS (rc=0)** | `36 passed; 0 failed` |
| 7 | `cargo test ... niche_forge --jobs 2` | **PASS (rc=0)** | `14 passed; 0 failed` |
| 8 | `cargo test ... agent_registry --jobs 2` | **PASS (rc=0)** | `25 passed; 0 failed` (23 + 2 parité channel_plan) |
| 9 | `cargo test ... schemas --jobs 2` | **PASS (rc=0)** | `22 passed; 0 failed` |
| 10 | `cargo test ... parity_contract_tests --jobs 2` | **PASS (rc=0)** | `3 passed; 0 failed` |

---

## 5. Limites de Vérification

- Aucun écran UI v2 n'a été ouvert ni contrôlé (Lot R2 n'ajoute aucune modification frontend ; `resources/ui-v2/` est intact).
- Le chemin de création réelle de projet (`project_coordinator::run`, runtime Bun) n'a pas été exécuté. La logique atomique est couverte par `launch_item_with_creator` avec un créateur injecté hors-ligne.
- Les 13 commandes CLI n'ont pas été lancées sur la vraie base utilisateur ; elles sont couvertes par les tests unitaires de dispatch et de parité.

---

## 6. Revalidation post-audit R2

**Date :** 2026-12-13  
**Entrée :** `LOT-R2-AUDIT.md` — 5 correctifs chirurgicaux appliqués (dont les 3 bloquants).  
**Verdict :** **PASS — 9/9 portes, code retour 0 sur chacune, `--jobs 2`.**

### 6.1 Correctifs appliqués

| # | Correctif | Fichiers touchés |
|---:|---|---|
| 1 | `channelId` extrait avant `deny_unknown_fields` (`extract_channel_id`) | `src/channel_plan/mod.rs`, `src/agent_cli/channel_plan.rs`, `src/ui_bridge/channel_plan.rs` |
| 2 | Slug de pilier unique par chaîne (`WHERE channel_id=?1 AND slug=?2`) | `src/channel_plan/store.rs` |
| 3 | Garde `channel_not_active`, `active_project_id` persisté dans les deux branches, push `workspace.changed` / `project.changed` canonique / `projects.updated` bootstrap / `active_planner.updated` en `ActivePlannerSummary` | `src/channel_plan/launch.rs`, `src/ui_bridge/channel_plan.rs`, `src/ui_bridge/handlers.rs`, `src/agent_cli/channel_plan.rs` |
| 4 | `upsert_item` partiel préservant les champs `Option`, garde `project_required_for_publish`, `validate_iso_date` calendaire, enveloppe `"id"` sur `launch`, `"value": {}` | `src/channel_plan/store_items.rs`, `src/channel_plan/mod.rs`, `src/ui_bridge/channel_plan.rs`, `schemas/channel-plan-item-request.v1.schema.json` |
| 5 | Tests durcis (slug partagé inter-chaînes, update partiel, `project_required_for_publish`, date impossible, `extract_channel_id`, `channel_not_active`, enveloppe `"id"`) | `src/channel_plan/tests.rs`, `src/ui_bridge/channel_plan.rs` |

**Écart assumé (1 ligne, hors liste de l'audit) :** dans `src/ui_bridge/handlers/shell_handlers.rs`, `pub(super) fn build_bootstrap_payload` devient `pub(crate) fn` pour rendre possible le ré-export demandé `pub(super) use shell_handlers::build_bootstrap_payload;` dans `handlers.rs` (Rust interdit de réexporter une fonction plus privée que le ré-export). Aucun autre comportement ne change.

### 6.2 Fichiers protégés (0 modification)

`git diff --stat` sur les cibles protégées ne renvoie aucune ligne. SHA-256 identiques au rapport initial.

| Fichier protégé | SHA-256 vérifié |
|---|---|
| `Cargo.toml` | `42E1B821A26AD97F89A70E99B44D6D83D4C51F87390A2436FE2C65E4FF38AE5B` |
| `Cargo.lock` | `A77D0E2738BA3A932DCCE79CDA795F3748AF3119CC457EB9FA2E7F757E974A66` |
| `src/storage.rs` | `12BD6CE761EF85989BF569140294CF3C35BEACBD1D1EB74FBEB8627964BBD70A` |
| `src/active_planner/tests.rs` | `BF0243C9299FB83549B758CB12AB3A5956A73B10199CDF054AE41B7245F8AFF9` |
| `resources/ui-v2/` | 0 fichier modifié |
| `scripts/bridge-watch.ps1` | `7DA8D0DAFFACFA164B1D6CE9DF03A327609C02DE20C7B613F662AD6974755CB0` |

### 6.3 Tailles sur disque après corrections

`find src -name '*.rs' -size +200k` : aucun résultat. `grep -rn "allow(dead_code)"` sur les fichiers R2 : aucun résultat.

| Fichier | Octets | Plafond | Statut |
|---|---:|---:|---|
| `src/channel_plan/mod.rs` | 12 133 | < 16 000 | PASS |
| `src/channel_plan/store.rs` | 23 461 | < 24 000 | PASS |
| `src/channel_plan/store_items.rs` | 24 907 | < 26 000 | PASS |
| `src/channel_plan/launch.rs` | 12 510 | < 20 000 | PASS |
| `src/channel_plan/tests.rs` | 21 718 | < 28 000 | PASS |
| `src/agent_cli/channel_plan.rs` | 10 211 | < 14 000 | PASS |
| `src/ui_bridge/channel_plan.rs` | 13 319 | < 16 000 | PASS |
| `src/ui_bridge/handlers.rs` | 24 234 | < 25 000 | PASS |
| `src/agent_cli.rs` | 69 289 | < 69 632 | PASS |

### 6.4 Portes exécutées dans l'ordre (`--jobs 2`)

| # | Porte | Résultat | Détail exact |
|---:|---|---|---|
| 1 | Fichiers protégés + tailles + `#[allow(dead_code)]` | **PASS (rc=0)** | 0 ligne de diff, 6 SHA-256/états conformes, tous plafonds respectés, 0 `#[allow(dead_code)]`, 0 fichier > 204 800 o |
| 2 | `cargo clippy --bins --tests --jobs 2 -- -D warnings` | **PASS (rc=0)** | `Finished dev profile` — 0 warning, 0 error |
| 3 | `cargo test ... channel_plan --jobs 2` | **PASS (rc=0)** | `16 passed; 0 failed` (1462 filtrés) |
| 4 | `cargo test ... ui_bridge::channel_plan --jobs 2` | **PASS (rc=0)** | `2 passed; 0 failed` (1476 filtrés) |
| 5 | `cargo test ... active_planner --jobs 2` | **PASS (rc=0)** | `36 passed; 0 failed` (1442 filtrés) |
| 6 | `cargo test ... niche_forge --jobs 2` | **PASS (rc=0)** | `14 passed; 0 failed` (1464 filtrés) |
| 7 | `cargo test ... agent_registry --jobs 2` | **PASS (rc=0)** | `25 passed; 0 failed` (1453 filtrés) |
| 8 | `cargo test ... schemas --jobs 2` | **PASS (rc=0)** | `22 passed; 0 failed` (1456 filtrés) |
| 9 | `cargo test ... parity_contract_tests --jobs 2` | **PASS (rc=0)** | `3 passed; 0 failed` (1475 filtrés) |

### 6.5 Limites de cette revalidation

- Aucun écran UI v2 n'a été ouvert : les nouveaux formats `workspace.changed`, `project.changed` et `projects.updated` sont conformes au code appelant existant (`shellPushHandlers.ts` / `projects_handlers.rs`) mais n'ont pas été observés dans l'interface.
- Les commandes CLI n'ont pas été lancées sur la vraie base utilisateur ; le chemin `channelId`/`extract_channel_id` est couvert par les tests unitaires et par `request_payload`.
- La création réelle de projet (`project_coordinator::run`) n'a pas été exécutée ; le lancement est couvert par `launch_item_with_creator` hors-ligne.
