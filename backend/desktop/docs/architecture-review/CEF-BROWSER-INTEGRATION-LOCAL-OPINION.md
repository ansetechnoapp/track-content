# Avis Critique Indépendant — Intégration du Navigateur CEF (Agent Local -> Cloud)

- **Date :** 2026-12-30
- **Auteur :** Agent Local (inspection en lecture seule stricte)
- **Base dépôt vérifiée :** `main` @ `a0c07816` (`8` fichiers déjà modifiés hors périmètre navigateur, laissés strictement intacts)
- **Document examiné :** [CEF-BROWSER-INTEGRATION-CLOUD-BRIEF.md](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/docs/architecture-review/CEF-BROWSER-INTEGRATION-CLOUD-BRIEF.md)
- **Garanties respectées :** 0 fichier source modifié, 0 build/test `cargo`/`pnpm`/CEF, 0 commit Git. Seul ce rapport a été créé.

### Légende des marqueurs de preuve
- **`[lu]`** : vérifié directement dans le code source réel (`chemin:ligne`).
- **`[déduit]`** : conclusion technique découlant directement des faits `[lu]` sans exécution live.
- **`[non vérifié]`** : métrique runtime ou comportement live non mesuré (conformément à l'interdiction stricte de lancer un build, des tests ou le binaire).

---

## 1. Verdict global & contradictions factuelles

### Verdict global
L'orientation stratégique du Cloud — **garder CEF 154 natif**, corriger la réactivité et l'hygiène terrain avant d'ajouter des fonctionnalités, et geler le hors-périmètre — est globalement saine. En revanche, **l'analyse Cloud contient 3 erreurs factuelles notables** et **passe à côté des deux plus gros vrais goulots de réactivité/CPU** ainsi que de **plusieurs bugs concrets** présents dans le code réel.

### Trois contradictions factuelles majeures avec le code réel

1. **`src/migration/browser_import.rs` (66 548 o, 1 606 L) n'est PAS une dérive « navigateur généraliste ».**
   - `[lu]` `backend/desktop/src/migration/browser_import.rs:1,19` : c'est l'importateur d'archives `localStorage`/`IndexedDB` de l'ancienne application web Track Content retirée (`TOOLS_STATE_STORAGE_KEY = "track-content:tools-state:v1"`).
   - `[lu]` Ses seuls appelants en dehors des tests sont `backend/desktop/src/agent_cli/imports.rs:26` et `backend/desktop/src/agent_cli/mod.rs:1160` (ainsi que `backend/desktop/src/migration_tests.rs`).
   - Le geler reste pertinent, mais pour une raison historique (migration web retirée), pas comme une dérive du navigateur CEF.

2. **L'UI des extensions partagées n'existe déjà plus dans Svelte.**
   - `[lu]` `frontend/desktop-ui/src/components/browser/NavigatorRail.svelte:1-651` ne contient aucun onglet ni bouton Extensions ; une recherche sur `frontend/desktop-ui/src/` ne retourne que deux commentaires CSS obsolètes (`frontend/desktop-ui/src/styles/navigator-workspace.css:102,646`).
   - Recommander de « rendre la limite claire en UI » vise donc un écran inexistant. En revanche, le Cloud n'a pas vu que **7 routes RPC `browser.extensions.*`** (`backend/desktop/src/ui_bridge/handlers/browser_dispatch.rs:289-380`) et la sérialisation `extensions_snapshot()` à 4 Hz (`backend/desktop/src/sites/media_helpers.rs:1844`) restent câblées alors que seule la CLI `browser extensions` (`backend/desktop/src/browser_extensions_cli.rs`, 3 170 o / 67 L) s'en sert.

3. **`src/sites/flow_browser/lifecycle.rs:716-717` n'est pas du code runtime.**
   - `[lu]` `backend/desktop/src/sites/flow_browser/lifecycle.rs:690-725` : il s'agit uniquement du test unitaire `retry_presentation_recovers_closing_state_and_preserves_open_tabs` qui simule un `closing_error` / `error_feedback` factice. Le message réel provient uniquement de `host.rs:3718` (et `host.rs:2117,2173`), filtré par `embed.rs:65-68,1435-1442`.

### Évaluation synthétique des 6 reproches Cloud

| Reproche Cloud | Avis local | Faits vérifiés |
|---|---|---|
| **1. Poids & 2 « God files »** | **Fondé** | `[lu]` `browser-runtime/src/host.rs` = **180 941 o / 4 649 L** (`154 848 o / 3 948 L` prod + `26 093 o / 701 L` tests) ; `src/sites/flow_browser.rs` = **168 086 o / 4 148 L** (`146 901 o / 3 598 L` prod + `21 185 o / 550 L` tests). Satellites mesurés en Section 3. |
| **2. Double couche Agent** | **Partiellement fondé / exagéré** | `[lu]` Vrai doublon sur `browser-ensure.mjs` (22 514 o / 546 L) et `web-proof-capture.mjs` (4 139 o / 128 L). Exagéré sur `core.mjs`, `cdp.mjs`, `flow-*.mjs` et `broll-*.mjs`, qui remplissent un rôle légitime conforme à `memory/agents/02-budget-automatisation.md`. |
| **3. Taxe Win32 / boucle hôte / clavier** | **Sous-diagnostiqué** | `[lu]` `HOST_SNAPSHOT_SYNC_INTERVAL = 250 ms` est exact (`ui_v2/mod.rs:26,622-648`), mais le Cloud rate la **boucle hôte `tao` à 62,5 Hz (16 ms)** (`ui_v2/mod.rs:112-127`) et le **polling Svelte à 2 Hz (`setInterval(..., 500)`)** (`NavigatorWorkspace.svelte:144-153`). Confirme un vrai bug de vol de focus clavier en mode dock et de la logique HyperFrames morte dans `cef_compositor.rs`. |
| **4. Extensions partagées** | **Fond validé, constat UI erroné** | `[lu]` `browser_extensions.rs` (51 987 o / 1 416 L) + `updates` (12 532 o) + `state` (5 945 o). D'accord pour geler et assumer la limite `chrome.storage`, mais l'UI Svelte est déjà absente (`NavigatorRail.svelte:1-651`). |
| **5. Hygiène terrain & build** | **Confirmé + bug caché trouvé** | `[lu]` `bridge-watch.ps1:112-116,985,1069` : 100 % confirmé (`cef-browser` absent des exclusions). `host.rs:3718` + `embed.rs:65` : confirmé avec **bug réel à `embed.rs:1440`**. `build.mjs` : **nuancé** (`.tmp/cef` existe déjà à `build.mjs:20-22`, manque surtout un garde-fou de longueur `MAX_PATH` et une règle non datée). |
| **6. Périmètre & nommage** | **Partiellement contredit** | `[lu]` Gel de `bookmarks.rs` (53 015 o) pertinent. `migration/browser_import.rs` (66 548 o) mal classé (migration web historique). Renommage de `flow_browser/` à rejeter (164 occurrences dans 10 fichiers). |

### Vrais défauts CEF présents dans le code et MANQUÉS par le Cloud

1. **Boucle hôte `tao` forcée à 62,5 Hz (16 ms) dès que CEF est visible** : `[lu]` `backend/desktop/src/ui_v2/mod.rs:112-127,707-713`. La cause racine est que le thread transport `flow-cef-transport` (`backend/desktop/src/sites/flow_browser/embed.rs:883-907,1654-1827`) **ne possède pas `HostWakeup`** et ne réveille pas l'event loop. De plus, sa boucle socket unique à `read_timeout = 30 ms` (`embed.rs:1767-1771`) ajoute jusqu'à 30 ms de latence sur les commandes sortantes (`Command::Bounds`, `ActivatePage`, etc.) `[déduit]`.
2. **Polling frontend permanent à 2 Hz (`setInterval(..., 500)`)** : `[lu]` `frontend/desktop-ui/src/components/browser/NavigatorWorkspace.svelte:144-153` appelle `browser.refresh()` (`browser.state`) en boucle continue et met à jour `nowMs` même en phase `visible`, doublant le canal push `browser.state.updated` déjà présent (`frontend/desktop-ui/src/lib/browser.svelte.ts:50-54`). S'y ajoute un `setTimeout(refresh, 80)` redondant après chaque commande (`browser.svelte.ts:242-246`).
3. **Bug de vol de focus en mode dock sur `Ctrl+Maj+B` / `Ctrl+Maj+S`** : `[lu]` `keyboard_relay.rs:119-120` consomme ces touches inconditionnellement -> `ui_v2/mod.rs:344-354` appelle systématiquement `view.focus()` -> `shellShortcuts.ts:41` ignore le signal lorsque `!app.isBrowser`. En outre, la règle `isEditable` diverge entre `App.svelte:504-556` et `keyboard_relay.rs:117-120`.
4. **Bug d'état caché dans `embed.rs:1440`** : `[lu]` sur toute `NonFatalPageRejection::Silent` (popup ou slot inattendu pendant la restauration), `embed.rs:1440` force `self.restore_pending = false` **avant** l'arrivée d'`Event::RestoreComplete` (et écrit encore `[cef-non-fatal-error]` sur `stderr` à `embed.rs:1436`).
5. **Appels Win32 inutiles au boot et hors écran** :
   - `[lu]` `ui_v2/mod.rs:582-586` appelle `self.sites_slot.ensure_created(window)` à chaque tick dès le lancement, créant le HWND `TrackContent.HostCefSlot` même si le Navigateur n'est jamais ouvert.
   - `[lu]` `host_cef_slot.rs:400-415` appelle `SetWindowPos(hwnd, HWND_BOTTOM, ...)` à chaque tick dans `mask_behind_webview_sync()` sans mémoïser l'état masqué déjà appliqué.
6. **Logique HyperFrames morte toujours compilée dans `cef_compositor.rs`** : `[lu]` `SitesViewport { exclude_pid }` et `UnauthorizedCefHideMode::OnlyPid(u32)` (`cef_compositor.rs:65,75,84-87,153,522-533,578`) — pas seulement des commentaires.
7. **7 routes RPC `browser.extensions.*` orphelines côté UI** : `[lu]` `backend/desktop/src/ui_bridge/handlers/browser_dispatch.rs:289-380`, plus `extensions_snapshot()` reconstruit 4x/s (`media_helpers.rs:1844`) sans aucun consommateur Svelte.
8. **Doublon supplémentaire non relevé dans `agent-control/`** : `[lu]` `backend/desktop/agent-control/web-proof-capture.mjs` (4 139 o, 128 L) réimplémente la capture CDP `1920x1080` déjà fournie en Rust (`backend/desktop/src/browser_agent_cli.rs:1001-1044`).

---

## 2. Réactivité réelle (`ui_v2/mod.rs`, `cef_compositor.rs`, `host_cef_slot.rs`, `keyboard_relay.rs`)

### A. Pure *dirty flag* vs vrais goulots de la boucle hôte `tao`

- **Gain réel mais secondaire du *dirty flag* isolé sur `HOST_SNAPSHOT_SYNC_INTERVAL = 250 ms`** (`[lu]` `ui_v2/mod.rs:26,622-648`) :
  - Ce qui coûte réellement à 4 Hz aujourd'hui est `browser_snapshot()` (`[lu]` `media_helpers.rs:1769-1850`), qui reconstruit l'objet JSON complet (`sessions`, `pages`, `diagnostic_state()`, `bookmarks_sync.snapshot()` + `bookmarks::flatten_items(tree, 128)`, `extensions_snapshot()`), puis le clone (`ui_v2/mod.rs:642`).
  - Ce rebuild 4 Hz tourne **même après avoir quitté l'écran Navigateur** pendant les 180 s d'inactivité avant le reaper, à cause de la condition `|| sites_running` (`[lu]` `ui_v2/mod.rs:625`).
  - **Nuance sur `browser_favicons()`** : ce n'est **pas** un goulot — `[lu]` `media_helpers.rs:1758` / `flow_browser.rs:1158` effectuent un simple `Arc::clone(&self.favicons)` en $O(1)$.
  - **Piège avant de supprimer le timer de 250 ms** : `[lu]` `flow_browser.rs` positionne `state_push_pending` sur les changements de pages/onglets (`flow_browser.rs:3407`), du contrôleur (`flow_browser.rs:1169`), du catalogue sessions (`flow_browser.rs:659,669,869,916`) et des extensions (`flow_browser.rs:2397-2676`), **mais ne le positionne PAS** pour les mises à jour asynchrones de `bookmarks_sync` (`bookmarks.rs`), de `legacy_bookmarks_migration`, de `rail_preference.poll()` (`media_helpers.rs:1487`), ni pour les affectations directes `self.status = ...` (`flow_browser.rs:3484,3500`). Un pur *dirty flag* exige d'abord de couvrir ces 4 sources (ex. compteur de génération sur `bookmarks_sync` + flag côté `Workspace`).

- **Les 2 vrais goulots qui dominent la charge (prioritaires sur le simple *dirty flag*) :**
  1. **Boucle `tao` à 62,5 Hz (`16 ms`) quand `viewport_visible`** (`[lu]` `ui_v2/mod.rs:112-127,707-713`) : à chaque tick de 16 ms, `tick()` traverse `sites_slot.sync_host_client_size`, `sites_workspace.poll`, `sync_browser`, `cef_compositor.sync()` -> `demote_other_cef_siblings()` -> `direct_children(parent)` + `IsWindowVisible` + `GetWindowThreadProcessId` sur tous les enfants (`[lu]` `cef_compositor.rs:265-380,514-580`), `GetClientRect` + `MapWindowPoints`, `ensure_hwnd_on_top`.
     - **Alerte critique `[déduit]` :** ne **jamais** augmenter `compute_host_repaint_ms` de 16 ms à 250 ms tant que `embed.rs::communicate()` (`embed.rs:1654-1827`) n'a pas reçu un `HostWakeup` (idéalement en scindant le `TcpStream` via `try_clone()` entre un thread lecteur bloquant et un thread écrivain bloquant : 0 ms de latence sur raccourcis/bounds et réveil purement événementiel).
  2. **Polling Svelte à 500 ms** (`[lu]` `NavigatorWorkspace.svelte:144-153`) : une fois le push backend complet, il faut supprimer l'appel périodique à `browser.refresh()` et n'activer le timer `nowMs` que lorsque `presentationPhase !== 'visible'` (pour les seuils `preparingTimedOut` / `hiddenRetrySuggested`).
  - *Note de mesure :* `[non vérifié]` en profilage CPU live (interdiction de lancer le binaire), mais les fréquences (62,5 Hz, 4 Hz, 2 Hz) et la nature des appels Win32 exécutés à chaque tick sont `[lu]` directement.

### B. Propreté de `cef_compositor.rs` + `host_cef_slot.rs` & robustesse Win32

- **`cef_compositor.rs` (31 059 o / 906 L, dont 24 310 o prod)** : contient de la **vraie logique HyperFrames morte** (`[lu]`) :
  - `CefCompositorTarget::SitesViewport { exclude_pid: Option<u32> }` (`cef_compositor.rs:65`),
  - `UnauthorizedCefHideMode::OnlyPid(u32)` (`cef_compositor.rs:75,84-87,153,578`),
  - le filtrage `exclude_pid` dans `find_visible_sites_cef_viewport` (`cef_compositor.rs:522-533`).
  - En production, seul `HostSlot` ou `SitesViewport { exclude_pid: None }` (repli si `sites_slot_hwnd.is_none()`) sont appelés (`[lu]` `ui_v2/mod.rs:671-676`). Retirer `exclude_pid`/`OnlyPid` + mettre à jour les commentaires (`cef_compositor.rs:6,259,827,850`) est un nettoyage sûr.
- **`host_cef_slot.rs` (14 060 o / 482 L)** : la logique est **100 % active** pour `sites_slot` (`[lu]` `ui_v2/mod.rs:232,582,671`) — seul le commentaire d'en-tête (`host_cef_slot.rs:2`) est un vestige HyperFrames. À corriger proprement : création paresseuse de `sites_slot` au premier besoin CEF + cache d'état dans `mask_behind_webview_sync()` (`host_cef_slot.rs:400-415`).
- **Overlays / drag / redimensionnement** : conception **solide et propre** (`[lu]` `browser_occlusion.rs:1-120` avec plafond `MAX_PARTIAL_OVERLAYS = 8` et repli `FullMask` à 75 %, `viewportOcclusion.ts:1-62` avec `MutationObserver` + 320 ms de settle, `NavigatorWorkspace.svelte:122-128` qui fige le rectangle pendant `panelResizing`, `native_viewport.rs:1-250`, `native_window_guard.rs:1-200` avec `WH_CBT` + `SetWindowSubclass`).

### C. Alignement `keyboard_relay.rs` <-> `shellShortcuts.ts` <-> `App.svelte`

- Les 4 jetons (`command_palette`, `toggle_browser`, `toggle_rail`, `toggle_sessions`) sont bien alignés (`[lu]` `keyboard_relay.rs:33-42` vs `shellShortcuts.ts:6`), AZERTY/AltGr est rigoureusement protégé (`keyboard_relay.rs:110-114`), et la parité des couleurs `--bg-app` avec `tokens.css` est couverte par test (`keyboard_relay.rs:267-283`).
- **2 défauts réels constatés `[lu]` :**
  1. **Vol de focus en mode dock** : `keyboard_relay.rs:119-120` intercepte `Ctrl+Maj+B` et `Ctrl+Maj+S` quelle que soit la vue active ; `ui_v2/mod.rs:344-354` appelle `view.focus()` ; puis `shellShortcuts.ts:41` ignore silencieusement l'événement quand `!app.isBrowser`. L'utilisateur perd donc son focus dans la page dockée sans effet visible.
  2. **Asymétrie `isEditable`** : `App.svelte:504-514` déclenche `Ctrl+K` **avant** le test `isEditable` (`App.svelte:516`), alors que `keyboard_relay.rs:117` exige `!focus_on_editable_field`. Inversement, `App.svelte:535-556` bloque `Ctrl+Maj+E/B/S` en champ éditable alors que `keyboard_relay.rs:118-120` les relaye toujours. Il faut harmoniser la politique dans un contrat unique (avec test de parité croisé Rust/TS).

---

## 3. Dé-monolithisation (`host.rs` 181 Ko & `flow_browser.rs` 168 Ko) — vrai besoin ou sur-ingénierie ?

### Verdict
**Vrai besoin ciblé** sur `host.rs` et `flow_browser.rs` (les deux approchent de 200 Ko et agrègent 4 à 5 responsabilités distinctes), mais **pas de découpage généralisé des satellites** (sur-ingénierie / risque de régression disproportionné).

### Mesures exactes vérifiées (`[lu]`)

| Fichier | Total | Code prod | Tests `mod tests` | Décision |
|---|---:|---:|---:|---|
| `browser-runtime/src/host.rs` | 180 941 o (4 649 L) | 154 848 o (3 948 L) | 26 093 o (701 L) | **Découper (Lot 2)** |
| `src/sites/flow_browser.rs` | 168 086 o (4 148 L) | 146 901 o (3 598 L) | 21 185 o (550 L) | **Découper (Lot 2)** |
| `src/sites/media_helpers.rs` | 102 821 o (2 454 L) | 102 821 o (2 454 L) | 0 o | Reporter (P3) |
| `src/sites/flow_browser/embed.rs` | 88 541 o (2 361 L) | 70 359 o (1 839 L) | 18 182 o (522 L) | Extraire `transport.rs` seul (Lot 1) |
| `src/sites/flow_browser/media_import.rs` | 86 496 o (2 167 L) | 59 825 o (1 509 L) | 26 671 o (658 L) | Ne pas toucher |
| `src/sites/flow_browser/controller.rs` | 65 255 o (1 790 L) | 47 908 o (1 333 L) | 17 347 o (457 L) | Ne pas toucher |
| `src/sites/flow_browser/native_downloads.rs` | 61 085 o (1 682 L) | 49 697 o (1 361 L) | 11 388 o (321 L) | Ne pas toucher |

### Coutures naturelles de découpage (`[lu]`)

**Dans `browser-runtime/src/host.rs` (objectif < 95 Ko) :**
1. `restore_plan.rs` : `BeginRestoreOutcome`, `BrowserAdmission`, `RestoreProgress`, `begin_restore`, `assign_restore_slot`, `classify_browser_creation` (`host.rs:107-202`) + leurs tests unitaires.
2. `offscreen_host.rs` : `ActiveOffscreenRendererAuthorization`, `PendingOffscreenRendererReset`, `OffscreenClient`, `OffscreenLifetime`, `OffscreenRequest`, `OffscreenVisibility` (`host.rs:37-98,2717-3050`).
3. `downloads_host.rs` : `BeforeDownloadDecision`, `SurfaceDownloads` (`host.rs:581-630,3119-3233`).
4. `cef_handlers.rs` (ou sous-dossier `handlers/`) : `BrowserApp`, `ProcessHandler`, `BrowserClient`, `PageLoading`, `SurfaceRequest`, `PageFocus`, `FaviconDownload`, `Display`, `Lifetime` (`host.rs:2614-3948`).
- Ce qui reste dans `host.rs` : `State`, `run()`, `HostTask` et cycle de vie de fenêtre. *(Rappel : tout changement dans `browser-runtime/` impose un rebuild via `browser-runtime/build.mjs` et la mise à jour de `runtime.json`.)*

**Dans `src/sites/flow_browser.rs` (objectif < 95 Ko) :**
1. `flow_browser/extensions_sync.rs` : `ExtensionIoResult` + orchestration des extensions (`flow_browser.rs:237-243,2356-2699`).
2. `flow_browser/session_catalog.rs` : `CatalogIoOperation`/`CatalogAction`/`CatalogIoResult`, CRUD sessions et `poll_catalog_io` (`flow_browser.rs:366-381,600-1017`).
3. `flow_browser/project_binding.rs` : `ProjectPollResult` + logique de résolution/liaison projet (`flow_browser.rs:382-420,1204-1466`).
4. `flow_browser/tab_snapshot.rs` : `SnapshotIoRequest`/`SnapshotIoResult`, `persist_pages`, `restore_tabs_enabled` (`flow_browser.rs:345-365,1845-2026`).

**Sort des satellites :**
- `embed.rs` : ne découper **que** `embed/transport.rs` (`communicate` + `write_command`, `embed.rs:1654-1840`) dans le cadre de la refonte IPC `HostWakeup` du Lot 1.
- `media_helpers.rs` : seul candidat ultérieur (séparer la façade UI `browser_snapshot` / `try_browser_ui_command` `media_helpers.rs:1758-2150` des helpers de recherche médias Sites). À reporter après Lots 1 et 2.
- `media_import.rs`, `controller.rs`, `native_downloads.rs` : modules métier cohésifs (48 à 60 Ko de code prod), à laisser intacts.

**Renommage de `src/sites/flow_browser/` : À REJETER.**
- `[lu]` `git grep -c "flow_browser" -- backend/desktop/src/` relève **164 occurrences dans 10 fichiers** (dont 115 dans `media_helpers.rs`), sans compter la doc et les tests. ROI strictement négatif : corriger uniquement le commentaire d'en-tête périmé `src/sites/flow_browser.rs:1` (`//! Sites, Tools, and HyperFrames...`).

---

## 4. Double couche Agent (`browser_agent_cli.rs` vs `agent-control/*.mjs`)

### Répartition exacte vérifiée aujourd'hui (`[lu]`)

- **Côté Rust (`browser_agent_cli.rs` 60 628 o / 1 598 L, `browser_cdp.rs` 4 779 o, `flow_browser/cdp.rs` 6 101 o, `browser_extensions_cli.rs` 3 170 o) :**
  - Commandes : `browser cdp | extensions | session | ensure | targets | open | screenshot | capture-target | eval` (`browser_agent_cli.rs:21-36`).
  - Atouts exclusifs Rust : `--background`, `--reveal`, `capture-target` (mesure rectangle DOM + `.meta.json`), `eval`, gestion `session`/`extensions`, accès direct à `Store` SQLite et à `human_verification::classify_active_gate` (`browser_agent_cli.rs:365-374`).
  - **Manque réel côté Rust :** pas d'option `--restart`, et `--force` (`browser_agent_cli.rs:596`) ne fait qu'ignorer le gate humain sans récupération dure (arrêt vérifié des processus bloqués/dupliqués).

- **Côté Node (`agent-control.mjs` 13 851 o + `agent-control/*.mjs`) :**
  - **Vrais doublons à résorber :**
    1. `browser-ensure.mjs` (22 514 o / 546 L) duplique `browser_agent_cli.rs::run_ensure` (mêmes constantes `90_000`/`15_000`/`180_000`/`https://www.google.com/` à `browser-ensure.mjs:7-11` vs `browser_agent_cli.rs:11-16`, même détection de gate `browser-ensure.mjs:165-189`, même résolution de profil `140-163`), **à l'exception** de la récupération dure (`listTrackContentProcesses` CIM + `CloseMainWindow` + `taskkill /T /F` + attente purge heartbeat SQLite à `browser-ensure.mjs:69-138,307-360`).
    2. `web-proof-capture.mjs` (4 139 o / 128 L) duplique la capture `1920x1080` `Emulation.setDeviceMetricsOverride` + `Page.captureScreenshot` déjà implémentée en Rust (`browser_agent_cli.rs:1001-1044`).
  - **Modules Node légitimes à CONSERVER tels quels** (conformes à `memory/agents/02-budget-automatisation.md`, qui réserve Node 22 au pilotage CEF/CDP) :
    - `agent-control.mjs`, `core.mjs` (16 254 o), `start.mjs`, `sandbox.mjs`, `native-dialogs.mjs/.ps1` : harnais transversal de **tout** Desktop live (`studio`, `input`, `dialogs`, `sandbox-*`, `quiz-apply`, `template-apply`, vérification SHA-256 du bundle et `cefProtocolVersion()` à `core.mjs:75-156`), appelé partout par `.agents/skills/*`, `tools/registry/diagnostics-and-media.json` et `tools/*.mjs`.
    - `cdp.mjs` (6 450 o / 99 L) : client WebSocket CDP Node léger, dépendance directe de `flow-commands.mjs` et `broll-commands.mjs` (`[lu]` graphe d'imports).
    - `flow-*.mjs` (`flow-page.mjs`, `flow-commands.mjs`, `flow-batch-plan.mjs`, `flow-collect.mjs`, `flow-ui.mjs`, `flow-video-plan.mjs`, `ai-video-collect.mjs`) et `broll-*.mjs` (`broll-commands.mjs`, `broll-page.mjs`, `broll-results.mjs`, `broll-inspect.mjs`, `broll-search.mjs`) : sélecteurs DOM tiers, plans de lots et collecte SHA-256 vers `medias/<folderId>/`.

### Rentabilité du Lot 3 proposé par le Cloud
**À ajuster (réduire la portée).**
- **Rentable :** porter la récupération forcée vérifiée (`--restart` / `--force-recover`) dans `browser_agent_cli.rs`, puis transformer `agent-control.mjs browser-ensure` en mince façade délégant vers `native(executable, ['browser', 'ensure', ...])` (compatibilité préservée avec tous les skills et `tools/registry/diagnostics-and-media.json:388`). Même approche pour `web-proof-capture.mjs` (déléguer la capture à `browser open`/`screenshot` en ne gardant côté Node que le nommage `webproof_*.png`).
- **Non rentable / contre-productif :** réécrire `core.mjs`, `cdp.mjs`, `flow-*.mjs` ou `broll-*.mjs` en Rust.

---

## 5. Hygiène terrain (`host.rs:3718`, `bridge-watch.ps1`, `build.mjs`) & extensions

### A. `host.rs:3718` (« Index de restauration CEF dupliqué ou inattendu ») & `embed.rs:65,1435`

- **Cause racine exacte `[lu]` :**
  - `classify_browser_creation(explicit_creation, restore_index, restore_target, slot_available)` (`host.rs:185-201`) renvoie `BrowserAdmission::Reject` (et non `IgnoreUnrequested`) dans deux cas :
    1. `(Some(_), None)` : **toute création explicite (`NewPage` ou popup `on_before_popup` à `host.rs:3539`, qui instancie un `BrowserClient` avec `explicit_creation = true, restore_index = None`) survenant pendant que `s.restore_target` est encore `Some(_)`** ;
    2. `(Some(_), Some(idx))` lorsque le slot est déjà occupé ou hors bornes (ou `(None, Some(_))` si la restauration est terminée).
  - À `host.rs:3654-3720`, tout `BrowserAdmission::Reject` (ou échec `assign_restore_slot`) positionne `accepted = false, reject_silently = false` et émet `Event::Error { message: "Index de restauration CEF dupliqué ou inattendu; cette page est refusée." }` (`host.rs:3718`), en complément de `host.rs:2117,2173` (`"Page de restauration CEF inattendue."`).
  - `embed.rs:65-68,1435-1442` masque bien ces deux messages en `NonFatalPageRejection::Silent` (pas de fermeture de session ni de bandeau UI), **mais** :
    - `embed.rs:1436` pollue toujours `stderr` via `eprintln!("[cef-non-fatal-error] {message}")` ;
    - **bug réel à `embed.rs:1440` :** `self.restore_pending = false;` est exécuté même sur un rejet silencieux, ce qui peut lever prématurément le verrou `restore_pending` avant `Event::RestoreComplete`.
  - `[lu]` `lifecycle.rs:716-717` n'est qu'un test unitaire.

- **Correction racine recommandée :**
  1. Dans `host.rs:185-201,3654-3720` : distinguer une création explicite/popup survenant pendant une restauration (refus silencieux ou mise en file jusqu'à `RestoreComplete`, sans `Event::Error`) d'une véritable violation de protocole ; réserver `Event::Error` aux vraies erreurs fatales.
  2. Dans `embed.rs:1435-1442` : ne **pas** remettre `self.restore_pending = false` sur `NonFatalPageRejection::Silent` et supprimer le bruit `stderr` pour ce cas.

### B. `scripts/bridge-watch.ps1:112-116,985,1069` (verrous LevelDB `cef-browser`)
- **100 % confirmé `[lu]`.** `$ExcludedLogDirNames` (`bridge-watch.ps1:112-116`) contient `"CEF"` et `"leveldb"`, mais **omet `"cef-browser"`**, alors que le profil réel réside sous `<desktopData>\cef-browser\profile` (`[lu]` `src/sites.rs:28`, `flow_browser.rs:136`). Le job de scan (`bridge-watch.ps1:1058-1079`) descend donc dans les `.log` internes verrouillés et appelle `[System.IO.File]::OpenRead(...)` (`bridge-watch.ps1:985,1069`), sans `FileShare.ReadWrite`, produisant des faux positifs `"ERROR: Unable to inspect log ..."` dans `latest-errors.md`.
- **Correction (taille S, risque très faible) :** ajouter `"cef-browser"` (et les éventuels autres dossiers `cef-*` comme `"cef-canvas-renderer"`) à `$ExcludedLogDirNames`, et ouvrir les `.log` avec `[System.IO.File]::Open($path, 'Open', 'Read', 'ReadWrite, Delete')` aux lignes `985` et `1069`.

### C. `browser-runtime/build.mjs` (`MAX_PATH`)
- **Nuancé `[lu]`.** Une atténuation existe déjà (`build.mjs:20-22` : `let cargoTarget = path.join(workspace, '.tmp/cef')`).
- **Ce qui manque vraiment :**
  - aucun contrôle préventif de longueur des chemins (`cargoTarget`, `customCefPath` qui est déjà très long sous `durableCodecSdk` à `build.mjs:24,67` et encore davantage dans un worktree secondaire) ni de l'état de `LongPathsEnabled` avant d'invoquer CMake/MSVC ;
  - une garde rigide et datée sur `--cargo-target-dir` (`build.mjs:26,64-66` : `.tmp/cef-codecs-20261021` ou `T:/`) à assouplir vers `.tmp/` ou un chemin court explicite.

### D. Extensions partagées & gel `bookmarks.rs` / `browser_import.rs`
- **Extensions (`browser_extensions.rs` 52,0 Ko + `updates` 12,5 Ko + `state` 5,9 Ko)** : accord sur le fond avec le Cloud — assumer la limite Chromium (`chrome.storage` isolé par session) et ne plus empiler de contournements. Compte tenu de l'absence actuelle d'UI Extensions Svelte (`[lu]` `NavigatorRail.svelte:1-651`) :
  - geler `browser_extensions.rs` (usage CLI `browser extensions` uniquement) ;
  - retirer la sérialisation inutile de `extensions: self.flow_browser.extensions_snapshot()` du snapshot périodique (`media_helpers.rs:1844`) ;
  - évaluer le retrait des 7 routes RPC orphelines `browser.extensions.*` (`ui_bridge/handlers/browser_dispatch.rs:289-380`, règle « Zéro code mort » de `07-logiciel-de-bureau.md`, en mettant à jour `parity_contract_tests.rs:268-271`).
- **`src/sites/bookmarks.rs` (53 015 o)** : **Feu vert pour le gel** (Chromium gère déjà le CRUD).
- **`src/migration/browser_import.rs` (66 548 o)** : **Feu vert pour le gel**, mais **reclassé hors chantier CEF** (migration d'archives web historiques `/tools`).

---

## 6. Tableau décisionnel final & plan recommandé

| Lot / Action | Verdict | Priorité | Taille | Risque régression | Justification & preuves |
|---|---|---:|:---:|:---:|---|
| **Lot 1 — `bridge-watch.ps1`** : exclure `cef-browser` + `FileShare.ReadWrite, Delete` | **Feu vert** | P0 | S | Très faible | Élimine immédiatement les faux positifs LevelDB (`bridge-watch.ps1:112-116,985,1069`). |
| **Lot 1 — `host.rs:3718` + `embed.rs:1436,1440`** : admission pendant restauration + garder `restore_pending` sur rejet silencieux | **Feu vert** | P0 | S | Faible | Corrige la vraie cause racine et le bug `self.restore_pending = false` (`embed.rs:1440`). |
| **AJOUT LOCAL — `embed/transport.rs` (`HostWakeup` + split TCP read/write) + baisse `compute_host_repaint_ms`** | **Feu vert** | P0 | M | Moyen | Supprime la boucle hôte `tao` à 62,5 Hz (`ui_v2/mod.rs:112-127`) et la latence `read_timeout = 30 ms` (`embed.rs:1767-1771`). **Prérequis strict** avant d'abaisser `compute_host_repaint_ms`. |
| **Lot 1 — `NavigatorWorkspace.svelte:144-153` + `ui_v2/mod.rs:622-648`** : arrêter le polling Svelte 500 ms en phase `visible` + dirty flag Rust complet | **À ajuster** | P0 | M | Moyen | Couvrir d'abord `bookmarks_sync`, `legacy_bookmarks_migration`, `rail_preference` et `self.status`, et retirer `|| sites_running` hors écran Navigateur (`ui_v2/mod.rs:625`). |
| **Lot 1 — `keyboard_relay.rs` + `ui_v2/mod.rs:344-354` + `App.svelte:504-556`** : contrat clavier unifié | **À ajuster** | P1 | S | Faible | Corrige le vol de focus en mode dock sur `Ctrl+Maj+B/S` et l'asymétrie `isEditable` entre Rust et Svelte, avec test de parité. |
| **Lot 1 — `cef_compositor.rs` + `host_cef_slot.rs`** : retirer `exclude_pid`/`OnlyPid` + lazy-create `sites_slot` + cache `mask_behind_webview_sync` | **Feu vert** | P1 | S | Faible | Retire de la vraie logique morte HyperFrames (`cef_compositor.rs:65,75,84-87,153,522-533,578`) et supprime les appels Win32 inutiles. |
| **Lot 1 — `browser-runtime/build.mjs`** : garde-fou `MAX_PATH` + retrait date `20261021` | **À ajuster** | P1 | S | Très faible | `.tmp/cef` existe déjà (`build.mjs:20-22`) ; ajouter un contrôle explicite de longueur avant CMake/MSVC. |
| **Lot 2 — Découpage `browser-runtime/src/host.rs`** (181 Ko -> < 95 Ko) | **Feu vert** | P2 | M | Moyen | 4 coutures nettes (`restore_plan`, `offscreen_host`, `downloads_host`, `cef_handlers`). Impose rebuild `browser-runtime/build.mjs` + `runtime.json`. |
| **Lot 2 — Découpage `src/sites/flow_browser.rs`** (168 Ko -> < 95 Ko) | **Feu vert** | P2 | M | Faible à moyen | 4 coutures internes nettes (`extensions_sync`, `session_catalog`, `project_binding`, `tab_snapshot`). Aucune API publique cassée. |
| **Lot 2 — Allègement des satellites** (`media_helpers.rs` seul ; hors `media_import`/`controller`/`native_downloads`) | **À reporter** | P3 | M | Élevé sur import/downloads | `media_import.rs`, `controller.rs` et `native_downloads.rs` sont cohésifs (48–60 Ko prod). Traiter `media_helpers.rs` (103 Ko) plus tard si besoin. |
| **Lot 2 — Renommage `src/sites/flow_browser/`** | **À rejeter** | — | L | Moyen | 164 occurrences dans 10 fichiers pour zéro gain fonctionnel ou perf. Corriger juste le commentaire `flow_browser.rs:1`. |
| **Lot 3 — Unifier `browser-ensure.mjs` & `web-proof-capture.mjs` vers `browser_agent_cli.rs`** | **À ajuster** | P2 | M | Moyen | Ajouter d'abord `--restart` (récupération forcée vérifiée) en Rust, puis garder `agent-control.mjs browser-ensure` comme mince façade compatible skills. |
| **Lot 3 — Rapatrier `core.mjs` / `cdp.mjs` / `flow-*.mjs` / `broll-*.mjs` en Rust** | **À rejeter** | — | L | Élevé | Rôle propre et conforme à `memory/agents/02-budget-automatisation.md` ; coût élevé sans gain réel. |
| **Lot 3 — Extensions partagées** : gel + retrait du snapshot 4 Hz + audit des 7 RPC orphelins | **À ajuster** | P2 | S | Faible | Ne pas inventer de message sur une UI Svelte inexistante (`NavigatorRail.svelte:1-651`). Documenter la limite `chrome.storage` en CLI/doc. |
| **Lot 3 — Gel `bookmarks.rs` & `migration/browser_import.rs`** | **Feu vert** | P3 | S | Nul | Gel confirmé (en reclassant `browser_import.rs` comme migration web historique hors périmètre CEF). |

### Ordre de priorité réel recommandé
1. **Vague P0 (hygiène & vraie réactivité) :** `bridge-watch.ps1` -> `host.rs:3718` + `embed.rs:1436,1440` -> `embed/transport.rs` (`HostWakeup` + split TCP) puis baisse de `compute_host_repaint_ms` -> dirty flag Rust complet + arrêt du polling Svelte 500 ms en phase `visible`.
2. **Vague P1 (propreté Win32 & clavier) :** `keyboard_relay.rs` / `ui_v2/mod.rs` / `App.svelte` -> nettoyage HyperFrames dans `cef_compositor.rs` + optimisations `host_cef_slot.rs` -> garde-fou `MAX_PATH` dans `build.mjs`.
3. **Vague P2 (maintenabilité & unification pragmatique) :** découpage `host.rs` & `flow_browser.rs` -> récupération dure `--restart` dans `browser_agent_cli.rs` + délégation depuis `browser-ensure.mjs` / `web-proof-capture.mjs` -> retrait d'`extensions_snapshot()` du snapshot périodique et audit des 7 RPC orphelins.
4. **Vague P3 (optionnelle) :** séparation de la façade navigateur dans `media_helpers.rs`.

### Ce qu'il ne faut surtout PAS toucher
- **`browser-runtime/src/native_window_guard.rs`** (`WH_CBT` + `SetWindowSubclass` anti-fenêtres fantômes).
- **`browser-runtime/src/native_viewport.rs`** (placement `SetWindowPos` sur thread UI CEF — ne jamais remplacer par `CefWindow::set_bounds`).
- **`src/ui_v2/browser_occlusion.rs` & `frontend/desktop-ui/src/lib/viewportOcclusion.ts`** (découpage GDI des menus flottants).
- **`src/ui_v2/cef_idle_reaper.rs` & `src/sites/tab_suspender.rs`** (0 Mo au repos et mise en veille des onglets).
- **`browser-runtime/src/session_contexts.rs`** (isolation multi-sessions par chaîne).
- **`src/sites/flow_browser/media_import.rs`, `native_downloads.rs`, `controller.rs`, `picker.js`** (câblage métier Studio critique).
- **`agent-control/flow-*.mjs`, `broll-*.mjs`, `cdp.mjs`, `core.mjs`** (contrat de pilotage Node 22 / skills existants).
- **Ne jamais abaisser `compute_host_repaint_ms` de 16 ms sans avoir préalablement branché `HostWakeup` dans `embed.rs::communicate()`.**
