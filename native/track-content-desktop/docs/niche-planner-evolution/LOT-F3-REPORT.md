# Rapport LOT-F3 — Traceur Sidebar & Toile de planification (UI v2, zéro formulaire)

Date d'exécution : 2026-12-12
Spec appliquée : `docs/niche-planner-evolution/LOT-F3-SPEC.md` (Étape 0 + Étapes 1 à 3, puis portes de l'Étape 4).

## Résumé

Les trois correctifs RPC et lecture de l'Étape 0 sont appliqués : `show` et `next`
resynchronisent seulement quand une écriture a réellement lieu, la charge utile
RPC plate conserve `reason` (block) et `stepKey` (insert_step), et
`active_planner.status(Some(projectId))` renvoie `activePlan: null` sans erreur
pour un projet sans plan.

L'Étape 1 ajoute le store réactif `activePlanner.svelte.ts` et route l'écran
`planner_canvas` dans le catalogue, la barre d'activité, la palette de commandes,
les pushes WebSocket, `App.svelte` et `agent_live.rs`.

L'Étape 2 monte `SidebarActivePlanTracker.svelte` dans les tiroirs `studio` et
`agents` de la Sidebar : traceur compact, lecture et navigation uniquement.

L'Étape 3 livre la toile : moteur géométrique pur, cartes d'étapes avec
réaction humaine 1-clic, surface pan/zoom avec caméra agent et mini-carte,
inspecteur latéral et écran orchestrateur avec bascule Toile | Liste.

Aucun fichier protégé n'a été touché. Aucun `#[allow(dead_code)]` ajouté, aucun
`<form` et aucune couleur hexadécimale codée en dur dans les nouveaux fichiers.

## Fichiers créés

Tailles mesurées, en octets.

| Fichier | Taille | Plafond spec |
|---|---:|---:|
| `resources/ui-v2/src/lib/activePlanner.svelte.ts` | 12 146 | < 18 000 |
| `resources/ui-v2/src/components/SidebarActivePlanTracker.svelte` | 7 730 | < 12 000 |
| `resources/ui-v2/src/components/planner/plannerCanvasLayout.ts` | 8 082 | < 10 000 |
| `resources/ui-v2/src/components/planner/PlannerStepCard.svelte` | 11 174 | < 14 000 |
| `resources/ui-v2/src/components/planner/PlannerNodeInspector.svelte` | 12 268 | < 14 000 |
| `resources/ui-v2/src/components/planner/PlannerCanvasStage.svelte` | 10 645 | < 20 000 |
| `resources/ui-v2/src/components/planner/PlannerCanvasScreen.svelte` | 7 049 | < 16 000 |
| `resources/ui-v2/src/styles/planner-canvas.css` | 12 945 | < 15 000 |

Chaque fichier reste aussi sous 24 000 octets.

Remarque d'implémentation : les styles propres à la carte d'étape et à
l'inspecteur sont placés dans le bloc `<style>` scopé de leur composant. Ils
utilisent les mêmes variables `tokens.css`. Ce découpage garde
`planner-canvas.css` sous son plafond de 15 Ko sans dupliquer de couleur.

## Fichiers existants modifiés

| Fichier | Taille finale | Nature |
|---|---:|---|
| `src/active_planner/store.rs` | 28 249 | `sync_decisions_if_unlocked`, `show_plan_with_sync`, `status` tolérant |
| `src/active_planner/mission.rs` | 11 813 | `next_mission_with_sync` |
| `src/active_planner/tests.rs` | 30 874 | 2 nouveaux tests Étape 0 |
| `src/ui_bridge/active_planner.rs` | 10 997 | `request_payload(method, params)`, émission conditionnelle, 1 test |
| `src/agent_cli/active_planner.rs` | 7 779 | notification conditionnelle sur `show`/`next` |
| `src/ui_v2/agent_live.rs` | 30 704 | mapping `planner_canvas` aller et retour |
| `src/ui_bridge/parity_contract_tests.rs` | 13 342 | `'planner_canvas'` dans les écrans requis |
| `resources/ui-v2/src/lib/types.ts` | 32 617 | `ScreenId` |
| `resources/ui-v2/src/lib/catalog.ts` | 20 365 | `SCREEN_META`, `SCREEN_ORDER`, `MAIN_WORKSPACE_SCREENS` |
| `resources/ui-v2/src/lib/activityBar.ts` | 3 324 | `drawerForScreen` |
| `resources/ui-v2/src/lib/state/shellPushHandlers.ts` | 6 844 | routage `active_planner.updated` / `niche_forge.updated` |
| `resources/ui-v2/src/components/modals/CommandPaletteModal.svelte` | 19 629 | `SCREEN_ORDER` |
| `resources/ui-v2/src/components/Sidebar.svelte` | 23 404 | entrée `Toile Planificateur` + 2 montages du traceur |
| `resources/ui-v2/src/App.svelte` | 13 091 | chargement paresseux de `PlannerCanvasScreen` |

`Sidebar.svelte` reste sous 26 000 octets et `App.svelte` sous 15 000 octets.

## Portes de validation de l'Étape 4

Exécutées séquentiellement dans l'ordre demandé, sur la machine locale Windows.

| # | Porte | Résultat exact |
|---:|---|---|
| 1 | `pnpm --dir resources/ui-v2 check` | PASS — `svelte-check found 0 errors and 75 warnings in 34 files`. Aucun avertissement dans les fichiers F3. |
| 2 | `pnpm --dir resources/ui-v2 build` | PASS — `✓ built in 27.86s`, `dist/index.html` reconstruit, 93 assets, entrée 275,37 Ko. |
| 3 | `cargo clippy --bins --tests --jobs 2 -- -D warnings` | PASS — sortie `Finished`, 0 avertissement Clippy. |
| 4 | `cargo test --bin track-content-desktop active_planner --jobs 2` | PASS — `17 passed; 0 failed`. 12 tests du store, 2 tests de catalogue CLI, 1 test du pont RPC et les 2 nouveaux tests Étape 0. |
| 5 | `cargo test --bin track-content-desktop parity_contract_tests --jobs 2` | PASS — `3 passed; 0 failed`. L'écran `planner_canvas` est présent dans `catalog.ts`. |
| 6 | `cargo test --bin track-content-desktop agent_registry --jobs 2` | PASS — `23 passed; 0 failed`. |
| 7 | `cargo test --bin track-content-desktop ui_v2 --jobs 2` | PASS — `33 passed; 0 failed`. |
| 8 | Vérifications statiques | PASS — `0` occurrence de `<form` dans `SidebarActivePlanTracker.svelte` et `components/planner/*` ; `0` couleur hexadécimale dans `planner-canvas.css` et `components/planner/*` ; `0` fichier UI v2 au-dessus de 46 080 o ; `0` fichier Rust au-dessus de 204 800 o. |
| 9 | `powershell -ExecutionPolicy Bypass -File packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | PASS — `[PASS] 1` hygiène, `[PASS] 2` budget de modularité (`Rust >200KB: 0`, `UI v2 >45KB: 0`), `[PASS] 3` compilation, `[PASS] 4` Clippy 0 avertissement, `[SKIP] 5` tests, `[PASS] 6` UI v2 (0 erreur, 93 assets). 0 FAIL, 0 WARN. |
| 10 | Rapport LOT-F3 | Rédigé dans le présent fichier. |

La porte 9 a reçu un chemin de rapport et un dossier miroir temporaires afin de
ne pas écraser `docs/maintenance-gate-report.md` déjà modifié dans le worktree
et de ne pas publier un rapport vers un dossier Drive. La sortie temporaire n'a
pas été conservée.

## Preuves Zéro-Formulaire et thèmes

- Recherche `grep -rn "<form"` sur `SidebarActivePlanTracker.svelte` et
  `resources/ui-v2/src/components/planner/*` : 0 résultat.
- Aucun `<input>` d'édition de plan, aucun bouton « + Ajouter une étape » et
  aucun glisser-déposer de réordonnancement dans ces fichiers. La seule action
  humaine est la résolution d'une décision déjà créée par l'agent
  (`autopilot.decisions.resolve`).
- Recherche `grep -rniE "#[0-9a-f]{3,8}\b"` sur `planner-canvas.css` et
  `components/planner/*` : 0 résultat. Toutes les couleurs viennent de
  `tokens.css` (`--bg-*`, `--text-*`, `--border*`, `--accent*`, `--success`,
  `--warning`, `--error`) ou de `color-mix(...)` sur ces variables, donc les
  thèmes Sombre et Clair suivent automatiquement.
- `@media (prefers-reduced-motion: reduce)` désactive les animations de flux,
  de halo de carte et les transitions de cadre.

## Preuves code mort et fichiers protégés

- `grep -rn "allow(dead_code)"` sur `src/active_planner`,
  `src/ui_bridge/active_planner.rs`, `src/agent_cli/active_planner.rs`,
  `components/planner/*`, `SidebarActivePlanTracker.svelte` et
  `activePlanner.svelte.ts` : 0 résultat. Aucune annotation ajoutée.
- `git status --porcelain` sur les chemins protégés renvoie une liste vide, et
  les tailles sont inchangées :
  - `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/package.json`,
    `resources/ui-v2/pnpm-lock.yaml` : aucune modification.
  - `src/storage.rs` : 203 436 o.
  - `resources/ui-v2/src/lib/studio.svelte.ts` : 44 995 o.
  - `resources/ui-v2/src/lib/state.svelte.ts` : 31 917 o.
  - `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` : 44 176 o.
  - `scripts/bridge-watch.ps1` : aucune modification.
- `pnpm build` a reconstruit `resources/ui-v2/dist` : les anciens noms de
  chunks sont remplacés par les nouveaux, comme pour chaque build UI v2.

## Limites de vérification

Les portes ci-dessus prouvent la compilation, les tests, le contrat d'écrans et
les règles statiques. Je n'ai pas lancé l'application de bureau : le rendu
visuel de la toile, du traceur Sidebar et de l'inspecteur n'a donc pas été
observé. À contrôler à l'écran dans les thèmes Sombre et Clair : cadrage
initial, pan et zoom, caméra `Suivre l'agent`, mini-carte, ouverture de
l'inspecteur via `Escape`, et cartes `waiting_human` avec réaction 1-clic.
