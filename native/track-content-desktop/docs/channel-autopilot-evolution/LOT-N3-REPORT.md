# Compte rendu — LOT-N3

**Date :** 11 décembre 2026  
**Spécification :** [LOT-N3-SPEC.md](./LOT-N3-SPEC.md)

## Résultat

Le Capability Lab est livré avec stockage SQLite isolé par compte/niche, blueprints, benchmarks, évaluation et liaison aux projets, transition de statut des vidéos Radar, création intégrée de manques logiciel et export du backlog. Les 12 commandes CLI, 12 méthodes RPC, schémas v1 stricts, entrées de registre SSOT et trois ancrages UI v2 sont raccordés.

Le découpage final respecte le plafond particulier de `store_ops.rs` (< 28 000 octets). Aucun manifeste ni fichier strictement protégé n’a été modifié. Les huit tests hors-ligne prescrits passent.

## Garde-fous et tailles

- **Fichiers protégés : 0 changement** dans `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/lib/state.svelte.ts` et `scripts/bridge-watch.ps1` (aucun changement staged ou unstaged observé).
- **Hors périmètre :** aucune modification N3 dans `design/` ni dans `docs/interface-ui-ux-reference.md`. Des changements préexistants dans `design/native-desktop-mockups/creators-radar-2026-12-11/` et `docs/interface-ui-ux-reference.md` étaient déjà présents au début de la tâche et ont été conservés.
- 291 fichiers Rust sous `src/` inspectés : **0 > 204 800 octets**.
- 222 fichiers source UI v2 inspectés : **0 > 46 080 octets**. La porte unifiée rapporte également **0 UI v2 > 45 Ko**.
- Chaque nouveau fichier de `src/capability_lab/` fait moins de 35 000 octets; `store.rs` fait 26 293 et `store_ops.rs` 27 065 (< 28 000).
- `src/agent_cli.rs` : 67 180 (< 69 000); `src/ui_bridge/handlers.rs` : 22 023 (< 24 000); `CreatorsVideoPlayerModal.svelte` : 18 328 (< 20 000); `StudioComparisonView.svelte` : 13 033 (< 16 000); `HomeCapabilityLabPanel.svelte` : 12 429 (< 24 000); `CapabilityGapDrawer.svelte` : 10 308 (< 20 000); `capabilityLab.svelte.ts` : 7 607 (< 14 000).
- **0 `#[allow(dead_code)]` ajouté.**
- Les 23 variables CSS référencées par les deux nouveaux composants sont toutes définies dans `tokens.css`; aucune valeur de couleur littérale n’a été relevée.
- Aucun changement de dépendance : `jsonschema` est une dépendance de développement, pas une dépendance runtime. La validation runtime applique le sous-ensemble des contraintes utilisées par les trois schémas; les tests compilent les schémas avec `jsonschema::validator_for` et vérifient également les résultats du validateur runtime.

Les octets indiqués sont les tailles finales complètes, pas les deltas N3. Les sources N1/N2 déjà présentes dans le worktree ne sont pas attribuées à ce lot.

### Nouveaux fichiers

| Fichier | Octets |
|---|---:|
| `src/capability_lab/mod.rs` | 4 995 |
| `src/capability_lab/store.rs` | 26 293 |
| `src/capability_lab/store_ops.rs` | 27 065 |
| `src/capability_lab/tests.rs` | 13 205 |
| `src/agent_cli/benchmark.rs` | 9 056 |
| `src/ui_bridge/capability_lab.rs` | 10 592 |
| `src/agent_registry/catalog_cli_capability_lab.rs` | 10 315 |
| `schemas/capability-blueprint-request.v1.schema.json` | 1 280 |
| `schemas/capability-benchmark-request.v1.schema.json` | 2 557 |
| `schemas/capability-gap-request.v1.schema.json` | 1 125 |
| `resources/ui-v2/src/lib/capabilityLab.svelte.ts` | 7 607 |
| `resources/ui-v2/src/components/studio/CapabilityGapDrawer.svelte` | 10 308 |
| `resources/ui-v2/src/components/screens/home/HomeCapabilityLabPanel.svelte` | 12 429 |

### Fichiers existants modifiés

| Fichier | Octets |
|---|---:|
| `src/desktop_main.rs` | 9 759 |
| `src/agent_cli.rs` | 67 180 |
| `src/agent_cli/schemas.rs` | 37 122 |
| `src/agent_registry/mod.rs` | 18 012 |
| `src/ui_bridge/mod.rs` | 45 364 |
| `src/ui_bridge/handlers.rs` | 22 023 |
| `src/ui_bridge/parity_contract_tests.rs` | 11 275 |
| `resources/ui-v2/src/lib/state/shellPushHandlers.ts` | 6 444 |
| `resources/ui-v2/src/components/production/CreatorsVideoPlayerModal.svelte` | 18 328 |
| `resources/ui-v2/src/components/studio/StudioComparisonView.svelte` | 13 033 |
| `resources/ui-v2/src/components/screens/home/HomeScreen.svelte` | 7 053 |

### Sortie de build UI v2

`resources/ui-v2/dist/` a été reconstruit avec **89 assets** et `index.html` de 534 octets; les 90 fichiers totalisent **1 886 196 octets**. Le contenu hashé reflète aussi les lots N1/N2 déjà présents dans le worktree.

## Portes de validation — ordre de l’Étape 4

| Porte | Résultat |
|---|---|
| Garde-fous et tailles | **PASS** — protections/exclusions vérifiées, plafonds globaux et ciblés respectés, zéro allowance ajoutée. |
| `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | **PASS**, code 0 — 0 erreur Svelte/TypeScript; 75 avertissements dans 34 fichiers. |
| `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | **PASS**, code 0 — Vite a produit la distribution UI v2. |
| `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | **PASS**, code 0 — 0 avertissement Clippy, 0 erreur. |
| Filtre `capability_lab` | **PASS** — 8 réussis, 0 échec. |
| Filtre `creators_radar` | **PASS** — 11 réussis, 0 échec. |
| Filtre `workspace_hub` | **PASS** — 8 réussis, 0 échec. |
| Filtre `agent_registry` | **PASS** — 19 réussis, 0 échec. |
| Filtre `parity_contract_tests` | **PASS** — 3 réussis, 0 échec. |
| Filtre `schemas` | **PASS** — 14 réussis, 0 échec. |
| `benchmark summary` | **PASS**, code 0 — JSON valide et résumé de la niche active. |
| `agent search "benchmark capability gap manque blueprint"` | **PASS**, code 0 — JSON valide; les 12 routes `cli.benchmark.*` sont les 12 premiers résultats. |
| `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | **PASS**, code 0 — hygiène, budget modularité, Clippy et UI passent. Le test général est ignoré par `-SkipTests`; les six filtres ciblés ci-dessus ont été exécutés séparément. |

La vérification UI a d’abord révélé un type trop étroit pour le statut `wont_fix`; le type du sélecteur a été aligné sur `SoftwareGap['status']`. Le découpage initial du store a aussi fait ressortir les erreurs de compilation et de validation; celles-ci ont été corrigées avant les passes finales. Aucune capture d’écran ni revue visuelle dans une fenêtre Desktop n’est revendiquée.

Un contrôle complémentaire global `git diff --check` signale un espace final préexistant à `docs/channel-autopilot-evolution/MASTER-PLAN.md:4`, dans un fichier hors périmètre N3; il n’a pas été modifié. La porte unifiée prescrite passe.

## Sorties JSON des smoke tests

`benchmark summary` :

```json
{
  "accountId": "acc_default",
  "benchmarkCount": 0,
  "blueprintCount": 0,
  "channelId": "ch_default",
  "channelName": "Chaîne Principale",
  "criticalGapCount": 0,
  "fragileCount": 0,
  "masteredCount": 0,
  "missingGapCount": 0,
  "nicheTopic": "Général",
  "openGapCount": 0,
  "recentBenchmarks": []
}
```

`agent search` — projection JSON des résultats pertinents (15 résultats renvoyés; les 12 commandes Capability Lab occupent les 12 premières positions) :

```json
{
  "protocol": "track-content-agent-search-response.v1",
  "query": "benchmark capability gap manque blueprint",
  "returned_results": 15,
  "design_review_matches": 12,
  "top_benchmark_routes": [
    {"id":"cli.benchmark.blueprint.get","score":625,"ui_rpc_equivalent":"capability_lab.blueprint.get"},
    {"id":"cli.benchmark.blueprint.list","score":610,"ui_rpc_equivalent":"capability_lab.blueprint.list"},
    {"id":"cli.benchmark.blueprint.upsert","score":610,"ui_rpc_equivalent":"capability_lab.blueprint.upsert"},
    {"id":"cli.benchmark.gaps.list","score":600,"ui_rpc_equivalent":"capability_lab.gaps.list"},
    {"id":"cli.benchmark.gaps.update","score":600,"ui_rpc_equivalent":"capability_lab.gaps.update"},
    {"id":"cli.benchmark.gaps.create","score":585,"ui_rpc_equivalent":"capability_lab.gaps.create"},
    {"id":"cli.benchmark.gaps.export","score":535,"ui_rpc_equivalent":"capability_lab.gaps.export"},
    {"id":"cli.benchmark.list","score":480,"ui_rpc_equivalent":"capability_lab.benchmark.list"},
    {"id":"cli.benchmark.summary","score":475,"ui_rpc_equivalent":"capability_lab.summary"},
    {"id":"cli.benchmark.delete","score":475,"ui_rpc_equivalent":"capability_lab.benchmark.delete"},
    {"id":"cli.benchmark.evaluate","score":460,"ui_rpc_equivalent":"capability_lab.benchmark.evaluate"},
    {"id":"cli.benchmark.create","score":445,"ui_rpc_equivalent":"capability_lab.benchmark.create"}
  ]
}
```

## Effet de la porte unifiée

La commande prescrite a également écrit `docs/maintenance-gate-report.md` et l’a recopié vers `G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\maintenance-gate-report.md`, conformément au comportement du script.
