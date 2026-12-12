# LOT-N4-SPEC — Orchestrateur Autopilote (7 Étapes), Boîte de Décisions Humaines (`Agent Pilote <-> Humain Assistant`) & Clôture N1–N4

> **Destinataire :** Agent d'implémentation local.
> **Date :** 2026-12-12
> **Plan parent :** `native/track-content-desktop/docs/channel-autopilot-evolution/MASTER-PLAN.md`
> **Prérequis validés :** Lots N1 (`workspace_hub`), N2 (`creators_radar`) et N3 (`capability_lab`)
> **Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/channel-autopilot-evolution/LOT-N4-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs` *(203 436 o — 0 octet ajouté)*
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` *(44 995 o)*
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` *(31 917 o)*
- `scripts/bridge-watch.ps1`
- **Hors périmètre strict :** ne créer aucune maquette/capture dans `design/` et ne pas modifier `docs/interface-ui-ux-reference.md`.

### Plafonds de modularité obligatoires
- **0 fichier Rust > 200 Ko** (`204 800` octets).
- **0 fichier UI v2 > 45 Ko** (`46 080` octets).
- Chaque nouveau fichier Rust sous `src/autopilot/` < `30 000` o ; `src/agent_cli.rs` < `69 000` o ; `src/ui_bridge/handlers.rs` < `24 000` o ; `WorkPanel.svelte` < `18 000` o ; `WorkPanelDecisionQueue.svelte` < `24 000` o ; `Titlebar.svelte` < `21 000` o ; `autopilot.svelte.ts` < `14 000` o.
- **Zéro `#[allow(dead_code)]` ajouté.**
- **100 % variables CSS `tokens.css` (thèmes Clair & Sombre).**

### Nouveaux fichiers à créer
1. `native/track-content-desktop/src/autopilot/mod.rs` *(constantes enums `AUTOPILOT_STAGES`, `AUTOPILOT_RUN_STATUSES`, `DECISION_KINDS`, `DECISION_STATUSES`, DTOs publics `AutopilotRunRecord`, `StageCheckpoint`, `HumanDecisionCard`, `DecisionOption`, `AutopilotSummary`, `NextActionBrief`, `AutopilotError` — < 12 Ko)*
2. `native/track-content-desktop/src/autopilot/store.rs` *(store SQLite auto-initialisé `AutopilotStore`, DDL 2 tables `autopilot_runs` et `autopilot_decisions`, contexte `(account_id, channel_id)` + respect du verrou N1, machine à états `start_or_resume_run`, `advance_stage`, `set_run_status`, `status`, `list_runs`, `next_action` — < 28 Ko)*
3. `native/track-content-desktop/src/autopilot/store_decisions.rs` *(CRUD `list_decisions`, `request_decision`, `resolve_decision` avec reprise auto du run + apprentissage optionnel `remember_directive` vers `workspace_accounts.collab_preferences_json`, `dismiss_decision` — < 24 Ko)*
4. `native/track-content-desktop/src/autopilot/tests.rs` *(min. 8 tests unitaires 100 % hors-ligne sur bases isolées — < 18 Ko)*
5. `native/track-content-desktop/src/agent_cli/autopilot.rs` *(10 routes CLI déterministes `autopilot *` avec validation JSON stricte et notification `cli_notify::notify_event("autopilot.updated", ...)` — < 16 Ko)*
6. `native/track-content-desktop/src/ui_bridge/autopilot.rs` *(10 handlers JSON-RPC `autopilot.*` + émission `PushEvent::new("autopilot.updated", summary)` et `workspace.changed` si directive apprise — < 16 Ko)*
7. `native/track-content-desktop/src/agent_registry/catalog_cli_autopilot.rs` *(enregistrement SSOT des 10 commandes CLI `cli.autopilot.*` avec `ui_rpc_equivalents` 1:1 — < 14 Ko)*
8. `native/track-content-desktop/schemas/autopilot-run-request.v1.schema.json` *(schéma Draft 2020-12 strict démarrage/avancement d'un run autopilote)*
9. `native/track-content-desktop/schemas/autopilot-decision-request.v1.schema.json` *(schéma Draft 2020-12 strict création d'une carte de décision humaine)*
10. `native/track-content-desktop/schemas/autopilot-resolve-request.v1.schema.json` *(schéma Draft 2020-12 strict résolution d'une carte de décision)*
11. `native/track-content-desktop/resources/ui-v2/src/lib/autopilot.svelte.ts` *(store Svelte 5 dédié aux runs autopilotes, cartes de décision, saut vers vue/timecode et push `autopilot.updated` — < 14 Ko)*
12. `native/track-content-desktop/resources/ui-v2/src/components/WorkPanelDecisionQueue.svelte` *(composant Boîte de Décisions & Barre 7 étapes monté dans le Copilote `WorkPanel.svelte` — < 24 Ko)*

### Fichiers existants à modifier (modifications chirurgicales)
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/CapabilityGapDrawer.svelte` *(Étape 0 : 2 micro-finitions N3)*
2. `native/track-content-desktop/src/ui_bridge/capability_lab.rs` *(Étape 0 : nettoyage clés d'enveloppe RPC plat)*
3. `native/track-content-desktop/src/desktop_main.rs` *(déclarer `pub mod autopilot;`)*
4. `native/track-content-desktop/src/agent_cli.rs` *(déclarer `mod autopilot;`, router `["autopilot", rest @ ..]` vers `autopilot::dispatch(rest)` et ajouter 1 ligne dans `print_help()`)*
5. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer les 3 nouveaux schémas `autopilot-*.v1.schema.json` dans `SCHEMAS`)*
6. `native/track-content-desktop/src/agent_registry/mod.rs` *(déclarer `pub mod catalog_cli_autopilot;` et l'inclure dans `registry()`)*
7. `native/track-content-desktop/src/ui_bridge/mod.rs` *(déclarer `pub mod autopilot;`)*
8. `native/track-content-desktop/src/ui_bridge/handlers.rs` *(router `m if m.starts_with("autopilot.") => super::autopilot::dispatch(m, &request.params, context, &mut events)`)*
9. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter les 12 nouveaux fichiers dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*
10. `native/track-content-desktop/resources/ui-v2/src/lib/state/shellPushHandlers.ts` *(relayer `'autopilot.updated'` vers `autopilot.applyPush(payload)`)*
11. `native/track-content-desktop/resources/ui-v2/src/components/WorkPanel.svelte` *(monter paresseusement `WorkPanelDecisionQueue.svelte` via `<AsyncView />` en haut de l'onglet `'home'` / Copilote)*
12. `native/track-content-desktop/resources/ui-v2/src/components/Titlebar.svelte` *(ajouter `autopilot.pendingCount` au badge `copiloteIssues` afin que toute carte de décision en attente allume immédiatement l'icône Copilote)*

---

## Étape 0 — 2 Micro-finitions Lot N3 (pré-requis 10 lignes)

1. **`resources/ui-v2/src/components/studio/CapabilityGapDrawer.svelte` :**
   - Dans le `$effect` qui sélectionne `benchmarkId`, remplacer `if (!benchmarkId && benchmarks.length)` par :
     ```ts
     const stillValid = benchmarks.some((benchmark) => benchmark.benchmarkId === benchmarkId);
     if (!stillValid) {
       const related = projectId
         ? benchmarks.find((benchmark) => benchmark.projectId === projectId)
         : undefined;
       benchmarkId = (related ?? benchmarks[0])?.benchmarkId ?? '';
     }
     ```
   - N'afficher la case `inlineGap` (`Créer aussi un manque à partir du verdict`) que lorsque `verdict !== 'mastered'`.
   - Réinitialiser `gapTitle = ''`, `symptom = ''`, `proposedSolution = ''` après un `createGap` réussi.
2. **`src/ui_bridge/capability_lab.rs::request_payload` :**
   - Dans le fallback plat (quand `request`/`payload` est absent), retirer également `benchmarkId`, `benchmark_id`, `gapId` et `gap_id` pour que les appels JSON-RPC plats sur `benchmark.evaluate` et `gaps.update` passent la validation `additionalProperties: false`.

---

## Étape 1 — Socle Rust `src/autopilot/` (Machine à états 7 étapes + Boîte de Décisions + Apprentissage)

### 1.1 Schéma SQLite dans `AutopilotStore::build(database, hub)`
Ne **pas** modifier `src/storage.rs`. Configurer `database.connection.busy_timeout(Duration::from_secs(2))` puis exécuter `execute_batch`:

```sql
CREATE TABLE IF NOT EXISTS autopilot_runs (
    run_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    project_id TEXT NOT NULL UNIQUE,
    reference_video_id TEXT,
    benchmark_id TEXT,
    autonomy_mode TEXT NOT NULL DEFAULT 'autopilot',
    current_stage TEXT NOT NULL DEFAULT 'ideation',
    status TEXT NOT NULL DEFAULT 'running',
    goal_summary TEXT NOT NULL DEFAULT '',
    stage_checkpoints_json TEXT NOT NULL DEFAULT '[]',
    last_agent_id TEXT NOT NULL DEFAULT '',
    last_note TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_autopilot_runs_channel
    ON autopilot_runs(channel_id, status, updated_at_ms DESC);

CREATE TABLE IF NOT EXISTS autopilot_decisions (
    decision_id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    stage TEXT NOT NULL,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    prompt TEXT NOT NULL,
    options_json TEXT NOT NULL DEFAULT '[]',
    target_screen TEXT NOT NULL DEFAULT '',
    target_studio_view TEXT NOT NULL DEFAULT '',
    target_timecode_sec REAL,
    expected_asset_kind TEXT NOT NULL DEFAULT '',
    blocking INTEGER NOT NULL DEFAULT 1,
    status TEXT NOT NULL DEFAULT 'pending',
    requested_by_agent TEXT NOT NULL DEFAULT '',
    selected_option_id TEXT NOT NULL DEFAULT '',
    response_text TEXT NOT NULL DEFAULT '',
    provided_path TEXT NOT NULL DEFAULT '',
    remembered_directive TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    resolved_at_ms INTEGER,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_autopilot_decisions_channel
    ON autopilot_decisions(channel_id, status, created_at_ms DESC);

CREATE INDEX IF NOT EXISTS idx_autopilot_decisions_project
    ON autopilot_decisions(project_id, status, created_at_ms DESC);
```

### 1.2 Constantes & règles métier strictes
- `AUTOPILOT_STAGES`: `["ideation", "script", "audio", "visuals", "assembly", "benchmark_audit", "delivery"]`
- `AUTOPILOT_RUN_STATUSES`: `["idle", "running", "waiting_human", "completed", "paused", "failed"]`
- `DECISION_KINDS`: `["choice", "review_segment", "provide_asset", "unlock_gate"]`
- `DECISION_STATUSES`: `["pending", "resolved", "dismissed"]`
- **Isolation & Verrou N1 :** toutes les lectures/écritures vérifient `(active_account_id, channel_id)` et toute mutation refuse si `locked == true` (`account_locked`).
- **Règles de la machine à états (`store.rs`) :**
  1. `start_or_resume_run(project_id, payload)` : crée le run s'il n'existe pas (en héritant de `autonomy_mode` du compte actif) ou le reprend s'il était `paused`/`failed`/`idle`. Vérifie que `project_id` est non vide (1..=128 chars).
  2. `advance_stage(project_id, payload)` :
     - Compte les décisions `status = 'pending' AND blocking = 1` sur le projet. S'il en reste au moins une, refuse avec `LabError / AutopilotError::new("pending_decisions_blocking", "Résolvez les décisions humaines bloquantes avant de passer à l'étape suivante.")`.
     - Ajoute un `StageCheckpoint { stage, completed_at_ms, agent_id, summary, artifacts }` dans `stage_checkpoints_json`.
     - Si `current_stage == "delivery"` (et aucun `next_stage` antérieur demandé), passe `status = "completed"`. Sinon avance à l'étape suivante de `AUTOPILOT_STAGES` (ou à `next_stage` si explicitement fourni et valide) et garde `status = "running"`.
  3. **Cycle de vie d'une décision (`store_decisions.rs`) :**
     - `request_decision(project_id, payload)` :
       - Crée automatiquement le run en `ideation` s'il n'existe pas encore pour ce `project_id`.
       - Pour `kind == "choice"`, exige au moins 2 options (max 6) dans `options` (`{ id, label, summary? }`).
       - Si `blocking == true`, bascule le run à `status = "waiting_human"`.
     - `resolve_decision(decision_id, payload)` :
       - Refuse si `status != "pending"` (`decision_already_closed`).
       - Pour `kind == "choice"`, vérifie que `selected_option_id` correspond à l'une des options proposées (ou accepte une réponse libre si `response_text` est non vide).
       - Marque `status = "resolved"`, renseigne `selected_option_id`, `response_text`, `provided_path`, `resolved_at_ms`.
       - Si aucune autre décision `pending AND blocking = 1` ne reste sur le projet et que le run était `waiting_human`, repasse automatiquement le run à `status = "running"`.
       - **Apprentissage collaboratif N1 :** si `remember_directive == true`, prend `directive_text` (sinon `response_text` trimmé, max 240 chars) et, s'il est non vide, l'ajoute (sans doublon insensible à la casse, en respectant la limite de 20 directives) dans `collab_preferences.agent_directives` du compte actif via `WorkspaceHubStore` ! Retourne `directive_saved: bool` afin que le pont RPC émette aussi `workspace.changed`.
     - `dismiss_decision(decision_id, reason)` : passe `status = "dismissed"` et relance le run en `"running"` si plus aucune décision bloquante n'est `pending`.
  4. **`next_action(project_id)` (boussole unique de l'agent autonome) :**
     - Retourne `NextActionBrief`:
       - `account_id`, `autonomy_mode`, `agent_directives` (règles apprises du compte),
       - `channel_id`, `channel_name`, `channel_dna` (ADN complet de la niche),
       - `project_id`, `run` (`Option<AutopilotRunRecord>`),
       - `pending_decisions` (cartes bloquantes/non bloquantes en attente de l'humain),
       - `recently_resolved_decisions` (5 dernières décisions humaines résolues pour que l'agent applique immédiatement le choix de l'utilisateur),
       - `recommended_mode`: `"wait_for_human"` (si au moins 1 décision bloquante est `pending`), `"execute_stage"` (si le run est `running`), `"start_run"` (si aucun run), `"done"` (si `completed`), ou `"paused"`.

---

## Étape 2 — Parité 100 % Agent-First : CLI `autopilot *`, RPC `autopilot.*`, Schémas v1 & Registre SSOT

### 2.1 Schémas JSON v1 (`native/track-content-desktop/schemas/`)
Créer 3 schémas stricts Draft 2020-12 (`additionalProperties: false`) et les enregistrer dans `SCHEMAS` de `src/agent_cli/schemas.rs` :
1. `autopilot-run-request.v1.schema.json` (`reference_video_id?`, `benchmark_id?`, `goal_summary?`, `agent_id?`, `summary?`, `artifacts?`, `next_stage?`, `stage?`).
2. `autopilot-decision-request.v1.schema.json` (`stage?`, `kind`, `title`, `prompt`, `options?`, `target_screen?`, `target_studio_view?`, `target_timecode_sec?`, `expected_asset_kind?`, `blocking?`, `requested_by_agent?`).
3. `autopilot-resolve-request.v1.schema.json` (`selected_option_id?`, `response_text?`, `provided_path?`, `remember_directive?`, `directive_text?`).

### 2.2 Commandes CLI (`src/agent_cli/autopilot.rs` + branchement dans `src/agent_cli.rs`)
Exposer ces **10 routes déterministes** (JSON via `super::print_json` + `cli_notify::notify_event("autopilot.updated", ...)` sur mutation) :
1. `autopilot status [--project-id <id>]`
2. `autopilot runs list [--channel-id <id>] [--status <status>]`
3. `autopilot run start <project-id> <request.json>`
4. `autopilot run advance <project-id> <request.json>`
5. `autopilot run set-status <project-id> <running|paused|failed|completed> [--note <text>]`
6. `autopilot decisions list [--project-id <id>] [--status pending|resolved|dismissed|all]`
7. `autopilot decisions request <project-id> <request.json>`
8. `autopilot decisions resolve <decision-id> <request.json>`
9. `autopilot decisions dismiss <decision-id> [--reason <text>]`
10. `autopilot next-action [--project-id <id>]`

### 2.3 Handlers RPC UI v2 (`src/ui_bridge/autopilot.rs` + dispatch dans `src/ui_bridge/handlers.rs`)
Exposer les **10 méthodes RPC 1:1** (en nettoyant les clés d'enveloppe `projectId`/`decisionId`/`channelId` dans le fallback `request_payload`, et en poussant `PushEvent::new("autopilot.updated", summary)` sur chaque mutation + `workspace.changed` si une directive a été mémorisée) :
- `autopilot.status`
- `autopilot.runs.list`
- `autopilot.run.start`
- `autopilot.run.advance`
- `autopilot.run.set_status`
- `autopilot.decisions.list`
- `autopilot.decisions.request`
- `autopilot.decisions.resolve`
- `autopilot.decisions.dismiss`
- `autopilot.next_action`

### 2.4 Registre SSOT (`src/agent_registry/catalog_cli_autopilot.rs`)
Enregistrer les **10 commandes CLI** (`cli.autopilot.*`) sous `Domain::Runs` — **sans modifier l'enum `Domain`** — avec :
- `ui_rpc_equivalents` contenant **exactement** le nom de la méthode `autopilot.*` correspondante (100 % couvert par `agent_full_coverage_contract`, **0 exception ajoutée** à `ALLOWED_UNMAPPED_RPCS`),
- `schema_id` pointant vers `Some("autopilot-run-request.v1")` / `Some("autopilot-decision-request.v1")` / `Some("autopilot-resolve-request.v1")`,
- `keywords` bilingues FR/EN (`autopilot`, `autopilote`, `decision`, `validation`, `humain`, `copilote`, `etape`, `stage`, `workflow`, `agent`, `choice`, `review`, `directive`, `next action`).

---

## Étape 3 — Interface UI v2 Svelte 5 (Boîte de Décisions dans `WorkPanel.svelte` + Badge `Titlebar.svelte`)

### 3.1 Store dédié (`resources/ui-v2/src/lib/autopilot.svelte.ts`, < 14 Ko)
- État réactif `$state` : `summary`, `activeRun`, `pendingDecisions`, `resolvedDecisions`, `loading`, `busy`, `error`, `notice`.
- Getter `pendingCount`: nombre de décisions `pending` sur la niche/projet actif.
- Méthodes : `loadForProject(projectId?, options?: { quiet?: boolean })`, `startRun(projectId, goalSummary?)`, `setRunStatus(projectId, status, note?)`, `resolveDecision(decisionId, payload)`, `dismissDecision(decisionId, reason?)`, `applyPush(payload)` (silencieux, filtré sur la niche active), `openDecisionContext(card)` (bascule sur `card.targetStudioView` via `app.openStudioView(...)` ou `card.targetScreen` via `app.openScreen(...)`, et si `card.targetTimecodeSec !== null` et qu'une composition est chargée, positionne la tête de lecture via la méthode de seek existante de `studio`).

### 3.2 Composant `WorkPanelDecisionQueue.svelte` (< 24 Ko, 100 % `tokens.css` Clair & Sombre)
Monté paresseusement via `<AsyncView />` dans `WorkPanel.svelte` (onglet `'home'` / Copilote), juste sous `.wp-kpi-row` :
1. **Bandeau Autopilote (7 étapes) :**
   - Affiche la progression visuelle des 7 étapes (`Idéation · Script · Audio · Visuels · Montage · Audit · Livraison`), le statut courant (`Autopilote actif`, `En attente de votre avis`, `En pause`, `Terminé`), et le bouton contextuel (`Lancer l'autopilote` / `Pause` / `Reprendre`, désactivé si `!app.activeProject.projectId || workspaceHub.locked`).
2. **Boîte de Décisions Humaines (cartes `pending`) :**
   - Si vide : message concis *« Aucune décision en attente — l'agent peut travailler en autonomie. »*
   - Pour chaque carte `pending`, afficher badge type (`Choix`, `Revue`, `Apport`, `Déblocage`), badge `Bloquant` si `blocking`, étape, agent demandeur, titre, question de l'agent, puis contrôles adaptés :
     - **`choice` :** boutons radio/cartes pour chaque option + champ note facultatif + case `Mémoriser comme directive pour mes agents` + bouton **`Valider mon choix`**.
     - **`review_segment` :** bouton **`Ouvrir la vue` / `Aller à MM:SS`** (appelle `autopilot.openDecisionContext(card)`), champ retour court + case `Mémoriser` + boutons **`Valider`** et **`Demander retouche`**.
     - **`provide_asset` :** bouton **`Choisir un fichier…`** (`work_panel.pick_media_file` pour remplir `providedPath`) + champ chemin/note + bouton **`Transmettre à l'agent`**.
     - **`unlock_gate` :** bouton **`Ouvrir Navigateur`** (si `targetScreen === 'browser'`) + bouton **`Débloquer / Approuver`**.
   - Bouton discret `Ignorer` (`dismissDecision`).
3. **Historique compact :** bloc `<details>` replié par défaut listant les 5 dernières décisions résolues.

### 3.3 `Titlebar.svelte` (1 ligne chirurgicale)
- Importer `autopilot` dans `Titlebar.svelte` et calculer `const copiloteIssues = $derived(app.unresolvedIssueCount + autopilot.pendingCount);` (et mettre à jour le texte d'infobulle si `autopilot.pendingCount > 0` pour signaler les décisions en attente).

---

## Étape 4 — Tests Obligatoires, Portes de Validation & Clôture N1–N4

### 4.1 Tests unitaires obligatoires dans `src/autopilot/tests.rs` (min. 8 tests, 100 % hors-ligne)
1. `run_starts_and_advances_through_all_seven_stages_to_completed` : démarre un run sur `proj_1`, avance sur les 7 étapes jusqu'à `"delivery"` -> vérifie 7 checkpoints persistés et `status == "completed"`.
2. `blocking_decision_pauses_stage_advance_and_resumes_on_resolve` : demande une décision `choice` bloquante sur `ideation` -> vérifie `run.status == "waiting_human"`, refus de `advance_stage` avec code `"pending_decisions_blocking"`, puis résolution -> `run.status == "running"` et `advance_stage` réussit.
3. `resolve_decision_with_remember_directive_enriches_account_preferences` : résout une décision avec `remember_directive: true` et `directive_text: "Garder les intros sous 15 secondes"` -> vérifie que `workspace_accounts.collab_preferences_json.agentDirectives` contient la directive sans doublon.
4. `next_action_aggregates_channel_dna_directives_and_decisions` : vérifie que `next_action` renvoie `autonomy_mode`, `agent_directives`, `channel_dna`, `pending_decisions`, `recently_resolved_decisions` et le bon `recommended_mode` (`wait_for_human` puis `execute_stage`).
5. `dismiss_decision_unblocks_waiting_run` : vérifie que `dismiss_decision` repasse le run de `waiting_human` à `running`.
6. `autopilot_is_strictly_isolated_per_niche_and_account` : vérifie zéro fuite entre deux niches et deux comptes.
7. `locked_account_blocks_autopilot_mutations` : verrouille un compte protégé par PIN et vérifie que `start_or_resume_run`, `advance_stage`, `request_decision`, `resolve_decision` et `dismiss_decision` renvoient `account_locked`.
8. `autopilot_payloads_validate_against_v1_schemas` : valide des payloads valides et invalides avec `jsonschema::validator_for` contre les 3 schémas `autopilot-*.v1.schema.json`.

### 4.2 Portes bloquantes (exécuter séquentiellement — TOUTES code retour 0)
1. **Contrôle garde-fous & tailles :**
   - Vérifier que `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `studio.svelte.ts`, `state.svelte.ts`, `scripts/bridge-watch.ps1` sont **non modifiés**, et qu'aucun changement n'est ajouté dans `design/` ni `docs/interface-ui-ux-reference.md`.
   - Vérifier les tailles exactes en octets : **0 fichier Rust > 204 800 o**, **0 fichier UI v2 > 46 080 o**, **0 `#[allow(dead_code)]` ajouté**.
2. **UI v2 :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   pnpm --dir native/track-content-desktop/resources/ui-v2 build
   ```
   -> **0 erreur svelte-check**, `dist/` reconstruit.
3. **Rust Clippy strict :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings
   ```
   -> **code 0 (0 warning, 0 erreur)**.
4. **Tests ciblés N1 + N2 + N3 + N4 + contrats :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop autopilot --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop capability_lab --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop creators_radar --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop workspace_hub --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2
   ```
   -> **100 % PASS**.
5. **Smoke tests CLI lecture seule :**
   ```powershell
   cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- autopilot status
   cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- autopilot next-action
   cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- agent search "autopilot decision etape validation"
   ```
   -> **code 0**, JSON valide avec `recommendedMode`, `channelDna`, et les 10 commandes `cli.autopilot.*` remontées en tête.
6. **Build binaire & Porte de maintenance unifiée :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests
   ```
   -> **PASS** sur toutes les portes actives (0 FAIL, 0 WARN).
7. **Rapport final obligatoire :** écrire `native/track-content-desktop/docs/channel-autopilot-evolution/LOT-N4-REPORT.md` avec : confirmation des 2 micro-finitions N3 (Étape 0), liste complète des fichiers créés/modifiés + tailles exactes en octets, résultats de chaque porte, sorties JSON des smoke tests CLI et confirmation de 0 régression sur les fichiers protégés.
