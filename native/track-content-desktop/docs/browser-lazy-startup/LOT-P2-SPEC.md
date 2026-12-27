# LOT-P2-SPEC — Démarrage Paresseux Natif (Protocole CEF `14`, 1 Seul Onglet Actif + `N-1` en Veille `☾`)

- **Date :** 2026-12-27
- **Plan parent :** `native/track-content-desktop/docs/browser-lazy-startup/MASTER-PLAN.md`
- **Prérequis bloquants :** **Lot P0 et Lot P1 validés (`LOT-P0-REPORT.md` & `LOT-P1-REPORT.md` audités).**
- **Protocole CEF :** montée atomique **`13 → 14`** (Desktop + `browser-runtime` + gardes packaging + `agent-control/core.mjs` livrés **ensemble**).
- **Rapport obligatoire :** `native/track-content-desktop/docs/browser-lazy-startup/LOT-P2-REPORT.md`

---

## 0. Objectif & Fichiers Protégés

Ne charger au démarrage (et lors de chaque redémarrage CEF pour capture, extensions ou `CefIdleReaper`) **que l'onglet actif** (`active_index`, plus toute page explicitement marquée `load: true` par un agent ou l'utilisateur), en laissant tous les autres onglets immédiatement en état **en veille (`☾`)** dans `browser-runtime` : **1 seul `CefBrowser` / 1 seule cible CDP au démarrage**, zéro chargement simultané des `N-1` autres pages.

### Fichiers STRICTEMENT PROTÉGÉS (0 octet modifié)
- `native/track-content-desktop/Cargo.toml`, `Cargo.lock`, `browser-runtime/Cargo.toml`
- `native/track-content-desktop/resources/ui-v2/package.json`, `pnpm-lock.yaml`
- `scripts/bridge-watch.ps1`

---

## 1. Étape 1 — Protocole CEF `13 → 14` (`browser-runtime/src/protocol.rs` & Gardes)

1. **`browser-runtime/src/protocol.rs` :**
   - Passer `pub const PROTOCOL_VERSION: u32 = 14;` (mettre à jour le test unitaire autour de l. 280).
   - Étendre `Command::RestorePage` :
     ```rust
     RestorePage {
         url: String,
         session_id: String,
         restore_index: usize,
         #[serde(default)]
         title: String,
         #[serde(default)]
         load: bool,
     }
     ```
   - `StartupRestore { page_count, active_index }` garde ses champs existants, mais la convention v14 verrouille que **`config.url` et `config.session_id` désignent l'onglet d'index `active_index`** (et non plus l'index `0`).
2. **Alignement exhaustif de tous les gardes de version `14` :**
   - `native/track-content-desktop/src/sites/flow_browser/embed.rs` (test manifeste ~l. 1967)
   - `native/track-content-desktop/src/editing_studio/native_export/engine_tests.rs` (~l. 27)
   - `native/track-content-desktop/packaging/Build-DesktopPackage.ps1` (~l. 95 et 101 — **ASCII pur obligatoire, 0 octet > 127**)
   - `native/track-content-desktop/agent-control/core.mjs` (~l. 100 : `const expectedCefProtocol = 14;` — corrige l'écart déjà présent sur `12`)

---

## 2. Étape 2 — Restauration Paresseuse dans `browser-runtime/src/host.rs` & `page_lifecycle.rs`

1. **Ouverture directe de `active_index` (fin du chargement inutile de l'index `0`) :**
   - Dans `on_context_initialized` (`host.rs:2535`) : `let initial_restore_index = config.startup_restore.map(|restore| restore.active_index);` (au lieu de `0`).
   - Mettre à jour `begin_restore` (`host.rs:152`), `assign_restore_slot` (`host.rs:173`) et le contrôle `RestorePage` (`host.rs:2024`) pour que le slot pré-rempli soit `active_index` (et refuser `restore_index == active_index` au lieu de `restore_index == 0`).
   - `Created` continue de ne partir que pour la page active avec sa fenêtre (aucune régression de présentation).
2. **Plage d'IDs réservée pour les onglets restaurés en veille :**
   - Définir dans `page_lifecycle.rs` : `pub const DORMANT_RESTORE_ID_BASE: i32 = 1 << 30;` (`1_073_741_824`), avec `dormant_restore_page_id(restore_index: usize) -> i32` produisant un ID positif unique garanti sans collision avec les `browser.identifier()` séquentiels de CEF (1, 2, 3…).
3. **Exécution de `Command::RestorePage { url, session_id, restore_index, title, load }` :**
   - Vérifier la validité (`valid_url`, `valid_session_id`, session enregistrée, slot libre et `restore_index != active_index`).
   - **Si `load == true` :** comportement existant — appelle `create_browser(url, session_id, Some(restore_index))` (utilisé pour les sondes agent ou pages demandées pendant le boot).
   - **Si `load == false` (cas nominal démarrage paresseux) :**
     - **Ne pas appeler `create_browser(...)`.**
     - Générer `page_id = dormant_restore_page_id(restore_index)`.
     - Enregistrer dans `State` :
       - `page_sessions.insert(page_id, session_id.clone())`
       - `page_metadata.insert(page_id, (title.clone(), url.clone()))`
       - `discarded_pages.insert(page_id, DiscardedPage { url, title, session_id })` (selon la structure exacte de `host.rs`)
     - Appeler `assign_restore_slot(..., restore_index, page_id)`.
     - **Ordre d'événements impératif :** émettre **`Event::PageDiscarded { page_id, session_id, url, title }`** **AVANT** `Event::RestoreComplete` (afin que `embed.rs` connaisse déjà l'URL et le titre de chaque page dormante et ne crée jamais de `PageInfo` à URL vide bloquant `persist_pages`).
     - Si `assign_restore_slot` renvoie `RestoreProgress::Complete` (dernier slot rempli par un dormant), vider `restore_slots` et émettre `Event::RestoreComplete { page_order, active_page_id }` directement depuis `RestorePage` (puisque `on_after_created` ne sera pas appelé pour ce dormant).

---

## 3. Étape 3 — `StartupPage { state, load }` côté Desktop (`flow_browser.rs`, `session_worker.rs`, `embed.rs`, `page_recovery.rs`)

1. **Type en mémoire uniquement (jamais sérialisé dans `browser-tabs.json`) :**
   ```rust
   #[derive(Clone, Debug, PartialEq, Eq)]
   pub(super) struct StartupPage {
       pub state: PageState,
       pub load: bool,
   }
   ```
2. **Règles de positionnement de `load` :**
   - Pages restaurées depuis `browser-tabs.json` ou reconstruites depuis des onglets ouverts lors d'un redémarrage (`switch_mode`, `apply_extensions_restart`, `plan_extensions_restart_pages`, `preserve_live_pages_for_relaunch`, `reopen_cached_pages`) : `load: false` pour toutes les pages **sauf** l'index `startup_active_index` (qui ouvre directement via `config.url` / `config.session_id`).
   - Toute page ajoutée explicitement en attente pendant le démarrage (`waiting_pages`, `open_page_in_session` en arrière-plan par un agent `BrowserNavigateInSession` ou l'utilisateur) : **`load: true`** (garantit que les sondes d'agents chargent immédiatement et obtiennent leur `targetId` CDP sans timeout).
3. **`session_worker.rs` (~l. 328) :**
   - Sélectionner `initial_page = request.startup_pages[request.active_index]` (et non plus `[0]`) pour `config.url` et `config.session_id`.
4. **`embed.rs` (~l. 1090–1105) :**
   - Envoyer `Command::RestorePage` pour tous les `(restore_index, page)` où `restore_index != active_index` (au lieu de `.skip(1)`), en passant `title: page.state.title` et `load: page.load`.

---

## 4. Étape 4 — Tests Unitaires, Rebuild CEF 154 & Essai Réel Complet

### 4.1 Tests unitaires obligatoires
- **`browser-runtime` :**
  1. `lazy_restore_with_active_index_3_of_7_loads_only_slot_3_and_keeps_exact_order`
  2. `dormant_restore_ids_never_collide_with_cef_browser_ids`
  3. `restore_complete_emits_after_page_discarded_when_last_slot_is_dormant`
  4. `restore_page_with_load_true_creates_live_browser`
- **Desktop (`flow_browser`, `page_recovery`, `embed`) :**
  1. `background_agent_page_queued_during_startup_sets_load_true`
  2. `session_worker_starts_active_index_page_not_index_zero`
  3. `embed_queues_restore_pages_skipping_active_index_and_forwarding_title_and_load`
  4. `mode_switch_and_extension_restart_preserve_titles_and_restore_lazily`

### 4.2 Portes de Validation Séquentielles Obligatoires (Code 0)
*(Fermer `track-content-desktop.exe` avant de compiler.)*
1. `cargo test --manifest-path native/track-content-desktop/browser-runtime/Cargo.toml` → **100 % PASS**
2. `cargo clippy --manifest-path native/track-content-desktop/browser-runtime/Cargo.toml --all-targets -- -D warnings` → **0 warning**
3. Rebuild incrémental CEF 154.0.34 v14 : `node native/track-content-desktop/browser-runtime/build.mjs --incremental` (vérifier `runtime/cef/154.0.34/runtime.json` -> `"protocol_version": 14`)
4. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` & `build` → **0 erreur**
5. `powershell -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` → **6/6 PASS (`FAIL: 0, WARN: 0`)**

### 4.3 Essai Réel Obligatoire (Preuve `[observé]` dans `LOT-P2-REPORT.md`)
Exécuter un essai réel isolé avec **7 onglets répartis sur 3 sessions** (`default`, `session-a`, `session-b`, avec `active_index = 3` dans `session-a`) et observer :
1. **Ouverture initiale :** la vue s'ouvre directement sur `session-a` (jamais « Toutes les sessions »), et exactement **1 seule cible page CDP** existe au démarrage (les 6 autres onglets sont en veille `☾` avec leur titre).
2. **Clic sur un onglet `☾` :** réveille uniquement cet onglet (2 cibles CDP vivantes).
3. **Clic `↗` (détacher)** sur `session-b` (non encore visitée) : crée exactement **1 seule fenêtre détachée** (zéro doublon).
4. **Fermeture de l'onglet actif** à côté d'un onglet `☾` : réveille le voisin dans la même session (zéro page Google parasite).
5. **Suppression de la session active :** bascule proprement sur `Personnel` (`default`).
6. **Passage en mode capture :** redémarre CEF en ne rechargeant que l'onglet actif.

Consigner toutes les preuves chiffrées (`[observé]` vs `[lu]`) dans `native/track-content-desktop/docs/browser-lazy-startup/LOT-P2-REPORT.md`.
