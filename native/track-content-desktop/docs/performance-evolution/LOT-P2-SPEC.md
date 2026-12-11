# LOT-P2-SPEC — UI v2 Lazy-Loading, Chunks Autonomes Embarqués & Build Accéléré

- **Date :** 2026-12-11
- **Plan directeur :** `native/track-content-desktop/docs/performance-evolution/MASTER-PLAN.md`
- **Prérequis :** Clôturer ou stabiliser le Lot P1 avant de lancer P2 (P2 ne touche pas `src/storage*` ni `src/agent_cli*`).
- **Problèmes mesurés :**
  1. `resources/ui-v2/dist/index.html` pèse **1 708,8 Ko** en un seul bloc monolithique (JS ~1,4 Mo + CSS ~300 Ko, avertissement Vite `> 500 kB`), parsé intégralement par WebView2 dès le démarrage.
  2. `App.svelte`, `WorkspaceScreens.svelte`, `WorkPanel.svelte`, `StudioMontageView.svelte`, `StudioPreviewStage.svelte`, `agentControlHandler.ts` et `captureHook.ts` importent statiquement toutes les vues secondaires, modales, onglets et overlays Motion (~62 Ko rien que pour `MotionVectorCanvasOverlay`, `MotionMaskOverlay`, `MotionPathOverlay` et leurs helpers).
  3. `src/ui_bridge/mod.rs` force `Cache-Control: no-store` sur tous les fichiers statiques et n'embarque que `dist/index.html` (`include_str!`), empêchant le code-splitting Vite.
  4. `pnpm check & build` prend **93,7 s** (`tsconfig.json` n'active pas `skipLibCheck: true`).
- **Rapport obligatoire à produire :** `native/track-content-desktop/docs/performance-evolution/LOT-P2-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs` et `src/storage/*`
- `native/track-content-desktop/src/ui_v2/*` (réservé au Lot P3)
- `native/track-content-desktop/resources/ui-v2/package.json` et `pnpm-lock.yaml` (aucune dépendance npm à ajouter)
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` (44 995 o) et `src/lib/state.svelte.ts` (31 917 o)

### Nouveaux fichiers à créer (3 fichiers propres)
1. `native/track-content-desktop/build.rs` *(cible < 6 Ko — génère `$OUT_DIR/embedded_ui_v2.rs` à partir de `resources/ui-v2/dist/`)*
2. `native/track-content-desktop/src/ui_bridge/embedded_ui.rs` *(cible < 6 Ko — lookup sécurisé + tests de parité des assets embarqués)*
3. `native/track-content-desktop/resources/ui-v2/src/components/AsyncView.svelte` *(cible < 3 Ko — chargeur réutilisable avec cache mémoire, états loading/erreur + bouton Réessayer)*

### Fichiers existants à modifier
**Côté Rust & Packaging :**
1. `native/track-content-desktop/src/ui_bridge/mod.rs` *(DOIT RESTER **<= 45 500 octets** — retirer `EMBEDDED_INDEX_HTML`, brancher `mod embedded_ui;`, ajouter le repli embarqué sur `GET /<rel>`, ajouter `write_http_response_with_cache` avec `immutable` sur `/assets/*` et `no-cache` sur `/`)*
2. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter `build.rs`, `src/ui_bridge/embedded_ui.rs`, `resources/ui-v2/src/components/AsyncView.svelte`)*
3. `native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` *(**ASCII pur 0 octet > 127** — Gate 6 enrichi : vérifie `dist/index.html` + `dist/assets/*.js`, affiche `entryJsKb`, `largestChunkKb`, `totalDistKb`, `chunkCount`)*
4. `native/track-content-desktop/packaging/Capture-PerfBaseline.ps1` *(**ASCII pur 0 octet > 127** — ajouter `uiDistEntryJsKb`, `uiDistLargestChunkKb`, `uiDistTotalKb`, `uiDistChunkCount` tout en conservant `uiDistIndexKb` pour rétrocompatibilité)*

**Côté UI v2 (`native/track-content-desktop/resources/ui-v2/`) :**
5. `vite.config.ts` *(supprimer `inlineEntryAssets()`, configurer `build.rollupOptions.output.manualChunks` + garder un garde-fou léger sur la présence de `dist/index.html` et `dist/assets/`)*
6. `tsconfig.json` *(ajouter `"skipLibCheck": true` tout en gardant `"strict": true`)*
7. `src/App.svelte` *(passer les vues et modales en `import()` via `AsyncView.svelte` + préchargement parallèle de `StudioMontageView` pendant `app.init()` + import dynamique de `codeArtefactsStore.svelte` dans le `setTimeout` de 3 s)*
8. `src/components/screens/WorkspaceScreens.svelte` *(passer `HomeScreen`, `SettingsScreen`, `AgentScriptsScreen`, `ProjectsScreen` en `import()` via `AsyncView.svelte`)*
9. `src/components/WorkPanel.svelte` *(passer `NavigatorWorkspace`, `WorkPanelDossier`, `WorkPanelMediaViewer` en `import()` via `AsyncView.svelte`)*
10. `src/components/studio/StudioMontageView.svelte` *(garder `TabMedia` statique pour zéro flash ; passer `TabSequences`, `TabText`, `TabSkills`, `TabEffects`, `TabTemplate` et `RhythmGeneratorPanel` en `import()` via `AsyncView.svelte`)*
11. `src/components/studio/StudioPreviewStage.svelte` *(DOIT **MAIGRIR** sous **44 500 octets** — passer `MotionVectorCanvasOverlay`, `MotionMaskOverlay`, `MotionPathOverlay` et `ExpandedPreviewScrubber` en `import()` via `AsyncView.svelte`)*
12. `src/lib/agentControlHandler.ts` *(remplacer l'import statique de `comparison.svelte` par `await import('./comparison.svelte')` uniquement dans les branches qui utilisent `comparison`)*
13. `src/lib/captureHook.ts` *(remplacer l'import statique de `settings.svelte` par `await import('./settings.svelte')` uniquement si `opts.settingsTab` est demandé)*
14. `src/styles/studio.css` + composants cibles (`StudioMotionWorkspace.svelte`, `StudioComparisonView.svelte`, `StudioCodeArtefactsView.svelte`, `StudioVideoReviewView.svelte`) *(déplacer les `@import` CSS spécifiques uniquement si `rg` confirme qu'aucune autre vue n'utilise leurs classes)*

---

## 1. Étape 1 — Embarquement autonome multi-fichiers (`build.rs` + `src/ui_bridge/embedded_ui.rs` + `mod.rs`)

### 1.1 `native/track-content-desktop/build.rs` (< 6 Ko)
Cargo exécute automatiquement `build.rs` à la racine du crate sans toucher `Cargo.toml`.
1. Localiser `dist_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")).join("resources/ui-v2/dist")`.
2. Vérifier que `dist_dir.join("index.html").is_file()` ; sinon `panic!("resources/ui-v2/dist/index.html manquant : exécutez `pnpm --dir native/track-content-desktop/resources/ui-v2 build`.")`.
3. Émettre `println!("cargo:rerun-if-changed=resources/ui-v2/dist");` ainsi que `cargo:rerun-if-changed=<rel_path>` pour **chaque sous-dossier et chaque fichier** trouvé récursivement sous `dist_dir` (ordre trié déterministe, séparateurs `/`).
4. Écrire dans `PathBuf::from(env::var("OUT_DIR")).join("embedded_ui_v2.rs")` :
   ```rust
   pub(crate) const EMBEDDED_UI_ASSETS: &[(&str, &[u8])] = &[
       ("assets/...", include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/resources/ui-v2/dist/assets/..."))),
       ("index.html", include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/resources/ui-v2/dist/index.html"))),
   ];
   ```
   *Règle Windows stricte :* toujours normaliser les chemins générés dans `concat!(...)` en slashs `/` afin d'éviter tout échappement `\` dans les littéraux Rust.

### 1.2 `native/track-content-desktop/src/ui_bridge/embedded_ui.rs` (< 6 Ko)
- Inclure le fichier généré : `include!(concat!(env!("OUT_DIR"), "/embedded_ui_v2.rs"));`
- Exposer :
  - `pub(crate) fn asset(rel_path: &str) -> Option<&'static [u8]>` :
    - Normalise un `/` initial éventuel (`rel_path.trim_start_matches('/')`).
    - Rejette immédiatement `""`, `".."`, `':'`, `'\\'`.
    - Recherche dans `EMBEDDED_UI_ASSETS` (recherche binaire `binary_search_by_key` puisque `build.rs` trie les entrées, ou itération O(n) sur ~25 entrées).
  - `pub(crate) fn index_html() -> &'static [u8]` (retourne `asset("index.html").unwrap_or_default()`).
  - `pub(crate) fn cache_control_for_asset(rel_path: &str) -> &'static str` :
    - Si `rel_path.starts_with("assets/")` → `"public, max-age=31536000, immutable"`
    - Sinon → `"no-cache"`
- **Tests unitaires obligatoires dans `src/ui_bridge/embedded_ui.rs` :**
  1. `embedded_index_html_is_non_empty_and_all_referenced_assets_exist` : lit `index_html()` en UTF-8, extrait toutes les références `src="..."` et `href="..."` pointant vers `./assets/...` ou `assets/...` ou `/assets/...`, et vérifie que **100 %** existent dans `asset(...)` avec longueur > 0, et qu'au moins 1 fichier `.js` est embarqué.
  2. `embedded_ui_rejects_traversal_and_handles_leading_slash` : vérifie que `asset("../Cargo.toml") == None`, `asset("assets\\foo.js") == None`, `asset("/index.html").is_some()`, et `cache_control_for_asset("assets/app-123.js").contains("immutable")`.

### 1.3 Mise à jour chirurgicale de `src/ui_bridge/mod.rs` (<= 45 500 octets)
1. Ajouter `mod embedded_ui;` et supprimer `const EMBEDDED_INDEX_HTML: &str = include_str!(...);`.
2. Ajouter `write_http_response_with_cache(stream, status, reason, content_type, cache_control, body)` et faire déléguer `write_http_response(...)` vers elle avec `"no-store"`.
3. Sur `GET /` et `GET /index.html` :
   - Lire `dist_root/index.html` sur disque si présent, sinon repli `embedded_ui::index_html()`.
   - Répondre avec `write_http_response_with_cache(&mut out, 200, "OK", "text/html; charset=utf-8", "no-cache", &bytes)`.
4. Sur `GET /<rel>` :
   - Tenter d'abord `dist_root.and_then(|root| read_safe_dist_asset(root, rel))` ; si `None`, tenter `embedded_ui::asset(rel).map(|b| b.to_vec())`.
   - Répondre avec `write_http_response_with_cache(&mut out, 200, "OK", content_type_for_path(rel), embedded_ui::cache_control_for_asset(rel), &bytes)`.
5. Ajouter 1 test HTTP réel dans `src/ui_bridge/mod.rs::tests` vérifiant qu'un `UiBridgeServer::start_ephemeral()` sert `GET /` en `200 OK` avec `Cache-Control: no-cache` et le premier chunk JS référencé dans `index.html` en `200 OK` avec `application/javascript` et `Cache-Control: public, max-age=31536000, immutable`.

---

## 2. Étape 2 — Vite multi-chunks, `tsconfig.json` & `AsyncView.svelte`

### 2.1 `native/track-content-desktop/resources/ui-v2/vite.config.ts`
- Supprimer `inlineEntryAssets()`.
- Conserver `base: './'`, `outDir: 'dist'`, `emptyOutDir: true`, `assetsDir: 'assets'`, `target: 'es2022'`, `sourcemap: false`.
- Configurer `build.chunkSizeWarningLimit: 500` et `build.rollupOptions.output.manualChunks` :
  - `if (id.includes('/node_modules/svelte/') || id.includes('\\node_modules\\svelte\\')) return 'vendor-svelte';`
  - Laisser Rollup/Vite créer automatiquement un chunk dédié par `import()` dynamique sans forcer de fusion artificielle.
- Ajouter un petit plugin `verifyMultiChunkBuild()` en `closeBundle()` qui vérifie que `dist/index.html` existe et qu'au moins un chunk `.js` a été généré dans `dist/assets/`, et logue `[ui-v2] build multi-chunks: N fichiers dans dist/assets/`.

### 2.2 `native/track-content-desktop/resources/ui-v2/tsconfig.json`
- Ajouter `"skipLibCheck": true` dans `compilerOptions` (sans toucher `"strict": true` ni aucune autre règle stricte).

### 2.3 Nouveau composant `resources/ui-v2/src/components/AsyncView.svelte` (< 3 Ko)
```svelte
<script lang="ts">
  import type { Component } from 'svelte';

  type AnyComponent = Component<any, any, any>;
  type Loader = () => Promise<{ default: AnyComponent }>;

  const moduleCache = new WeakMap<Loader, AnyComponent>();
  ...
```
*(Utiliser un `<script module>` pour partager `moduleCache` entre toutes les instances de `AsyncView` !)*

Comportement exact requis :
- Props : `loader: Loader`, `props?: Record<string, unknown>`, `label?: string` (défaut `'Chargement…'`), `compact?: boolean` (défaut `false`, utile pour overlays ou panneaux discrets).
- **Cache synchrone instantané :** si `moduleCache.has(loader)`, rendre immédiatement `<Resolved {...props} />` sans aucun état de chargement ni scintillement lors des retours sur une vue déjà ouverte.
- **Anti-race condition :** si `loader` change en cours de route (navigation rapide), ignorer la résolution obsolète via un compteur `loadSeq`.
- **Gestion d'erreur :** si l'`import()` échoue, afficher une carte sobre 100 % `tokens.css` avec le message d'erreur et un bouton `Réessayer` qui relance `loader()`.
- **Zéro impact sur la mise en page :** lorsque `Resolved` est monté, le rendre directement sans wrapper `<div>` superflu qui casserait les grilles flex/grid parentes (`display: contents` uniquement ou rendu direct `{#if Resolved}<Resolved {...props} />{/if}`).

---

## 3. Étape 3 — Découpage des imports dans UI v2 (0 flash, 0 régression)

### 3.1 `src/App.svelte`
1. Garder en import statique uniquement le châssis permanent : `Titlebar`, `Tabstrip`, `ActivityBar`, `Sidebar`, `WorkPanel`, `PopoverHost`, `AsyncView`.
2. Définir les loaders constants au niveau `<script>` (références stables pour le `WeakMap` d'`AsyncView` !) :
   - `loadStudioMontage = () => import('./components/studio/StudioMontageView.svelte')`
   - `loadStudioMotion = () => import('./components/studio/motion-workspace/StudioMotionWorkspace.svelte')`
   - `loadStudioComparison = () => import('./components/studio/StudioComparisonView.svelte')`
   - `loadStudioTextAudio = () => import('./components/studio/text/StudioTextAudioView.svelte')`
   - `loadStudioAudio = () => import('./components/studio/audio/StudioAudioView.svelte')`
   - `loadStudioVisuals = () => import('./components/studio/visuals/StudioVisualsView.svelte')`
   - `loadStudioFrameReview = () => import('./components/studio/frame-review/StudioFrameReviewView.svelte')`
   - `loadStudioVideoReview = () => import('./components/studio/video-review/StudioVideoReviewView.svelte')`
   - `loadStudioCodeArtefacts = () => import('./components/studio/code-artefacts/StudioCodeArtefactsView.svelte')`
   - `loadMotionScreen = () => import('./components/motion/MotionScreen.svelte')`
   - `loadProductionScreen = () => import('./components/production/ProductionScreen.svelte')`
   - `loadWorkspaceScreens = () => import('./components/screens/WorkspaceScreens.svelte')`
   - `loadNavigatorWorkspace = () => import('./components/browser/NavigatorWorkspace.svelte')`
   - `loadHyperframesStudio = () => import('./components/hyperframes/HyperframesStudioWorkspace.svelte')`
   - Modales & tiroirs conditionnels :
     - `{#if app.createModalOpen}<AsyncView loader={loadProjectCreateModal} compact />{/if}`
     - `{#if app.commandPaletteOpen}<AsyncView loader={loadCommandPaletteModal} compact />{/if}`
     - `{#if app.isStudio && studio.libraryDrawerOpen}<AsyncView loader={loadLibraryDrawer} compact />{/if}`
     - `{#if app.isStudio && studio.expandedPreviewOpen}<AsyncView loader={loadExpandedPreviewModal} compact />{/if}`
     *(Attention : vérifier avant de conditionner ces 4 modales qu'aucune d'entre elles n'enregistre de raccourci clavier global nécessaire quand elle est fermée ! `Ctrl+K` et `Escape` sont déjà gérés dans `App.svelte` ; confirmer pour les 4.)*
3. **Préchargement zéro-latence au boot :** dans `onMount`, appeler `void loadStudioMontage();` en parallèle de `app.init()` et `studio.init()` pour que la vue par défaut soit déjà en cache quand `app.data` arrive.
4. **Retrait de `codeArtefactsStore.svelte` du chemin critique :** remplacer l'import statique en tête de `App.svelte` par un `setTimeout(..., 3_000)` propre (avec `clearTimeout` dans le cleanup `$effect`) qui exécute `void import('./lib/codeArtefactsStore.svelte').then(({ codeArtefacts }) => codeArtefacts.prefetchProject(pid, 0));`.

### 3.2 `src/components/screens/WorkspaceScreens.svelte`
- Remplacer les 4 imports statiques (`HomeScreen`, `SettingsScreen`, `AgentScriptsScreen`, `ProjectsScreen`) par 4 loaders stables passés à `<AsyncView>`.

### 3.3 `src/components/WorkPanel.svelte`
- Remplacer les 3 imports statiques (`NavigatorWorkspace`, `WorkPanelDossier`, `WorkPanelMediaViewer`) par 3 loaders stables passés à `<AsyncView>` (`props={{ mode: 'dock' }}` pour `NavigatorWorkspace`, `compact` pour le panneau latéral).

### 3.4 `src/components/studio/StudioMontageView.svelte`
- Conserver `TabMedia`, `StudioPreviewStage`, `StudioInspector`, `StudioTimelineStrip` en imports statiques (cœur de la vue Montage).
- Passer en `<AsyncView>` les 5 onglets secondaires (`TabSequences`, `TabText`, `TabSkills`, `TabEffects`, `TabTemplate`) + `RhythmGeneratorPanel` (monté uniquement si `rhythmView`).

### 3.5 `src/components/studio/StudioPreviewStage.svelte` (objectif : taille < 44 500 octets)
- Passer les 3 overlays Motion lourds (~62 Ko avec leurs helpers) en `<AsyncView compact>` :
  - `MotionVectorCanvasOverlay` (uniquement monté quand `isVectorOverlayActive && comp`)
  - `MotionMaskOverlay` (uniquement monté quand `isMaskOverlayActive && comp`)
  - `MotionPathOverlay` (uniquement monté quand `motionWorkspaceMode && interactiveCanvas && showMotionPath && ...`)
- Passer également `ExpandedPreviewScrubber` en `<AsyncView compact>` (uniquement monté quand `expandedMode`).
- Préserver intégralement toutes les props transmises à chaque overlay.

### 3.6 Stores dynamiques & Découpage CSS par vue
1. **`src/lib/agentControlHandler.ts` :** supprimer `import { comparison } from './comparison.svelte';` en tête de fichier et utiliser `const { comparison } = await import('./comparison.svelte');` uniquement dans le handler de comparaison.
2. **`src/lib/captureHook.ts` :** supprimer `import { settingsStore } from './settings.svelte';` en tête de fichier et utiliser `const { settingsStore } = await import('./settings.svelte');` uniquement quand `opts.settingsTab` est fourni.
3. **Découpage CSS (`src/styles/studio.css`) :**
   - Vérifier par `rg` avant chaque déplacement qu'aucune autre vue n'utilise les classes du fichier :
     - Déplacer `@import './studio-motion-workspace.css';` dans `StudioMotionWorkspace.svelte` (vérifier si `.stage-wireframe-*` est utilisé uniquement quand `StudioMotionWorkspace` est monté — oui).
     - Déplacer `@import './studio-comparison.css';` dans `StudioComparisonView.svelte`.
     - Déplacer `@import './studio-code-artefacts.css';` dans `StudioCodeArtefactsView.svelte`.
     - Déplacer `@import './studio-video-review.css';` dans `StudioVideoReviewView.svelte` **uniquement** si `StudioFrameReviewView.svelte` n'utilise aucune classe `.vr-*` (sinon importer aussi `studio-video-review.css` dans `StudioFrameReviewView.svelte` ou la garder).

---

## 4. Étape 4 — Alignement des métriques Packaging (ASCII pur strict)

1. **`native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` (Gate 6) :**
   - Vérifier à la fois `dist\index.html` ET qu'il existe au moins un fichier `.js` dans `dist\assets\`.
   - Calculer :
     - `$totalDistKb` : somme de tous les fichiers sous `dist\`
     - `$entryJsKb` : taille de `dist\assets\index-*.js` (ou premier script référencé dans `dist\index.html`)
     - `$largestChunkKb` : taille du plus gros fichier `.js` sous `dist\assets\`
     - `$chunkCount` : nombre total de fichiers sous `dist\assets\`
   - Afficher dans le résumé Gate 6 :
     `0 svelte-check errors, dist built (entry: {0} KB, largest: {1} KB, total: {2} KB, {3} assets).`
2. **`native/track-content-desktop/packaging/Capture-PerfBaseline.ps1` :**
   - Conserver `uiDistIndexKb` (rétrocompatibilité) et ajouter dans `artifacts` :
     - `uiDistEntryJsKb`
     - `uiDistLargestChunkKb`
     - `uiDistTotalKb`
     - `uiDistChunkCount`
   - Rester strictement **0 octet non-ASCII** et **< 15 Ko** pour `perf-baseline.json`.

---

## 5. Portes de validation obligatoires (séquentielles — TOUTES à code retour 0)

Exécuter dans cet ordre exact et consigner tous les résultats exacts (dont la liste complète des chunks Vite avant/après et le temps exact de `pnpm check` + `pnpm build`) dans `native/track-content-desktop/docs/performance-evolution/LOT-P2-REPORT.md` :

1. **Contrôle fichiers protégés & tailles :**
   - `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/package.json`, `pnpm-lock.yaml`, `studio.svelte.ts`, `state.svelte.ts`, `src/storage*`, `src/ui_v2/*` intacts.
   - `StudioPreviewStage.svelte` **< 44 500 octets** (en baisse vs 44 954 o) ; `src/ui_bridge/mod.rs` **<= 45 500 octets** ; **0 fichier UI v2 > 46 080 o** ; **0 fichier `.rs` > 204 800 o**.
   - **0 octet non-ASCII** + **0 erreur AST PowerShell** sur `Invoke-MaintenanceGate.ps1` et `Capture-PerfBaseline.ps1`.
2. **UI v2 Check & Build chronométrés :**
   ```powershell
   Measure-Command { pnpm --dir native/track-content-desktop/resources/ui-v2 check }
   Measure-Command { pnpm --dir native/track-content-desktop/resources/ui-v2 build }
   ```
   - **BLOQUANT :** code `0` (`0 errors` sur `svelte-check`), **0 avertissement Vite `Some chunks are larger than 500 kB`**, chunk d'entrée JS **< 350 Ko** (vs **1 708,8 Ko** en baseline), et aucun chunk JS individuel **>= 500 Ko**.
3. **Rust Clippy & Tests (validation de `build.rs` + `embedded_ui` + HTTP) :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_bridge --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2 -- --test-threads=1
   ```
   - **BLOQUANT :** code `0`, `0` warning Clippy, `0` `#[allow(dead_code)]`, tous les tests `embedded_ui` + `ui_bridge` + `parity_contract_tests` PASS.
4. **Capture de la nouvelle baseline Perf & Porte Qualité :**
   ```powershell
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -Samples 2 -IntervalSeconds 1
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests
   ```
   - Vérifier que `04_reports/perf-baseline.json` contient bien `uiDistEntryJsKb`, `uiDistLargestChunkKb`, `uiDistTotalKb` et `uiDistChunkCount`, et que la Porte Qualité affiche **PASS** (0 FAIL, 0 WARN).
