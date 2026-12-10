# LOT-C1-REPORT — Registre SSOT Unifié (`src/agent_registry/`), Recherche Filtrée (`agent search`) & Suggestions (`agent suggest` / `agent history`)

Date : 2026-12-09  
Spécification : [LOT-C1-SPEC.md](LOT-C1-SPEC.md)  
Statut : **VALIDÉ** (toutes les portes de la Section 8 passées avec code retour 0)

---

## 1. Périmètre et Contraintes Vérifiées

- `Cargo.toml` et `Cargo.lock` : **non modifiés** par ce lot.
- `resources/ui-v2/` : **non modifié** par ce lot.
- Aucun `#[allow(dead_code)]` ajouté.
- Tous les sous-modules de `src/agent_registry/` sont strictement sous 40 Ko.
- `src/agent_cli.rs` reste sous 68 Ko (**65 813 octets**).

---

## 2. Fichiers Créés et Modifiés (tailles exactes en octets)

### Nouveaux fichiers (`src/agent_registry/` & `schemas/`)
| Fichier | Taille (octets) | Rôle |
| :--- | ---: | :--- |
| `native/track-content-desktop/src/agent_registry/mod.rs` | 9 938 | Types canoniques, `OnceLock` SSOT, points d'entrée CLI & RPC |
| `native/track-content-desktop/src/agent_registry/catalog_cli.rs` | 33 540 | Catalogue des 66 commandes CLI |
| `native/track-content-desktop/src/agent_registry/catalog_live.rs` | 13 627 | Catalogue des 34 actions Live (`ui_v2_wired` honnête) |
| `native/track-content-desktop/src/agent_registry/catalog_scripts.rs` | 6 649 | Agrégation dynamique `tool_catalog::MODULES` + helpers + skills |
| `native/track-content-desktop/src/agent_registry/search.rs` | 16 415 | Normalisation FR/EN, scoring pondéré, filtres, préconditions |
| `native/track-content-desktop/src/agent_registry/suggest.rs` | 9 430 | Moteur de suggestions 4 signaux + garde anti-boucle |
| `native/track-content-desktop/src/agent_registry/history.rs` | 3 581 | Façade historique SQLite & détection de boucle d'échecs |
| `native/track-content-desktop/src/agent_registry/tests.rs` | 9 671 | 10 tests unitaires et d'intégration |
| `native/track-content-desktop/schemas/agent-command-index.v1.schema.json` | 1 030 | Schéma JSON Draft 2020-12 strict (`agent index`) |
| `native/track-content-desktop/schemas/agent-search-response.v1.schema.json` | 739 | Schéma JSON Draft 2020-12 strict (`agent search`) |
| `native/track-content-desktop/schemas/agent-suggest-response.v1.schema.json` | 1 014 | Schéma JSON Draft 2020-12 strict (`agent suggest`) |

### Fichiers modifiés
- `native/track-content-desktop/src/desktop_main.rs` : déclaration `pub mod agent_registry;`.
- `native/track-content-desktop/src/agent_runtime/store.rs` : table `agent_action_history`, `record_agent_action`, `list_agent_actions`, journalisation best-effort dans `Store::complete`.
- `native/track-content-desktop/src/agent_cli/schemas.rs` : enregistrement des 3 nouveaux schémas v1.
- `native/track-content-desktop/src/agent_cli.rs` (65 813 octets) : routes `agent index|search|suggest|history`, journalisation CLI dans `run()`, mise à jour de `AGENT_DISCOVERY_COMMANDS` et `print_help()`.
- `native/track-content-desktop/src/ui_bridge/handlers.rs` : routes RPC `agent.registry.index`, `agent.registry.search`, `agent.registry.suggest`.

---

## 3. Compteurs Réels de `agent index`

```json
{"by_surface":{"cli":66,"live":34,"script":51,"skill":5},"total":156,"unwired_live":17,"wired_live":17}
```

- **Total** : `156` entrées (`cli`: 66, `live`: 34, `script`: 51, `skill`: 5).
- **Live câblées UI v2** (`ui_v2_wired: true`) : `17`.
- **Live non câblées UI v2** (`ui_v2_wired: false`, avec `Precondition::LiveHandlerWired`) : `17`.

---

## 4. Résultats des Portes de Validation (Section 8)

1. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → **code 0** (`Finished dev profile`).
2. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **code 0** (0 warning).
3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0** (`1294 passed; 0 failed; 3 ignored`).
4. **Smoke tests CLI** (tous **code 0**) :
   - `track-content-desktop --compact agent index` : JSON valide, `total: 156`.
   - `track-content-desktop --compact agent search "voix gemini" --surface live` : retourne `live.studio_audio_tts` (score `330`, `executable_now: false`, `unmet_preconditions: ["desktop_live", "live_handler_wired", "active_project"]`).
   - `track-content-desktop --compact agent suggest --limit 5` : retourne 5 suggestions classées avec `loop_guard.triggered: false`.
   - `track-content-desktop --compact agent history --limit 5` : retourne les 3 actions CLI précédentes (`cli.agent.suggest`, `cli.agent.search`, `cli.agent.index`).

---

## 5. Notes pour le Lot C2 (`desktop inspect --depth full`)

- `ui_bridge/handlers.rs` construit actuellement un `RuntimeContext` minimal (`desktop_live: true`, `active_project_id`). Lors du Lot C2, enrichir ce contexte avec `active_screen`, `active_studio_view`, `has_composition`, `active_composition_id` et `active_composition_revision` permettra à `agent.registry.search` et `agent.registry.suggest` d'exploiter 100 % des préconditions en direct.

---

## 6. Revalidation post-audit C1

Date de revalidation : 2026-12-09  
Correctifs appliqués : les 6 correctifs chirurgicaux de [LOT-C1-AUDIT.md](LOT-C1-AUDIT.md) (zéro commande CLI inventée, scission `catalog_cli.rs` + `catalog_cli_studio.rs`, `desktop_live` sur `"running"` + enrichissement `RuntimeContext` via `Database` & `StudioStore`, suppression de `canvas_renderer_control` avec parité stricte `Live ↔ contract::capabilities()` = 33, `runtime_context_from_bridge` dans `handlers.rs`, qualification des scripts + agrégation dynamique des 20 vrais skills Studio, journalisation live fidèle + repli à froid `suggest.rs` + schémas v1 durcis).

### Tailles exactes en octets (contrôle modularité)
| Fichier | Taille (octets) | Limite |
| :--- | ---: | :--- |
| `src/agent_registry/catalog_cli.rs` | 23 440 | < 40 960 |
| `src/agent_registry/catalog_cli_studio.rs` | 20 293 | < 40 960 |
| `src/agent_registry/catalog_live.rs` | 13 486 | < 40 960 |
| `src/agent_registry/catalog_scripts.rs` | 8 542 | < 40 960 |
| `src/agent_registry/history.rs` | 3 581 | < 40 960 |
| `src/agent_registry/mod.rs` | 13 963 | < 40 960 |
| `src/agent_registry/search.rs` | 16 415 | < 40 960 |
| `src/agent_registry/suggest.rs` | 10 067 | < 40 960 |
| `src/agent_registry/tests.rs` | 13 452 | < 40 960 |
| `src/agent_cli.rs` | 65 863 | < 69 632 (68 Ko) |

### Résultats des portes de revalidation (toutes code 0)
1. `Cargo.toml`, `Cargo.lock` et `resources/ui-v2/` : **intouchés** par ce lot.
2. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → **code 0**.
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **code 0** (0 warning, 0 `#[allow(dead_code)]`).
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0** (`1299 passed; 0 failed; 3 ignored`).
5. **Smoke tests CLI réels** (tous **code 0**) :
   - `agent index` : `{"by_surface":{"cli":88,"live":33,"script":51,"skill":20},"total":192,"unwired_live":16,"wired_live":17}`
   - `agent search "couper silence audio" --limit 5` : `total_matches: 42`, `returned: 5`, `runtime_context.has_composition: true`, top hits `live.studio_silence_control`, `skill.audio.audio_silence_cleaner`, `cli.editing_studio.timeline.cut_candidates`.
   - `agent suggest --limit 5` : 5 suggestions classées avec `loop_guard.triggered: false` et `runtime_context` complet.

---

## 7. Validation finale Lot C1

Date : 2026-12-09  
Finitions appliquées : les 4 finitions de [LOT-C1-AUDIT-FINAL.md](LOT-C1-AUDIT-FINAL.md) (correction des 9 syntaxes CLI dans `catalog_cli.rs`, ajout des ~75 routes CLI omises réparties dans `catalog_cli_tools.rs` et `catalog_cli_studio_ext.rs`, intégration des 5 vrais skills `text_motion` via `motion_skills_catalog()`, correction des 3 références `unblock_with` + test bloquant `registry_cross_references_resolve`).

### Tailles exactes en octets (contrôle modularité final)
| Fichier | Taille (octets) | Limite |
| :--- | ---: | :--- |
| `src/agent_registry/catalog_cli.rs` | 26 748 | < 40 960 |
| `src/agent_registry/catalog_cli_tools.rs` | 16 747 | < 40 960 |
| `src/agent_registry/catalog_cli_studio.rs` | 20 293 | < 40 960 |
| `src/agent_registry/catalog_cli_studio_ext.rs` | 21 272 | < 40 960 |
| `src/agent_registry/catalog_live.rs` | 13 492 | < 40 960 |
| `src/agent_registry/catalog_scripts.rs` | 8 582 | < 40 960 |
| `src/agent_registry/history.rs` | 3 581 | < 40 960 |
| `src/agent_registry/mod.rs` | 14 162 | < 40 960 |
| `src/agent_registry/search.rs` | 16 415 | < 40 960 |
| `src/agent_registry/suggest.rs` | 10 067 | < 40 960 |
| `src/agent_registry/tests.rs` | 14 669 | < 40 960 |
| `src/agent_cli.rs` | 65 863 | < 69 632 (68 Ko) |

### Résultats des portes finales (toutes code 0)
1. `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/` : **intouchés** par ce lot.
2. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → **code 0**.
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **code 0** (0 warning, 0 `#[allow(dead_code)]`).
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0** (`1300 passed; 0 failed; 3 ignored`, incluant `registry_cross_references_resolve`).
5. Smoke test `agent index` → **code 0** :
   ```json
   {"by_surface":{"cli":178,"live":33,"script":51,"skill":25},"total":287,"unwired_live":16,"wired_live":17}
   ```
