# Rapport Final de Vérification — Évolution LiveScene & Parité CapCut (`Lots 1 → 4`)

- **Date :** 2026-12-29
- **Base Git (`HEAD`) :** `272ec8c5` (**0 commit créé**, working tree prêt pour audit)
- **Plan de référence :** `backend/desktop/docs/livescene-capcut-evolution/MASTER-PLAN.md`
- **Verdict global :** **PASS — Tous les raccords finaux, compilations, portes qualité, tests Rust (`108/108`), tests navigateur réels (`10/10`), build debug et synchronisation de skills sont au vert.**

---

## 1. Raccords finaux appliqués & correctifs

### 1.1 Extension `trim-right` LiveScene jusqu'à 20 s (`backend/desktop/src/editing_studio/composition.rs`)
- Dans `Composition::validate()` (`for clip in &self.video_clips`, lignes 2437–2465) : si `self.motion_craft_recipes.contains_key(&clip.clip_id)`, vérifie uniquement que l'asset existe, que `asset.kind == CompositionAssetKind::Video`, et que `clip.source_in_us.saturating_add(source_duration_us) <= 20_000_000` (au lieu de borner à `asset.duration_us`, la LiveScene étant recuite à la volée à l'export).
- Les clips vidéo classiques (hors `motion_craft_recipes`) restent strictement soumis à `check_asset(...)` (`<= asset.duration_us`).
- Test unitaire ajouté : `editing_studio::composition::tests::live_scene_allows_trim_right_beyond_baked_asset_up_to_20s` (couvre : `12 s` OK, `20 s` OK, `20 s + 1 µs` rejeté, clip non-LiveScene `5 s > 4 s` rejeté).

### 1.2 Loader ES module Three.js `0.180.0` hors-ligne (`backend/desktop/src/editing_studio/motion_craft.rs`)
- **Constat vérifié :** `three.module.min.js` (`338 908 o`) importe exclusivement `"./three.core.min.js"` (index 4338, 0 import dynamique), et `three.core.min.js` était absent du dossier `backend/desktop/resources/motion-runtimes/three-0.180.0/`.
- **Acquisition vérifiée (MIT, 0 €, hors `package.json`) :** téléchargement de `https://cdn.jsdelivr.net/npm/three@0.180.0/build/three.core.min.js` (`381 124 o`, `REVISION = "180"`, SHA-256 `61BA0DF005B05991361D040D8FF670E1AADFD0CE7AEEBD1FDB0725957A8957DE`). Concordance bit-à-bit confirmée entre le `three.module.min.js` local et celui de `three@0.180.0` sur jsDelivr : SHA-256 identique `E2B5EE6BCCD38FD6D8A2428546B83C5F2426D84B152EF82BE8055556E3B40EB6` (`338 908 o`). `0` occurrence de `</` dans les deux fichiers (échappement défensif `.replace("</", "<\\/")` conservé).
- **Câblage opt-in (`params.useThree == true` uniquement) :**
  - Ajout de `const THREE_CORE_MIN_JS: &str = include_str!("../../resources/motion-runtimes/three-0.180.0/three.core.min.js");`.
  - Dans `render_motion_craft_html()` : injection de `#mc-three-core-src` et `#mc-three-src`, création de `coreUrl` (Blob URL), remplacement `moduleSrc.replaceAll('"./three.core.min.js"', JSON.stringify(coreUrl))`, création de `moduleUrl`, `window.THREE = await import(moduleUrl);`, et révocation explicite des **deux** Blob URLs (`moduleUrl` puis `coreUrl`) dans `finally`.
- **Test unitaire enrichi :** `editing_studio::motion_craft::tests::custom_html_three_js_injection_is_strictly_opt_in` vérifie aussi la présence/absence de `mc-three-core-src`, `replaceAll('"./three.core.min.js"', JSON.stringify(coreUrl))`, `URL.revokeObjectURL(moduleUrl)` et `URL.revokeObjectURL(coreUrl)`.

### 1.3 Contrat de parité & synchronisation des skills
- `backend/desktop/src/ui_bridge/parity_contract_tests.rs:85` : ajout de `"src/editing_studio/linked_groups.rs"` dans `expected_paths`.
- Après rebuild du binaire debug `track-content-desktop.exe`, exécution de `editing-studio skills sync-agent-standard` :
  - Dry-run : `dryRun: true, written: 1, unchanged: 42, removedStale: 0`
  - Sync réelle : `dryRun: false, written: 1, unchanged: 42, removedStale: 0` → `.agents/skills/tc-domain-live-scene-and-motion/references/visual_production_director.md` mis à jour (lignes 28 et 90 contiennent désormais `useThree: true`, `window.__tcOnSeek` et la règle Natif vs LiveScene).

### 1.4 Correctif asynchrone dans la suite navigateur (`backend/desktop/tests/live-scene-engine-fidelity.test.mjs`)
- Ajout du paramètre `interactive` et du loader Blob ES module `three.core.min.js` + `three.module.min.js` dans `buildSceneHtml()` pour tester le chemin réel identique à `motion_craft.rs`.
- Ajout des 2 nouveaux essais navigateur réels (`svg_element_supports_drag_transform_and_inline_text_edit` et `custom_html_use_three_loads_offline_and_seeks_deterministically`).
- **Écart détecté & corrigé en 1re passe (`8/10 → 10/10`) :** `window.postMessage` étant asynchrone, la lecture synchrone de `ls-select` juste après `pointerup` retournait `undefined` sur les 2 nouveaux essais (alors que le déplacement SVG `dx=49.7, dy=-22.8, transformBox=fill-box` et le chargement Three.js `revision="180", errors=[]` réussissaient déjà). Ajout d'un `await new Promise((resolve) => setTimeout(resolve, 20))` avant vérification des événements `ls-select` / `ls-text-patch`, plus correction de la coquille `erreurattendue` → `erreur attendue`.

---

## 2. Commandes exécutées & résultats chiffrés exacts

| Contrôle | Commande | Résultat exact | Durée |
| :--- | :--- | :--- | :--- |
| Anti-résidus (pré-build & post-build) | `git grep -nE "unpack_layers\|craft-unpack\|motion_craft_unpack\|unpackToNativeLayers\|Recuire MP4" -- ':!*.md' ':!*docs/*' ':!backend/desktop/docs/*'` | **0 hit** (exit 1 `git grep` = aucun résidu) | < 1 s |
| TypeScript / Svelte | `pnpm --dir frontend/desktop-ui check` | **PASS** — `svelte-check found 0 errors and 3 warnings in 3 files` (warnings a11y préexistants) | inclus |
| Build Frontend | `pnpm --dir frontend/desktop-ui build` | **PASS** — `143` fichiers dans `dist/assets/`, `tc-scene-engine.js` `96 510 o` | `39.90 s` |
| Clippy strict (100 % CPU, sans `--jobs`) | `cargo clippy --manifest-path backend/desktop/Cargo.toml --bins --tests -- -D warnings` | **PASS** — `0` warning, `0` error (4 crates workspace) | `4m 53s` |
| Tests bin `track-content-desktop` | `cargo test --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop -- linked_groups motion_craft studio_timeline_ops studio_assets subprojects parity_contract_tests agent_registry schemas live_scene_allows_trim_right` | **PASS** — `23 passed; 0 failed; 0 ignored` (`439 filtered out`) | `1.81 s` |
| Tests intégration sécurité process | `cargo test --manifest-path backend/desktop/Cargo.toml --test no_unprotected_commands` | **PASS** — `7 passed; 0 failed; 0 ignored` | `28.03 s` |
| Tests crate `tc-studio` (`editing_studio`) | `tc_studio-2a9e20a6c57ca96f.exe linked_groups motion_craft subprojects live_scene_allows_trim_right --test-threads=1` | **PASS** — `29 passed; 0 failed; 0 ignored` (`1291 filtered out`) | `8.14 s` |
| Tests crate `tc-agent-cli` (`agent_registry`, `schemas`) | `tc_agent_cli-8313ee7040158478.exe agent_registry schemas --test-threads=1` | **PASS** — `49 passed; 0 failed; 0 ignored` (`262 filtered out`) | `3.31 s` |
| Build binaire debug | `cargo build --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop` | **PASS** — `track-content-desktop.exe` (`94 911 488 o`, `2026-12-29 06:38:42`) | `3m 45s` |
| Fidélité moteur navigateur réel (Edge headless) | `node --test backend/desktop/tests/live-scene-engine-fidelity.test.mjs` | **PASS** — `10/10 passed; 0 failed` | `99.01 s` |
| Sync skills agent standard | `track-content-desktop.exe --compact editing-studio skills sync-agent-standard` | **PASS** — `written: 1, unchanged: 42, removedStale: 0` | < 1 s |
| Hygiène workspace (Gate 1 `Invoke-MaintenanceGate.ps1`) | Contrôle `target_check/`, `.tmp.mjs`, pureté ASCII des `.ps1` de `backend/desktop/packaging/` | **PASS** — `HYGIENE_ISSUES=0` | < 1 s |
| Budget modularité (Gate 2 `Invoke-MaintenanceGate.ps1`) | Audit tailles `src/` + `crates/*/src/` (`.rs`) et `frontend/desktop-ui/src/` | **PASS** — `Rust >= 200 KB: 0`, `UI v2 src/ >= 45 KB: 0`, `Rust 100–200 KB: 17` | < 1 s |

> **Note de transparence :** `track-content-desktop` étant un workspace à 4 crates (`Cargo.toml`), les modules `editing_studio` (`linked_groups`, `motion_craft`, `subprojects`, `composition`) et `agent_registry`/`schemas` résident dans `tc-studio` et `tc-agent-cli`, pas dans le binaire racine seul (`23` tests `ui_bridge`). Ils ont été exécutés directement via les binaires fraîchement compilés par `cargo test --workspace --no-run` (`tc_studio-2a9e20a6c57ca96f.exe` et `tc_agent_cli-8313ee7040158478.exe`) pour éviter une recompilation redondante. De même, les Gates 1 et 2 d'`Invoke-MaintenanceGate.ps1` ont été exécutés directement en PowerShell plutôt que de relancer l'intégralité du script (qui aurait refait `clippy` + `pnpm build` + `cargo test --workspace`).

### Détails des 2 nouveaux essais navigateur (`live-scene-engine-fidelity.test.mjs`)
- **Test 9 (`svg_element_supports_drag_transform_and_inline_text_edit`, `287 ms`) :**
  - `wf_node_0` confirmé `SVGElement && !(el instanceof HTMLElement)`, présent ainsi que `wf_node_1` dans `ls-layers`.
  - Drag souris réel (`pointerdown` → `pointermove` → `pointerup`) sur `wf_node_1` : `ls-select` émis, `dx=49.7`, `dy=-22.8`, `transformBox=fill-box`.
  - Double-clic sur `<text data-mc-text-path="nodes.0.label">` dans `wf_node_0` : `<input id="tc-svg-inline-input">` ouvert avec `"Étape A"`, validation `Enter` → texte mis à jour en `"Étape A modifiée"`, `ls-text-patch` émis (`elementId: "wf_node_0"`, `value: "Étape A modifiée"`).
- **Test 10 (`custom_html_use_three_loads_offline_and_seeks_deterministically`, `322 ms`) :**
  - `window.THREE` chargé hors-ligne via Blob ES modules (`three.core.min.js` + `three.module.min.js`) : `errors=[]`, `revision="180"`, `isScene=true`, `childCount=1`.
  - `window.__tcOnSeek(t)` exécuté de manière déterministe : `seekLog=[0,0,0.5,1.25,0.5]`, `rotY` et `posX` strictement identiques entre les deux passages à `t=0.5`.
  - Surcouche HTML `[data-tc-id="overlay_title"]` au-dessus du `<canvas>` WebGL : `elementFromPoint` retourne la surcouche et le clic émet bien `ls-select`.

---

## 3. Audit de modularité & tailles exactes des fichiers du working tree

- **Plafonds `Invoke-MaintenanceGate.ps1` :**
  - `Rust >= 200 KB` : **0**
  - `UI v2 src/ >= 45 KB` : **0**
  - `Rust 100–200 KB` : **17** (fichiers du chantier présents dans cette tranche : `composition.rs` `150.4 KB`, `motion_craft.rs` `125.7 KB`, `studio_timeline_ops.rs` `101.9 KB`)
- **Diff global (`git diff --shortstat`) :** `127 files changed, 1357 insertions(+), 2425 deletions(-)` (inclut la régénération complète de `frontend/desktop-ui/dist/assets/`).

### Fichiers sources modifiés / ajoutés / supprimés (hors `dist/assets/`)

| Statut | Fichier | Taille (octets) |
| :--- | :--- | ---: |
| `M` | `backend/desktop/src/editing_studio/composition.rs` | `154 043` |
| `M` | `backend/desktop/src/editing_studio/motion_craft.rs` | `128 704` |
| `M` | `backend/desktop/src/ui_bridge/studio_timeline_ops.rs` | `104 332` |
| `M` | `backend/desktop/schemas/ui-rpc-methods.v1.json` | `58 994` |
| `M` | `backend/desktop/src/agent_cli/schemas.rs` | `52 242` |
| `M` | `backend/desktop/resources/motion-runtimes/motion-craft-stage.html` | `52 001` |
| `M` | `backend/desktop/resources/motion-runtimes/live-scene-runtime.js` | `48 526` |
| `M` | `backend/desktop/src/ui_bridge/studio_assets.rs` | `44 406` |
| `M` | `backend/desktop/src/agent_cli/editing_studio/motion_studio.rs` | `41 214` |
| `M` | `frontend/desktop-ui/src/lib/studio/motionCraftLive.svelte.ts` | `40 888` |
| `M` | `backend/desktop/src/ui_bridge/parity_contract_tests.rs` | `38 061` |
| `M` | `frontend/desktop-ui/src/lib/studio.svelte.ts` | `37 468` |
| `M` | `backend/desktop/tests/live-scene-engine-fidelity.test.mjs` | `36 190` |
| `M` | `frontend/desktop-ui/src/components/studio/StudioMontageView.svelte` | `28 852` |
| `M` | `backend/desktop/src/agent_registry/catalog_cli_studio.rs` | `26 884` |
| `M` | `frontend/desktop-ui/src/components/studio/timeline/TimelineContextMenu.svelte` | `24 851` |
| `M` | `frontend/desktop-ui/src/components/studio/timeline/studioTimelineStripLogic.ts` | `24 642` |
| `M` | `backend/desktop/src/editing_studio/subprojects.rs` | `24 345` |
| `M` | `frontend/desktop-ui/src/components/studio/inspector/InspectorMotionCraftTab.svelte` | `24 245` |
| `M` | `frontend/desktop-ui/src/components/studio/StudioTimelineStrip.svelte` | `24 104` |
| `M` | `frontend/desktop-ui/src/components/studio/motion-workspace/LiveSceneTimelinePanel.svelte` | `22 288` |
| `M` | `backend/desktop/src/editing_studio/mod.rs` | `15 660` |
| `M` | `frontend/desktop-ui/src/components/studio/motion-workspace/MotionDopeSheetPanel.svelte` | `14 707` |
| `M` | `frontend/desktop-ui/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` | `14 481` |
| `M` | `frontend/desktop-ui/src/components/studio/preview/PreviewFloatingContextBar.svelte` | `12 653` |
| `M` | `frontend/desktop-ui/src/lib/studio/motionCraftModel.ts` | `11 400` |
| `M` | `frontend/desktop-ui/src/components/studio/timeline/montageTimelineAdapter.ts` | `8 990` |
| `M` | `backend/desktop/src/workspace_leases/guard.rs` | `8 691` |
| `M` | `backend/desktop/src/ui_bridge/studio_motion_craft.rs` | `8 040` |
| `A` | `backend/desktop/src/editing_studio/linked_groups.rs` | `7 985` |
| `M` | `backend/desktop/src/agent_registry/catalog_live_scenes.rs` | `5 877` |
| `M` | `backend/desktop/resources/editing-studio/visual-skills/visual_production_director.md` | `5 529` |
| `M` | `.agents/skills/tc-domain-live-scene-and-motion/references/visual_production_director.md` | synchronisé |
| `M` | `frontend/desktop-ui/src/components/studio/preview/PreviewRetouchAsk.svelte` | `3 894` |
| `M` | `backend/desktop/resources/editing-studio/visual-skills/visual_production_director.json` | `2 410` |
| `M` | `frontend/desktop-ui/src/components/studio/timeline/liveSceneDoubleClick.ts` | `2 163` |
| `A` | `backend/desktop/resources/motion-runtimes/three-0.180.0/three.core.min.js` | `381 124` |
| `D` | `backend/desktop/src/editing_studio/motion_craft_unpack.rs` | supprimé |
| `D` | `backend/desktop/schemas/studio-motion-craft-unpack-request.v1.schema.json` | supprimé |

---

## 4. Point restant avant commit

Aucun blocage technique : **0 commit Git créé** conformément à la consigne. Avant de commiter, noter que `backend/desktop/docs/architecture-review/` (`UNPACK-LAYERS-AND-LIVESCENE-*.md`) et `backend/desktop/docs/livescene-capcut-evolution/` sont non suivis, et que `frontend/desktop-ui/dist/` contient les nouveaux chunks fraîchement compilés (`143` fichiers).

---

## 5. Revalidation post-audit Cloud

- **Date :** 2026-12-29 (`HEAD` inchangé : `272ec8c5`, **0 commit créé**)
- **Verdict global :** **PASS (`FAIL: 0, WARN: 0`)** — les 4 bugs fonctionnels relevés par l'audit Cloud sont corrigés et testés unitairement, le rendu `single_frame` Three.js `0.180.0` est confirmé réel, la porte complète `Invoke-MaintenanceGate.ps1` est verte (`6/6`), `live-scene-engine-fidelity.test.mjs` est `10/10` et le binaire debug `track-content-desktop.exe` est recompilé.

### 5.1 Correctifs appliqués (points 1 → 4)

| Point | Fichiers modifiés (taille finale) | Correctif & test unitaire |
| :--- | :--- | :--- |
| **1 — `[CRITIQUE]` Coupe `Ctrl+B` d'une LiveScene** | `backend/desktop/src/editing_studio/motion_craft_recipes.rs` (`22 094 o`), `backend/desktop/src/ui_bridge/studio_assets.rs` (`48 694 o`) | `share_recipe_after_split` et `share_recipe_after_duplicate` passées en `pub`. `copy_clip_metadata_on_split` appelle désormais `motion_craft_recipes::share_recipe_after_split(composition, original_id, split_id)` (préserve `scene_duration_sec = Some(4.0)` sur les deux moitiés et partitionne `linked_sfx_clip_ids` selon `tail.start_us`). Test ajouté : `ui_bridge::studio_assets::tests::split_live_scene_preserves_scene_window_and_partitions_sfx` (`AudioClip` avec `gain: 1.0`, `AudioClipKind::Effect`). |
| **2 — `[CRITIQUE]` `paste_attributes`, `duplicate` & `transfer_track`** | `backend/desktop/src/ui_bridge/studio_timeline_ops.rs` (`107 705 o`) | Retrait de la copie de `motion_craft_recipes` dans `copy_clip_metadata` (`Ctrl+Maj+V` ne transforme plus un B-roll cible en LiveScene). Appel à `share_recipe_after_duplicate(composition, clip_id, &new_id)` dans `clone_clip_at` (vide `linked_sfx_clip_ids` sur la copie). `recipe.linked_sfx_clip_ids.clear()` ajouté dans `handle_composition_transfer_track`. Tests ajoutés : `paste_attributes_does_not_copy_live_scene_recipe` et `duplicate_single_clip_keeps_recipe_and_clears_linked_sfx`. |
| **3 — `[HAUT]` Détection `mp4Dirty` après coupe ou étirement** | `backend/desktop/src/editing_studio/motion_craft.rs` (`129 428 o`) | `live_scene_mp4_is_stale` retourne désormais aussi `true` si `clip.source_in_us != 0` ou si `((clip.duration_us as f64 / 1_000_000.0) - recipe.duration_sec).abs() >= 0.05`. Assertions ajoutées dans `a_live_scene_is_stale_until_its_mp4_really_exists` (`source_in_us = 500_000` → stale, `duration_us = 2_040_000` → frais, `duration_us = 2_100_000` → stale). |
| **4 — `[HAUT]` `Alt+Clic` / `Alt+Drag` sur clip d'un groupe lié** | `frontend/desktop-ui/src/components/studio/timeline/timelineDrag.ts` (`24 772 o`), `studioTimelineStripLogic.ts` (`24 790 o`), `StudioTimelineStrip.svelte` (`24 122 o`, sous le budget `24 576 o`) | Ajout de `altKey: boolean` dans `ClipDragState` (valorisé à `ev.altKey` dans `createInitialClipDrag`). Si `ev.altKey`, `movingClipIds` n'est pas étendu via `linkedGroups`. Dans `applyUnmovedClipClick` et `onWinUp`, `d.altKey` est transmis en 3e argument `isolate` à `studio.selectClip(id, add, isolate)` (et la branche `else if (d.altKey)` garde le membre isolé après `pointerup`). |

> **Incident intermédiaire corrigé :** la première passe `Invoke-MaintenanceGate.ps1` a échoué à la compilation des deux nouveaux tests (champs `gain_db`/`AudioClipKind::Sfx` inexistants dans `studio_assets.rs` et imports `CompositionAsset`, `CompositionAssetKind`, `MediaFitMode`, `VideoClip`, `json` manquants dans `studio_timeline_ops::tests`). Les 13 erreurs ont été corrigées immédiatement avant la passe verte ci-dessous.

### 5.2 Vérification rendu réel Three.js `0.180.0` (`studio-motion-craft-render.mjs`)
- **Attente `__tcReady` confirmée :** `backend/desktop/resources/motion-runtimes/studio-motion-craft-render.mjs` (lignes 390–405) attend déjà `Boolean(window.__tcReady && typeof window.__tcSeek === "function")` (timeout 10 s) avant `waitForAssetsLoaded`, `collectScriptErrors`, `captureSingleFrames` et `runDomPreRenderAudit`. Aucune modification du script nécessaire.
- **Rendu `single_frame` réel exécuté** (scène `custom_html` avec `params.useThree: true`, `useGsap: false`, `1920×1080`, `sec: 0.5`) :
  - `EXIT: 0`, PNG écrit : **`22 719 o`**
  - `STDOUT` : `{"ok":true,"mode":"single_frame","width":1920,"height":1080,"frames":[{"sec":0.5,"outPng":"...\\frame.png"}],"domElements":[{"id":"auto_node_0","kind":"block","label":"Bloc 1","text":""},{"id":"lbl","kind":"text","label":"Titre 3D","text":"THREE r180 t=0.00"},{"id":"speaker_overlay","kind":"badge","label":"Médaillon Présentateur","text":""}]}`

### 5.3 Porte complète `Invoke-MaintenanceGate.ps1`, suite navigateur & binaire debug

Rapport officiel fraîchement généré : `backend/desktop/docs/maintenance-gate-report.md` (**2026-12-29 07:18:51**, `860,7s`, `8` cœurs logiques / 100 % CPU, miroité sur `G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\maintenance-gate-report.md`).

- **Statut global `Invoke-MaintenanceGate.ps1` : `PASS` (`FAIL: 0, WARN: 0`)**

| Gate | Statut | Durée | Résultat exact |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | `3,7s` | No residual artifacts or non-ASCII `.ps1` issues. |
| 2. Modularity Budget | **PASS** | `0,4s` | `Rust >200KB: 0` \| `Rust 100-200KB: 17` \| `UI v2 >45KB: 0` |
| 3. Cargo Check | **PASS** | `0,0s` | `0 compile errors (--workspace --bins --tests)`, prouvé par Clippy. |
| 4. Cargo Clippy (`-D warnings`) | **PASS** | `29,9s` | `0 Clippy warnings/errors (--workspace --bins --tests)`. |
| 5. Cargo Test (`--workspace --bins --tests`) | **PASS** | `713,7s` | `311 passed; 0 failed; 0 ignored` (`18.52s`) \| `133 passed; 0 failed; 1 ignored` (`34.48s`) \| `1320 passed; 0 failed; 0 ignored` (`257.87s`) \| `463 passed; 0 failed; 2 ignored` (`81.83s`) \| `463 passed; 0 failed; 2 ignored` (`46.12s`) \| `7 passed; 0 failed; 0 ignored` (`25.98s`). |
| 6. UI v2 (`pnpm check` & `build`) | **PASS** | `112,9s` | `0 svelte-check errors`, `dist built` (`entry: 91,3 KB` / limite `205 KB`, `largest: 182,1 KB`, `total: 3040,7 KB`, `143 assets`). |

- **Anti-résidus final :** `git grep -nE "unpack_layers|craft-unpack|motion_craft_unpack|unpackToNativeLayers|Recuire MP4" -- ':!*.md' ':!*docs/*' ':!backend/desktop/docs/*'` → **exit 1 (0 hit)**.
- **Suite navigateur réelle `node --test backend/desktop/tests/live-scene-engine-fidelity.test.mjs` :** **PASS `10/10`**, `0` échec (`100 170,38 ms`).
  - Essai 9 (`svg_element_supports_drag_transform_and_inline_text_edit`) : `dx=49.7, dy=-22.8, transformBox=fill-box`, `#tc-svg-inline-input` → `"Étape A modifiée"`, `ls-text-patch` émis sur `wf_node_0`.
  - Essai 10 (`custom_html_use_three_loads_offline_and_seeks_deterministically`) : `revision="180"`, `isScene=true`, `childCount=1`, `seekLog=[0,0,0.5,1.25,0.5]`, `errors=[]`, surcouche HTML `[data-tc-id="overlay_title"]` cliquable.
- **Build debug `cargo build --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop` :** **PASS** (`1m 43s`), `backend/desktop/target/debug/track-content-desktop.exe` = **`94 817 280 o`** (`2026-12-29 07:20:33`).
