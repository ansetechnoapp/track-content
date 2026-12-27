# Guide de Finition & Revue Locale — Lots P0 + P1 + P2 (Code Couplé Protocole CEF 14)

- **Date :** 2026-12-27
- **Socle déjà livré et compilé par Auto-Bridge v3 (`tc_v1.210.0_browser_lazy_startup_p0_p1_p2_wave1.zip`) :**
  1. `browser-runtime/src/page_lifecycle.rs` *(NOUVEAU — 100 % des règles pures P0/P2 + 9 tests unitaires)*
  2. `src/sites/flow_browser/embed.rs` *(P0 : `target_id = None` sur `PageDiscarded`, préservation d'URL non vide sur `Event::Page`, +2 tests unitaires)*
  3. `src/sites/media_helpers.rs` *(P1 : `browser_principal_view: false` par défaut, `SessionDelete -> false`, `open_native_bookmark_manager -> "default"`, préservant `ExtensionsUpdate` et `execute_browser_ui_command -> Result`)*
  4. `src/ui_bridge/browser.rs` *(P1 : `initial_snapshot` `principalView: false`, +1 test unitaire)*
  5. `src/sites/tab_suspender.rs` *(P1 : `DEFAULT_SESSION_SLEEP_SECS = 180`, +1 test unitaire)*
  6. `src/ui_bridge/parity_contract_tests.rs` *(P0 : enregistre `browser-runtime/src/page_lifecycle.rs`)*
  7. **5/5 fichiers UI v2 P1 complets :** `browser.svelte.ts` (`deleteSession -> 'default'`, `wakingPageIds`, `activatePage`), `navigatorActions.svelte.ts` (« Toutes les sessions » vs « Ouverture… », `sessionTabBreakdown`), `NavigatorSessionsDrawer.svelte` (« Toutes les sessions » déplacée en bas + infobulle `total · live chargé(s)`), `NavigatorRail.svelte` (spinner `.zen-tab-waking`, clic strict), `navigator-workspace.css` (`.zen-tab-waking` 100 % `tokens.css`).

---

## Ce qu'il reste à brancher atomiquement en local (Couplé Protocole CEF `13 → 14` & `browser-tabs.json` v3)

Les fichiers ci-dessous sont couplés entre eux (`host.rs` 170 Ko, `flow_browser.rs` 154 Ko, `protocol.rs` v14, `browser_tabs.rs` v3, `agent-control/core.mjs` hors périmètre Auto-Bridge) et nécessitent la recompilation incrémentale CEF 154 (`node native/track-content-desktop/browser-runtime/build.mjs --incremental`).

### Bloc A — Runtime CEF (`browser-runtime/src/{lib,protocol,host}.rs`)

1. **`browser-runtime/src/lib.rs` :** ajouter `mod page_lifecycle;` juste avant `mod page_targets;`.
2. **`browser-runtime/src/protocol.rs` :**
   - Passer `pub const PROTOCOL_VERSION: u32 = 14;` (et `assert_eq!(PROTOCOL_VERSION, 14);` dans `bounds_carries_a_revision_and_presentation_ack_is_versioned`).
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
     },
     ```
   - Ajouter le test `restore_page_defaults_title_and_lazy_load_on_the_wire`.
3. **`browser-runtime/src/host.rs` :**
   - Importer `crate::page_lifecycle::{self, DiscardedPage, WakeDecision, WakeIntent, dormant_restore_page_id};` et supprimer la définition locale redondante `struct DiscardedPage`.
   - Ajouter `waking_pages: HashMap<i32, WakeIntent>` dans `State` (initialisé à `HashMap::new()` dans `run`).
   - Ajouter `fn total_page_count() -> usize { STATE.with(|s| s.borrow().as_ref().map_or(0, |s| s.page_order.len())) }` et remplacer `browsers().len() >= MAX_PAGES` par :
     - `total_page_count() >= MAX_PAGES` dans `open_chrome_page`, `Command::NewPage`, `Command::OpenUrlInSession`, `on_before_popup` ;
     - `self.page_id.is_none() && self.restore_index.is_none() && total_page_count() >= MAX_PAGES` dans `on_after_created` *(indispensable pour pouvoir réveiller un onglet dormant quand 32 onglets existent déjà)*.
   - **Réveil sûr (`activate_page`, `set_page_detached`, `on_after_created`) :**
     - Dans `activate_page(identifier)` : après la garde `discarding_pages`, appeler `page_lifecycle::begin_wake(&mut state.discarded_pages, &mut state.waking_pages, identifier, false)`. Sur `AlreadyWaking`, mettre à jour `active_page_id = Some(identifier)` et retourner sans recréer de navigateur. Sur `StartCreate(intent)`, poser `active_page_id = Some(identifier)` et appeler `create_browser_for_page(&intent.url, &intent.session_id, identifier, intent.detached)` ; en cas d'échec, appeler `page_lifecycle::fail_wake` et ré-émettre `Event::PageDiscarded` + `Event::Error`.
     - Dans `set_page_detached(page_id, detached)` lorsque `page(page_id).is_none()` : si `!detached`, retourner ; sinon appeler `page_lifecycle::begin_wake(..., page_id, true)`. Sur `AlreadyWaking`, retourner (`detached` a été promu à `true` sur l'intention en vol). Sur `StartCreate(intent)`, vérifier `valid_url(&intent.url)` puis appeler `create_browser_for_page(&intent.url, &intent.session_id, page_id, true)` avec rollback `fail_wake` si échec.
     - Dans `on_after_created` pour `BrowserAdmission::PageReplacement(replacement_id)` : appeler `let wake_intent = page_lifecycle::complete_wake(&mut s.waking_pages, replacement_id);`. Si `wake_intent.is_some_and(|w| w.detached && !self.detached)`, poster `post(Command::DetachPage { page_id })` juste après admission (élimine tout doublon sur le bouton `↗`). Si `!accepted` et `self.page_id.is_some()`, appeler `fail_wake`.
     - Dans `on_before_close` sur `activate_after_discard`: remplacer l'appel direct à `create_browser_for_page` par `activate_page(page_id)`.
   - **Fermeture sûre (`close_page`, `close_discarded_page`, `on_before_close`) :**
     - Utiliser `page_lifecycle::next_page_in_session_on_close(&state.page_order, &state.page_sessions, page_id)` pour choisir le voisin dans la même session.
     - Dans `close_page(page_id)` : si `last || (was_active && neighbor.is_none())`, naviguer `target` vers `DEFAULT_HOME_URL` (reste dans la même session sans fermer CEF). Sinon si `was_active`, insérer `closing_pages.insert(page_id)`, fermer `target` et appeler `activate_page(neighbor)` (réveille le voisin s'il dort !). Si `!was_active`, simplement fermer `target` (couvre la suppression d'une session après bascule vers `default`).
     - Dans `on_before_close` : ne créer `DEFAULT_HOME_URL` que si `s.page_order.is_empty()` et aucun réveil/remplacement n'est actif ; si `active_page_id` pointe vers une entrée de `discarded_pages`, appeler `activate_page(wake_id)`.
   - **URL non destructive & `Ctrl+Tab` scopé par session :**
     - Dans `emit_page_metadata` : utiliser `page_lifecycle::merge_non_empty_url(&metadata.1, &raw_url)`.
     - Dans `select_chrome_page` : utiliser `page_lifecycle::select_page_in_session(&state.page_order, &state.page_sessions, state.active_page_id, selection)`.
   - **Restauration paresseuse sur `active_index` (Protocole 14) :**
     - `begin_restore` : placer `page_order.first()` dans `slots[active_index]` (et non `slots[0]`).
     - `assign_restore_slot` : poser `active_page_id` sur `index == active_index` (et non `index == 0`).
     - `on_context_initialized` (`host.rs:2535`) : `let initial_restore_index = config.startup_restore.map(|restore| restore.active_index);`.
     - `Command::RestorePage { url, session_id, restore_index, title, load }` :
       - Refuser `*restore_index == active_index || *restore_index >= expected`.
       - Si `*load == true` : appeler `create_browser(url, session_id, Some(*restore_index))`.
       - Si `*load == false` : `let page_id = dormant_restore_page_id(*restore_index);`, insérer dans `page_sessions`, `page_metadata`, `discarded_pages`, appeler `assign_restore_slot`, émettre **`Event::PageDiscarded`** **AVANT** `Event::RestoreComplete` (et vider `restore_slots` + émettre `Event::RestoreComplete` si `RestoreProgress::Complete`).
   - Mettre à jour le test `prearmed_restore_rejects_an_unindexed_popup_then_finishes_in_snapshot_order` (slot initial = `active_index` = `1`) et ajouter `lazy_restore_with_active_index_3_of_7_loads_only_slot_3_and_keeps_exact_order`.

---

### Bloc B — Desktop Rust (`browser-tabs.json` v3, `StartupPage`, Constructeur Commun, Session de Démarrage, Protocole 14)

1. **`src/sites/browser_tabs.rs` :**
   - Passer `PageState` à `{ url, session_id, #[serde(default, skip_serializing_if = "String::is_empty")] title, #[serde(default, skip_serializing_if = "is_false")] last_in_session }` avec `PageState::new(url, session_id)`.
   - Exporter `MAX_PAGE_URL_BYTES`, `MAX_PAGE_TITLE_BYTES = 512`, `sanitize_title(&str) -> String`, `Snapshot::structural_eq(&self, other: &Self) -> bool`, `backup_orphan_snapshot(path: &Path)`.
   - `Snapshot::new` écrit `schema_version: 3` et normalise tous les titres sans jamais échouer sur un titre.
   - Relever `MAX_SNAPSHOT_BYTES` de `+36 KiB`.
   - `load()` lit `1`, `2` et `3`. `save()` copie une seule fois un fichier `v2` existant vers `browser-tabs.v2.json`.
   - `deduplicate_home_pages` reporte `last_in_session` et `title` non vide sur la page conservée.
   - Ajouter les 6 tests unitaires v3 (v1/v2/v3, troncature UTF-8 > 512 o, backup v2, `structural_eq`, `deduplicate_home_pages`).
2. **`src/sites/flow_browser/page_recovery.rs` :**
   - Ajouter `pub(super) struct StartupPage { pub state: PageState, pub load: bool }` (`StartupPage::lazy` / `StartupPage::eager`).
   - Ajouter le constructeur commun `pub(super) fn build_page_states_from_live(pages: &[PageInfo], active_page_id: Option<PageId>, last_page_by_session: &HashMap<String, PageId>) -> (Vec<PageState>, usize)` (ignore `url.trim().is_empty()` pour éviter le piège `saved_page_url("") -> chrome://bookmarks/`, filtre `> MAX_PAGE_URL_BYTES`, préserve `title` + `last_in_session`, tronque à `MAX_PAGES` en gardant toujours l'onglet actif).
   - Dans `append_waiting_pages` et `queue_page_in_session` : marquer chaque page explicitement demandée (sondes agents / utilisateur) avec **`StartupPage::eager(...)` (`load: true`)** ; marquer les pages conservées/restaurées avec `StartupPage::lazy(...)`.
   - Ajouter les tests `background_agent_page_queued_during_startup_sets_load_true` et `build_page_states_skips_empty_url_and_preserves_titles_and_last_in_session`.
3. **`src/sites/flow_browser.rs`, `embed.rs`, `session_worker.rs`, `lifecycle.rs`, `capture_actions.rs`, `human_verification.rs` :**
   - Migrer `startup_pages` / `restore_plan` vers `Vec<StartupPage>`.
   - `session_worker.rs:328` : choisir `initial_page = startup_pages.get(active_index).or_else(|| startup_pages.first())` (et non `.first()`), tout en conservant `browser_extensions::prepare_launch(&profile)`.
   - `embed.rs:1093` : boucler sur `pages.into_iter().enumerate()` en sautant `restore_index == active_index` (au lieu de `.skip(1)`) et en transmettant `title: page.state.title, load: page.load`. Mettre à jour `"protocol_version": 14` au test l. 1967.
   - `flow_browser.rs` :
     - `active_session_id()` : ajouter le repli `self.startup_pages.get(self.startup_active_index).map(|p| p.state.session_id.as_str())`.
     - `preview_pages_for_snapshot()` : si `self.pages.is_empty() && self.saved_tabs_known && !self.startup_pages.is_empty()`, exposer les `startup_pages` en veille (`id = -(idx as i32) - 1`, `discarded: true`) et brancher `media_helpers.rs::browser_snapshot()` dessus avec `tabsLocked = tab_actions_locked() || using_preview_pages`.
     - `apply_snapshot_io_result` : sur pages orphelines (session supprimée du catalogue), sauvegarder `browser-tabs.orphans-backup.json` et écarter uniquement les pages orphelines au lieu de tout refuser ; mémoriser les `last_in_session` pour réhydrater `last_page_by_session` dès la fin du restore ; poser `requested_url` sur `startup_pages[startup_active_index]`.
     - `persist_pages` : utiliser `build_page_states_from_live`, **ne plus jamais appeler `queue_snapshot_clear()`** sur dépassement/erreur, et espacer les sauvegardes d'au moins `30 s` lorsque `saved.structural_eq(&snapshot)` (seul le titre a changé).
     - Migrer `switch_mode`, `apply_extensions_restart`, `capture_actions.rs::preserve_live_pages_for_relaunch`, `lifecycle.rs::plan_extensions_restart_pages` sur `build_page_states_from_live`.
     - Conserver intactes `update_extensions` et `browser_extensions::updates::check_due`.
4. **Gardes protocole CEF `14` :**
   - `src/editing_studio/native_export/engine_tests.rs:27` → `14`
   - `packaging/Build-DesktopPackage.ps1:95,101` → `14` *(ASCII pur strict)*
   - `packaging/Build-AgentUpdate.mjs:34` → `14`
   - `agent-control/core.mjs:100` → `14` *(hors périmètre Auto-Bridge — à aligner en local)*

---

## Portes & Essai Réel à Consigner dans `native/track-content-desktop/docs/browser-lazy-startup/LOT-P0-P2-REVIEW-REPORT.md`

1. Revue critique complète des 11 fichiers déjà livrés par le Cloud (Wave 1) + application propre des Blocs A & B ci-dessus.
2. `cargo test --manifest-path native/track-content-desktop/browser-runtime/Cargo.toml` + `cargo clippy --manifest-path native/track-content-desktop/browser-runtime/Cargo.toml --all-targets -- -D warnings` → **0 erreur, 0 warning**.
3. `node native/track-content-desktop/browser-runtime/build.mjs --incremental` → vérifier `runtime/cef/154.0.34/runtime.json` (`"protocol_version": 14`, hashes OK).
4. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` & `build` → **0 erreur, 0 warning**.
5. `powershell -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` → **6/6 PASS (`FAIL: 0, WARN: 0`)**.
6. **Essai réel 7 onglets / 3 sessions** (`active_index = 3` dans une session dédiée) :
   - Compter les cibles page CDP au démarrage (**attendu : 1 seule**), vérifier l'absence de « Toutes les sessions » au boot ;
   - Clic sur un onglet `☾` → réveil unique (2 cibles CDP) ;
   - Clic `↗` sur une session non visitée → **1 seule** fenêtre détachée (zéro doublon) ;
   - Fermeture de l'onglet actif à côté d'un dormant → réveil du voisin (zéro page Google parasite) ;
   - Suppression de la session active → bascule sur `Personnel` (`default`) ;
   - Passage en mode capture → seul l'onglet actif recharge.
