# LOT-N3-SPEC — Banc de Test Capacités (`Capability Lab`), Déconstruction de Références & Registre des Manques Logiciel

> **Destinataire :** Agent d'implémentation local.  
> **Date :** 2026-12-11  
> **Plan parent :** `native/track-content-desktop/docs/channel-autopilot-evolution/MASTER-PLAN.md`  
> **Prérequis validés :** Lot N1 (`src/workspace_hub/`) et Lot N2 (`src/creators_radar/`)  
> **Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/channel-autopilot-evolution/LOT-N3-REPORT.md`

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
- Chaque nouveau fichier Rust sous `src/capability_lab/` < `35 000` o ; `src/agent_cli.rs` < `69 000` o ; `src/ui_bridge/handlers.rs` < `24 000` o ; `HomeCapabilityLabPanel.svelte` < `24 000` o ; `CapabilityGapDrawer.svelte` < `20 000` o ; `StudioComparisonView.svelte` < `16 000` o ; `CreatorsVideoPlayerModal.svelte` < `20 000` o.
- **Zéro `#[allow(dead_code)]` ajouté.**
- **100 % variables CSS `tokens.css` (thèmes Clair & Sombre).**

### Nouveaux fichiers à créer
1. `native/track-content-desktop/src/capability_lab/mod.rs` *(constantes enums, DTOs publics `ReferenceBlueprintRecord`, `CapabilityBenchmarkRecord`, `SoftwareGapRecord`, `CapabilityLabSummary`, `BacklogExport`, `LabError` — < 12 Ko)*
2. `native/track-content-desktop/src/capability_lab/store.rs` *(store SQLite auto-initialisé `CapabilityLabStore`, DDL 3 tables `capability_blueprints`, `capability_benchmarks`, `capability_software_gaps`, contexte `(account_id, channel_id)` + respect du verrou N1, CRUD blueprints & summary — < 28 Ko)*
3. `native/track-content-desktop/src/capability_lab/store_ops.rs` *(CRUD & évaluation des benchmarks, liaison projet benchmark `role = 'benchmark'`, passage auto vidéo `status = 'benchmarked'`, CRUD `software_gaps` et générateur de backlog Markdown/JSON — < 28 Ko)*
4. `native/track-content-desktop/src/capability_lab/tests.rs` *(min. 8 tests unitaires 100 % hors-ligne sur bases isolées — < 18 Ko)*
5. `native/track-content-desktop/src/agent_cli/benchmark.rs` *(12 routes CLI déterministes `benchmark *` avec validation JSON stricte et notification `cli_notify::notify_event("capability_lab.updated", ...)` — < 16 Ko)*
6. `native/track-content-desktop/src/ui_bridge/capability_lab.rs` *(12 handlers JSON-RPC `capability_lab.*` + émission `PushEvent::new("capability_lab.updated", summary)` — < 16 Ko)*
7. `native/track-content-desktop/src/agent_registry/catalog_cli_capability_lab.rs` *(enregistrement SSOT des 12 commandes CLI `cli.benchmark.*` avec `ui_rpc_equivalents` 1:1 — < 14 Ko)*
8. `native/track-content-desktop/schemas/capability-blueprint-request.v1.schema.json` *(schéma Draft 2020-12 strict pour déconstruction d'une vidéo de référence)*
9. `native/track-content-desktop/schemas/capability-benchmark-request.v1.schema.json` *(schéma Draft 2020-12 strict pour création/évaluation d'un benchmark)*
10. `native/track-content-desktop/schemas/capability-gap-request.v1.schema.json` *(schéma Draft 2020-12 strict pour création/mise à jour d'un manque logiciel)*
11. `native/track-content-desktop/resources/ui-v2/src/lib/capabilityLab.svelte.ts` *(store Svelte 5 dédié aux blueprints, benchmarks, gaps et export backlog — < 14 Ko)*
12. `native/track-content-desktop/resources/ui-v2/src/components/studio/CapabilityGapDrawer.svelte` *(tiroir contextuel dans `Comparaison` : sélection/évaluation du benchmark actif + signalement 1-clic d'un manque logiciel pré-rempli avec `comparison.shareReceipt?.folder` — < 20 Ko)*
13. `native/track-content-desktop/resources/ui-v2/src/components/screens/home/HomeCapabilityLabPanel.svelte` *(panneau Banc de Test & Manques Logiciel intégré dans `HomeScreen` : KPIs niche, liste des benchmarks, backlog filtrable des `software_gaps`, changement de statut, export Markdown — < 24 Ko)*

### Fichiers existants à modifier (modifications chirurgicales)
1. `native/track-content-desktop/src/desktop_main.rs` *(déclarer `pub mod capability_lab;`)*
2. `native/track-content-desktop/src/agent_cli.rs` *(déclarer `mod benchmark;`, router `["benchmark", rest @ ..]` vers `benchmark::dispatch(rest)` et ajouter 1 ligne dans `print_help()`)*
3. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer les 3 nouveaux schémas `capability-*.v1.schema.json` dans `SCHEMAS`)*
4. `native/track-content-desktop/src/agent_registry/mod.rs` *(déclarer `pub mod catalog_cli_capability_lab;` et l'inclure dans `registry()`)*
5. `native/track-content-desktop/src/ui_bridge/mod.rs` *(déclarer `pub mod capability_lab;`)*
6. `native/track-content-desktop/src/ui_bridge/handlers.rs` *(router `m if m.starts_with("capability_lab.") => super::capability_lab::dispatch(m, &request.params, context, &mut events)`)*
7. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter les 13 nouveaux fichiers dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*
8. `native/track-content-desktop/resources/ui-v2/src/lib/state/shellPushHandlers.ts` *(relayer `'capability_lab.updated'` vers `capabilityLab.applyPush(payload)`)*
9. `native/track-content-desktop/resources/ui-v2/src/components/production/CreatorsVideoPlayerModal.svelte` *(ajouter un bouton compact **`Tester (Benchmark)`** sur chaque pattern horodaté + bouton **`Créer Benchmark`** dans `Actions de référence`, reliés à `capabilityLab.createBenchmark(...)`)*
10. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioComparisonView.svelte` *(ajouter le bouton **`Verdict & Manque`** dans `.cmp-bar` ouvrant `CapabilityGapDrawer.svelte` paresseusement via `<AsyncView />`)*
11. `native/track-content-desktop/resources/ui-v2/src/components/screens/home/HomeScreen.svelte` *(monter `HomeCapabilityLabPanel.svelte` paresseusement via `<AsyncView />` sous la grille principale)*

---

## Étape 1 — Socle Rust `src/capability_lab/` (Blueprints + Benchmarks + Software Gaps)

### 1.1 Schéma SQLite dans `CapabilityLabStore::build(database, hub)`
Ne **pas** modifier `src/storage.rs`. Configurer `database.connection.busy_timeout(Duration::from_secs(2))` puis exécuter `execute_batch`:

```sql
CREATE TABLE IF NOT EXISTS capability_blueprints (
    blueprint_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    video_id TEXT NOT NULL,
    youtube_video_id TEXT NOT NULL DEFAULT '',
    reference_title TEXT NOT NULL,
    creator_title TEXT NOT NULL DEFAULT '',
    hook_analysis TEXT NOT NULL DEFAULT '',
    pacing_avg_cut_sec REAL NOT NULL DEFAULT 0.0,
    visual_density_score INTEGER NOT NULL DEFAULT 0,
    motion_style TEXT NOT NULL DEFAULT '',
    audio_design_notes TEXT NOT NULL DEFAULT '',
    packaging_notes TEXT NOT NULL DEFAULT '',
    required_capabilities_json TEXT NOT NULL DEFAULT '[]',
    upgrade_opportunities_json TEXT NOT NULL DEFAULT '[]',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE(channel_id, video_id)
);

CREATE INDEX IF NOT EXISTS idx_capability_blueprints_channel
    ON capability_blueprints(channel_id, updated_at_ms DESC);

CREATE TABLE IF NOT EXISTS capability_benchmarks (
    benchmark_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    video_id TEXT,
    blueprint_id TEXT,
    pattern_id TEXT,
    project_id TEXT,
    title TEXT NOT NULL,
    segment_start_sec INTEGER NOT NULL DEFAULT 0,
    segment_end_sec INTEGER NOT NULL DEFAULT 15,
    target_capability TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'planned',
    verdict TEXT NOT NULL DEFAULT 'pending',
    agent_commands_used_json TEXT NOT NULL DEFAULT '[]',
    comparison_bundle_path TEXT NOT NULL DEFAULT '',
    score_visual INTEGER,
    score_pacing INTEGER,
    score_audio INTEGER,
    score_overall INTEGER,
    findings TEXT NOT NULL DEFAULT '',
    reusable_asset_ref TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_capability_benchmarks_channel
    ON capability_benchmarks(channel_id, verdict, updated_at_ms DESC);

CREATE TABLE IF NOT EXISTS capability_software_gaps (
    gap_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    benchmark_id TEXT,
    video_id TEXT,
    pattern_id TEXT,
    title TEXT NOT NULL,
    layer TEXT NOT NULL,
    severity TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'open',
    reference_timecode TEXT NOT NULL DEFAULT '',
    evidence_path TEXT NOT NULL DEFAULT '',
    symptom TEXT NOT NULL,
    proposed_solution TEXT NOT NULL DEFAULT '',
    target_lot TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_capability_gaps_channel
    ON capability_software_gaps(channel_id, status, severity, updated_at_ms DESC);
```

### 1.2 Enums & règles de validation métier strictes
- `BENCHMARK_STATUSES`: `"planned" | "running" | "evaluated" | "archived"`
- `BENCHMARK_VERDICTS`: `"pending" | "mastered" | "fragile" | "missing_gap"`
- `GAP_LAYERS`: `"rust" | "webgl" | "cli" | "ui" | "audio" | "assets" | "workflow"`
- `GAP_SEVERITIES`: `"critical" | "high" | "medium" | "low"`
- `GAP_STATUSES`: `"open" | "planned" | "resolved" | "wont_fix"`
- **Scores d'évaluation :** si fournis, chaque score (`score_visual`, `score_pacing`, `score_audio`, `score_overall`) est borné `0..=100`. Si `score_overall` est omis alors que les 3 sous-scores sont présents, calculer leur moyenne arrondie automatiquement.
- **Plage temporelle benchmark :** `0 <= segment_start_sec <= segment_end_sec <= 86400`.
- **Règles de liaison automatique :**
  1. Lorsqu'un benchmark référence un `project_id` non vide qui existe dans `projects` / `project_registry`, tenter automatiquement `hub.assign_project(project_id, &ctx.channel_id, "benchmark")` (rôle benchmark N1).
  2. Lorsqu'un benchmark lié à un `video_id` existant dans `radar_videos` est créé ou évalué, mettre à jour `radar_videos.status = 'benchmarked'` si `status` était `'inbox'` ou `'to_study'`.
  3. Lorsqu'un benchmark est évalué avec `verdict = "missing_gap"` ou `"fragile"` ET que la requête contient un bloc optionnel `gap`, créer automatiquement le `SoftwareGapRecord` rattaché dans la même opération !
  4. **Respect strict de N1 :** toutes les lectures et écritures sont filtrées par `(active_account_id, channel_id)` (erreur `channel_not_found` si une niche étrangère est passée) et toute mutation vérifie `!locked` (`account_locked`).

### 1.3 Export Backlog Actionnable (`export_gaps_backlog`)
- Filtres optionnels : `status` (défaut `"open"` + `"planned"`, ou `"all"`), `layer`, `severity`.
- Retourne `BacklogExport`:
  - `channel_id`, `channel_name`, `niche_topic`, `generated_at_ms`, `total_gaps`, `counts_by_severity`, `counts_by_layer`, `gaps: Vec<SoftwareGapRecord>`,
  - `markdown: String` : document Markdown propre, directement copiable pour spécifier un futur lot (en-tête niche + tableau récapitulatif + sections groupées `Critique`, `Haut`, `Moyen`, `Bas` avec couche, timecode de référence, preuve A/B, symptôme et piste de solution technique).

---

## Étape 2 — Parité 100 % Agent-First : CLI `benchmark *`, RPC `capability_lab.*`, Schémas v1 & Registre SSOT

### 2.1 Schémas JSON v1 (`native/track-content-desktop/schemas/`)
Créer 3 schémas stricts Draft 2020-12 (`additionalProperties: false`) et les enregistrer dans `SCHEMAS` de `src/agent_cli/schemas.rs` :
1. `capability-blueprint-request.v1.schema.json` (`video_id`, `reference_title?`, `creator_title?`, `hook_analysis?`, `pacing_avg_cut_sec?`, `visual_density_score?`, `motion_style?`, `audio_design_notes?`, `packaging_notes?`, `required_capabilities?`, `upgrade_opportunities?`).
2. `capability-benchmark-request.v1.schema.json` (`video_id?`, `blueprint_id?`, `pattern_id?`, `project_id?`, `title?`, `segment_start_sec?`, `segment_end_sec?`, `target_capability?`, `status?`, `verdict?`, `agent_commands_used?`, `comparison_bundle_path?`, `score_visual?`, `score_pacing?`, `score_audio?`, `score_overall?`, `findings?`, `reusable_asset_ref?`, `gap?`).
3. `capability-gap-request.v1.schema.json` (`benchmark_id?`, `video_id?`, `pattern_id?`, `title?`, `layer?`, `severity?`, `status?`, `reference_timecode?`, `evidence_path?`, `symptom?`, `proposed_solution?`, `target_lot?`).

### 2.2 Commandes CLI (`src/agent_cli/benchmark.rs` + branchement dans `src/agent_cli.rs`)
Exposer ces **12 routes déterministes** (sortie JSON via `super::print_json` + `cli_notify::notify_event("capability_lab.updated", ...)` sur mutation) :
1. `benchmark summary [--channel-id <id>]`
2. `benchmark blueprint list [--channel-id <id>]`
3. `benchmark blueprint upsert <request.json>`
4. `benchmark blueprint get <video-id>`
5. `benchmark list [--verdict pending|mastered|fragile|missing_gap] [--project-id <id>] [--limit <n>]`
6. `benchmark create <request.json>`
7. `benchmark evaluate <benchmark-id> <request.json>`
8. `benchmark delete <benchmark-id>`
9. `benchmark gaps list [--status open|planned|resolved|wont_fix|all] [--layer <layer>] [--severity <sev>]`
10. `benchmark gaps create <request.json>`
11. `benchmark gaps update <gap-id> <request.json>`
12. `benchmark gaps export [--status open|planned|all] [--layer <layer>]`

### 2.3 Handlers RPC UI v2 (`src/ui_bridge/capability_lab.rs` + dispatch dans `src/ui_bridge/handlers.rs`)
Exposer les **12 méthodes RPC 1:1** (chaque mutation pousse `PushEvent::new("capability_lab.updated", summary)`) :
- `capability_lab.summary`
- `capability_lab.blueprint.list`
- `capability_lab.blueprint.upsert`
- `capability_lab.blueprint.get`
- `capability_lab.benchmark.list`
- `capability_lab.benchmark.create`
- `capability_lab.benchmark.evaluate`
- `capability_lab.benchmark.delete`
- `capability_lab.gaps.list`
- `capability_lab.gaps.create`
- `capability_lab.gaps.update`
- `capability_lab.gaps.export`

### 2.4 Registre SSOT (`src/agent_registry/catalog_cli_capability_lab.rs`)
Enregistrer les **12 commandes CLI** (`cli.benchmark.*`) sous `Domain::DesignReview` — **sans modifier l'enum `Domain`** — avec :
- `ui_rpc_equivalents` contenant **exactement** le nom de la méthode `capability_lab.*` correspondante (100 % couvert par `agent_full_coverage_contract`, **0 exception ajoutée** à `ALLOWED_UNMAPPED_RPCS`),
- `schema_id` pointant vers `Some("capability-blueprint-request.v1")` / `Some("capability-benchmark-request.v1")` / `Some("capability-gap-request.v1")`,
- `keywords` bilingues FR/EN (`benchmark`, `capability`, `lab`, `blueprint`, `deconstruction`, `gap`, `manque`, `logiciel`, `backlog`, `verdict`, `mastered`, `fragile`, `comparaison`, `reference`).

---

## Étape 3 — Interface UI v2 Svelte 5 (3 points d'ancrage intégrés, zéro écran supplémentaire)

### 3.1 Store dédié (`resources/ui-v2/src/lib/capabilityLab.svelte.ts`, < 14 Ko)
- État réactif `$state` : `summary`, `blueprints`, `benchmarks`, `gaps`, `filterGapStatus: 'all' | 'open' | 'planned' | 'resolved'`, `filterGapLayer`, `loading`, `busy`, `error`, `notice`, `drawerOpen` (pour `CapabilityGapDrawer` dans `Comparaison`).
- Gestion propre du changement de niche (réinitialisation des données et invalidation de séquence comme `creatorsRadar.svelte.ts`) et `applyPush(payload)` en mode silencieux (`quiet: true`, filtré sur la niche active).
- Utiliser `$state.snapshot(...)` avant tout clonage.

### 3.2 Point d'ancrage 1 — `CreatorsVideoPlayerModal.svelte`
- Sur chaque carte de pattern horodaté dans `Patterns Techniques`, ajouter un bouton compact **`Tester`** (désactivé si `busy || workspaceHub.locked`) qui appelle `capabilityLab.createBenchmark({ videoId: video.videoId, patternId: pattern.patternId, projectId: app.activeProject.projectId || undefined, title: `${video.creatorTitle || 'Réf'} · ${pattern.title}`, segmentStartSec: pattern.startSec, segmentEndSec: pattern.endSec, targetCapability: pattern.targetCapability })` puis notifie via `app.notify('success', 'Benchmark créé dans le Capability Lab.')`.
- Dans `Actions de référence`, ajouter un bouton compact **`Benchmark 15s`** créant un benchmark sur l'intro `0..15s` de la vidéo.

### 3.3 Point d'ancrage 2 — `StudioComparisonView.svelte` + `CapabilityGapDrawer.svelte` (< 20 Ko)
- Dans `.cmp-bar` de `StudioComparisonView.svelte` (juste à gauche de `Copier comparaison`), ajouter un bouton compact **`Verdict & Manque`** qui bascule `capabilityLab.drawerOpen`.
- Lorsque `capabilityLab.drawerOpen` est vrai, afficher `CapabilityGapDrawer.svelte` via `<AsyncView />` en panneau latéral droit **à l'intérieur de `StudioComparisonView`** (pas d'overlay CEF plein écran) :
  - **Bloc 1 — Évaluer un Benchmark :** sélecteur de benchmark de la niche active (pré-sélectionnant celui lié à `app.activeProject.projectId` s'il existe), choix du verdict (`Maîtrisé`, `Fragile`, `Manque logiciel`), 3 curseurs/champs numériques `Visuel / Rythme / Audio (0–100)`, champ `Constats` et `Asset/Template réutilisable`, bouton `Enregistrer le verdict`.
  - **Bloc 2 — Signaler un manque logiciel (`software_gap`) :** formulaire rapide (`Titre`, `Couche`, `Sévérité`, `Timecode référence`, `Preuve A/B` pré-remplie automatiquement par `comparison.shareReceipt?.folder ?? ''`, `Symptôme observé`, `Piste d'amélioration`), bouton `Ajouter au backlog logiciel`.

### 3.4 Point d'ancrage 3 — `HomeScreen.svelte` + `HomeCapabilityLabPanel.svelte` (< 24 Ko)
- Monter `<AsyncView loader={loadHomeCapabilityLab} />` sous la grille principale dans `HomeScreen.svelte`.
- `HomeCapabilityLabPanel.svelte` affiche pour la niche active (`workspaceHub.activeChannel?.name`) :
  - 4 compteurs compacts : `Blueprints`, `Maîtrisés`, `Fragiles`, `Manques ouverts` (avec compteur critique mis en évidence via `var(--error)`).
  - Barre d'actions : filtres `Statut` (`Ouverts`, `Planifiés`, `Résolus`, `Tous`) et `Couche`, + bouton **`Copier le backlog Markdown`** (appelle `capability_lab.gaps.export`, copie `markdown` dans le presse-papiers et notifie via `app.notify`).
  - Liste des **Benchmarks récents** (badge verdict `Maîtrisé` / `Fragile` / `Manque`, scores, bouton `Ouvrir Comparaison` qui appelle `app.openStudioView('reference_comparison')`).
  - Liste des **Manques logiciel (`software_gaps`)** triés par sévérité avec sélecteur rapide de statut (`open` / `planned` / `resolved` / `wont_fix`, désactivé si `workspaceHub.locked`), timecode, couche et piste de solution.
  - Formulaire dépliable **`+ Nouveau manque logiciel`** directement accessible depuis le panneau.

---

## Étape 4 — Tests Obligatoires & Portes de Validation Séquentielles

### 4.1 Tests unitaires obligatoires dans `src/capability_lab/tests.rs` (min. 8 tests, 100 % hors-ligne)
1. `blueprint_upsert_persists_updates_and_validates_bounds` : crée puis met à jour un `ReferenceBlueprintRecord` sur la même vidéo (`UNIQUE(channel_id, video_id)`), vérifie `required_capabilities` et `upgrade_opportunities`.
2. `benchmark_lifecycle_updates_video_status_and_project_role` : crée un projet fixture dans `projects`, une vidéo dans `radar_videos` (`status = 'to_study'`), crée un benchmark rattaché aux deux, vérifie que la vidéo passe à `'benchmarked'` et que `workspace_channel_projects` enregistre `role = 'benchmark'`.
3. `benchmark_evaluate_computes_overall_score_and_creates_inline_gap` : évalue un benchmark avec `verdict = "missing_gap"`, `score_visual = 40`, `score_pacing = 70`, `score_audio = 85` (sans `score_overall`) + bloc `gap` intégré -> vérifie `score_overall == 65` et la création automatique du `SoftwareGapRecord` lié.
4. `gaps_filter_by_status_layer_severity_and_export_markdown_backlog` : crée 3 gaps de sévérités/couches différentes, passe l'un à `resolved`, vérifie le filtrage et la présence des sections/colonnes exactes dans `export_gaps_backlog().markdown`.
5. `capability_lab_is_strictly_isolated_per_niche_and_account` : vérifie zéro fuite de blueprints, benchmarks et gaps entre deux niches et deux comptes.
6. `locked_account_blocks_capability_lab_mutations` : verrouille un compte protégé par PIN et vérifie que `upsert_blueprint`, `create_benchmark`, `evaluate_benchmark`, `create_gap` et `update_gap` retournent `account_locked`.
7. `capability_lab_payloads_validate_against_v1_schemas` : valide des payloads valides et invalides avec `jsonschema::validator_for` contre les 3 nouveaux schémas v1.
8. `benchmark_rejects_invalid_segment_and_out_of_range_scores` : vérifie le rejet propre de `segment_end_sec < segment_start_sec`, `score_visual = 105` et `layer = "unknown"`.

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
4. **Tests ciblés + contrats :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop capability_lab --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop creators_radar --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop workspace_hub --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas --jobs 2 -- --test-threads=1
   ```
   -> **100 % PASS**.
5. **Smoke tests CLI lecture seule :**
   ```powershell
   cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- benchmark summary
   cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- agent search "benchmark capability gap manque blueprint"
   ```
   -> **code 0**, JSON valide avec résumé de la niche active et les 12 commandes `cli.benchmark.*` remontées en tête.
6. **Porte de maintenance unifiée :**
   ```powershell
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests
   ```
   -> **PASS** sur toutes les portes actives.
7. **Rapport obligatoire :** écrire `native/track-content-desktop/docs/channel-autopilot-evolution/LOT-N3-REPORT.md` avec : liste des fichiers créés/modifiés + tailles exactes en octets, résultats de chaque porte, sorties JSON des smoke tests CLI et confirmation de 0 régression sur les fichiers protégés.
