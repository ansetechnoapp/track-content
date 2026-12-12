# Rapport LOT-F2 — Planificateur actif sur rails

Date d'exécution : 2026-12-12

## Résumé

Les étapes 0 à 4 de `LOT-F2-SPEC.md` sont implémentées. Le socle ajoute le
store SQLite du planificateur et ses opérations, les paquets de mission bornés,
les vérifications déterministes sur les données du Studio, les 10 routes CLI,
les 10 RPC, le catalogue agent et les quatre schémas de requête versionnés.
Les finitions de l'étape 0 tolèrent `params = null` à la compilation d'un
gabarit NicheForge et évitent de dupliquer le contrôle `human_decision_resolved`.

Les contrôles de composition ont été isolés dans
`src/active_planner/verifier/composition.rs` afin de respecter le plafond du
fichier `verifier.rs` sans changer leur comportement.

## Fichiers créés

Tailles mesurées après formatage, en octets.

| Fichier | Taille |
|---|---:|
| `src/active_planner/mod.rs` | 11 161 |
| `src/active_planner/mission.rs` | 11 476 |
| `src/active_planner/plan_init.rs` | 13 182 |
| `src/active_planner/store.rs` | 27 210 |
| `src/active_planner/store_ops.rs` | 26 911 |
| `src/active_planner/verifier.rs` | 22 491 |
| `src/active_planner/verifier/composition.rs` | 6 161 |
| `src/active_planner/tests.rs` | 28 265 |
| `src/agent_cli/active_planner.rs` | 7 655 |
| `src/ui_bridge/active_planner.rs` | 8 289 |
| `src/agent_registry/catalog_cli_active_planner.rs` | 11 578 |
| `schemas/active-planner-init-request.v1.schema.json` | 655 |
| `schemas/active-planner-complete-request.v1.schema.json` | 1 084 |
| `schemas/active-planner-block-request.v1.schema.json` | 1 729 |
| `schemas/active-planner-insert-step-request.v1.schema.json` | 2 179 |

## Fichiers existants modifiés

Tailles finales mesurées après formatage, en octets.

| Fichier | Taille |
|---|---:|
| `src/ui_bridge/niche_forge.rs` | 7 419 |
| `src/niche_forge/compiler.rs` | 16 123 |
| `src/desktop_main.rs` | 9 799 |
| `src/agent_cli.rs` | 69 124 |
| `src/agent_cli/schemas.rs` | 39 979 |
| `src/agent_registry/mod.rs` | 18 345 |
| `src/ui_bridge/mod.rs` | 45 696 |
| `src/ui_bridge/handlers.rs` | 23 773 |
| `src/ui_bridge/parity_contract_tests.rs` | 13 310 |

## Portes de validation de l'étape 5

Exécutées séquentiellement dans l'ordre demandé.

| # | Porte | Résultat exact |
|---:|---|---|
| 1 | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | PASS — compilation terminée, 0 avertissement Clippy. |
| 2 | Tests filtre `active_planner` | PASS — 14 réussis, 0 échec; le filtre inclut les 12 tests Active Planner et 2 tests de catalogue CLI. |
| 3 | Tests filtre `niche_forge` | PASS — 11 réussis, 0 échec. |
| 4 | Tests filtre `autopilot` | PASS — 10 réussis, 0 échec. |
| 5 | Tests filtre `agent_registry` | PASS — 23 réussis, 0 échec, dont `agent_full_coverage_contract`. |
| 6 | Tests filtre `parity_contract_tests` | PASS — 3 réussis, 0 échec; le nouveau sous-module du vérificateur est recensé. |
| 7 | Tests filtre `schemas` | PASS — 19 réussis, 0 échec, dont `every_schema_file_on_disk_is_indexed`. |
| 8 | Build CLI et smoke tests | PASS — `cargo build --bin track-content-desktop` réussi. `active-planner status` a produit un JSON valide (planCount `0`, activePlan `null`). `agent search` a produit un JSON valide et classé ces dix commandes en tête : `cli.active_planner.status`, `cli.active_planner.next`, `cli.active_planner.list`, `cli.active_planner.show`, `cli.active_planner.init`, `cli.active_planner.receipts`, `cli.active_planner.block`, `cli.active_planner.complete`, `cli.active_planner.insert_step`, `cli.active_planner.skip`. |
| 9 | `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | PASS global — 0 FAIL, 0 WARN. Workspace hygiene PASS; budget de modularité PASS (0 Rust > 200 KiB, 0 source UI v2 > 45 KiB); Clippy PASS (0 erreur/avertissement); tests SKIP comme demandé; vérification et build UI v2 PASS (0 erreur Svelte, 91 assets). |
| 10 | Rapport LOT-F2 | Rédigé dans le présent fichier. |

La porte 9 a reçu des chemins temporaires explicites pour son rapport et son
miroir externe, afin de ne pas écraser le fichier
`docs/maintenance-gate-report.md` déjà modifié dans le worktree ni de publier un
rapport vers un dossier Drive. La sortie temporaire a été supprimée après
lecture.

## Garde-fous et tailles

- Tous les fichiers sous `src/active_planner/` sont sous 32 000 octets; le plus
  volumineux est `tests.rs` à 28 265 octets. `verifier.rs` est à 22 491 octets,
  sous son plafond spécifique.
- `src/agent_cli.rs` mesure 69 124 octets (< 70 000); `src/ui_bridge/handlers.rs`
  mesure 23 773 octets (< 25 000).
- Aucun des 317 fichiers Rust n'excède 204 800 octets. Le plus grand est
  `src/storage.rs`, à 203 436 octets.
- Recherche ciblée : aucune annotation `#[allow(dead_code)]` dans
  `src/active_planner/`; aucune annotation de ce type ni référence ajoutée à
  `ALLOWED_UNMAPPED_RPCS` dans les ajouts au code source.
- Les fichiers protégés sont restés intacts : `Cargo.toml`, `Cargo.lock`,
  `src/storage.rs`, `src/editing_studio/composition.rs`, `resources/ui-v2/` et
  `scripts/bridge-watch.ps1`. `git status --short` ne signale aucun changement
  sur ces chemins.
