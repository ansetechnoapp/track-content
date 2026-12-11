# LOT P2 — Rapport d’implémentation et de validation

- **Date :** 2026-12-11
- **Spécification :** [LOT-P2-SPEC.md](./LOT-P2-SPEC.md)
- **Résultat :** toutes les portes obligatoires de la Section 5 passent après correction d’un lint Clippy.

## Résumé

- Le démarrage charge maintenant le châssis permanent et précharge `StudioMontageView`; les vues secondaires, onglets, modales, overlays et stores sont répartis en imports dynamiques.
- `AsyncView.svelte` partage un cache mémoire entre instances, évite les résolutions obsolètes et rend les erreurs de chargement réessayables.
- Vite émet des chunks JavaScript et CSS distincts. Le binaire Rust embarque récursivement `dist/` et sert les assets embarqués si le répertoire sur disque est absent.
- Aucun fichier protégé n’a été modifié dans le cadre du LOT P2. Les changements P1 déjà présents dans `src/storage.rs` et `src/storage/maintenance.rs` étaient visibles dès l’état initial et ont été conservés.
- Pour que le store des paramètres ne soit chargé que si `opts.settingsTab` est fourni, le hook d’inspection `captureHook` n’expose plus son ancien champ `settingsTab`; aucun consommateur interne n’a été trouvé. L’application du tab demandé reste conditionnelle et différée.

## Mesures avant / après

Mesure du `dist/` présent avant le premier build P2 :

| Fichier / mesure | Avant | Après |
|---|---:|---:|
| `dist/index.html` | 1 749 766 o (1 708,76 KiB) | 534 o (0,52 KiB) |
| Chunk JS d’entrée | `index-sIgZYpng.js`, 1 444 597 o | `index-Cti33mKf.js`, 233 688 o (228,21 KiB) |
| Plus grand chunk JS | 1 444 597 o | 233 688 o (228,21 KiB) |
| Assets dans `dist/assets/` | 2 | 79 (49 JS, 30 CSS) |
| Taille totale de `dist/` | 3 499 179 o | 1 772 061 o (1 730,53 KiB) |

L’entrée JS diminue de **83,82 %** par rapport au chunk JS P0/P1 observé avant le build. Le total de `dist/` diminue de **49,36 %** malgré l’émission des chunks autonomes. Aucun chunk JS n’atteint 500 000 o; aucun avertissement Vite `Some chunks are larger than 500 kB` n’a été émis.

### Inventaire complet des chunks JavaScript Vite

Avant : `index-sIgZYpng.js` — 1 444 597 o.

Après (49 fichiers, tailles exactes en octets) :

```text
40965  AgentScriptsScreen-BYqu0gG9.js
13395  codeArtefactsStore.svelte-ByxPrU6_.js
9447   CommandPaletteModal-HNX1WR0A.js
1050   ExpandedPreviewModal-t2qEUT7g.js
3877   ExpandedPreviewScrubber-m6TNoaVo.js
30600  HomeScreen-BvCYCETC.js
6944   HyperframesStudioWorkspace-BrULRN3S.js
233688 index-Cti33mKf.js
9216   LibraryDrawer-DXFUg0yC.js
10135  MotionMaskOverlay-CG6Bvrc2.js
5854   MotionPathOverlay-C1iuPq83.js
58253  MotionScreen-B8AM6bDt.js
11366  motionStageWorldsHelpers-BaK20gMb.js
11198  MotionVectorCanvasOverlay-Bsmp-wjq.js
7735   motionVectorHelpers-DuLGxC1o.js
28512  motionWorkspace.svelte-CS0qLMWu.js
16588  NavigatorWorkspace-BAd5CcDw.js
25871  ProductionScreen-Cmi_wMk6.js
3853   ProjectCreateModal-Bb7cQIly.js
10742  ProjectsScreen-BM_qJiVo.js
4231   RhythmGeneratorPanel-DVc6Ib8v.js
12568  scripts.svelte-DbCD4Kec.js
8804   settings.svelte-tDZipH-t.js
38088  SettingsScreen-BKMXjpAH.js
94539  StudioAudioView-fqlT9GCS.js
25665  StudioCodeArtefactsView-DrOyoxsL.js
18082  StudioComparisonView-DQcWtqiB.js
51023  StudioFrameReviewView-C7nmR63S.js
62419  StudioInspector-Bc-xq5y8.js
11889  StudioMontageView-C0l-rajQ.js
95990  StudioMotionWorkspace-CKCa8-Aa.js
87840  StudioPreviewStage-D1rRwa68.js
72593  StudioTextAudioView-B-NcFJKO.js
86785  StudioTimelineStrip-BKJyPLbB.js
50362  StudioVideoReviewView-BuuJ4t-m.js
47641  StudioVisualsView-D4RAZy1Y.js
6528   TabEffects-KqyWrXMF.js
9536   TabSequences-Bm8IV0wi.js
9771   TabSkills-2uEQmIAM.js
14690  TabTemplate-DCx1JSFi.js
4423   TabText-ylEQERa-.js
3032   timelineMediaVisuals-CGut6DIE.js
14509  timelineWheel-D8XhxWaa.js
5689   UnifiedTimelineRuler-D0eAkzAV.js
50849  vendor-svelte-C7e2-9RI.js
26488  videoReviewStore.svelte-Ciu5LWQO.js
6587   WorkPanelDossier-DRcfYOrC.js
3032   WorkPanelMediaViewer-ClAH0Bqn.js
1901   WorkspaceScreens-S0C-3UgD.js
```

Le CSS d’entrée avant P2 était `index-aGTUVm4r.css` (304 816 o). Après, Vite produit 30 assets CSS séparés inclus dans les 79 assets; les feuilles Comparaison, Code & Artefacts, Motion et Revue vidéo ne sont plus importées globalement depuis `studio.css`.

## Tailles des sources P2

| Fichier | Octets |
|---|---:|
| `build.rs` | 2 274 |
| `src/ui_bridge/embedded_ui.rs` | 5 786 |
| `src/ui_bridge/mod.rs` | 45 154 |
| `src/ui_bridge/parity_contract_tests.rs` | 9 002 |
| `resources/ui-v2/vite.config.ts` | 1 605 |
| `resources/ui-v2/tsconfig.json` | 375 |
| `resources/ui-v2/src/App.svelte` | 10 246 |
| `resources/ui-v2/src/components/AsyncView.svelte` | 2 678 |
| `resources/ui-v2/src/components/screens/WorkspaceScreens.svelte` | 1 264 |
| `resources/ui-v2/src/components/WorkPanel.svelte` | 15 240 |
| `resources/ui-v2/src/components/studio/StudioMontageView.svelte` | 16 187 |
| `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` | 44 176 |
| `resources/ui-v2/src/components/studio/preview/previewHelpers.ts` | 24 003 |
| `resources/ui-v2/src/components/studio/preview/previewStageModel.ts` | 10 999 |
| `resources/ui-v2/src/lib/agentControlHandler.ts` | 12 221 |
| `resources/ui-v2/src/lib/captureHook.ts` | 9 922 |
| `resources/ui-v2/src/styles/studio.css` | 299 |
| `resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` | 9 408 |
| `resources/ui-v2/src/components/studio/StudioComparisonView.svelte` | 11 481 |
| `resources/ui-v2/src/components/studio/code-artefacts/StudioCodeArtefactsView.svelte` | 3 848 |
| `resources/ui-v2/src/components/studio/video-review/StudioVideoReviewView.svelte` | 7 058 |
| `packaging/Invoke-MaintenanceGate.ps1` | 16 850 |
| `packaging/Capture-PerfBaseline.ps1` | 13 554 |

Les limites strictes sont respectées : `build.rs`, `embedded_ui.rs` et `AsyncView.svelte` sont chacun sous leur plafond; `mod.rs` fait 45 154 o (<= 45 500); `StudioPreviewStage.svelte` fait 44 176 o (< 44 500). Il reste **0 fichier UI v2 source > 46 080 o**, **0 fichier `.rs` > 204 800 o** et **0 `#[allow(dead_code)]` ajouté**.

## Portes de validation — Section 5

### 1. Tailles, protections, ASCII et AST PowerShell

- Résultat : **PASS**.
- PowerShell : `Invoke-MaintenanceGate.ps1` **16 850 o, 0 octet non-ASCII, 0 erreur AST**; `Capture-PerfBaseline.ps1` **13 554 o, 0 octet non-ASCII, 0 erreur AST**.
- Contrôle des plafonds : tous les fichiers nommés ci-dessus respectent leur seuil; les scans UI/Rust donnent chacun **0 fichier trop grand**.
- `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/package.json`, `pnpm-lock.yaml`, `src/lib/studio.svelte.ts`, `src/lib/state.svelte.ts` et `src/ui_v2/` sont restés intacts. Les deux chemins P1 `src/storage.rs` et `src/storage/maintenance.rs` étaient déjà modifiés/non suivis avant P2 et le sont restés sans intervention P2.

### 2. UI v2 — commandes chronométrées

Commandes exécutées séquentiellement avec `Measure-Command` :

```powershell
Measure-Command { pnpm --dir native/track-content-desktop/resources/ui-v2 check }
Measure-Command { pnpm --dir native/track-content-desktop/resources/ui-v2 build }
```

- `check` : code **0**, **0 erreur**, 75 avertissements Svelte sur 34 fichiers; durée mesurée **77,9158249 s**.
- `build` : code **0**, durée mesurée **53,2206612 s**; Vite annonce `built in 38.73s` et `build multi-chunks: 79 fichiers dans dist/assets/`.
- Durée cumulée mesurée : **131,1364861 s**. La baseline historique du plan était 93,7 s; cette exécution dépasse donc cette mesure de **37,4364861 s** (~39,95 %). Aucun gain de durée n’est revendiqué; les seuils bloquants de découpage et de taille sont satisfaits.
- Entrée JS : **233 688 o (228,21 KiB)**, donc < 350 Ko; chunk JS maximum : **233 688 o**, donc aucun chunk >= 500 Ko; avertissement Vite de chunk > 500 kB : **absent**.

### 3. Clippy Rust et tests

Commande finale :

```powershell
cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings
```

- Code retour **0**, durée **6 min 28 s**, **0 avertissement Clippy**.
- Une première exécution a détecté `collapsible_if` dans la nouvelle branche HTTP; la condition a été fusionnée comme recommandé puis Clippy a repassé.

Commandes de tests exécutées ensuite, séquentiellement :

```powershell
cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_bridge --jobs 2 -- --test-threads=1
cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2 -- --test-threads=1
```

- `ui_bridge` : **96 réussis, 0 échec, 0 ignoré** (1 269 filtrés), dont les deux tests `embedded_ui` et le test HTTP réel avec cache-control; durée **42,16 s**.
- `parity_contract_tests` : **3 réussis, 0 échec, 0 ignoré** (1 362 filtrés).
- Aucun `#[allow(dead_code)]` n’a été ajouté.

### 4. Baseline et porte qualité

Commande de capture :

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -Samples 2 -IntervalSeconds 1
```

La capture a écrit `G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\perf-baseline.json` (**5 752 o**, `durationSec=3.34`). Valeurs vérifiées :

| Champ JSON | Valeur |
|---|---:|
| `uiDistIndexKb` | 0,52 |
| `uiDistEntryJsKb` | 228,21 |
| `uiDistLargestChunkKb` | 228,21 |
| `uiDistTotalKb` | 1 730,53 |
| `uiDistChunkCount` | 79 |

Commande de qualité :

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests
```

- Résultat global : **PASS**, **FAIL: 0, WARN: 0**.
- Gate 1 Workspace Hygiene : PASS, 4,4 s.
- Gate 2 Modularity Budget : PASS, 0,3 s (**0 Rust > 200 Ko; 0 UI v2 > 45 Ko**).
- Gate 3 Cargo Check : PASS, 0 compile error.
- Gate 4 Cargo Clippy : PASS, 0 avertissement/erreur, 3,9 s.
- Gate 5 Cargo Test : SKIP conformément à `-SkipTests`; les suites ciblées obligatoires ont été exécutées séparément et passent.
- Gate 6 UI v2 : PASS, 0 erreur Svelte; entrée 228,2 KB, maximum 228,2 KB, dist total 1 730,5 KB, 79 assets; 91,4 s.

Le script a aussi actualisé `docs/maintenance-gate-report.md` et son miroir Drive.

## Note hors des portes demandées

L’agent Rust a également essayé `cargo fmt --check`; cette commande reste en échec sur du formatage préexistant dans `tests/no_unprotected_commands.rs`, fichier laissé intact et hors du périmètre P2. Le formatage ciblé des nouveaux fichiers Rust ainsi que `git diff --check` passent.
