# LOT-C1-AUDIT — Correctifs Chirurgicaux Obligatoires Post-Audit C1

Date : 2026-12-09  
Statut C1 : **NON VALIDÉ — 6 correctifs obligatoires (dont 4 bloquants/critiques) avant passage au Lot C2**  
Base auditée : `LOT-C1-REPORT.md`, `src/desktop_main.rs`, `src/agent_registry/*.rs`, `schemas/agent-{command-index,search-response,suggest-response}.v1.schema.json`, `src/agent_cli.rs`, `src/agent_cli/schemas.rs`, `src/agent_runtime/store.rs`, `src/ui_bridge/handlers.rs`.

---

## Contraintes absolues pendant l'application de ces 6 correctifs
- **NE PAS modifier** `Cargo.toml`, `Cargo.lock` ni `resources/ui-v2/`.
- **NE PAS ajouter** de `#[allow(dead_code)]`.
- **Budget modularité strict :** chaque fichier sous `src/agent_registry/` doit rester **strictement inférieur à 40 960 octets (< 40 Ko)** (scinder `catalog_cli.rs` en deux modules `catalog_cli.rs` + `catalog_cli_studio.rs`), `src/agent_cli.rs` doit rester **< 68 Ko**, et aucun fichier `.rs` du dépôt ne doit dépasser 200 Ko.

---

## Correctif 1 (BLOQUANT) — Éliminer 100 % des commandes CLI inventées et indexer l'intégralité des vraies routes de `agent_cli.rs` & `desktop.rs`

### Problème constaté
`src/agent_registry/catalog_cli.rs` ne couvre que 66 entrées, dont **~15 commandes ou syntaxes fictives qui échouent dans `src/agent_cli.rs::dispatch()`** :
- Commandes inexistantes à **supprimer impérativement** : `desktop message`, `projects select`, `dossiers create`, `media import`, `media inspect`, `media contact-sheet`, `editing-studio status`, `editing-studio render`, `browser status`, `browser navigate`, `browser snapshot`, `sites list`, `capcut status`, `capcut voice-sync`, `hyperframes status`.
- Syntaxes erronées à **aligner sur `dispatch()`** :
  - `desktop events <session_id> <after_event_id> [wait_ms]` (et non `--session-id <id>`)
  - `projects preview-create <title>` et `projects create <title> --confirm` (et non `<request.json>`)
  - `dossiers list` et `dossiers show <folder-id>` (sans `--project-id`)
  - `media list <project-id>` (sans `--project-id`)
  - `editing-studio timeline show <project-id> <composition-id>`, `timeline cut-candidates <request.json>`, `timeline preview <request.json>`
  - `editing-studio text-audio show <project-id> <composition-id> [offset limit [script_offset script_limit]]`, `text-audio check <project-id> <composition-id>`, `text-audio preview <request.json>`, `text-audio apply-proposal <set-id> <proposal-id>`
  - `editing-studio code-artefacts scan <project-id>` (sans `--project-id`), `code-artefacts purge <request.json> [--confirm]`
  - `editing-studio script-visuals check <project-id> [...]`
  - `next-task <run-id> [--claim <agent-id>]`, `submit-task <run-id> <task-id> <result.json>`

### Correction exacte
1. **Scinder `catalog_cli.rs` en deux sous-modules < 38 Ko chacun :**
   - `src/agent_registry/catalog_cli.rs` : commandes hors `editing-studio` (`agent *`, `desktop *`, `projects *`, `dossiers *`, `media *`, `recipes`, `tools`, `tool`, `sites *`, `browser cdp`, `motion *`, `dynamic-text *`, `speech *`, `vectorize *`, `captures *`, `capcut *`, `operations *`, `artifacts *`, `google-drive *`, `scripts *`, `hyperframes *`, `import-d1-*`, `browser-export-preview`, `validate`, `create`, `show`, `run-checks`, `next-task`, `task-claim release`, `submit-task`).
   - `src/agent_registry/catalog_cli_studio.rs` : toutes les routes `editing-studio *` (`renders`, `versions`, `frames`, `present`, `comments`, `corrections list/show/next/renew/release/submit`, `design board/require-approved/plan/present/sync-composition/comments/events/corrections next|acknowledge|renew|release`, `timeline list/show/create/cut-candidates/edit/sequence/insert-media/import-asset/replace-missing-asset/remove-asset/transfer-track/rename/duplicate/delete/reorder/preview`, `quiz apply`, `recap plan/generate`, `skills list/show/render-prompt/edit/delete`, `template list/search/index/show/apply/save-custom`, `text-audio capabilities/show/check/edit/preview/review/propose/proposal show/apply-proposal/retain-proposal/discard-proposal`, `script-visuals capabilities/show/edit/check/import/transfer/undo-transfer/resume-transfer/cancel-transfer/transfer-all`, `motion capabilities/validate/preview-frames`, `code-artefacts scan/classify/purge`).
2. **Garantir un inventaire 100 % fidèle aux routes réelles de `src/agent_cli.rs` et `src/agent_cli/desktop.rs`** (environ 165–171 entrées CLI réelles, zéro route inventée).
   - Inclure aussi `desktop result <request_id>` (actuellement absent).
   - Renseigner `schema_id` sur chaque commande ayant un schéma v1 correspondant (`editing-studio-present.v1`, `editing-studio-correction-submit.v1`, `timeline-preview-request.v1`, `script-visual-agent-import.v1`, `script-visual-edit.v1`, `script-visual-transfer.v1`, `skills-edit-request.v1`, `skills-render-prompt.v1`, `studio-motion-preview-request.v1`, `motion-export-request.v1`, `dynamic-text-request.v1`, `speech-review-request.v1`, `media-catalog-request.v1`, `captures-extract-request.v1`, `dossier-create-preview.v1`, `agent-request.v1`, `agent-task-submission.v1`, etc.).
   - Pour les mots-clés bilingues des commandes existantes (ex. `"sous-titres capcut"` -> associer à `live.studio_capcut_control`, `script.reuse.capcut.caption_conversion_preflight` et `cli.capcut.audit` ; `"couper silence audio"` -> associer à `live.studio_silence_control` et `cli.editing_studio.timeline.cut_candidates`), s'assurer que les tests de recherche ne dépendent d'aucune commande supprimée.
3. **Corriger `src/agent_cli.rs::print_help()` :**
   - Remplacer les lignes erronées ajoutées en C1 (`editing-studio timeline cut-candidates|preview <project-id>` -> `editing-studio timeline cut-candidates|preview <request.json>`) et ajouter `desktop inspect` et `desktop cancel <request_id>` sur la ligne `Desktop live: ...`.
4. **Rendre `resolve_cli_command_id()` précis (`src/agent_registry/mod.rs`) :**
   - Extraire uniquement les mots-clés littéraux (avant le premier `<` ou `[`) de `cmd.command_template` pour calculer le préfixe exact le plus long, afin qu'un argument positionnel (ex. un `project_id`) ne fausse jamais la correspondance.

---

## Correctif 2 (CRITIQUE) — Corriger `desktop_live` (bug `"live"` vs `"running"`) et enrichir `build_headless_context()`

### Problème constaté
Dans `src/agent_registry/mod.rs` :
```rust
let desktop_live = crate::agent_runtime::store::Store::open()
    .ok()
    .and_then(|store| store.status().ok())
    .and_then(|v| v.get("live").and_then(Value::as_bool))
    .unwrap_or(false);
```
Or `Store::status()` (`src/agent_runtime/store.rs`) émet `"running": !sessions.is_empty()` et `"sessions": [...]`. `v.get("live")` vaut donc **toujours `None` -> `false`**, même quand Track Content Desktop est ouvert !

### Correction exacte dans `src/agent_registry/mod.rs`
1. Lire `status.get("running").and_then(Value::as_bool).unwrap_or(false)` dans `build_headless_context(project_id)`.
2. Lorsque `desktop_live == true`, extraire depuis `sessions[0]["state"]` (si présent) :
   - `active_screen`: `state.get("screen").and_then(Value::as_str)`
   - `active_studio_view`: `state.get("studio_view").and_then(Value::as_str)`
   - `active_project_id`: `project_id` explicite sinon `state.get("project_id").and_then(Value::as_str)`
3. En fallback (ou si `active_project_id` est encore `None`), ouvrir `crate::storage::Database::open()` et lire `setting_value("active_project_id")`.
4. Si `active_project_id` est résolu, interroger `crate::editing_studio::StudioStore::open()` -> `list_compositions(pid)` pour renseigner :
   - `has_composition: !list.is_empty()`
   - `active_composition_id: primary.map(|c| c.composition_id.clone())`
   - `active_composition_revision: primary.map(|c| c.revision.to_string())`
5. Ajouter un helper interne testable `runtime_context_from_status_json(status: &Value, explicit_project_id: Option<String>) -> RuntimeContext` et le couvrir par un test unitaire prouvant que `"running": true` met bien `desktop_live == true` et extrait `screen`, `studio_view`, `project_id`.

---

## Correctif 3 (CRITIQUE) — Supprimer l'action live fantôme `canvas_renderer_control` et verrouiller l'égalité stricte `Live ↔ contract::capabilities()`

### Problème constaté
`src/agent_registry/catalog_live.rs` déclare une 34ᵉ entrée `live.canvas_renderer_control` qui **n'existe pas** dans `src/agent_runtime/contract.rs::Command` ni dans `contract::capabilities()["actions"]` (qui en compte exactement 33 hors `input` : 17 câblées + 16 non câblées dans `src/ui_v2/agent_live.rs`).

### Correction exacte
1. **Supprimer** l'entrée `live("canvas_renderer_control", ...)` de `src/agent_registry/catalog_live.rs` (total exact : **33** entrées `Surface::Live` : **17** `ui_v2_wired: true`, **16** `ui_v2_wired: false`).
2. **Corriger le descripteur `live.studio_timeline`** : mettre `category: Category::Navigate` / `title: "Piloter Vue Timeline Live"` et préciser qu'il pilote la sélection, le playhead, le zoom, le magnétisme et la zone de travail sans écrire la composition (les mutations de composition passent par `cli.editing_studio.timeline.edit` ou `live.studio_timeline_action`).
3. **Renforcer le test `registry_live_actions_match_contract_capabilities` (`src/agent_registry/tests.rs`) :**
   - Construire les deux `BTreeSet<String>` : `expected` = toutes les actions de `contract::capabilities()["actions"]` sauf `"input"`, et `actual` = tous les `live_action` des entrées `Surface::Live` du registre.
   - Faire **`assert_eq!(actual, expected)`** (égalité stricte dans les deux sens : aucune action manquante, aucune action fantôme !).

---

## Correctif 4 (CRITIQUE) — Alimenter le `RuntimeContext` complet dans `src/ui_bridge/handlers.rs`

### Problème constaté
Les routes RPC `"agent.registry.search"` et `"agent.registry.suggest"` dans `src/ui_bridge/handlers.rs` laissent `active_screen: None`, `active_studio_view: None`, `has_composition: false`, violant la Section 5.5 de `LOT-C1-SPEC.md`.

### Correction exacte
1. Créer un helper `pub fn runtime_context_from_bridge(context: &crate::ui_bridge::handlers::BridgeContext, project_override: Option<&str>) -> RuntimeContext` dans `src/agent_registry/mod.rs` (ou directement dans `handlers.rs` sans dupliquer) qui lit :
   - `desktop_live: true`
   - `session = context.session.lock()` -> `active_screen`, `active_studio_view`, `active_project_id` (surchargé si `params["projectId"]` / `params["project_id"]` non vide)
   - Si `active_project_id` est non vide, résout `has_composition`, `active_composition_id`, `active_composition_revision` via `StudioStore::open()?.list_compositions(pid)`.
2. Appeler ce helper dans `"agent.registry.search"` et `"agent.registry.suggest"` de `src/ui_bridge/handlers.rs`.
3. Ajouter un test unitaire dans `src/agent_registry/tests.rs` (utilisant `BridgeContext::new(...)` + `handlers::dispatch`) vérifiant que `agent.registry.search` et `agent.registry.suggest` retournent bien `runtime_context.desktop_live == true`, `active_screen == "editing_studio"` et `active_studio_view == "montage_video"`.

---

## Correctif 5 (MOYEN) — Agréger dynamiquement les 25 vrais skills Studio & qualifier le risque/gate réel des scripts

### Problème constaté
1. `src/agent_registry/catalog_scripts.rs` code en dur 5 faux skills (`skill://skill.audio.edge_tts_voice`, etc.) au lieu de charger les vrais skills du Studio (text_motion, video_montage, audio, visual_research).
2. Tous les scripts `Surface::Script` sont marqués `risk: RiskLevel::Write` et `human_gate: HumanGate::None`, alors que certains sont strictement en lecture seule (`*.preflight`, `*.health`, `*.inspect`, `*.sources`, `*.projects`, `*.project-info`, `*.link-status`, `*.watch-status`, `*.run-files`, `*.adapters`, `*.tools-check`, `*.transitions-plan`, `project.registry-audit`) et d'autres sont des écritures/rendus protégés soumis à `HumanGate::DesktopReceipt` (`*.render`, `*.apply`, `*.run`, `*.export`, `*.separate-copy`, `*.remove-all`, `*.restore`, `*.contact-sheets`, `*.analyze`, `*.preview-frame`).

### Correction exacte dans `src/agent_registry/catalog_scripts.rs`
1. **Qualifier `risk`, `category`, `idempotent`, `human_gate` pour chaque `script_id` de `tool_catalog::available_script_ids` :**
   - Lecture seule (`preflight`, `health`, `inspect`, `sources`, `projects`, `project-info`, `status`, `files`, `adapters`, `tools-check`, `plan`, `audit`) -> `RiskLevel::Read`, `Category::Inspect`, `HumanGate::None`, `idempotent: true`.
   - Rendu (`render`, `preview`, `contact-sheets`, `analyze`, `export`, `separate-copy`) -> `RiskLevel::Render`, `Category::Render`, `HumanGate::DesktopReceipt`, `idempotent: false`.
   - Destructif (`remove-all`) -> `RiskLevel::Destructive`, `Category::Manage`, `HumanGate::DesktopReceipt`, `idempotent: false`.
   - Autres mutations (`apply`, `save`, `start`, `stop`, `approve`, `restore`, `run`) -> `RiskLevel::Write`, `Category::Manage`, `HumanGate::DesktopReceipt`, `idempotent: false`.
   - Corriger `command_template`: `"scripts plan <request.json> puis scripts run <request.json> (script_id=<script_id>)"`.
2. **Agréger dynamiquement les vrais skills embarqués dans `crate::editing_studio` :**
   - Inspecter les catalogues natifs (`crate::editing_studio::skill_catalog`, `audio_skills`, `video_montage_skills`, `visual_research_skills` ou le point d'entrée utilisé par `editing_studio::skills_list`) et créer une entrée `Surface::Skill` pour **chaque skill réel** (les 4 sections : `text_motion`, `video_montage`, `audio`, `visual_research`, soit ~25 skills réels), avec :
     - `id`: `format!("skill.{section_slug}.{}", skill.id)`
     - `command_template`: `format!("editing-studio skills show {section_slug} {}", skill.id)`
     - `example_invocation`: `format!("track-content-desktop --compact editing-studio skills show {section_slug} {}", skill.id)`
     - `title`, `summary`, `keywords` issus directement des champs réels du skill.
3. Ajouter un test dans `src/agent_registry/tests.rs` vérifiant qu'au moins 20 vrais skills sont indexés sur les 4 sections et que chaque `command_template` de skill commence par `"editing-studio skills show "`.

---

## Correctif 6 (MOYEN) — Journalisation live fidèle (`store.rs`), suggestions à froid non vides (`suggest.rs`) & schémas JSON v1 plus stricts

### Corrections exactes
1. **`src/agent_runtime/store.rs` (`Store::complete`) :**
   - Résoudre le vrai domaine depuis le registre :
     ```rust
     let command_id = format!("live.{action_name}");
     let domain = crate::agent_registry::find_by_id(&command_id)
         .map(|d| crate::agent_registry::enum_label(&d.domain))
         .unwrap_or_else(|| "window".to_owned());
     ```
   - Transmettre `project_id: request.expected_project_id.clone()` (ou extrait depuis `serde_json::to_value(&request.command)["project_id"]` si absent de `expected_project_id`).
2. **`src/agent_registry/suggest.rs` (`suggest_next_with_actions`) :**
   - Supprimer le double `if score <= 0` redondant.
   - Ajouter un signal de repli quand `ctx.active_project_id.is_some() && ctx.has_composition` et qu'aucun autre signal n'a scoré de commande (ex. session à froid sans historique) : proposer `cli.editing_studio.timeline.show`, `cli.editing_studio.timeline.edit`, `cli.editing_studio.timeline.preview` et `cli.editing_studio.script_visuals.check` (score `+35`, raison `"Projet et composition prêts : inspecter, éditer ou vérifier la timeline."`) pour que `agent suggest` ne retourne **jamais** une liste vide.
3. **Durcir les 3 schémas v1 (`schemas/agent-command-index.v1.schema.json`, `agent-search-response.v1.schema.json`, `agent-suggest-response.v1.schema.json`) :**
   - Définir les champs `required` et `properties` des objets dans `commands[]`, `results[]` (`score`, `matched_fields`, `executable_now`, `unmet_preconditions`, `unblock_with`, `schema_command`, `descriptor`), `suggestions[]` (`rank`, `score`, `command_id`, `title`, `command_template`, `surface`, `domain`, `executable_now`, `unmet_preconditions`, `reasons`, `schema_command`) et `runtime_context` (`desktop_live`, `active_screen`, `active_studio_view`, `active_project_id`, `has_composition`, `active_composition_id`, `active_composition_revision`).
   - Le test `generated_outputs_validate_against_new_v1_schemas` doit valider les 3 payloads réels contre ces schémas durcis.
4. **Tests supplémentaires obligatoires dans `src/agent_registry/tests.rs` :**
   - `cli_catalog_has_no_invented_roots_and_covers_core_families` : vérifie qu'aucune entrée `Surface::Cli` ne porte les anciens préfixes inventés (`desktop message`, `projects select`, `dossiers create`, `media import`, `editing-studio status`, `editing-studio render`, `browser status`, `sites list`, `capcut status`, `capcut voice-sync`, `hyperframes status`) et que le total CLI est >= 150.
   - `headless_context_reads_running_flag_and_session_state` : vérifie le Correctif 2.
   - `rpc_search_and_suggest_populate_bridge_runtime_context` : vérifie le Correctif 4.
   - `suggest_never_returns_empty_on_active_project_with_composition_and_no_history` : vérifie le Correctif 6.

---

## Portes de revalidation obligatoires (séquentielles — TOUTES à code retour 0)

Exécuter dans cet ordre exact et consigner tous les résultats dans une nouvelle section **`## 6. Revalidation post-audit C1`** de `native/track-content-desktop/docs/agent-control-evolution/LOT-C1-REPORT.md` :

1. Vérifier que `Cargo.toml`, `Cargo.lock` et `resources/ui-v2/` sont intouchés (`git status --short`).
2. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → **code 0**.
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **code 0 (0 warning, 0 `#[allow(dead_code)]` ajouté)**.
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0 (0 failed, incluant les nouveaux tests de parité stricte)**.
5. Smoke tests CLI réels (tous **code 0**) :
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent index` (vérifier `counts.total >= 240`, `by_surface.live == 33`, `wired_live == 17`, `unwired_live == 16`, `by_surface.skill >= 20`).
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent search "couper silence audio" --limit 5`
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent suggest --limit 5`
6. Contrôle modularité exact (tailles en octets dans le rapport) : **tous les fichiers de `src/agent_registry/` strictement < 40 960 octets**, **`src/agent_cli.rs` < 68 Ko**, **0 fichier `.rs` > 204 800 octets**.
