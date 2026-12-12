# Rapport LOT N4 — Orchestrateur Autopilote

Date : 2026-12-12  
Spécification : `LOT-N4-SPEC.md`  
Résultat final : **PASS** — toutes les portes demandées ont réussi après correction du test d’ordre des gardes.

## Étape 0 — Micro-finitions N3

- `CapabilityGapDrawer.svelte` conserve le benchmark sélectionné s’il existe encore; sinon il privilégie celui du projet actif, puis le premier benchmark. La case de création du manque n’apparaît pas pour `mastered`, et les champs sont vidés après une création réussie.
- `capability_lab.rs::request_payload` retire aussi `benchmarkId`, `benchmark_id`, `gapId` et `gap_id` des enveloppes plates. Le test `flat_request_payload_removes_benchmark_and_gap_envelope_keys` couvre ces quatre clés.

## Fichiers source créés

| Fichier | Octets |
|---|---:|
| `src/autopilot/mod.rs` | 4 105 |
| `src/autopilot/store.rs` | 25 737 |
| `src/autopilot/store_decisions.rs` | 21 644 |
| `src/autopilot/tests.rs` | 11 928 |
| `src/agent_cli/autopilot.rs` | 7 556 |
| `src/ui_bridge/autopilot.rs` | 8 329 |
| `src/agent_registry/catalog_cli_autopilot.rs` | 10 846 |
| `schemas/autopilot-run-request.v1.schema.json` | 1 117 |
| `schemas/autopilot-decision-request.v1.schema.json` | 1 809 |
| `schemas/autopilot-resolve-request.v1.schema.json` | 847 |
| `resources/ui-v2/src/lib/autopilot.svelte.ts` | 9 601 |
| `resources/ui-v2/src/components/WorkPanelDecisionQueue.svelte` | 17 469 |

## Fichiers source modifiés

| Fichier | Octets |
|---|---:|
| `resources/ui-v2/src/components/studio/CapabilityGapDrawer.svelte` | 10 534 |
| `src/ui_bridge/capability_lab.rs` | 11 349 |
| `src/desktop_main.rs` | 9 778 |
| `src/agent_cli.rs` | 67 333 |
| `src/agent_cli/schemas.rs` | 37 290 |
| `src/agent_registry/mod.rs` | 18 116 |
| `src/ui_bridge/mod.rs` | 45 383 |
| `src/ui_bridge/handlers.rs` | 22 323 |
| `src/ui_bridge/parity_contract_tests.rs` | 11 902 |
| `resources/ui-v2/src/lib/state/shellPushHandlers.ts` | 6 582 |
| `resources/ui-v2/src/components/WorkPanel.svelte` | 15 393 |
| `resources/ui-v2/src/components/Titlebar.svelte` | 19 872 |

Les trois schémas sont Draft 2020-12 stricts (`additionalProperties: false`) et publiés dans le catalogue CLI. Les dix commandes CLI sont déclarées sous `Domain::Runs` avec une correspondance RPC 1:1, les trois `schema_id` requis et les mots-clés FR/EN. Le pont expose les dix méthodes `autopilot.*`, pousse `autopilot.updated` après chaque mutation et pousse `workspace.changed` lorsqu’une directive est mémorisée. Les tests de parité statique couvrent les douze nouveaux fichiers N4.

## Artefacts générés par la reconstruction UI

La reconstruction exigée a réémis les 91 assets de `resources/ui-v2/dist/assets/` et `dist/index.html` (534 octets). Les 91 assets totalisent 1 907 917 octets. Les tailles exactes des bundles N4 sont :

| Asset généré | Octets |
|---|---:|
| `dist/assets/CapabilityGapDrawer-Bsj5eUyp.js` | 7 737 |
| `dist/assets/CapabilityGapDrawer-geuPUlrn.css` | 2 329 |
| `dist/assets/WorkPanelDecisionQueue-Buh7uElr.js` | 10 979 |
| `dist/assets/WorkPanelDecisionQueue-CBUrF3MM.css` | 6 327 |

Le rapport de la porte unifiée, également réécrit par le script demandé, est `docs/maintenance-gate-report.md` (**1 815 octets**). Le script a aussi signalé le miroir du rapport vers le pont Drive local.

## Étape 4 — Portes et résultats

1. **Garde-fous et tailles : PASS.** 0 fichier Rust source au-dessus de 204 800 octets; 0 fichier UI v2 source maintenu au-dessus de 46 080 octets (hors `dist/` généré et `node_modules/`); 0 `#[allow(dead_code)]` dans les nouveaux modules Rust. Les plafonds spécifiques sont respectés : `store.rs` 25 737/28 000, `store_decisions.rs` 21 644/24 000, `agent_cli.rs` 67 333/69 000, `handlers.rs` 22 323/24 000, `WorkPanel.svelte` 15 393/18 000, `WorkPanelDecisionQueue.svelte` 17 469/24 000, `Titlebar.svelte` 19 872/21 000 et `autopilot.svelte.ts` 9 601/14 000 octets.
2. **UI v2 : PASS.** `pnpm --dir native\track-content-desktop\resources\ui-v2 check` : code 0, 0 erreur svelte-check et 75 avertissements. `pnpm --dir native\track-content-desktop\resources\ui-v2 build` : code 0; `dist/` reconstruit. Les couleurs des deux composants de décision utilisent les variables de thème existantes; aucune couleur hex/RGB/HSL littérale n’y est présente.
3. **Clippy strict : PASS.** `cargo clippy --manifest-path native\track-content-desktop\Cargo.toml --bins --tests --jobs 2 -- -D warnings` : code 0, aucune alerte ni erreur.
4. **Tests ciblés : PASS.**

   | Sélecteur | Résultat |
   |---|---:|
   | `autopilot` | 9/9 (8 tests autopilot requis + contrat des 10 commandes) |
   | `capability_lab` | 9/9 |
   | `creators_radar` | 11/11 |
   | `workspace_hub` | 8/8 |
   | `agent_registry` | 20/20 |
   | `parity_contract_tests` | 3/3 |
   | `schemas` | 15/15 |
   | `no_unprotected_commands` | 7/7 |

   Les huit sélecteurs ont été lancés séquentiellement, chacun avec code 0. Le premier passage autopilot avait révélé que `advance_stage` retournait `run_not_running` avant le code requis `pending_decisions_blocking`; la vérification des décisions a été déplacée avant celle du statut, puis Clippy et les huit sélecteurs ont tous repassé.
5. **Smoke CLI en lecture seule : PASS.** Les trois commandes ont renvoyé un JSON valide. `status` a montré le compte/niche par défaut, zéro run et zéro décision en attente. `next-action` a retourné `recommendedMode: "start_run"` et l’ADN complet de la niche. Pour `agent search "autopilot decision etape validation"`, le JSON indique `returned=16`, `totalMatches=16`; les dix commandes N4 sont les dix premiers résultats, dans cet ordre :

   ```text
   cli.autopilot.decisions.request
   cli.autopilot.decisions.list
   cli.autopilot.decisions.dismiss
   cli.autopilot.decisions.resolve
   cli.autopilot.run.advance
   cli.autopilot.next_action
   cli.autopilot.runs.list
   cli.autopilot.status
   cli.autopilot.run.start
   cli.autopilot.run.set_status
   ```

   Sortie JSON `autopilot status` :

   ```json
   {
     "accountId": "acc_default",
     "activeRun": null,
     "channelId": "ch_default",
     "channelName": "Chaîne Principale",
     "pendingDecisionCount": 0,
     "runCount": 0
   }
   ```

   Sortie JSON `autopilot next-action` :

   ```json
   {
     "accountId": "acc_default",
     "agentDirectives": [],
     "autonomyMode": "autopilot",
     "channelDna": {
       "avoidRules": [],
       "defaultRecipeId": null,
       "defaultWorldId": null,
       "editorialPromise": "",
       "preferredSkills": [],
       "referenceNotes": "",
       "targetAudience": "",
       "targetCutIntervalSec": 3.5,
       "targetDurationSec": 600,
       "targetLufs": -14.0,
       "toneKeywords": []
     },
     "channelId": "ch_default",
     "channelName": "Chaîne Principale",
     "pendingDecisions": [],
     "projectId": null,
     "recentlyResolvedDecisions": [],
     "recommendedMode": "start_run",
     "run": null
   }
   ```

6. **Build binaire et maintenance : PASS.** `cargo build --manifest-path native\track-content-desktop\Cargo.toml --bin track-content-desktop --jobs 2` a réussi. `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` a terminé avec code 0 : hygiène, modularité, Cargo check/Clippy et UI v2 PASS; 0 FAIL, 0 WARN. La porte a bien omis les tests via `-SkipTests`; ceux-ci ont été exécutés séparément à l’étape 4.4.

## Fichiers protégés et limites de comparaison

`Cargo.toml`, `Cargo.lock`, `src/storage.rs` (203 436 octets), `studio.svelte.ts` (44 995 octets), `state.svelte.ts` (31 917 octets) et `scripts/bridge-watch.ps1` sont restés non modifiés. Aucun fichier n’a été écrit sous `design/` ni dans `docs/interface-ui-ux-reference.md`. Ces deux derniers emplacements présentaient déjà des changements indexés au début de la tâche (maquette Créateurs et référence UI); ils ont été laissés en l’état, sans nettoyage ni réversion. Aucun écart détecté dans les contrats existants N1–N3 après les tests ciblés.

Taille finale du présent rapport : 8260 octets.
