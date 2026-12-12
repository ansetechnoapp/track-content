# LOT-F2-SPEC — Moteur Planificateur Actif sur Rails, Colis de Mission Borné & Vérificateurs Déterministes Rust pour Petits Agents

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-12  
**Plan parent :** `native/track-content-desktop/docs/niche-planner-evolution/MASTER-PLAN.md`  
**Prérequis validés :** Lot F1 (`src/niche_forge/`), Lots N1–N4 (`src/workspace_hub/`, `src/creators_radar/`, `src/capability_lab/`, `src/autopilot/`).  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/niche-planner-evolution/LOT-F2-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs` *(203 436 o — 0 octet ajouté)*
- `native/track-content-desktop/resources/ui-v2/` *(aucune modification frontend dans Lot F2 — réservé aux Lots F3 et F4)*
- `native/track-content-desktop/src/editing_studio/composition.rs` *(152 056 o — lecture seule via `StudioStore::list_compositions`)*
- `scripts/bridge-watch.ps1`

### Plafonds de modularité obligatoires
- **0 fichier Rust > 200 Ko** (204 800 octets).
- Chaque nouveau fichier sous `src/active_planner/` **< 32 000 octets**.
- `src/agent_cli.rs` < 70 000 octets ; `src/ui_bridge/handlers.rs` < 25 000 octets.
- **Zéro `#[allow(dead_code)]` ajouté.**
- **Zéro exception ajoutée** dans `ALLOWED_UNMAPPED_RPCS` (`agent_full_coverage_contract`).

### Nouveaux fichiers à créer (12 fichiers)
1. `native/track-content-desktop/src/active_planner/mod.rs` *(constantes enums, DTOs publics `ActivePlanRecord`, `ActivePlanStepRecord`, `PlanCheckResult`, `StepReceiptRecord`, `ActivePlanDetail`, `ActivePlannerSummary`, `MissionPacket`, `MissionSkillDigest`, `MissionStyleHints`, `StepCompletionReport`, `PlannerError` — < 15 Ko)*
2. `native/track-content-desktop/src/active_planner/store.rs` *(store SQLite auto-initialisé `ActivePlannerStore`, DDL des 3 tables `active_plans`, `active_plan_steps`, `active_plan_receipts`, contexte `(account_id, channel_id)` + verrou PIN N1, `status`, `list_plans`, `show_plan`, `list_receipts`, `sync_decisions_for_project` — < 28 Ko)*
3. `native/track-content-desktop/src/active_planner/store_ops.rs` *(mutations agent : `init_plan`, `next_mission` avec plafond strict `<= 6 000` octets, `complete_step` + escalade auto à `max_attempts` vers `AutopilotStore`, `block_step`, `insert_step`, `skip_step` — < 30 Ko)*
4. `native/track-content-desktop/src/active_planner/verifier.rs` *(moteur déterministe pur des 10 `AutoCheckSpec` sur la vraie `Composition` SQLite, le disque, `AutopilotStore` et le reçu d'étape, plus générateur de diagnostic chirurgical FR — < 24 Ko)*
5. `native/track-content-desktop/src/active_planner/tests.rs` *(min. 12 tests unitaires et d'intégration hors-ligne sur bases SQLite temporaires isolées, incluant simulation bout-en-bout d'un petit agent — < 28 Ko)*
6. `native/track-content-desktop/src/agent_cli/active_planner.rs` *(10 routes CLI déterministes `active-planner *` avec notification WebSocket `active_planner.updated` + `autopilot.updated` — < 16 Ko)*
7. `native/track-content-desktop/src/ui_bridge/active_planner.rs` *(10 handlers JSON-RPC `active_planner.*` + émission `PushEvent` — < 16 Ko)*
8. `native/track-content-desktop/src/agent_registry/catalog_cli_active_planner.rs` *(enregistrement SSOT des 10 commandes CLI `cli.active_planner.*` sous `Domain::Runs` avec parité RPC 1:1 — < 14 Ko)*
9. `native/track-content-desktop/schemas/active-planner-init-request.v1.schema.json`
10. `native/track-content-desktop/schemas/active-planner-complete-request.v1.schema.json`
11. `native/track-content-desktop/schemas/active-planner-block-request.v1.schema.json`
12. `native/track-content-desktop/schemas/active-planner-insert-step-request.v1.schema.json`

### Fichiers existants à modifier (9 fichiers — modifications chirurgicales)
1. `native/track-content-desktop/src/ui_bridge/niche_forge.rs` *(Étape 0.1 : tolérer `params = null` sur `niche_forge.template.compile`)*
2. `native/track-content-desktop/src/niche_forge/compiler.rs` *(Étape 0.2 : dédoublonner `human_decision_resolved` dans `compile_auto`)*
3. `native/track-content-desktop/src/desktop_main.rs` *(déclarer `pub mod active_planner;` après `pub mod niche_forge;`)*
4. `native/track-content-desktop/src/agent_cli.rs` *(déclarer `mod active_planner;`, router `["active-planner", rest @ ..]` et ajouter 1 ligne dans `print_help()`)*
5. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer les 4 schémas `active-planner-*.v1.schema.json` dans `SCHEMAS`)*
6. `native/track-content-desktop/src/agent_registry/mod.rs` *(déclarer `pub mod catalog_cli_active_planner;` et l'inclure dans `registry()`)*
7. `native/track-content-desktop/src/ui_bridge/mod.rs` *(déclarer `pub mod active_planner;` après `pub mod niche_forge;`)*
8. `native/track-content-desktop/src/ui_bridge/handlers.rs` *(router `m if m.starts_with("active_planner.") => super::active_planner::dispatch(m, &request.params, context, &mut events)`)*
9. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter tous les nouveaux fichiers Rust et schémas de `active_planner` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

---

## Étape 0 — 2 Micro-finitions issues de l'audit Lot F1

1. **`src/ui_bridge/niche_forge.rs` (`niche_forge.template.compile`) :**
   - Si `params.is_null()` (ou si `params.get("request").is_some_and(Value::is_null)`), appeler `store.compile_template(channel, None)` au lieu d'échouer dans `split_channel_id`.
2. **`src/niche_forge/compiler.rs` (`compile_auto`) :**
   - Avant `checks.push(gate_check)` pour `human_decision_resolved`, vérifier `if !checks.iter().any(|c| c.kind == "human_decision_resolved")` afin d'éviter tout doublon si un Niche Skill de la phase déclare déjà ce contrôle.

---

## Étape 1 — Socle SQLite & Contrat d'Exécution `src/active_planner/`

### 1.1 Schéma SQLite auto-initialisé dans `ActivePlannerStore::initialize(&self)`
Ne **pas** modifier `src/storage.rs`. Configurer `database.connection.busy_timeout(Duration::from_secs(2))` puis exécuter `execute_batch` :

```sql
CREATE TABLE IF NOT EXISTS active_plans (
    plan_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    project_id TEXT NOT NULL UNIQUE,
    run_id TEXT,
    template_id TEXT NOT NULL,
    template_version INTEGER NOT NULL DEFAULT 1,
    style_profile_version INTEGER NOT NULL DEFAULT 0,
    title TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active',
    current_step_id TEXT,
    total_steps INTEGER NOT NULL DEFAULT 0,
    completed_steps INTEGER NOT NULL DEFAULT 0,
    last_agent_id TEXT NOT NULL DEFAULT '',
    last_note TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_active_plans_channel
    ON active_plans(account_id, channel_id, status, updated_at_ms DESC);

CREATE TABLE IF NOT EXISTS active_plan_steps (
    step_id TEXT PRIMARY KEY,
    plan_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    step_key TEXT NOT NULL,
    order_index INTEGER NOT NULL,
    phase TEXT NOT NULL,
    title TEXT NOT NULL,
    objective TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'pending',
    requires_human_gate INTEGER NOT NULL DEFAULT 0,
    decision_kind TEXT,
    linked_decision_id TEXT,
    skill_slug TEXT,
    allowed_commands_json TEXT NOT NULL DEFAULT '[]',
    auto_checks_json TEXT NOT NULL DEFAULT '[]',
    attempt_count INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 3,
    last_check_results_json TEXT NOT NULL DEFAULT '[]',
    last_error TEXT NOT NULL DEFAULT '',
    artifact_summary TEXT NOT NULL DEFAULT '',
    artifact_paths_json TEXT NOT NULL DEFAULT '[]',
    preview_meta_json TEXT NOT NULL DEFAULT '{}',
    started_at_ms INTEGER,
    completed_at_ms INTEGER,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE(plan_id, step_key)
);

CREATE INDEX IF NOT EXISTS idx_active_plan_steps_order
    ON active_plan_steps(plan_id, order_index ASC);

CREATE TABLE IF NOT EXISTS active_plan_receipts (
    receipt_id TEXT PRIMARY KEY,
    plan_id TEXT NOT NULL,
    step_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    attempt_number INTEGER NOT NULL,
    agent_id TEXT NOT NULL DEFAULT '',
    outcome TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    metrics_json TEXT NOT NULL DEFAULT '{}',
    check_results_json TEXT NOT NULL DEFAULT '[]',
    artifacts_json TEXT NOT NULL DEFAULT '[]',
    created_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_active_plan_receipts_project
    ON active_plan_receipts(project_id, created_at_ms DESC);
```

### 1.2 Isolation, Verrou PIN N1 & Constructeur de Test Isolé
- Toutes les opérations résolvent `(account_id, channel_id)` via `WorkspaceHubStore::bootstrap_summary()`.
- Si un `project_id` possède déjà un plan dans un autre compte ou une autre niche → erreur `"project_scope_mismatch"`.
- Toute mutation vérifie `ensure_unlocked()` (`"account_locked"` si le compte actif est verrouillé).
- Exposer `#[cfg(test)] pub(crate) fn from_path(path: &std::path::Path) -> PlannerResult<Self>` ouvrant `Database::open_at(path)`, `WorkspaceHubStore::from_database(...)`, `NicheForgeStore::from_path(path)` et `AutopilotStore::from_isolated(...)` sur la même base SQLite temporaire afin de tester la chaîne complète **NicheForge → ActivePlanner → Verifier (Composition réelle) → Autopilot (Décision humaine)** 100 % hors-ligne.

### 1.3 Instanciation Automatique du Plan (`init_plan`)
- Signature : `init_plan(&mut self, project_id: &str, payload: Option<&Value>) -> PlannerResult<ActivePlanDetail>`
- Payload optionnel (`active-planner-init-request.v1`) :
  - `title`: `Option<String>` (max 140 chars, défaut `template.title`)
  - `goalSummary`: `Option<String>` (max 2000 chars, transmis au run `autopilot`)
  - `agentId`: `Option<String>` (max 120 chars)
  - `reset`: `Option<bool>` (défaut `false` — si un plan existe déjà dans la même niche et `reset == false`, renvoie simplement `show_plan(project_id)` de façon idempotente)
  - `forceReset`: `Option<bool>` (défaut `false` — requis si le plan existant est `completed` et que `reset == true`)
  - `maxAttemptsPerStep`: `Option<u32>` (`1..=6`, défaut `3`)
- Comportement :
  1. Lit `forge.template_get(Some(&ctx.channel_id))?`. Si `None`, appelle automatiquement `forge.compile_template(Some(&ctx.channel_id), None)?` (garantit que même une niche toute neuve produit immédiatement ses 18 étapes atomiques).
  2. Démarre ou reprend le run `autopilot` du projet via `autopilot.start_or_resume_run(project_id, ...)` pour obtenir `run_id` (si le run est déjà `completed`, ne pas échouer : conserver `run_id = existing.run_id`).
  3. Insère `active_plans` + toutes les lignes `active_plan_steps` dans une transaction SQLite, en marquant l'étape `order_index == 1` à `status = "active"` (`started_at_ms = Some(now)`) et `current_step_id = Some(first_step_id)`.

### 1.4 Synchronisation Automatique des Décisions Humaines (`sync_decisions_for_project`)
Avant `show_plan`, `next_mission` et `complete_step`, exécuter une synchronisation idempotente légère :
- Pour chaque étape du projet en `status == "waiting_human"` qui possède `linked_decision_id = Some(dec_id)` :
  - Vérifie le statut de `dec_id` dans `AutopilotStore::list_decisions(Some(project_id), Some("all"))`.
  - Si la décision est `"resolved"` ou `"dismissed"` :
    - Si l'étape avait atteint `attempt_count >= max_attempts` (escalade anti-boucle), remettre `attempt_count = 0` pour redonner un budget propre à l'agent après déblocage humain.
    - Remettre l'étape à `status = "active"`, nettoyer `last_error`, et si plus aucune étape n'est `waiting_human` / `blocked`, remettre le plan à `status = "active"` et `current_step_id = Some(step.step_id)`.

### 1.5 Colis de Mission Borné pour Petit Agent (`next_mission`)
Objectif : qu'un petit modèle IA n'ait **jamais** besoin de lire 30 fichiers ni 25 skills globaux. Un seul appel `active-planner next [--project-id <id>]` lui donne tout ce qu'il faut, garanti **<= 6 000 octets JSON (< ~1 500 tokens)** :
- Résout le projet : `--project-id` si fourni, sinon le plan `active` ou `waiting_human` le plus récemment mis à jour dans la niche active (`plan_not_found` s'il n'y en a aucun).
- Exécute `sync_decisions_for_project`.
- Construit `MissionPacket` :
  - `planId`, `projectId`, `channelId`, `channelName`, `planStatus`
  - `progress`: `{ completedSteps, totalSteps, progressPct, currentPhase }`
  - `step`: `Option<MissionStep>` (`stepId`, `stepKey`, `orderIndex`, `phase`, `title`, `objective`, `status`, `attemptCount`, `maxAttempts`, `requiresHumanGate`, `decisionKind`, `linkedDecisionId`, `lastError`, `lastCheckResults`)
  - `nicheSkill`: `Option<MissionSkillDigest>` — **uniquement** le skill correspondant à `step.skill_slug` (avec `slug`, `title`, `objective`, `rules`, `parameters` compacté).
  - `styleHints`: `MissionStyleHints` — condensé court issu du `NicheStyleProfile` (ou `ChannelDna` en repli) : `styleTitle`, `targetCutIntervalSec`, `maxStaticSpanSec`, `targetLufs`, `defaultWorldId`, `hookTargetDurationSec`, `thumbnailMaxWords`, `avoidRules` (max 5).
  - `allowedCommands`: `Vec<String>` (les 2..=10 commandes autorisées pour cette étape).
  - `autoChecks`: `Vec<AutoCheckSpec>` (les contrôles exacts que Rust va vérifier à la clôture).
  - `previousStepSummary`: `Option<PreviousStepContext>` (`stepKey`, `title`, `artifactSummary` <= 300 chars, `artifactPaths` max 5).
  - `pendingHumanDecisions`: décisions `pending` du projet (max 3 résumés compacts) si le plan est `waiting_human`.
  - `completeCommandHint`: commande exacte prête à lancer (`track-content-desktop active-planner complete <project_id> <step_key> <receipt.json>`).
  - `budgetBytes`: taille réelle en octets du `MissionPacket` sérialisé, **strictement <= 6 000 octets** (si dépassement initial, tronquer dans l'ordre `nicheSkill.parameters` → `previousStepSummary.artifactSummary` → `styleHints.avoidRules` → `lastCheckResults` jusqu'à passer sous 6 000 octets).

---

## Étape 2 — Moteur de Vérification Déterministe Rust (`src/active_planner/verifier.rs`)

### 2.1 Contrat de requête `complete_step` (`active-planner-complete-request.v1`)
```json
{
  "agentId": "small-agent-v1",
  "summary": "Montage brut assemblé sur 14 plans sans chevauchement.",
  "artifacts": ["docs/scripts/hook.md"],
  "metrics": {
    "measuredLufs": -14.2,
    "maxStaticSpanSec": 2.9,
    "wordCount": 145
  },
  "flags": {
    "briefLocked": true
  },
  "previewMeta": {
    "kind": "timeline",
    "thumbnailPath": "captures/scene_03.png",
    "studioView": "montage_video",
    "timecodeSec": 18.5
  },
  "compositionId": "optional-comp-id"
}
```
*(`previewMeta` servira directement au Lot F3 pour afficher l'aperçu média et le bouton « Ouvrir dans le Studio » sur chaque carte de la Toile Futuriste.)*

### 2.2 Évaluation Déterministe des 10 `AutoCheckSpec`
Charger la `Composition` active du projet depuis `StudioStore::open_at_or_default` (via `StudioStore::list_compositions(project_id)` — choisir `compositionId` si précisé, sinon la composition ayant le plus grand `updated_at_ms`).

Chaque check produit `PlanCheckResult { kind, operator, label, passed, measured, message }` :

1. **`non_empty_artifact`** : passe si `summary.trim().chars().count() >= 10` OU si `artifacts` contient au moins 1 chaîne non vide.
2. **`file_exists`** :
   - Cibles : si `check.value` est une chaîne non vide, ce chemin ; sinon tous les chemins de `request.artifacts` (au moins 1 requis).
   - Passe si chaque chemin cible existe sur disque (`Path::is_file()`), n'utilise pas de segment parent malformé (`..` refusé si chemin relatif), et a `metadata.len() > 0`.
3. **`max_static_span_sec`** :
   - **Mesure sur la vraie `Composition` SQLite (prioritaire si composition avec clips visuels) :**
     - Collecter tous les clips visuels actifs (`video_clips`, `image_clips`, `text_clips`, `graphic_clips`, `quiz_clips` non présents dans `disabled_clip_ids`).
     - Construire la liste triée de tous les horodatages de « rupture visuelle » (`start_us` et `start_us + duration_us` de chaque clip visuel, `time_us` des `keyframes` de clips visuels, `start_us` et `end_us` des `stage_actions`, et timestamps des clés `stage_camera`).
     - Calculer l'écart maximal consécutif (en secondes) entre deux ruptures visuelles couvert par au moins un clip visuel (`max_span_sec`).
   - **Repli :** si aucune composition avec clips visuels n'existe, lire `metrics.maxStaticSpanSec` (ou `metrics.max_static_span_sec`). Si absent → `passed = false` avec message explicite.
   - Comparer `measured` au seuil `check.value` selon `operator` (`lte` par défaut).
4. **`target_lufs_range`** :
   - Lit `metrics.measuredLufs` (alias `measured_lufs`, `lufs`).
   - Vérifie `min <= measured <= max` avec `check.value = [min, max]` (`operator == "range"`), ou `lte`/`gte`/`eq` si nombre scalaire.
   - Si métrique absente → `passed = false` (*"Mesure LUFS manquante dans metrics.measuredLufs."*).
5. **`has_world_applied`** :
   - Inspecte `composition.stage_world` (sur la vraie `Composition` SQLite).
   - Si `check.value` est une chaîne non vide → passe ssi `stage_world.as_ref().map(|w| w.world_id.as_str()) == Some(expected)`.
   - Si `check.value` est `true` ou `operator == "exists"` → passe ssi `stage_world.is_some()`.
6. **`zero_clip_overlap`** :
   - Inspecte la vraie `Composition` SQLite (si aucune composition → `passed = false`, *"Aucune composition active à vérifier."*).
   - Regroupe par `track_id` les clips actifs (hors `disabled_clip_ids`) dans `video_clips` et `image_clips` ; trie par `start_us` et vérifie qu'aucun clip suivant n'a `next.start_us < prev.start_us + prev.duration_us`.
   - En cas de chevauchement → `passed = false`, diagnostic citant la piste et les deux `clip_id` en conflit.
7. **`min_clip_count`** :
   - Compte tous les clips non désactivés (`video_clips + image_clips + text_clips + graphic_clips + audio_clips`) dans la `Composition` active (ou `metrics.clipCount` si pas de composition). Compare avec `check.value` (`gte` par défaut).
8. **`min_word_count`** :
   - Lit `metrics.wordCount` (alias `word_count`) ; sinon, si `artifacts[0]` est un fichier texte lisible (`<= 512 Ko`), compte ses mots (`split_whitespace().count()`) ; sinon compte les mots de `request.summary`. Compare avec `check.value` (`gte` par défaut).
9. **`human_decision_resolved`** :
   - Interroge `AutopilotStore::list_decisions(Some(project_id), Some("all"))`.
   - Si `step.linked_decision_id` est défini : passe ssi cette décision a `status == "resolved"`.
   - Sinon : passe ssi il existe au moins une décision `status == "resolved"` pour `stage == step.phase` (ou `title` contenant `step.step_key`) ET aucune décision `blocking == true && status == "pending"` sur `stage == step.phase`.
   - Si échec → message clair indiquant à l'agent de demander d'abord une décision via `active-planner block` (ou `autopilot decisions request`) et d'attendre la validation humaine.
10. **`custom_receipt_flag`** :
    - Si `check.value` est `{ "key": "<k>", "expected": <v> }`, lit `flags[k]` ou `metrics[k]` et applique `operator` (`exists | eq | gte | lte`). Si `check.value` est une chaîne `<k>`, vérifie que `flags[k] == true` (ou présent pour `exists`).

### 2.3 Comportement en cas d'Échec & Escalade Automatique Anti-Boucle
Lors de `complete_step` :
- Si **tous** les checks passent (`all_passed == true`) :
  - `outcome = "passed"`, étape courante → `status = "done"`, `completed_at_ms = Some(now)`, `last_error = ""`.
  - Recalcule `completed_steps` (`COUNT` des étapes `done` ou `skipped`).
  - Active la prochaine étape `pending` (plus petit `order_index`), renseigne `started_at_ms = Some(now)` et `plan.current_step_id = Some(next_step_id)`.
  - Si plus aucune étape restante → `plan.status = "completed"`, `plan.current_step_id = None`.
  - Retourne `StepCompletionReport { passed: true, escalated: false, decisionId: None, step, nextStep, plan, checkResults, diagnostic: "" }`.
- Si **au moins 1** check échoue (`all_passed == false`) :
  - Incrémente `step.attempt_count += 1`.
  - Compose `diagnostic` concis listant chaque check échoué et sa cause mesurée.
  - **Si `step.attempt_count >= step.max_attempts` :**
    - Appelle `AutopilotStore::request_decision(project_id, ...)` avec `stage = step.phase`, `kind = step.decision_kind.unwrap_or("review_segment")`, `blocking = true`, `title = format!("Déblocage étape : {}", step.title)`, `prompt = diagnostic`, `requestedByAgent = agent_id` (et si `kind == "choice"`, fournit 2 options génériques `"continue_with_adjustments"` / `"skip_step"` pour respecter la validation `2..=6` options d'`AutopilotStore`).
    - Passe `step.status = "waiting_human"`, `step.linked_decision_id = Some(decision.decision_id)`, `plan.status = "waiting_human"`, `outcome = "escalated"`.
    - Retourne `StepCompletionReport { passed: false, escalated: true, decisionId: Some(...), ... }` (l'appelant CLI/RPC pousse à la fois `active_planner.updated` et `autopilot.updated`).
  - **Sinon (`attempt_count < max_attempts`) :**
    - Garde `step.status = "active"`, `outcome = "failed"`, enregistre `last_error = diagnostic` et `last_check_results`, et renvoie `StepCompletionReport { passed: false, escalated: false, ... }` afin que le petit agent corrige et relance.

### 2.4 Autres Opérations Agent (`block_step`, `insert_step`, `skip_step`)
- **`block_step(project_id, step_id_or_key, payload)` (`active-planner-block-request.v1`) :**
  - `reason` (1..=1000 chars), `agentId` optionnel, `requestDecision` (bool, défaut `false`), `decision` (objet optionnel `{ kind, title, prompt, options, targetScreen, targetStudioView, targetTimecodeSec, expectedAssetKind, blocking }`).
  - Si `requestDecision == true` (ou `decision.is_some()`), crée la carte dans `AutopilotStore::request_decision`, lie `step.linked_decision_id`, et passe étape + plan en `waiting_human`.
  - Sinon passe étape en `blocked` et plan en `paused`, enregistre `last_error = reason`.
- **`insert_step(project_id, payload)` (`active-planner-insert-step-request.v1`) :**
  - Plafond strict : **40 étapes max** par plan (`plan_step_limit_reached`).
  - Insère une nouvelle étape `pending` juste après `afterStepKey` (ou après l'étape active courante si omis), valide unicité de `stepKey`, phase, `autoChecks`, et décale proprement `order_index` des étapes suivantes dans une transaction SQLite.
- **`skip_step(project_id, step_id_or_key, reason)` :**
  - Refuse (`human_gate_required`) si `step.requires_human_gate == true` et qu'aucune décision n'est résolue.
  - Passe l'étape à `skipped`, met à jour `completed_steps`, et si c'était l'étape active, active la suivante (ou passe le plan à `completed`).

---

## Étape 3 — Parité 100 % Agent-First : 10 CLI, 10 RPC, 4 Schémas JSON v1 & Registre SSOT

### 3.1 Schémas JSON v1 (`native/track-content-desktop/schemas/`)
Créer 4 schémas Draft 2020-12 stricts (`additionalProperties: false` au niveau racine) et les déclarer dans `SCHEMAS` de `src/agent_cli/schemas.rs` :
1. `active-planner-init-request.v1.schema.json`
2. `active-planner-complete-request.v1.schema.json`
3. `active-planner-block-request.v1.schema.json`
4. `active-planner-insert-step-request.v1.schema.json`

### 3.2 Commandes CLI (`src/agent_cli/active_planner.rs` + routage dans `src/agent_cli.rs`)
Exposer exactement ces **10 routes déterministes** (sortie JSON via `super::print_json` ; chaque mutation pousse `active_planner.updated`, et `init` / `block` / escalade `complete` poussent aussi `autopilot.updated`) :
1. `active-planner status [--project-id <id>]`
2. `active-planner list [--channel-id <id>] [--status <status>]`
3. `active-planner init <project-id> [<request.json>]`
4. `active-planner show <project-id>`
5. `active-planner next [--project-id <id>]`
6. `active-planner complete <project-id> <step-id-or-key> <request.json>`
7. `active-planner block <project-id> <step-id-or-key> <request.json>`
8. `active-planner insert-step <project-id> <request.json>`
9. `active-planner skip <project-id> <step-id-or-key> [--reason <text>]`
10. `active-planner receipts <project-id> [--step-id <id>] [--limit <n>]`

### 3.3 Handlers RPC UI v2 (`src/ui_bridge/active_planner.rs` + dispatch dans `src/ui_bridge/handlers.rs`)
Exposer les **10 méthodes RPC 1:1** (acceptant `camelCase` et `snake_case`, tolérant `params = null` ou objet vide sur `status`/`list`/`next`/`init`) :
- `active_planner.status`
- `active_planner.list`
- `active_planner.init` *(pousse `active_planner.updated` + `autopilot.updated`)*
- `active_planner.show`
- `active_planner.next`
- `active_planner.complete` *(pousse `active_planner.updated` + `autopilot.updated` si escalade)*
- `active_planner.block` *(pousse `active_planner.updated` + `autopilot.updated` si décision créée)*
- `active_planner.insert_step`
- `active_planner.skip`
- `active_planner.receipts`

### 3.4 Registre SSOT (`src/agent_registry/catalog_cli_active_planner.rs`)
Enregistrer les **10 commandes CLI** (`cli.active_planner.*`) sous `Domain::Runs` avec :
- `ui_rpc_equivalents` 1:1 exact sur `active_planner.*` (**0 exception** ajoutée à `ALLOWED_UNMAPPED_RPCS`),
- `schema_id` pointant vers les 4 nouveaux schémas `active-planner-*.v1`,
- `keywords` bilingues FR/EN (`planner`, `planificateur`, `plan`, `actif`, `etape`, `step`, `mission`, `next`, `complete`, `verifier`, `check`, `petit agent`, `rails`, `escalade`, `sidebar`, `canvas`),
- test unitaire dédié vérifiant la parité exacte des 10 commandes et des 4 schémas.

---

## Étape 4 — Suite de Tests Obligatoires (`src/active_planner/tests.rs` — min. 12 tests hors-ligne)

Tous les tests tournent sur un répertoire temporaire isolé (`std::env::temp_dir()`), **sans réseau** :
1. `init_plan_auto_compiles_missing_niche_template_creates_18_steps_and_is_idempotent` : initialise un plan sur une niche vierge sans gabarit préalable → compile automatiquement les 18 étapes, active l'étape 1, vérifie l'idempotence d'un second `init_plan`, puis vérifie `reset: true`.
2. `next_mission_returns_bounded_packet_under_6000_bytes_with_single_niche_skill_and_style_hints` : crée 3 Niche Skills (dont un avec `parameters` volontairement volumineux ~5 Ko), vérifie que `next_mission` ne renvoie que le skill de l'étape active, inclut `styleHints` et `completeCommandHint`, et garantit `budgetBytes <= 6000` (et taille JSON sérialisée réelle `<= 6000`).
3. `complete_step_passes_non_empty_artifact_file_exists_and_min_word_count_and_advances_step` : crée un fichier temporaire réel contenant 120 mots, valide `complete_step`, vérifie l'enregistrement dans `active_plan_receipts`, le passage à `done` et l'activation automatique de l'étape 2 avec `previousStepSummary`.
4. `verifier_checks_real_composition_for_max_static_span_has_world_and_zero_clip_overlap` : crée une vraie `Composition` SQLite via `StudioStore::save_composition` avec 2 clips qui se chevauchent et sans `stage_world` → `complete_step` échoue avec diagnostic citant les `clip_id` en conflit et le `world_id` manquant ; corrige la `Composition` (clips non chevauchants espacés de 2,5 s + `stage_world: "noir-archive"`) → `complete_step` passe.
5. `verifier_checks_target_lufs_range_min_clip_count_and_custom_receipt_flag` : teste l'échec puis la réussite de `target_lufs_range` (`-18.0` refusé, `-14.2` accepté), `min_clip_count` et `custom_receipt_flag`.
6. `complete_step_auto_escalates_to_human_decision_after_three_failed_attempts` : échoue 3 fois de suite sur la même étape → `attempt_count == 3`, `escalated == true`, `decisionId.is_some()`, étape + plan passent en `waiting_human` et une carte bloquante existe réellement dans `AutopilotStore`.
7. `resolving_human_decision_auto_resyncs_step_back_to_active_and_resets_attempts` : résout la carte humaine créée au test précédent via `AutopilotStore::resolve_decision` → `next_mission` resynchronise automatiquement l'étape en `active` (`attempt_count == 0`), puis `complete_step` avec `human_decision_resolved` passe.
8. `block_step_with_request_decision_creates_autopilot_card_and_pauses_without_decision` : teste les deux modes de `block_step` (`requestDecision: true` → `waiting_human` + carte ; `requestDecision: false` → `blocked` / plan `paused`).
9. `insert_step_reorders_subsequent_steps_and_enforces_40_step_cap` : insère une sous-étape corrective après `step_1`, vérifie la renumérotation `1..=N+1`, le rejet d'un `stepKey` dupliqué et la borne maximale à 40 étapes.
10. `skip_step_advances_optional_step_but_blocks_unresolved_human_gate` : vérifie qu'une étape sans gate peut être sautée (`skipped`) alors qu'une étape avec `requires_human_gate == true` sans décision résolue renvoie `human_gate_required`.
11. `active_planner_enforces_channel_isolation_and_account_pin_lock` : vérifie zéro fuite entre 2 niches et le rejet `account_locked` sur toutes les mutations quand le compte est verrouillé.
12. `small_agent_loop_completes_custom_multi_step_plan_and_validates_all_four_v1_schemas` : compile un gabarit custom de 4 étapes (dont 1 gate humain), simule un **petit agent** bouclant uniquement sur `next_mission` → `complete_step` (avec résolution humaine sur le gate) jusqu'à `plan.status == "completed"`, ET valide des payloads valides/invalides contre les 4 schémas JSON v1 via `jsonschema::validator_for`.

---

## Étape 5 — Portes de Validation Séquentielles Obligatoires & Rapport

Exécuter séquentiellement dans cet ordre (sans sauter aucune porte) :
1. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
2. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop active_planner --jobs 2` → **≥ 13/13 PASS** (12 tests store/verifier + 1 test catalogue)
3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop niche_forge --jobs 2` → **PASS** (incluant les 2 micro-finitions Étape 0)
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop autopilot --jobs 2` → **PASS**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2` → **PASS** (incluant `agent_full_coverage_contract`)
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **PASS**
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas --jobs 2` → **PASS** (`every_schema_file_on_disk_is_indexed`)
8. Reconstruire `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` puis exécuter les smoke tests CLI réels :
   - `track-content-desktop.exe active-planner status`
   - `track-content-desktop.exe agent search "planificateur actif mission verifier petit agent"` *(vérifier que les 10 commandes `cli.active_planner.*` remontent en tête)*
9. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS**
10. Rédiger `native/track-content-desktop/docs/niche-planner-evolution/LOT-F2-REPORT.md` avec : liste des fichiers créés/modifiés + tailles exactes en octets, résultats exacts de chaque porte de validation, preuve `0 #[allow(dead_code)]`, et preuve que les fichiers protégés sont restés intacts.
