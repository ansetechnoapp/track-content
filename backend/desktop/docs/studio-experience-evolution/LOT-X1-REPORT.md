# LOT-X1-REPORT — Socle Performance, CEF 100 % Paresseux & Veille Auto, Accélération Build & Proxies Vidéo FFmpeg

Date : 2026-12-16  
Spécification : `native/track-content-desktop/docs/studio-experience-evolution/LOT-X1-SPEC.md`

---

## 1. Vérification des 8 fichiers protégés

Vérifié via `git diff --name-only` : **0** fichier protégé modifié :
- `native/track-content-desktop/Cargo.toml` : non modifié
- `native/track-content-desktop/Cargo.lock` : non modifié
- `native/track-content-desktop/resources/ui-v2/package.json` : non modifié
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml` : non modifié
- `native/track-content-desktop/src/storage.rs` : non modifié
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` : non modifié
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` : non modifié
- `scripts/bridge-watch.ps1` : non modifié

---

## 2. Inventaire des fichiers créés et modifiés (tailles exactes en octets)

### Nouveaux fichiers créés (7)
- `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioSilence.ts` : **8 087 octets**
- `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioClipboardHistory.ts` : **8 764 octets**
- `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioProxies.svelte.ts` : **4 376 octets**
- `native/track-content-desktop/src/ui_v2/cef_idle_reaper.rs` : **8 693 octets**
- `native/track-content-desktop/src/editing_studio/proxies.rs` : **26 667 octets**
- `native/track-content-desktop/src/ui_bridge/studio_proxies.rs` : **3 974 octets**
- `native/track-content-desktop/schemas/media-proxies-request.v1.schema.json` : **576 octets**

### Fichiers modifiés principaux
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` : **33 567 octets** (allégé depuis 44 995 octets par extraction de `studioSilence.ts` et `studioClipboardHistory.ts`)
- `native/track-content-desktop/src/ui_v2/mod.rs` : **33 380 octets**
- `native/track-content-desktop/src/hyperframes_studio.rs` : garde `visible` sur `auto_open_pending` + `open(...)`, `is_busy_for_idle_reaper`, `sleep_idle_surface`
- `native/track-content-desktop/src/sites/media_helpers.rs` : `is_cef_running`, `is_busy_for_idle_reaper`, `sleep_idle_browser`
- `native/track-content-desktop/src/ui_bridge/handlers.rs` : `cef_lifecycle` et `proxy_jobs` sur `BridgeContext`
- `native/track-content-desktop/src/ui_bridge/inspect.rs` : exposition `browser.cefLifecycle`
- `native/track-content-desktop/src/ui_bridge/mod.rs` & `src/ui_bridge/handlers/studio_dispatch.rs` : routage `studio.media.proxies.*`
- `native/track-content-desktop/src/editing_studio/mod.rs` : déclaration `pub mod proxies;`
- `native/track-content-desktop/src/agent_cli/schemas.rs` : enregistrement `media-proxies-request.v1.schema.json`
- `native/track-content-desktop/src/agent_cli/editing_studio/timeline_assets.rs`, `src/agent_cli/editing_studio.rs`, `src/agent_cli.rs` : CLI `editing-studio media proxies <status|toggle|build|clear>`
- `native/track-content-desktop/src/agent_registry/catalog_cli_studio_ext.rs` : parité SSOT 4 actions `cli.editing_studio.media.proxies.*`
- `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` : ajout des 7 nouveaux fichiers dans `expected_paths`
- `native/track-content-desktop/resources/ui-v2/tsconfig.json` : `incremental: true` + `tsBuildInfoFile` dans `node_modules/.cache/`
- `native/track-content-desktop/packaging/Capture-PerfBaseline.ps1` : `binaryProfile`, `elapsedMs`, `uiDistAssetCount` (ASCII pur strict)
- `native/track-content-desktop/resources/ui-v2/src/components/studio/inspector/InspectorProjectDetails.svelte` : ligne `Proxy vidéo` (100 % `tokens.css`)
- `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewCanvasLayers.svelte` : résolution `studioProxies.resolvePlaybackPath(...)`

---

## 3. Résultats des 8 Portes de Validation Séquentielles (`--jobs 2`)

1. **Porte 1 — Intégrité & AST PowerShell :**
   - Fichiers protégés modifiés : `0`
   - `Capture-PerfBaseline.ps1` : `nonAscii=0`, `astErrors=0`
   - Contraintes : `0 #[allow(dead_code)]` ajouté, `0 std::process::Command::new` direct, `0` nouvelle couleur hexadécimale UI v2.
2. **Porte 2 — `pnpm --dir native/track-content-desktop/resources/ui-v2 check` :**
   - `svelte-check found 0 errors and 0 warnings` (`EXIT=0`, durée `73 912 ms`)
3. **Porte 3 — `pnpm --dir native/track-content-desktop/resources/ui-v2 build` :**
   - `✓ 456 modules transformed`, `✓ built in 39.73s`, `97 fichiers dans dist/assets/` (`EXIT=0`, durée totale `48 268 ms`)
4. **Porte 4 — `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` :**
   - `Finished dev profile` (`EXIT=0`, 0 warning, 0 error)
5. **Porte 5 — Tests ciblés hors-ligne (`-- --test-threads=1`) :**
   - `cef_idle_reaper` : **3 passed, 0 failed**
   - `hyperframes_studio` : **6 passed, 0 failed**
   - `proxies` : **4 passed, 0 failed**
   - `agent_registry` : **25 passed, 0 failed**
   - `schemas` : **25 passed, 0 failed**
   - `parity_contract_tests` : **3 passed, 0 failed**
   - `no_unprotected_commands` : **7 passed, 0 failed**
6. **Porte 6 — `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` :**
   - `[PASS] 1. Workspace Hygiene` · `[PASS] 2. Modularity Budget (Rust >200KB: 0 | UI v2 >45KB: 0)` · `[PASS] 3. Cargo Check` · `[PASS] 4. Cargo Clippy` · `[PASS] 6. UI v2` (`EXIT=0`)
7. **Porte 7 — Builds `debug` + `release` & Smoke Tests CLI :**
   - `cargo build --bin track-content-desktop --jobs 2` : `Finished dev profile in 5m 36s` (`EXIT=0`)
   - `cargo build --release --bin track-content-desktop --jobs 2` : `Finished release profile in 58m 29s` (`EXIT=0`)
   - `track-content-desktop.exe editing-studio media proxies status` : `EXIT=0` (`967 ms`)
   - `track-content-desktop.exe desktop inspect --depth summary` : `EXIT=0` (`23 ms`)
8. **Porte 8 — `Capture-PerfBaseline.ps1 -Samples 3 -IntervalSeconds 2 -IncludeCliInspect` :**
   - `Performance baseline saved: G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\perf-baseline.json` (`EXIT=0`)

---

## 4. Revalidation post-audit X1

Date : 2026-12-16  
Audit appliqué : `native/track-content-desktop/docs/studio-experience-evolution/LOT-X1-AUDIT.md` (5 correctifs chirurgicaux + 2 finitions finales `sleep_idle_session()` et `workArea`).

### 4.1 Correctifs appliqués
1. **Résolution projet, composition, audio & CLI (`proxies.rs`, `timeline_assets.rs`) :**
   - `resolve_canonical_project_dir` résout `folder_id` via `read_canonical_projects(&[])`, canonicalise avant `starts_with(&canonical_root)` et rejette les traversals (`../etc`).
   - `load_project_video_assets` résout l'UUID réel de la composition active (ou la plus récente) au lieu de `"default"`.
   - `encode_540p_proxy` remplace `-an` par `-c:a aac -b:a 96k`.
   - `editing-studio media proxies` lit en priorité `active_project_id` dans SQLite.
2. **Veille CEF `Sites` & `HyperFramesStudio` (`flow_browser/lifecycle.rs`, `sites/media_helpers.rs`, `hyperframes_studio.rs`, `ui_v2/mod.rs`) :**
   - `FlowBrowser::is_process_running()`, `is_busy_for_idle_reaper()`, `sleep_idle_session()` (annulation propre de `startup_task`, remise à `None` de `session`/`controller`/`closing_started`).
   - `HyperFramesStudio::has_active_resources(&self.webview_host)` branché dans `ui_v2/mod.rs`.
3. **Cycle de vie UI `studioProxies` & fallback (`studioProxies.svelte.ts`, `InspectorProjectDetails.svelte`, `PreviewCanvasLayers.svelte`, `studio.svelte.ts`, `studioClipboardHistory.ts`) :**
   - `studioProxies.init()` et `refresh(...)` branchés dans `studio.svelte.ts` / `bootstrapStudioAction` / `selectCompositionAction`.
   - `failedProxyPaths` + `markProxyFailed` + `onerror` sur `<video>` uniquement, style `.seg-btn` dans `InspectorProjectDetails.svelte` (100 % `tokens.css`), type `workArea: { inUs: number | null; outUs: number | null; trackIds: string[] | null }`.
4. **Garde-bail & propreté (`workspace_leases/guard.rs`, `studio_proxies.rs`) :**
   - `"studio.media.proxies.status"` classé en lecture seule ; import mort `json` retiré de `studio_proxies.rs`.
5. **Budgets de modularité stricts :**
   - `studio.svelte.ts` : **31 660 octets** (`< 32 000 o`)
   - `proxies.rs` : **25 545 octets** (`< 26 000 o`)
   - `ui_v2/mod.rs` : **33 372 octets** (`< 34 000 o`)
   - **0** fichier protégé modifié, **0** `#[allow(dead_code)]` ajouté.

### 4.2 Résultats des 7 Portes de Revalidation Séquentielles (`--jobs 2`)
1. **Intégrité & Tailles :** `PROTECTED_MODIFIED=0`, `ADDED_ALLOW_DEAD_CODE=0`, budgets respectés.
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check` :** `svelte-check found 0 errors and 0 warnings` (`EXIT=0`, `175 812 ms`).
3. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build` :** `✓ 456 modules transformed`, `97` assets (`EXIT=0`).
4. **`cargo clippy --bins --tests --jobs 2 -- -D warnings` :** `0` warning, `0` error (`EXIT=0`).
5. **9 suites de tests ciblées (`-- --test-threads=1`) :**
   - `cef_idle_reaper` : **3 passed, 0 failed**
   - `hyperframes_studio` : **6 passed, 0 failed**
   - `flow_browser::lifecycle` : **5 passed, 0 failed**
   - `proxies` : **5 passed, 0 failed**
   - `workspace_leases` : **24 passed, 0 failed**
   - `agent_registry` : **25 passed, 0 failed**
   - `schemas` : **25 passed, 0 failed**
   - `parity_contract_tests` : **3 passed, 0 failed**
   - `no_unprotected_commands` : **7 passed, 0 failed**
6. **`Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` :** `PASS` (`FAIL: 0`, `WARN: 0`, `Rust >200KB: 0`, `UI v2 >45KB: 0`).
7. **Builds `debug` (`2m 18s`) + `release` (`1m 04s`) & Smoke Tests CLI `release` :**
   - `track-content-desktop.exe editing-studio media proxies status` : `EXIT=0` (`1 824 ms`), `projectId` réel (`projet-495c77b5-9bb0-400f-a755-23a2c328536b`) et `compositionId` réel (`1d522a55-9f88-4975-a2a2-df9bc4761917`) résolus.
   - `track-content-desktop.exe desktop inspect --depth summary` : `EXIT=0` (`5 393 ms`), `cefLifecycle` présent (`HAS_CEF_LIFECYCLE=True`).
