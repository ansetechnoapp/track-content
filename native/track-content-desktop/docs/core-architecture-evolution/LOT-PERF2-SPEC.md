# LOT-PERF2-SPEC — Découpage Cargo Workspace (4 Crates) & Hygiène Bundle UI v2 < 200 Ko (100 % Code-Only)

**Plan parent :** `native/track-content-desktop/docs/core-architecture-evolution/MASTER-PLAN.md`  
**Ordre :** Lot 3 / 5 (exécuté en **100 % Code-Only** directement après `LOT-PERF1B-SPEC.md`, suivi immédiatement par `LOT-PERF3-SPEC.md`).

---

## 0. RÈGLE ABSOLUE : 100 % CODE-ONLY — ZÉRO COMMANDE LONGUE

- **INTERDICTION STRICTE** d'exécuter `cargo` (`check`, `clippy`, `test`, `build`, `run`), `pnpm` (`check`, `build`), `node --test`, `Capture-PerfBaseline.ps1` ou `Invoke-MaintenanceGate.ps1` pendant ce lot.
- Écris, modifie et supprime **100 % du code** demandé dans cette spécification (Rust, Svelte/TS, schémas JSON, scripts PowerShell ASCII pur, tests unitaires inclus), puis **arrête-toi immédiatement** avec uniquement la liste des fichiers touchés et leurs tailles en octets.
- **Aucune vérification ne sera lancée avant la fin complète de l'écriture de TOUS les lots (`PERF-1A` → `PERF-4`).** La passe globale de build / `clippy` / `pnpm` / tests et corrections progressives est regroupée exclusivement dans `FINAL-VERIFICATION-CHECKLIST.md`.

### Objectif d'architecture
1. **Diviser par 3 à 5× les temps de compilation incrémentale et `cargo clippy`** en exploitant le `[workspace] resolver = "3"` déjà présent dans `native/track-content-desktop/Cargo.toml` pour extraire 3 crates bibliothèques internes bien bornées (`crates/tc-core`, `crates/tc-studio`, `crates/tc-agent-cli`) consommées par le binaire racine `track-content-desktop` (`tc-desktop`).
2. **Ramener le chunk JS d'entrée UI v2 de `334,6 Ko` sous `200 Ko`** et délester `videoReviewStore.svelte.ts` (`44,4 Ko` → `< 28 Ko`), avec garde-fou automatique dans `vite.config.ts` et `Invoke-MaintenanceGate.ps1`.

### Fichiers protégés dans PERF-2
- `src/editing_studio/voice_studio/*`, `resources/ui-v2/src/components/studio/audio/*` (sauf `AudioTimeline.svelte` en PERF-3), `scripts/bridge-watch.ps1`.
- **Aucune nouvelle dépendance externe** ajoutée dans `Cargo.toml` (uniquement des crates path locales `crates/tc-*` partageant exactement les mêmes versions épinglées via `[workspace.dependencies]`).

---

## Étape 1 — Découpage Cargo Workspace à 4 Crates (`native/track-content-desktop/crates/`)

### 1.1 Structure cible (zéro cycle de dépendances)
```text
native/track-content-desktop/
  Cargo.toml              # [workspace] members = [".", "crates/tc-core", "crates/tc-studio", "crates/tc-agent-cli"]
  crates/
    tc-core/              # socle pur : system_command, domain, desktop_data, project_root, project_media_paths, worktree_runtime, storage (+ sous-modules), workspace_hub, workspace_leases, catalog, artifact_access, offscreen_renderer_contract
    tc-studio/            # dépend de tc-core : editing_studio (+ sous-modules), motion, motion_templates, niche_forge, active_planner, capability_lab, channel_plan, creators_radar, autopilot, planner, quiz_video, speech, dossiers, project_coordinator, project_registry_sync, google_drive, services
    tc-agent-cli/         # dépend de tc-core + tc-studio : agent_contract, agent_registry, agent_runtime, tool_catalog, dynamic_text_cli_support, script_bridge, agent_cli
  src/                    # crate binaire racine (track-content-desktop + track-content-desktop-agent-update) : desktop_main, main, agent_update, host_window, webview_host, layout, media, migration, demo_media, browser_cdp, terminal, worker, sites, ui_bridge, ui_v2
```

### 1.2 Règles strictes d'extraction sans régression
1. Factoriser les versions exactes déjà épinglées dans `[workspace.dependencies]` du `Cargo.toml` racine et référencer `{ workspace = true }` dans les 3 `crates/tc-*/Cargo.toml`, ainsi que `[workspace.lints.clippy]` (`lints.workspace = true`) pour conserver exactement les mêmes règles Clippy sur les 4 crates.
2. **Ne jamais casser les chemins d'import existants à l'intérieur des modules déplacés :**
   - Dans `src/desktop_main.rs` (crate racine), ré-exporter les modules déplacés (`pub use tc_core::{...}; pub use tc_studio::{...}; pub use tc_agent_cli::{...};`) afin que `ui_bridge`, `ui_v2` et les tests d'intégration (`tests/no_unprotected_commands.rs`) conservent leurs imports propres.
   - Si un module de `tc-studio` dépendait d'un type d'`ui_bridge` (par ex. `PushEvent` / `EventHub` dans `proxies.rs` ou `cli_notify` dans `agent_cli`), déplacer ces types légers de contrat (`PushEvent`, `EventHub`, `cli_notify`) dans `tc-core` (ex. `tc_core::events`) pour garantir un **graphe acyclique strict (`tc-core` → `tc-studio` → `tc-agent-cli` → `tc-desktop`)**.
   - Vérifier que tous les `include_str!` / chemins relatifs vers `resources/` ou `schemas/` utilisent `CARGO_MANIFEST_DIR` résolu proprement (ex. `../../resources/...` depuis `crates/tc-*` ou constante `workspace_root()` dans `tc-core`) afin qu'aucun test ne casse après déplacement.
3. **Mettre à jour `packaging/Invoke-MaintenanceGate.ps1` (ASCII pur strict) :**
   - Étendre la porte `2. Modularity Budget` pour scanner `src/` **ET** `crates/*/src/` (plafond identique 200 Ko par `.rs`).
   - Passer `--workspace --bins --tests` sur `cargo clippy` et `cargo test` afin que les 4 crates soient toujours vérifiées ensemble.
   - **Vérifier 0 octet non-ASCII dans `Invoke-MaintenanceGate.ps1`.**

---

## Étape 2 — Délestage `videoReviewStore.svelte.ts` (`44,4 Ko` → `< 28 Ko`)

1. Extraire de `resources/ui-v2/src/lib/videoReviewStore.svelte.ts` 2 modules TypeScript purs (< 12 Ko chacun) sans modifier aucune signature publique de `VideoReviewStore` ni de `videoReview` :
   - `resources/ui-v2/src/lib/videoReviewAnnotations.ts` : gestion du dessin, normalisation et persistance des annotations frame (`draftAnnotation`, `draftShapes`, `annotationsByComment`, helpers de géométrie/export).
   - `resources/ui-v2/src/lib/videoReviewRpc.ts` : appels `bridge.call(...)` typés (rendus, versions, commentaires, preuves, import média, historique, batch de corrections).
2. `videoReviewStore.svelte.ts` délègue vers ces 2 modules et redescend strictement sous **28 000 octets**.
3. Enregistrer ces 2 nouveaux fichiers dans `parity_contract_tests.rs`.

---

## Étape 3 — Retour du Chunk d'Entrée UI v2 sous `200 Ko` & Garde-fou Automatique

1. **Audit & découpage des imports statiques du chemin critique (`App.svelte`, `Sidebar.svelte`, `Titlebar.svelte`, `WorkPanel.svelte`, `state.svelte.ts`, `shellPushHandlers.ts`) :**
   - Identifier tout store ou écran lourd importé statiquement au démarrage (ex. `studio.svelte.ts`, `comparison.svelte.ts`, `motionWorkspace.svelte.ts`, `videoReviewStore.svelte.ts`, `audio.svelte.ts`, `textAudio.svelte.ts`, `visualsStore.svelte.ts`, `codeArtefactsStore.svelte.ts`, `frameDesignStore.svelte.ts`, `frameReviewStore.svelte.ts`, `creatorsRadar.svelte.ts`, `voiceStudio.svelte.ts`) et le basculer en import dynamique paresseux (ou dispatch d'événements WebSocket via un registre léger `registerPushListener(event, fn)` dans `shellPushHandlers.ts` pour éliminer l'import statique des stores métiers depuis le shell).
   - Résoudre l'avertissement Rollup préexistant sur le double import statique/dynamique de `comparison.svelte.ts`.
2. **Affiner `manualChunks` et ajouter le garde-fou bloquant dans `resources/ui-v2/vite.config.ts` :**
   - Conserver le chunk `vendor-svelte`.
   - Dans `verifyMultiChunkBuild()`, mesurer la taille exacte du chunk JS d'entrée référencé par `dist/index.html` (`entryJsBytes`) et **échouer le build** (`throw new Error(...)`) si `entryJsBytes > 205 * 1024` (plafond dur **205 Ko**, cible **< 200 Ko**).
3. **Ajouter le contrôle dans `packaging/Invoke-MaintenanceGate.ps1` (Gate 6, ASCII pur) :**
   - Reporter `entry: X KB (limit 205 KB)` et passer la Gate 6 en `FAIL` si le chunk d'entrée dépasse `205 KB`.
