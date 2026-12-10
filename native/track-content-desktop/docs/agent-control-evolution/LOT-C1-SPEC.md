# LOT-C1-SPEC — Registre SSOT Unifié (`src/agent_registry/`), Recherche Filtrée (`agent search`) & Moteur de Suggestions par Historique (`agent suggest` / `agent history`)

Date : 2026-12-09  
Dépendances : Aucune (premier lot de `docs/agent-control-evolution/MASTER-PLAN.md`)  
Objectif : **Créer une source de vérité unique, indexée et interrogeable en JSON pour 100 % des commandes CLI, commandes live Desktop, scripts allowlistés, schémas et skills de Track Content Desktop**, avec filtrage multi-facettes, évaluation de préconditions temps réel et suggestions contextuelles basées sur l'état du logiciel et l'historique des actions de l'agent.

---

## 1. Périmètre exact et contraintes strictes

### Dans le périmètre de C1 (obligatoire)
1. Créer le module `native/track-content-desktop/src/agent_registry/` découpé proprement en sous-modules (< 40 Ko chacun).
2. Ajouter la table SQLite `agent_action_history` dans `src/agent_runtime/store.rs` (SQLite standard, sans FTS5 afin de ne pas toucher `Cargo.toml`) et journaliser automatiquement les exécutions de commandes CLI et live (`desktop command`).
3. Implémenter le moteur de recherche pure Rust (`src/agent_registry/search.rs`) avec normalisation/pliage d'accents FR/EN, recherche multi-termes pondérée, filtres combinables (`domain`, `category`, `surface`, `risk`, `screen`, `view`, `executable_now`, `limit`) et évaluation de préconditions contre l'état courant.
4. Implémenter le moteur de suggestions (`src/agent_registry/suggest.rs`) combinant : (a) l'état courant du logiciel/projet, (b) le graphe de transitions métier (`typical_next`), (c) l'historique récent de l'agent (`agent_action_history`), et (d) une garde anti-boucle (remonte une commande de diagnostic/précondition après 2 échecs consécutifs sur la même commande).
5. Exposer les 4 nouvelles commandes CLI dans `src/agent_cli.rs` :
   - `agent index`
   - `agent search [query] [--domain <d>] [--category <c>] [--surface <s|...>] [--risk <r>] [--screen <sc>] [--view <v>] [--executable-now] [--limit <n>]`
   - `agent suggest [--project-id <id>] [--agent-id <id>] [--limit <n>]`
   - `agent history [--agent-id <id>] [--limit <n>]`
6. Exposer les 3 RPC UI v2 correspondants dans `src/ui_bridge/handlers.rs` (`agent.registry.index`, `agent.registry.search`, `agent.registry.suggest`) pour préparer la connexion UI v2 (Lot C4) et permettre aux tests/scripts d'interroger la fenêtre en direct.
7. Ajouter les 3 schémas JSON v1 sous `native/track-content-desktop/schemas/` et les enregistrer dans `src/agent_cli/schemas.rs` (`SCHEMAS`).
8. Mettre à jour `src/agent_cli.rs` : enrichir `AGENT_DISCOVERY_COMMANDS` et synchroniser `print_help()` avec l'ensemble des routes réellement dispatchées dans `agent_cli.rs`.
9. Écrire une suite complète de tests unitaires et d'intégration dans `src/agent_registry/tests.rs` (sans casser aucun des ~1 282 tests existants).

### Hors périmètre de C1 (NE PAS modifier ici)
- **NE PAS modifier `Cargo.toml`** ni `Cargo.lock`.
- **NE PAS modifier `resources/ui-v2/`** (le branchement Ctrl+K / `AgentScriptsScreen` est réservé au Lot C4).
- **NE PAS recâbler les 16 commandes manquantes de `src/ui_v2/agent_live.rs`** (réservé aux Lots C2/C3).
- **NE PAS casser les textes testés dans `src/tool_catalog.rs` et `src/agent_cli/shortcuts.rs`** (la purge des libellés historiques `egui` est réservée au Lot C3).

---

## 2. Architecture Modulaire de `src/agent_registry/`

Déclarer `pub mod agent_registry;` dans `native/track-content-desktop/src/desktop_main.rs` (à côté de `mod agent_cli;`, `mod agent_runtime;`, etc.).

Créer les fichiers suivants :

| Fichier | Responsabilité | Taille cible |
| :--- | :--- | :--- |
| `src/agent_registry/mod.rs` | Types publics (`CommandDescriptor`, `Surface`, `Domain`, `Category`, `RiskLevel`, `HumanGate`, `Precondition`, `SearchQuery`, `SearchHit`, `Suggestion`, `RuntimeContext`), agrégation paresseuse (`OnceLock<Vec<CommandDescriptor>>`), points d'entrée CLI (`cli_index`, `cli_search`, `cli_suggest`, `cli_history`) et RPC (`rpc_index`, `rpc_search`, `rpc_suggest`). | < 18 Ko |
| `src/agent_registry/catalog_cli.rs` | Inventaire structuré et exhaustif de toutes les commandes CLI exposées dans `src/agent_cli.rs` (y compris `agent`, `desktop`, `projects`, `dossiers`, `media`, `editing-studio`, `sites`, `browser`, `motion`, `dynamic-text`, `speech`, `vectorize`, `captures`, `capcut`, `operations`, `artifacts`, `google-drive`, `scripts`, `hyperframes`, `import-d1-*`, `recipes`, `tools`, `validate/create/show/next-task/submit-task`). | < 38 Ko |
| `src/agent_registry/catalog_live.rs` | Inventaire structuré des 32 actions live de `src/agent_runtime/contract.rs` (`Command`) + sous-opérations principales (`studio_audio_tts`, `studio_review_control`, `studio_render_control`, `studio_silence_control`, `studio_speech_control`, `studio_video_capture_control`, `studio_script_visuals_control`, `studio_skills_control`, `studio_capcut_control`, `browser_control`, `shell_preferences`, `work_panel_control`, `studio_panels`, `studio_timeline`, `studio_timeline_action`, `studio_chronology`, `studio_preview`, `studio_proposal_preview`, `studio_assemble_broll`, `canvas_renderer_*`, `navigate`, `select_project`, `studio_reveal`, `panel`, `browser_navigate*`, `browser_mode`, `refresh`, `snapshot`, `message`). Inclut `ui_v2_wired: bool` reflétant l'état exact actuel dans `agent_live.rs` (honnête, jamais mensonger). | < 35 Ko |
| `src/agent_registry/catalog_scripts.rs` | Agrégation dynamique/statique depuis `crate::tool_catalog::MODULES` + `available_script_ids()` + helpers `agent-control.mjs` (CDP, `flow-inspect`, `broll-search`, `broll-results`, `browser-ensure`) + catalogue des skills Studio (`crate::editing_studio::skill_catalog`, `audio_skills`, `video_montage_skills`, `visual_research_skills`) pour exposer les entrées `Surface::Script` et `Surface::Skill`. | < 20 Ko |
| `src/agent_registry/search.rs` | Normalisation Unicode (minuscules + pliage d'accents FR `éèêëàâäîïôöùûüçœæ` -> ASCII, séparation sur espaces/ponctuation/`_`/`-`/`.`), scoring déterministe pondéré (`id` exact = 120, préfixe `id` = 80, `aliases` = 70, `title` = 50, `keywords` = 40, `cli_template` = 35, `domain`/`category` = 25, `summary` = 15), filtres multi-facettes et évaluateur de préconditions (`evaluate_preconditions`). | < 22 Ko |
| `src/agent_registry/suggest.rs` | Moteur de suggestions contextuelles (`suggest_next`) croisant : `RuntimeContext` (fenêtre live ou headless, projet actif, présence de composition, révision, onglets/écran actif), historique d'actions récent (`history.rs`), transitions `typical_next` du dernier `command_id` réussi, et garde anti-boucle (si le même `command_id` échoue >= 2 fois sur les 5 dernières actions, pénaliser cette commande et promouvoir sa commande de diagnostic/remédiation). | < 18 Ko |
| `src/agent_registry/history.rs` | Façade légère sur `agent_runtime::store::Store` pour enregistrer un `ActionRecord` (sans jamais faire échouer une commande métier si le journal est verrouillé) et lire les dernières actions + statistiques de transitions (`prev_id -> next_id`) + détection de boucle d'échec. | < 12 Ko |
| `src/agent_registry/tests.rs` | Suite complète de tests unitaires et d'intégrité (`#[cfg(test)]`). | < 22 Ko |

---

## 3. Modèle de Données Canonique (`CommandDescriptor`)

Chaque entrée du registre suit cette structure (sérialisée en `snake_case`) :

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    Cli,
    Live,
    Script,
    Skill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Domain {
    Discovery,
    Window,
    Projects,
    Dossiers,
    Media,
    Timeline,
    Montage,
    Motion,
    TextAudio,
    AudioTts,
    Visuals,
    Rhythm,
    DesignReview,
    VideoReview,
    CodeArtefacts,
    Capcut,
    Browser,
    Sites,
    Drive,
    Hyperframes,
    Scripts,
    Runs,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Discover,
    Inspect,
    Navigate,
    Edit,
    Generate,
    Review,
    Render,
    Sync,
    Manage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Read,
    Write,
    Render,
    Destructive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HumanGate {
    None,
    ConfirmFlag,
    DesktopReceipt,
    ExplicitAuthorization,
    HumanOnlyUi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Precondition {
    DesktopLive,
    ActiveProject,
    CompositionLoaded,
    ExpectedRevision,
    LinkedCapcutDraft,
    BrowserReady,
    DriveConfigured,
    DesignApproved,
    LiveHandlerWired,
}
```

Champs de `CommandDescriptor` :
- `id: String` — identifiant canonique unique en `dot.case` (ex. `agent.search`, `desktop.inspect`, `cli.editing_studio.timeline.edit`, `live.studio_timeline`, `script.video.contact_sheets`, `skill.audio.gemini_tts_voice`).
- `surface: Surface`
- `domain: Domain`
- `category: Category`
- `title: String` — libellé français clair.
- `summary: String` — description précise de l'effet exact.
- `command_template: String` — invocation exacte (ex. `editing-studio timeline edit <request.json>` ou `desktop command <request.json> (action=studio_timeline)`).
- `aliases: Vec<String>` — alias courts FR/EN (ex. `["cut", "couper", "split", "timeline edit"]`).
- `keywords: Vec<String>` — mots-clés métier bilingues FR/EN.
- `schema_id: Option<String>` — doit correspondre à un `schema_id` réel de `src/agent_cli/schemas.rs` (vérifié par test unitaire !).
- `live_action: Option<String>` — si `Surface::Live`, nom exact dans `agent_runtime::contract::capabilities()["actions"]` (vérifié par test unitaire !).
- `ui_rpc_equivalents: Vec<String>` — noms exacts des RPC `src/ui_bridge/` couverts (ex. `["studio.composition.split_at_playhead", "studio.composition.move_clips"]`).
- `screens: Vec<String>` — écrans pertinents (`editing_studio`, `projects`, `browser`, `settings`, `home`, `motion`, `production`, `agent_scripts`, `hyperframes_studio`, ou vide si global).
- `studio_views: Vec<String>` — vues Studio pertinentes (`montage_video`, `timeline`, `text_audio_workshop`, `audio_workshop`, `script_visuals`, `rhythm`, `reference_comparison`, `frame_review`, `video_review`, `code_artefacts`, ou vide).
- `risk: RiskLevel`
- `human_gate: HumanGate`
- `idempotent: bool`
- `supports_dry_run: bool`
- `ui_v2_wired: bool` — `true` pour les commandes CLI opérationnelles et les actions live réellement câblées dans `src/ui_v2/agent_live.rs` ; **`false`** pour les 16 actions live non encore recâblées dans `agent_live.rs` (avec `Precondition::LiveHandlerWired` afin que `agent search --executable-now` ne trompe jamais un agent !).
- `preconditions: Vec<Precondition>`
- `unblock_with: Vec<String>` — `command_id` ou commandes exactes permettant de lever les préconditions ou de diagnostiquer un refus (ex. `["desktop.status", "cli.projects.list"]`).
- `typical_next: Vec<String>` — `command_id` suivants recommandés après succès (ex. après `cli.projects.preview_create` -> `["cli.projects.create", "cli.dossiers.show"]`).
- `example_invocation: String` — exemple concret et valide.

---

## 4. Persistance de l'Historique d'Actions (`src/agent_runtime/store.rs` & `history.rs`)

### 4.1 Nouvelle table SQLite dans `Store::from_database` (`src/agent_runtime/store.rs`)
Ajouter à la suite du `execute_batch(...)` existant dans `Store::from_database` :

```sql
CREATE TABLE IF NOT EXISTS agent_action_history(
    action_id INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id TEXT,
    agent_id TEXT NOT NULL,
    command_id TEXT NOT NULL,
    surface TEXT NOT NULL,
    domain TEXT NOT NULL,
    project_id TEXT,
    ok INTEGER NOT NULL,
    error_code TEXT,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_agent_action_history_agent_ts
    ON agent_action_history(agent_id, action_id DESC);
CREATE INDEX IF NOT EXISTS idx_agent_action_history_cmd
    ON agent_action_history(command_id, action_id DESC);
```

### 4.2 Méthodes à ajouter sur `Store` (`src/agent_runtime/store.rs`)
1. `pub fn record_agent_action(&self, entry: &AgentActionLog) -> Result<i64, String>` — insère une ligne et purge automatiquement les entrées au-delà des 5 000 plus récentes pour garder une base légère.
2. `pub fn list_agent_actions(&self, agent_id: Option<&str>, limit: usize) -> Result<Vec<AgentActionLog>, String>` — retourne les `limit` (borné à `1..=200`, défaut `20`) actions les plus récentes.
3. Dans `Store::complete(...)`, enregistrer automatiquement l'action live complétée/échouée (`command_id = format!("live.{}", action_name)`, `surface = "live"`, `ok = result.is_ok()`, `error_code`) sans jamais faire échouer la finalisation si l'insert rencontre un souci.
4. Dans `src/agent_cli.rs::run(...)` / `dispatch(...)`, mesurer `Instant::now()`, résoudre le `command_id` canonique via `crate::agent_registry::resolve_cli_command_id(command_args)` et enregistrer l'action en best-effort (sauf pour `agent history` et `help` afin d'éviter le bruit). Utiliser `std::env::var("TRACK_CONTENT_AGENT_ID").unwrap_or_else(|_| "cli-local".to_owned())` comme `agent_id`.

---

## 5. Spécification Exacte des 4 Nouvelles Commandes CLI & 3 RPC UI v2

### 5.1 `agent index` (CLI) & `agent.registry.index` (RPC)
Retourne l'index complet structuré :
```json
{
  "schema_version": 1,
  "protocol": "track-content-agent-command-index.v1",
  "schema_path": "native/track-content-desktop/schemas/agent-command-index.v1.schema.json",
  "counts": {
    "total": 220,
    "by_surface": { "cli": 135, "live": 32, "script": 45, "skill": 18 },
    "wired_live": 16,
    "unwired_live": 16
  },
  "domains": ["discovery", "window", "..."],
  "categories": ["discover", "inspect", "..."],
  "commands": [ /* CommandDescriptor[] */ ]
}
```

### 5.2 `agent search` (CLI) & `agent.registry.search` (RPC)
Syntaxe CLI acceptée (ordre des options libre après `agent search`) :
```text
track-content-desktop [--compact] agent search [query] \
  [--domain <domain[,domain2]>] \
  [--category <category[,cat2]>] \
  [--surface <cli|live|script|skill[,...]>] \
  [--risk <read|write|render|destructive[,...]>] \
  [--screen <screen_id>] \
  [--view <studio_view_id>] \
  [--project-id <project_id>] \
  [--executable-now] \
  [--limit <1..=100>]
```
- Si `query` est omis ou vide, tous les items correspondant aux filtres sont retournés triés de manière déterministe (`executable_now DESC`, `risk ASC`, `id ASC`).
- Si un nom de filtre ou une valeur d'enum est invalide, retourner une erreur claire listant les valeurs valides (jamais d'ignorance silencieuse).
- Pour chaque résultat (`results[]`) :
  - `score: u32`
  - `matched_fields: Vec<String>` (ex. `["id", "keywords", "title"]`)
  - `executable_now: bool`
  - `unmet_preconditions: Vec<Precondition>`
  - `unblock_with: Vec<String>`
  - `schema_command: Option<String>` (ex. `"agent schema show desktop-command.v1"`)
  - `descriptor: CommandDescriptor`
- Retourne aussi `runtime_context` (synthèse du contexte évalué : `desktop_live`, `active_screen`, `active_studio_view`, `active_project_id`, `has_composition`, `active_composition_id`, `active_composition_revision`) et `facets` (compteurs par `domain`, `category`, `surface`, `risk` sur l'ensemble filtré avant `limit`).

### 5.3 `agent suggest` (CLI) & `agent.registry.suggest` (RPC)
Syntaxe CLI :
```text
track-content-desktop [--compact] agent suggest [--project-id <id>] [--agent-id <id>] [--limit <1..=20>]
```
Logique de recommandation déterministe en 4 signaux cumulés :
1. **Signal d'état courant (`RuntimeContext`) :**
   - Si aucun projet actif -> promouvoir `cli.agent.context`, `cli.projects.list`, `cli.projects.preview_create`.
   - Si projet actif sans composition -> promouvoir `cli.editing_studio.timeline.create` ou `live.studio_chronology` (`create`).
   - Si fenêtre live active (`desktop_live == true`) -> promouvoir les commandes adaptées à `active_screen` et `active_studio_view`.
   - Si la dernière action a échoué -> ne jamais ignorer l'erreur.
2. **Signal de graphe de workflow (`typical_next`) :**
   - Lire la dernière action réussie dans `agent_action_history` pour `agent_id` ; booster les `command_id` présents dans son `typical_next` (+60 pts).
3. **Signal d'historique empirique (`agent_action_history`) :**
   - Compter les paires `(prev_command_id -> next_command_id)` réussies dans l'historique récent de l'agent ; booster jusqu'à +35 pts les transitions fréquentes et fiables.
   - Donner un léger bonus (+10 pts) aux commandes du même `domain` que les 3 dernières actions réussies.
4. **Garde anti-boucle (prioritaire) :**
   - Si un `command_id` a échoué **>= 2 fois** parmi les 5 dernières actions de cet agent sans succès intermédiaire :
     - marquer `loop_guard_triggered: true` dans la réponse,
     - exclure ou fortement pénaliser (-100 pts) la commande en boucle,
     - promouvoir en tête (+90 pts) ses `unblock_with` + `desktop.inspect` / `cli.projects.show` avec `reason: "Garde anti-boucle : <command_id> a échoué N fois de suite ; vérifiez l'état et les préconditions avant de réessayer."`.

Réponse JSON (`track-content-agent-suggest.v1`) :
- `schema_version: 1`, `protocol: "track-content-agent-suggest.v1"`
- `runtime_context`
- `based_on_recent_actions` (jusqu'à 5 derniers `{ command_id, ok, error_code, created_at_ms }`)
- `loop_guard: { triggered: bool, repeated_command_id: Option<String>, consecutive_failures: usize }`
- `suggestions[]`: `{ rank, score, command_id, title, command_template, surface, domain, executable_now, unmet_preconditions, reasons: Vec<String>, schema_command }`

### 5.4 `agent history` (CLI)
Syntaxe CLI :
```text
track-content-desktop [--compact] agent history [--agent-id <id>] [--limit <1..=200>]
```
Retourne `{ "schema_version": 1, "agent_id": ..., "count": N, "actions": [...] }`.

### 5.5 RPC UI v2 (`src/ui_bridge/handlers.rs`)
Ajouter 3 routes dans `handlers::dispatch` :
- `"agent.registry.index"` -> `crate::agent_registry::rpc_index()`
- `"agent.registry.search"` -> `crate::agent_registry::rpc_search(&request.params, context)`
- `"agent.registry.suggest"` -> `crate::agent_registry::rpc_suggest(&request.params, context)`

Important : quand appelés via RPC UI v2, `rpc_search` et `rpc_suggest` construisent le `RuntimeContext` **directement depuis `BridgeContext`** (donc `desktop_live = true`, `active_screen`, `active_studio_view`, `active_project_id` sans refaire d'appel TCP loopback !).

---

## 6. Schémas JSON v1 & Synchronisation `agent_cli.rs`

1. Créer 3 nouveaux fichiers sous `native/track-content-desktop/schemas/` (JSON Schema Draft 2020-12 strict, `additionalProperties: false` sur les objets racines) :
   - `agent-command-index.v1.schema.json`
   - `agent-search-response.v1.schema.json`
   - `agent-suggest-response.v1.schema.json`
2. Déclarer ces 3 schémas dans `SCHEMAS` de `native/track-content-desktop/src/agent_cli/schemas.rs` (le test existant `every_schema_file_on_disk_is_indexed` vérifiera automatiquement l'alignement disque ↔ `SCHEMAS`).
3. Dans `src/agent_cli.rs` :
   - Ajouter les 4 routes `agent index`, `agent search ...`, `agent suggest ...`, `agent history ...` (acceptant des arguments variadiques `rest @ ..` après `search`, `suggest`, `history`).
   - Ajouter `"agent index"`, `"agent search [query] [filters]"`, `"agent suggest [--project-id <id>]"`, `"agent history [--limit <n>]"` dans `AGENT_DISCOVERY_COMMANDS` et dans `print_help()`.
   - Compléter `print_help()` pour qu'il liste également toutes les routes existantes actuellement oubliées (`desktop inspect`, `editing-studio timeline cut-candidates|preview`, `editing-studio template search|index`, `editing-studio text-audio capabilities|show|check|edit|preview|review|propose|proposal show|apply-proposal|retain-proposal|discard-proposal`, `editing-studio motion capabilities|validate|preview-frames`, `editing-studio code-artefacts scan|classify|purge`, `editing-studio script-visuals check`, `speech validate|export|separation-plan`).

---

## 7. Tests Obligatoires (`src/agent_registry/tests.rs`)

Écrire au minimum ces 10 tests unitaires et d'intégration :
1. `registry_ids_are_unique_and_non_empty` : unicité stricte de `id`, champs `title`, `summary`, `command_template`, `example_invocation` non vides.
2. `registry_schema_refs_exist_in_embedded_schemas` : chaque `schema_id: Some(id)` résout via `crate::agent_cli::schemas::find(id)`.
3. `registry_live_actions_match_contract_capabilities` : chaque action de `crate::agent_runtime::contract::capabilities()["actions"]` (hors `input` supprimé ou explicitement documenté) possède une entrée `Surface::Live` dans le registre, et `ui_v2_wired` reflète fidèlement l'état actuel de `agent_live.rs`.
4. `registry_covers_all_tool_catalog_scripts` : chaque `script_id` retourné par `tool_catalog::available_script_ids(module.id)` est indexé dans `Surface::Script`.
5. `search_handles_french_accents_aliases_and_ranking` : une requête `"couper silence audio"` ou `"sous-titres capcut"` ou `"generer voix gemini"` renvoie les commandes pertinentes en tête avec un score déterministe.
6. `search_filters_by_domain_category_surface_risk_and_executable_now` : vérifie les filtres simples et combinés, le rejet propre des filtres inconnus, et que `--executable-now` filtre les commandes dont une précondition manque (notamment les commandes `Live` non encore câblées ou exigeant `DesktopLive`).
7. `suggest_uses_runtime_context_and_workflow_transitions` : sans projet -> propose découverte/projets ; après `cli.projects.preview_create` réussi -> promeut `cli.projects.create` ; après `cli.editing_studio.timeline.show` -> promeut les actions d'édition/preview.
8. `suggest_triggers_anti_loop_guard_after_two_consecutive_failures` : simule 2 échecs consécutifs sur `cli.editing_studio.timeline.edit` dans une DB SQLite temporaire -> `loop_guard.triggered == true`, commande en boucle déclassée, `unblock_with` / diagnostic promu en rang 1.
9. `action_history_persists_and_prunes_cleanly` : vérifie `record_agent_action` et `list_agent_actions` sur une DB SQLite temporaire isolée (jamais la DB de production de l'utilisateur !).
10. `generated_outputs_validate_against_new_v1_schemas` : valide avec `jsonschema::validator_for` les payloads réels de `index`, `search` et `suggest` contre les 3 nouveaux schémas `*.v1.schema.json`.

---

## 8. Portes de Validation Séquentielles & Rapport (`LOT-C1-REPORT.md`)

Exécuter dans l'ordre exact (toutes doivent sortir avec **code retour 0**) :
1. Vérifier que `Cargo.toml` et `resources/ui-v2/` sont intouchés (`git status --short`).
2. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` (0 warning, 0 `#[allow(dead_code)]` ajouté).
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`
5. Smoke test CLI réel du binaire compilé :
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent index` (vérifier `counts.total > 180`)
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent search "voix gemini" --surface live`
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent suggest --limit 5`
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent history --limit 5`
6. Contrôle modularité : vérifier qu'aucun fichier de `src/agent_registry/` ne dépasse 40 Ko, qu'aucun fichier `.rs` du repo ne dépasse 200 Ko et que `src/agent_cli.rs` reste compact (< 68 Ko).
7. Rédiger `native/track-content-desktop/docs/agent-control-evolution/LOT-C1-REPORT.md` contenant :
   - la liste exhaustive des fichiers créés/modifiés avec leurs tailles exactes en octets,
   - les compteurs réels de `agent index` (`total`, `by_surface`, `wired_live`, `unwired_live`),
   - les sorties exactes des 4 portes Cargo + smoke tests CLI,
   - toute réserve ou observation utile pour préparer le **Lot C2** (`desktop inspect --depth full`).
