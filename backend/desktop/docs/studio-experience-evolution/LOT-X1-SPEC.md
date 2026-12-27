# LOT-X1-SPEC — Socle Performance, CEF 100 % Paresseux & Veille Auto, Accélération Build & Proxies Vidéo FFmpeg

Date : 2026-12-16  
Plan directeur : `native/track-content-desktop/docs/studio-experience-evolution/MASTER-PLAN.md`  
Tâches couvertes : **T01** (`studio.svelte.ts` < 32 Ko) · **T02** (CEF paresseux + `CefIdleReaper`) · **T03** (Cache TS incrémental + télémétrie build & `cliInspect` release) · **T04** (Moteur Proxies FFmpeg + parité CLI/RPC/SSOT + UI `Proxy`).  
Objectif : **Assainir durablement la modularité UI v2, supprimer la consommation RAM/CPU inutile de CEF au démarrage et en veille, fiabiliser la télémétrie build/CLI, et doter le lecteur de proxies vidéo légers transparents sans jamais altérer l'export MP4 final.**

---

## 0. Garde-fous Absolus & Inventaire Exact

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `scripts/bridge-watch.ps1`

*(Exception explicitement autorisée dans ce lot : `resources/ui-v2/src/lib/studio.svelte.ts` EST la cible principale de T01 pour être ramenée de 44 995 o sous 32 000 o.)*

### Contraintes transversales obligatoires
- **Zéro** `#[allow(dead_code)]` ajouté.
- **Zéro** `std::process::Command::new` direct (utiliser `crate::worker::run_scheduled_media_command` ou `crate::system_command::background_command`, validé par `tests/no_unprotected_commands.rs`).
- **Zéro** nouvelle couleur hexadécimale dans UI v2 (`100 % tokens.css`).
- **Zéro** warning `svelte-check` (`pnpm check`: `0 errors and 0 warnings`) et **zéro** warning `cargo clippy --bins --tests -- -D warnings`.
- **Scripts `.ps1`** en ASCII pur strict (`0` caractère non-ASCII, `0` erreur AST PowerShell).
- **Modularité :** `studio.svelte.ts < 32 000 o`, `src/ui_v2/mod.rs < 34 000 o`, `src/ui_v2/cef_idle_reaper.rs < 14 000 o`, `src/editing_studio/proxies.rs < 26 000 o`, `src/ui_bridge/studio_proxies.rs < 14 000 o`, `0` fichier Rust `> 204 800 o`, `0` fichier UI v2 `> 46 080 o`.

### Nouveaux fichiers à créer (7 fichiers)
1. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioSilence.ts` *(extraction T01, < 10 Ko)*
2. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioClipboardHistory.ts` *(extraction T01, < 10 Ko)*
3. `native/track-content-desktop/src/ui_v2/cef_idle_reaper.rs` *(contrôleur pur de veille CEF T02, < 14 Ko)*
4. `native/track-content-desktop/src/editing_studio/proxies.rs` *(moteur proxies FFmpeg + file arrière-plan + tests hors-ligne T04, < 26 Ko)*
5. `native/track-content-desktop/src/ui_bridge/studio_proxies.rs` *(handlers RPC `studio.media.proxies.*` T04, < 14 Ko)*
6. `native/track-content-desktop/schemas/media-proxies-request.v1.schema.json` *(schéma Draft 2020-12 strict T04)*
7. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioProxies.svelte.ts` *(store UI v2 proxies + résolution URL lecture T04, < 8 Ko)*

### Rapport de clôture obligatoire
- `native/track-content-desktop/docs/studio-experience-evolution/LOT-X1-REPORT.md`

---

## 1. Étape 1 (T01) — Délestage chirurgical de `studio.svelte.ts` (`44 995 o` → `< 32 000 o`)

### 1.1 Extraction de `resources/ui-v2/src/lib/studio/studioSilence.ts`
Déplacer intégralement l'implémentation des opérations de détection/application des silences hors de `studio.svelte.ts` vers des fonctions typées prenant `s: StudioSilenceHost` (interface minimale ou `StudioState`) :
- `analyzeClipSilencesAction(s)`
- `cancelSilenceAnalysisAction(s)`
- `setSilenceRangeIncludedAction(s, index, included)`
- `setAllSilencesIncludedAction(s, included)`
- `applyClipSilencesAction(s, confirmFullClip)`
- `syncSilenceSelectionAction(s, ranges)`
- `refreshSilenceStatusAction(s)`
- `acceptSilenceSnapshotAction(s, payload, fromPush)`
- `discardSilenceUndoAction(s, jobId)`

Dans `studio.svelte.ts`, conserver les champs `$state` (`silenceThresholdDb`, `silenceMinSec`, `silencePaddingSec`, `silenceBusy`, `silenceError`, `silenceJobId`, `silenceReview`) ainsi que les signatures publiques exactes des méthodes (qui délèguent sur 1 ligne à `studioSilence.ts`).

### 1.2 Extraction de `resources/ui-v2/src/lib/studio/studioClipboardHistory.ts`
Déplacer intégralement l'implémentation de l'historique undo/redo, retrySave, création/suppression de composition et presse-papiers clips/attributs :
- `retrySaveAction(s)`
- `undoAction(s)` *(conserver impérativement `$state.snapshot(current)` avant `structuredClone` !)*
- `redoAction(s)` *(conserver impérativement `$state.snapshot(current)` avant `structuredClone` !)*
- `createCompositionAction(s, aspectRatio, customName)`
- `deleteCompositionAction(s, compositionId)`
- `copySelectedClipsAction(s)`
- `cutSelectedClipsAction(s)`
- `pasteClipsAtPlayheadAction(s)`
- `copyClipAttributesAction(s)`
- `pasteClipAttributesAction(s)`

### 1.3 Contrat de non-régression T01
- **Aucune signature publique** de `StudioState` ne change (`0` impact sur les appelants).
- Taille finale vérifiée de `resources/ui-v2/src/lib/studio.svelte.ts` : **strictement `< 32 000` octets**.
- Enregistrer `studioSilence.ts` et `studioClipboardHistory.ts` dans `expected_paths` de `src/ui_bridge/parity_contract_tests.rs`.

---

## 2. Étape 2 (T02) — CEF 100 % Paresseux & Veille Automatique (`CefIdleReaper`)

### 2.1 Correction du démarrage prématuré de HyperFrames Studio (`src/hyperframes_studio.rs`)
**Cause racine identifiée à l'audit :** `set_active_project()` positionne `self.auto_open_pending = !project_id.is_empty()`, et `sync_browser()` consomme `auto_open_pending` puis appelle `self.open(...)` (qui lance Node.js + CEF `Surface::HyperframesStudio`) **même quand `visible == false`** (au lancement de l'application sur `home` ou `editing_studio`).

**Correction obligatoire dans `src/hyperframes_studio.rs` :**
1. Dans `sync_browser(..., visible: bool, ...)`, ne consommer `self.auto_open_pending` **que lorsque `visible == true`** :
   ```rust
   if visible && self.auto_open_pending {
       self.auto_open_pending = false;
       if self.start_requested.is_none() && !self.starting {
           self.start_requested = Some(self.project_id.clone());
           self.create_requested = true;
       }
   }
   ```
2. Dans la garde d'ouverture CEF (`sync_browser`, autour de la ligne 303), exiger **`visible`** avant d'appeler `self.open(...)` :
   ```rust
   if visible
       && self.connected
       && self.error.is_none()
       && !self.checking
       && !host.has_view(crate::webview_host::Surface::HyperframesStudio)
   ```
3. Ajouter deux méthodes publiques propres sur `hyperframes_studio::Workspace` :
   - `pub fn is_busy_for_idle_reaper(&self) -> bool` -> retourne `self.starting || self.checking || self.start_requested.is_some() || self.refresh_requested`
   - `pub fn sleep_idle_surface(&mut self, host: &mut crate::webview_host::EmbeddedWebViewHost) -> bool` -> si `host.has_view(Surface::HyperframesStudio)` ou `!self.owned_previews.is_empty()` : ferme `Surface::HyperframesStudio`, appelle `self.stop_owned_previews()`, remet `connected = false`, `endpoint = None`, `current_url.clear()`, `auto_open_pending = !self.project_id.is_empty()` (ainsi le retour ultérieur sur l'écran `hyperframes_studio` relance proprement et sans écran blanc), et retourne `true`.
4. **Conservation stricte du correctif P5 :** dans `src/ui_v2/mod.rs`, ne jamais supprimer `self.hyperframes_slot.ensure_created(window)` ni `self.sites_slot.ensure_created(window)` avant `sync_browser` ; ne jamais altérer l'occlusion synchrone `hide_sync` / `mask_behind_webview_sync` / `show_clipped_sync`.

### 2.2 Ajout des helpers de veille propre sur `sites::Workspace` (`src/sites/media_helpers.rs` ou `src/sites/flow_browser/lifecycle.rs`)
Ajouter deux méthodes publiques minimalistes sur `crate::sites::Workspace` :
- `pub fn is_cef_running(&self) -> bool` -> `true` si une session `FlowBrowser` est active ou en cours de démarrage.
- `pub fn is_busy_for_idle_reaper(&self) -> bool` -> `true` si démarrage en cours, import média en cours, sélection/picker actif, restauration d'onglets en cours ou mode contrôlé agent (`background_requested || controlled`).
- `pub fn sleep_idle_browser(&mut self, host: &mut crate::webview_host::EmbeddedWebViewHost) -> bool` -> ferme proprement la session CEF `Sites` via `flow_browser.close(...)` / `host.close_cef(Surface::Sites)` en préservant le snapshot d'onglets (`restore_snapshot_requested = true` au prochain retour sur `Navigateur`), retourne `true` si une surface a bien été mise en veille.

### 2.3 Contrôleur pur `src/ui_v2/cef_idle_reaper.rs`
Créer `src/ui_v2/cef_idle_reaper.rs` (`< 14 Ko`) contenant :
- `pub const DEFAULT_CEF_IDLE_TIMEOUT_SECS: u64 = 180;`
- `pub fn resolve_idle_timeout_from_env() -> Option<Duration>` lisant `TRACK_CONTENT_CEF_IDLE_TIMEOUT_SEC` (`Some(0)` → `None` désactivé ; absent/invalide → `Some(Duration::from_secs(180))` ; valeur bornée entre `15` et `3600` s).
- `pub enum CefSurfaceLifecycle { Stopped, Active, IdleCountdown { remaining_secs: u64 }, Sleeping }`
- `pub struct CefIdleReaper` (avec `evaluate_surface(...)` 100 % pur prenant `now: Instant`, `running: bool`, `visible: bool`, `busy: bool` → retourne `should_reap: bool` et met à jour `reaped_count` + `snapshot_json()`).
- Brancher `CefIdleReaper` dans `UiV2HostApp::tick` (`src/ui_v2/mod.rs`) :
  - Évaluer `HyperframesStudio` et `Sites` à chaque tick (coût O(1), 0 allocation si inchangé).
  - Si `should_reap` est vrai : appeler `sleep_idle_surface` / `sleep_idle_browser` et `hide_sync()` sur le slot correspondant.
  - Mettre à jour un champ `cef_lifecycle: Mutex<Value>` dans `BridgeContext` uniquement quand l'état change (ou au plus toutes les 5 s pour le décompte), exposé sous `browser.cefLifecycle` dans `src/ui_bridge/inspect.rs` (`desktop inspect`).

### 2.4 Tests unitaires hors-ligne obligatoires (T02)
Dans `src/ui_v2/cef_idle_reaper.rs` et `src/hyperframes_studio.rs` :
1. `cef_idle_reaper_triggers_after_timeout_and_resets_when_visible_or_busy`
2. `cef_idle_reaper_disabled_when_timeout_is_none`
3. `cef_idle_reaper_transitions_to_sleeping_and_increments_reaped_count`
4. `hyperframes_does_not_auto_open_while_not_visible` (vérifie que `set_active_project` + `sync_browser(..., visible=false)` conserve `auto_open_pending == true` et ne démarre aucun serveur ni CEF).

---

## 3. Étape 3 (T03) — Cache TypeScript Incrémental, Télémétrie Build & `cliInspect` Release

### 3.1 Cache incrémental TypeScript (`resources/ui-v2/tsconfig.json`)
Ajouter dans `compilerOptions` de `resources/ui-v2/tsconfig.json` :
```json
"incremental": true,
"tsBuildInfoFile": "./node_modules/.cache/track-content-ui-v2.tsbuildinfo"
```
*(Emplacement dans `node_modules/.cache/` pour garder `git status` 100 % propre.)*

### 3.2 Amélioration ciblée de `packaging/Capture-PerfBaseline.ps1` (ASCII pur strict)
Sans casser aucun champ existant du JSON `perf-baseline.json` (`schemaVersion: 1`) :
1. Dans la section `cliInspect`, ajouter `"binaryProfile": ($binary -eq $releaseExe ? "release" : "debug")` (en syntaxe PowerShell 5.1 compatible `if ($binary -eq $releaseExe) { "release" } else { "debug" }`) et `"elapsedMs"` (durée réelle de la commande `desktop inspect --depth summary`).
2. Ajouter dans `artifacts` un compteur `uiDistAssetCount` et `cefProcessCount` déjà reflété dans `processes.cefBrowser.count`.
3. Vérifier par AST PowerShell (`[System.Management.Automation.Language.Parser]::ParseFile`) et scan caractère (`>= 128`) : **0 erreur AST, 0 caractère non-ASCII**.

---

## 4. Étape 4 (T04) — Moteur de Proxies Vidéo FFmpeg, Parité CLI/RPC/SSOT & Toggle UI `Proxy`

### 4.1 Moteur Rust `src/editing_studio/proxies.rs` (`< 26 Ko`)
Créer `src/editing_studio/proxies.rs` (déclaré dans `src/editing_studio/mod.rs`) :

1. **Modèles sérialisés (`#[serde(rename_all = "camelCase")]`) :**
   - `ProxyAssetStatus`: `Ready`, `Generating`, `Pending`, `Failed`, `Skipped`
   - `ProxyAssetEntry`: `{ assetId, sourcePath, proxyPath: Option<String>, status, width, height, sourceBytes, proxyBytes, error: Option<String> }`
   - `ProjectProxyStatus`: `{ projectId, compositionId: Option<String>, enabled: bool, generating: bool, totalVideoCount: usize, readyCount: usize, pendingCount: usize, failedCount: usize, skippedCount: usize, totalProxyBytes: u64, cacheDir: String, items: Vec<ProxyAssetEntry> }`
2. **Stockage local isolé par projet (0 modification de `src/storage.rs`) :**
   - Dossier cache : `<canonical_project_dir>/cache/proxies/` (résolu via `crate::project_root::discover_canonical_project_root()` + `read_canonical_projects`, strictement vérifié `starts_with(&project_dir)`).
   - État persistant : `<canonical_project_dir>/cache/proxies/proxy-state.json` (`{ "enabled": bool }`, écriture atomique `.tmp` → `rename`, défaut `enabled = false`).
   - Clé de fichier proxy déterministe : `sha256(canonical_source_path + ":" + file_len + ":" + mtime_secs)[..16]_540p.mp4`.
3. **Critères d'éligibilité & Encodage FFmpeg :**
   - Ne concerne que les assets vidéo (`kind == "video"` ou extension `.mp4/.mov/.mkv/.webm/.m4v/.avi`) dont le fichier source existe.
   - Si la vidéo source a déjà `height > 0 && height <= 540` et taille `<= 8 MiB` : statut `Skipped` (déjà légère, lecture directe optimale).
   - Sinon, encodage via `crate::worker::run_scheduled_media_command("ffmpeg", &args, 128 * 1024)` (ou `crate::system_command::background_command("ffmpeg")` si un `AtomicBool` d'annulation est surveillé ; **0 `std::process::Command::new` brut**), arguments exacts :
     ```text
     -hide_banner -loglevel error -y -i <source> -vf scale=-2:min(540,ih) -c:v libx264 -preset ultrafast -crf 26 -g 15 -pix_fmt yuv420p -an -movflags +faststart <tmp_mp4>
     ```
     puis `std::fs::rename(tmp_mp4, final_mp4)`.
   - **Invariant export :** `composition_render.rs` et HyperFrames ne lisent **jamais** `cache/proxies/` ; l'export final MP4 utilise toujours `asset.path`.
4. **Gestionnaire asynchrone `ProxyJobManager` (hébergé dans `BridgeContext`) :**
   - File de travail arrière-plan non bloquante avec `Arc<AtomicBool>` d'annulation et un seul job actif par projet (idempotent : relancer `build` alors qu'un job tourne pour le même projet retourne simplement le statut courant).
   - Émet `PushEvent::new("studio.proxies.updated", status_json)` au démarrage, après chaque proxy généré, et en fin de lot / annulation / purge.
   - Méthodes : `status(project_id, composition_id)`, `set_enabled(project_id, composition_id, enabled)`, `start_build(project_id, composition_id, asset_ids_opt, hub)`, `cancel(project_id)`, `clear(project_id, composition_id, hub)`.

### 4.2 Parité 100 % Agent-First (Schéma v1 + CLI + RPC + Registre SSOT)
1. **Schéma JSON v1 :** créer `native/track-content-desktop/schemas/media-proxies-request.v1.schema.json` (Draft 2020-12, `additionalProperties: false`, propriétés `projectId`, `compositionId`, `enabled`, `assetIds`) et l'enregistrer dans `SCHEMAS` de `src/agent_cli/schemas.rs`.
2. **RPC (`src/ui_bridge/studio_proxies.rs` + dispatch dans `src/ui_bridge/handlers/studio_dispatch.rs`) :**
   - `studio.media.proxies.status`
   - `studio.media.proxies.toggle`
   - `studio.media.proxies.build`
   - `studio.media.proxies.cancel`
   - `studio.media.proxies.clear`
   - Vérifier dans `src/workspace_leases/guard.rs` que `studio.media.proxies.status` est bien en lecture seule (non bloqué par un bail agent) et que `toggle`/`build`/`cancel`/`clear` sont autorisés proprement.
3. **CLI (`src/agent_cli/editing_studio/timeline_assets.rs` + routage dans `src/agent_cli/editing_studio.rs`) :**
   - `editing-studio media proxies status [--project <id>] [--composition <id>]`
   - `editing-studio media proxies toggle --enabled <true|false> [--project <id>] [--composition <id>]`
   - `editing-studio media proxies build [--project <id>] [--composition <id>]` *(mode synchrone borné en CLI pour l'agent, retourne `ProjectProxyStatus` JSON)*
   - `editing-studio media proxies clear [--project <id>] [--composition <id>]`
4. **Registre SSOT (`src/agent_registry/catalog_cli_studio_ext.rs`) :**
   - Enregistrer les 4 actions CLI (`cli.editing_studio.media.proxies.status`, `.toggle`, `.build`, `.clear`) avec leurs tags FR/EN (`proxy`, `proxies`, `fluide`, `540p`, `preview`, `cache`) et leurs `rpc_method` correspondants pour maintenir 100 % de parité (`agent_registry` tests à 0 failed).

### 4.3 UI v2 : Store `studioProxies.svelte.ts`, `InspectorProjectDetails.svelte` & `PreviewCanvasLayers.svelte`
1. **`resources/ui-v2/src/lib/studio/studioProxies.svelte.ts` (`< 8 Ko`) :**
   - État réactif `$state` : `status: ProjectProxyStatus | null`, `busy: boolean`, `error: string | null`.
   - Écoute `studio.proxies.updated` via `bridge.onEvent(...)` (filtre sur `app.activeProject.projectId`).
   - Méthodes : `init()`, `refresh(projectId?, compositionId?)`, `setEnabled(enabled: boolean)`, `buildAll()`, `cancel()`, `clear()`.
   - Helper pur `resolvePlaybackPath(sourcePath: string, previewQuality: PreviewQuality): string` : si `(status?.enabled || previewQuality !== 'full')` et qu'une entrée `Ready` correspond au `sourcePath` normalisé (insensible à la casse / séparateurs `\` vs `/`), retourne `entry.proxyPath`, sinon retourne `sourcePath` sans jamais casser la lecture.
2. **`resources/ui-v2/src/components/studio/inspector/InspectorProjectDetails.svelte` :**
   - Sous *Ressources & Structure*, ajouter une ligne **`Proxy vidéo`** sobre (100 % `tokens.css`, 0 couleur hex) :
     - Toggle segmenté `Activé` / `Désactivé` (comme `16:9` / `9:16`).
     - Badge discret d'état : `{readyCount}/{totalVideoCount} prêts` ou `Génération…` ou `Aucune vidéo`.
     - Petits boutons contextuels `Générer` (si des vidéos ne sont pas encore en proxy) / `Annuler` (si en cours) / `Vider` (si `totalProxyBytes > 0`).
3. **`resources/ui-v2/src/components/studio/preview/PreviewCanvasLayers.svelte` :**
   - Utiliser `bridge.mediaUrl(studioProxies.resolvePlaybackPath(layer.path, studio.previewQuality))` sur les éléments `<video>` de l'aperçu (et sur la copie floue d'arrière-plan si vidéo), en gardant un fallback transparent sur `layer.path` en cas d'erreur de lecture.
   - **Ne pas modifier `StudioPreviewStage.svelte`** (protégé).

### 4.4 Tests unitaires hors-ligne obligatoires (T04)
Dans `src/editing_studio/proxies.rs` :
1. `proxy_state_persists_toggle_atomically_inside_project_cache`
2. `proxy_key_changes_when_source_size_or_mtime_changes`
3. `proxy_status_skips_non_video_and_small_540p_assets_and_reports_pending`
4. `proxy_clear_removes_cached_files_and_keeps_original_sources_intact`

### 4.5 Contrat de modularité (`src/ui_bridge/parity_contract_tests.rs`)
Ajouter les 7 nouveaux fichiers dans `expected_paths` de `modularized_ui_bridge_and_ui_v2_submodules_remain_present`.

---

## 5. Portes de Validation Séquentielles Obligatoires (`--jobs 2` — TOUTES à code retour 0)

Exécuter **séquentiellement** (ne jamais paralléliser deux commandes Cargo ; fermer `track-content-desktop.exe` avant le build final si nécessaire) :

1. **Intégrité des fichiers protégés & tailles exactes :**
   - Vérifier via `git diff --name-only` que **0** fichier protégé n'a été modifié (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `state.svelte.ts`, `StudioPreviewStage.svelte`, `scripts/bridge-watch.ps1`).
   - Vérifier les tailles exactes : `studio.svelte.ts < 32 000 o`, `0` fichier Rust `> 204 800 o`, `0` fichier UI v2 `> 46 080 o`, `0 #[allow(dead_code)]` ajouté, `0` nouvelle couleur hex UI v2.
   - Vérifier `packaging/Capture-PerfBaseline.ps1` : `0` non-ASCII, `0` erreur AST PowerShell.
2. **Svelte Check (0 erreur, 0 warning) :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   ```
3. **Build UI v2 multi-chunks (mesurer la durée exacte) :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 build
   ```
4. **Clippy strict :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings
   ```
5. **Tests ciblés hors-ligne (tous `0 failed`) :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 cef_idle_reaper -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 hyperframes_studio -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 proxies -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 schemas -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2 -- --test-threads=1
   ```
6. **Porte Qualité Unifiée :**
   ```powershell
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests
   ```
   *(BLOQUANT : `PASS`, `FAIL: 0`, `WARN: 0`.)*
7. **Compilation `debug` + `release` & Smoke Tests CLI réels :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2
   cargo build --release --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2
   native/track-content-desktop/target/release/track-content-desktop.exe editing-studio media proxies status
   native/track-content-desktop/target/release/track-content-desktop.exe desktop inspect --depth summary
   ```
   *(Vérifier que les 2 commandes CLI sortent en JSON valide avec code 0 et `< 1 s` sur le binaire `release`.)*
8. **Capture Baseline Perf & Rapport Final :**
   ```powershell
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -Samples 3 -IntervalSeconds 2 -IncludeCliInspect
   ```
   Rédiger `native/track-content-desktop/docs/studio-experience-evolution/LOT-X1-REPORT.md` contenant :
   - la liste exhaustive des fichiers créés et modifiés avec leurs **tailles exactes en octets** (notamment `studio.svelte.ts`),
   - les sorties exactes de toutes les 8 portes de validation,
   - les durées mesurées (`pnpm check`, `pnpm build`, `cliInspect` release),
   - le compte-rendu de vérification des 8 fichiers protégés.
