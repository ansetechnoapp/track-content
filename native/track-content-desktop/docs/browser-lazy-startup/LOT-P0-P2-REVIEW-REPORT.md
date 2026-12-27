# Rapport de Revue, Finition & Validation Réelle — Lots P0–P2 (Démarrage Paresseux & Protocole CEF 14)

- **Date :** 2026-12-27
- **Périmètre :** Revue critique des 11 fichiers Cloud (Wave 1), application complète des Blocs A & B (`P0-P2-REMAINING-DIFFS.md`), 3 correctifs supplémentaires découverts lors de l'essai réel, rebuild incrémental CEF 154 protocole 14, portes de validation et essai réel isolé 7 onglets / 3 sessions.
- **Statut global :** **VALIDÉ — 6/6 portes `Invoke-MaintenanceGate.ps1` PASS (`FAIL: 0, WARN: 0`), 74/74 tests `browser-runtime` PASS, 6/6 scénarios live PASS.**

---

## 1. Revue critique des 11 fichiers Wave 1 (Cloud)

| # | Fichier | Verdict | Observations factuelles `[lu]` |
| :--- | :--- | :---: | :--- |
| 1 | `browser-runtime/src/page_lifecycle.rs` | Conforme (ajusté par câblage) | Règles pures P0/P2 complètes + 9 tests unitaires (`begin_wake`, `complete_wake`, `fail_wake`, `next_page_in_session_on_close`, `select_page_in_session`, `merge_non_empty_url`, `dormant_restore_page_id`, `has_room_for_new_page`). `has_room_for_new_page` était `pub(crate)` et devait être appelé depuis `host.rs` pour éviter un warning `dead_code` sous `-D warnings` : câblé sur les 5 gardes `MAX_PAGES`. |
| 2 | `src/sites/flow_browser/embed.rs` | Conforme | `apply_page_discarded_event` efface `target_id` et préserve URL/titre non vides ; `apply_page_metadata_event` refuse d'écraser une URL connue par `""` ou `"about:blank"` (+ 2 tests). |
| 3 | `src/sites/media_helpers.rs` | Conforme | `browser_principal_view: false` par défaut et après `SessionDelete`, `open_native_bookmark_manager` ouvre `chrome://bookmarks/` dans `"default"` avec `flow_mode = true`. |
| 4 | `src/ui_bridge/browser.rs` | Conforme | `initial_snapshot()` expose `"principalView": false` (+ 1 test). |
| 5 | `src/sites/tab_suspender.rs` | Conforme | `DEFAULT_SESSION_SLEEP_SECS = 180` (+ 1 test). |
| 6 | `src/ui_bridge/parity_contract_tests.rs` | Conforme | Enregistre `browser-runtime/src/page_lifecycle.rs`. |
| 7 | `resources/ui-v2/src/lib/browser.svelte.ts` | Conforme | `deleteSession -> 'default'`, suivi réactif `wakingPageIds` (timeout 8 s), `activatePage`. |
| 8 | `resources/ui-v2/src/lib/navigatorActions.svelte.ts` | Conforme | Distingue `'__principal__'` (« Toutes les sessions ») et `'__loading__'` (« Ouverture… »), expose `sessionTabBreakdown`. |
| 9 | `resources/ui-v2/src/components/browser/NavigatorSessionsDrawer.svelte` | Conforme | « Toutes les sessions » déplacée en bas après `.zen-drawer-sep`, infobulle `total · live chargé(s)`. |
| 10 | `resources/ui-v2/src/components/browser/NavigatorRail.svelte` | Conforme | Spinner `.zen-tab-waking`, désactivation des aperçus négatifs (`page.id < 0`), réveil strict au clic uniquement. |
| 11 | `resources/ui-v2/src/styles/navigator-workspace.css` | Conforme | `.zen-tab-waking` utilise exclusivement `tokens.css` (`--border-strong`, `--accent`) et respecte `prefers-reduced-motion`. |

**Écart factuel relevé dans le guide :**
- `native/track-content-desktop/agent-control/core.mjs` lit **déjà dynamiquement** `PROTOCOL_VERSION` depuis `browser-runtime/src/protocol.rs` via `cefProtocolVersion()` (lignes 75–80 et 108) : aucune constante codée en dur à modifier dans `core.mjs`.
- En revanche, `native/track-content-desktop/packaging/Build-AgentUpdate.mjs:35` contenait encore `const cefRuntimeProtocolVersion = 12;` : aligné sur **`14`**.

---

## 2. Changements appliqués (Blocs A & B + Correctifs issus de l'essai réel)

### Bloc A — Runtime CEF (`browser-runtime/src/{lib,protocol,host}.rs`)
- `lib.rs` : déclaration de `mod page_lifecycle;`.
- `protocol.rs` : `PROTOCOL_VERSION = 14`, extension `Command::RestorePage { url, session_id, restore_index, title, load }` (`#[serde(default)]`), test `restore_page_defaults_title_and_lazy_load_on_the_wire`.
- `host.rs` :
  - Import de `page_lifecycle::{self, DiscardedPage, WakeDecision, WakeIntent, dormant_restore_page_id}`, suppression de la `struct DiscardedPage` locale redondante, ajout de `waking_pages: HashMap<i32, WakeIntent>` et `total_page_count()`.
  - Remplacement des 5 gardes `browsers().len() >= MAX_PAGES` par `!page_lifecycle::has_room_for_new_page(total_page_count(), MAX_PAGES)` (`on_after_created` exempte `self.page_id.is_some() || self.restore_index.is_some()` pour permettre le réveil d'un dormant à 32 onglets).
  - Réveil anti-doublon via `begin_wake` / `complete_wake` / `fail_wake` dans `activate_page`, `set_page_detached`, `on_after_created` et `on_before_close`.
  - Fermeture scopée par session via `next_page_in_session_on_close` dans `close_discarded_page`, `close_page` et `on_before_close` (sans création de `DEFAULT_HOME_URL` parasite lorsqu'un onglet reste vivant, en réveil ou en veille).
  - `emit_page_metadata` utilise `merge_non_empty_url` ; `select_chrome_page` utilise `select_page_in_session`.
  - Restauration paresseuse protocole 14 sur `active_index` (`begin_restore`, `assign_restore_slot`, `on_context_initialized`, `Command::RestorePage` avec `dormant_restore_page_id` et émission `Event::PageDiscarded` **avant** `Event::RestoreComplete`).
  - Tests : mise à jour de `prearmed_restore_rejects_an_unindexed_popup_then_finishes_in_snapshot_order` + ajout de `lazy_restore_with_active_index_3_of_7_loads_only_slot_3_and_keeps_exact_order`.

### Bloc B — Desktop Rust & Gardes Protocole 14
- `src/sites/browser_tabs.rs` : `schema_version: 3`, `PageState` (`title`, `last_in_session`, `PageState::new`), `MAX_PAGE_URL_BYTES`, `MAX_PAGE_TITLE_BYTES = 512`, `sanitize_title`, `MAX_SNAPSHOT_BYTES += 36 KiB`, `structural_eq`, `backup_v2_snapshot_once`, `backup_orphan_snapshot`, report `last_in_session` + `title` dans `deduplicate_home_pages`, + 6 tests unitaires v3. `clear` et `clear_validated` marqués `#[cfg(test)]` (zéro `dead_code` en binaire non-test).
- `src/sites/flow_browser/page_recovery.rs` : `StartupPage { state, load }` (`lazy` / `eager`), constructeur commun `build_page_states_from_live` (ignore URLs vides/trop longues/sessions invalides, préserve `title` et `last_in_session`, tronque à `MAX_PAGES` en conservant l'actif), `queue_page_in_session` marque `StartupPage::eager`, + 2 tests.
- `src/sites/flow_browser/session_worker.rs` : ouverture directe de `select_initial_startup_page(&startup_pages, request.active_index)` au lieu de `.first()`, + 1 test.
- `src/sites/flow_browser/embed.rs` : migration `restore_plan` vers `StartupPage`, `build_restore_commands` sautant `active_index` et transmettant `title`/`load`, test manifeste `"protocol_version": 14`, + 2 tests (`restore_page_dispatch_skips_active_index_and_forwards_title_and_load`, `destroyed_closing_window_is_tolerated_only_for_explicit_close_or_detach`).
- `src/sites/flow_browser/lifecycle.rs` : migration `plan_extensions_restart_pages` sur `build_page_states_from_live` / `StartupPage` (UUIDs v4 valides dans le test unitaire).
- `src/sites/flow_browser/capture_actions.rs` & `human_verification.rs` : migration sur `build_page_states_from_live` / `StartupPage`.
- `src/sites/flow_browser.rs` : migration `startup_pages`/`waiting_pages`/`SessionStartRequest`, repli `active_session_id()`, `preview_pages_for_snapshot()`, élagage des pages orphelines avec `backup_orphan_snapshot`, réhydratation `last_page_by_session`, `persist_pages` via `build_page_states_from_live` sans `queue_snapshot_clear()` et throttling `30 s` sur changements de titre seuls (`structural_eq`), `SnapshotIoRequest::Clear` et `queue_snapshot_clear` marqués `#[cfg(test)]`, + 6 tests.
- `src/sites/media_helpers.rs` : branchement de `preview_pages_for_snapshot()` dans `browser_snapshot()` (`tabsLocked` inclut `using_preview`).
- `src/sites/browser_extensions.rs:54` : remplacement de `.iter().any(|entry| *entry == id)` par `CHROMIUM_BUILTIN_EXTENSION_IDS.contains(&id)` (lint `clippy::manual_contains`).
- Gardes protocole 14 : `src/editing_studio/native_export/engine_tests.rs:27` → `14`, `packaging/Build-DesktopPackage.ps1:95,101` → `14`, `packaging/Build-AgentUpdate.mjs:35` → `14`.

### Trois correctifs réels découverts et corrigés grâce à l'essai live
1. **Course `promote_detach` (`host.rs` + `lifecycle.rs`) :** lors du détachement (`↗`) d'un onglet en veille dans une session non visitée, `on_after_created` postait `Command::DetachPage` mais émettait aussi un `WindowReady` (`Event::Created`) sur le HWND embarqué voué à être détruit immédiatement, déclenchant `"La vue CEF n’est plus le composant enfant attendu."`.
   - Fix `host.rs` : `if promote_detach { post(Command::DetachPage { page_id }); return; }`.
   - Fix `lifecycle.rs` : dans `detach_browser_session`, détacher directement un onglet déjà `discarded` sans le réveiller en mode embarqué au préalable (et ne plus poser `pending_activate_session_id` périmé sur la session détachée).
2. **`pending_activate_session_id` périmé & sessions supprimées dans `switch_mode` (`flow_browser.rs`) :**
   - `activate_page` annule désormais tout `pending_activate_session_id` visant une autre session.
   - `filter_startup_pages_by_catalog` écarte de `startup_pages` (dans `switch_mode` et `apply_extensions_restart`) toute page appartenant à une session absente du catalogue (empêche un crash CEF lors d'un changement de mode pendant la fermeture asynchrone d'une session supprimée). Test unitaire ajouté : `switch_mode_drops_pages_from_deleted_sessions`.
3. **Faux positif `embedded(...)` lors de la fermeture de l'onglet actif pendant le réveil d'un autre (`embed.rs`) :** lors de `CatalogAction::Delete(SESSION_A)`, l'onglet actif de `SESSION_A` était détruit avant que l'onglet `default` en cours de réveil n'émette `Event::Created`.
   - Ajout de `window_page_id` / `closing_window_page_id` sur `Component` et du helper testé `should_accept_destroyed_closing_window` : l'erreur `embedded(...)` n'est levée **que** si la fenêtre existe encore hors parent ou si elle a été détruite sans fermeture/détachement explicite.

---

## 3. Résultats des portes de validation `[observé]`

1. **`browser-runtime` tests & clippy** (avec `CEF_PATH` SDK codecs et `--target-dir .tmp/cef --offline --locked`) :
   - `cargo test` : **74 passed; 0 failed; 0 ignored** (0.04s)
   - `cargo clippy --all-targets -- -D warnings` : **0 erreur, 0 warning** (8.14s)
2. **Rebuild incrémental CEF 154 protocole 14** (`node native/track-content-desktop/browser-runtime/build.mjs --incremental`) :
   - Code 0 (build release 39.48s)
   - `native/track-content-desktop/runtime/cef/154.0.34/runtime.json` : `"schema_version": 2`, `"protocol_version": 14`, `"offscreen_renderer": true`, `"offscreen_capture": true`, `"proprietary_codecs": true`, `"ffmpeg_branding": "Chrome"`
   - SHA-256 :
     - `track-content-browser.exe` : `cddab4dccb6c4d0ac01416864a9db5a021341514bb66570fa9716ce0a56a935c`
     - `track-content-browser.dll` : `9188b693bd2113c43cd292869a620fbf49af0d26b2198c5b355ac022b68e5a01`
     - `libcef.dll` : `66397adf92e7a9265e50d89e14d16fdf00f34b96bec35aca8099e16658e80534`
3. **UI v2 (`pnpm check` & `pnpm build`)** :
   - `svelte-check found 0 errors and 3 warnings in 3 files` (3 warnings préexistants hors fichiers navigateur).
   - `dist/` synchronisé (`entry: 87.1 KB`, `largest: 180.9 KB`, `total: 2864.4 KB`, `134 assets`).
4. **`Invoke-MaintenanceGate.ps1` final** (8/8 cœurs logiques, aucun `-Jobs 2`) :
   - **6/6 PASS (`FAIL: 0, WARN: 0`)**
   - `1. Workspace Hygiene` : **PASS** (7.4s)
   - `2. Modularity Budget` : **PASS** (0.5s) — Rust > 200 Ko : `0` | UI v2 > 45 Ko : `0`
   - `3. Cargo Check` : **PASS** (0 erreur)
   - `4. Cargo Clippy (-D warnings)` : **PASS** (37.6s, 0 warning / 0 erreur)
   - `5. Cargo Test` : **PASS** (521.9s) — `304 + 133 + 1297 + 455 + 455 + 7 passed; 0 failed` (5 ignorés préexistants)
   - `6. UI v2 (pnpm check & build)` : **PASS** (108.2s)

---

## 4. Essai réel isolé — 7 onglets / 3 sessions `[observé]`

Exécuté via un sandbox jetable (`lazy-p0p2-verify`, profil utilisateur réel intact, serveur HTTP loopback local `tab-0..tab-6`), avec 3 sessions (`default` / *Personnel*, `Session A` `…5501`, `Session B` `…5502`) et `browser-tabs.json` v3 à `active_index = 3` dans `Session A`.

*Note technique factuelle :* en mode manuel (`controlled: false`), `host.rs:2634` n'active volontairement pas `--remote-debugging-port` (`DevToolsActivePort` absent par conception de sécurité). Le nombre exact de cibles page CDP `/json/list` a donc été vérifié en mode capture (`controlled: true`), et l'état vivant/en veille (`livePageCount`/`discardedPageCount`) a été vérifié dans tous les scénarios.

| # | Scénario | Résultat `[observé]` | Verdict |
| :--- | :--- | :--- | :---: |
| 1 | Boot (7 onglets / 3 sessions, `active_index = 3`) | `principalView: false`, `activeSessionId: Session A`, `activePageId: 1` (`Fixture Tab 3`), **`livePageCount: 1`**, **`discardedPageCount: 6`** (IDs `1073741824`..`1073741830`, titres préservés, `targetId: null`). | **PASS** |
| 2 | Clic sur onglet `☾` (`tab-2`) | `activePageId: 1073741826`, **`livePageCount: 2`**, `discardedPageCount: 5`, `titleAfterWake: "Fixture Tab 2"`. | **PASS** |
| 3 | Détachement `↗` de `Session B` non visitée | **`detachedPagesInSessionB: 1`**, **`totalDetachedPages: 1`**, `livePageCount: 3` (`tab-5`), zéro doublon, zéro erreur de fenêtre enfant. | **PASS** |
| 4 | Fermeture actif (`tab-3`) près d'un dormant (`tab-2`) | `closedPageId: 1`, **`activePageId: 1073741826` (`tab-2` réveillé)**, `activeSessionId: Session A`, **`strayGooglePageCount: 0`**. | **PASS** |
| 5 | Suppression de la session active (`Session A`) | **`activeSessionId: "default"`** (*Personnel*), **`principalView: false`**, `remainingPageCount: 4` (les 2 onglets de `Session A` fermés), `activePageUrl: tab-1`. | **PASS** |
| 6 | Passage en mode capture (`controlled: true`) | `controlled: true`, `pageCount: 4`, **`livePageCount: 1`**, `discardedPageCount: 3`, **`cdpPageCount: 1`** (`/json/list` -> `tab-1`). Réveil ultérieur de `tab-0` -> **`cdpPageCount: 2`** (`tab-0` + `tab-1`). | **PASS** |

- Nettoyage vérifié : `agent-control.mjs sandbox-list` → `{"schema_version":1,"sandboxes":[]}`.

---

## 5. Intégrité des fichiers protégés, ASCII & budgets de taille `[observé]`

- **`git diff` sur les 6 fichiers strictement protégés : vide (0 octet modifié)**
  - `native/track-content-desktop/Cargo.toml`
  - `native/track-content-desktop/Cargo.lock`
  - `native/track-content-desktop/browser-runtime/Cargo.toml`
  - `native/track-content-desktop/resources/ui-v2/package.json`
  - `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
  - `scripts/bridge-watch.ps1`
- **`Build-DesktopPackage.ps1` ASCII pur :** `0` octet `> 127`.
- **Tailles finales des fichiers clés (plafonds : Rust `204 800` o, UI v2 `46 080` o) :**
  - `browser-runtime/src/host.rs` : `180 941` o
  - `browser-runtime/src/protocol.rs` : `25 414` o
  - `browser-runtime/src/page_lifecycle.rs` : `11 234` o
  - `browser-runtime/src/lib.rs` : `909` o
  - `src/sites/flow_browser.rs` : `168 086` o
  - `src/sites/media_helpers.rs` : `102 803` o
  - `src/sites/flow_browser/embed.rs` : `87 441` o
  - `src/sites/browser_extensions.rs` : `51 987` o
  - `src/ui_bridge/parity_contract_tests.rs` : `36 734` o
  - `src/sites/flow_browser/lifecycle.rs` : `34 124` o
  - `src/sites/flow_browser/page_recovery.rs` : `24 941` o
  - `src/sites/flow_browser/session_worker.rs` : `22 544` o
  - `src/sites/browser_tabs.rs` : `21 822` o
  - `src/sites/flow_browser/capture_actions.rs` : `17 189` o
  - `src/sites/tab_suspender.rs` : `16 558` o
  - `src/sites/flow_browser/human_verification.rs` : `8 414` o
  - `src/ui_bridge/browser.rs` : `7 752` o
  - `resources/ui-v2/src/styles/navigator-workspace.css` : `25 640` o
  - `resources/ui-v2/src/components/browser/NavigatorRail.svelte` : `24 294` o
  - `resources/ui-v2/src/lib/browser.svelte.ts` : `12 898` o
  - `resources/ui-v2/src/components/browser/NavigatorSessionsDrawer.svelte` : `9 885` o
  - `resources/ui-v2/src/lib/navigatorActions.svelte.ts` : `5 971` o
