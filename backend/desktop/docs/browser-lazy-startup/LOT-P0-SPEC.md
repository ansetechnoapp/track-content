# LOT-P0-SPEC — Hygiène Git (`tc_v1.207.0`) & Fiabilisation de la Veille Native CEF (`page_lifecycle.rs`, `host.rs`, `embed.rs`, `flow_browser.rs`)

- **Date :** 2026-12-27
- **Plan parent :** `native/track-content-desktop/docs/browser-lazy-startup/MASTER-PLAN.md`
- **Protocole CEF :** reste à **`13`** (aucun changement de schéma IPC dans ce lot).
- **Rapport obligatoire :** `native/track-content-desktop/docs/browser-lazy-startup/LOT-P0-REPORT.md`

---

## 0. Objectif & Fichiers Protégés

Corriger **tous les défauts structurels de la veille existante** avant d'introduire le démarrage paresseux en Lot P2 :
1. **Anti-doublon de réveil (`waking_pages`) :** deux ordres de réveil rapprochés (ou `↗` Détacher qui enchaîne `ActivatePage` + `DetachPage`) ne créent plus jamais deux processus/pages Chromium.
2. **Fermeture sûre près d'un onglet en veille :** fermer l'onglet actif à côté d'un onglet en veille réveille le voisin au lieu d'ouvrir une page Google parasite.
3. **Navigation clavier (`Ctrl+Tab` / `Ctrl+1..8`) et voisin de fermeture scopés à la session active :** empêche de réveiller par accident un onglet d'un autre compte Google ; fermer le dernier onglet d'une session rouvre l'accueil **dans cette même session**.
4. **Limite `MAX_PAGES = 32` calculée sur `page_order.len()`** (vivants + dormants), et protection de `browser-tabs.json` contre l'effacement si une page isolée est non restaurable.
5. **Propreté métadonnées & cibles CDP :** `target_id = None` dès `Event::PageDiscarded`, et interdiction de remplacer une URL connue par une chaîne vide côté hôte et côté Desktop.

### Fichiers STRICTEMENT PROTÉGÉS (0 octet modifié)
- `native/track-content-desktop/Cargo.toml`, `Cargo.lock`, `browser-runtime/Cargo.toml`
- `native/track-content-desktop/resources/ui-v2/package.json`, `pnpm-lock.yaml`
- `scripts/bridge-watch.ps1`
- `native/track-content-desktop/browser-runtime/src/protocol.rs` *(réservé au Lot P2)*

---

## 1. Étape 0 — Commit d'Hygiène de l'Existant (`tc_v1.207.0` + Docs d'Architecture)

Avant toute édition P0 :
1. Vérifier `git status` et commiter proprement l'existant déjà validé `SUCCES` :
   - Commit 1 : `feat(browser): automate multi-session extension sync and clean rail` (`browser_extensions.rs`, `browser_extensions_tests.rs`, `embed.rs`, `lifecycle.rs`, `media_helpers.rs`, `parity_contract_tests.rs`, `NavigatorRail.svelte`, suppression `NavigatorExtensionsDrawer.svelte`, et `resources/ui-v2/dist/`).
   - Commit 2 : `docs(browser-lazy-startup): add Cloud/Local review and P0-P2 specifications` (`docs/architecture-review/BROWSER-LAZY-STARTUP-*.md`, `docs/browser-lazy-startup/*`, `docs/INDEX.md`).
2. Vérifier que `git status` est propre avant d'entamer l'Étape 1.

---

## 2. Étape 1 — Extraction `browser-runtime/src/page_lifecycle.rs` (< 18 Ko)

`browser-runtime/src/host.rs` pèse déjà `170 411` octets (plafond `204 800`). Créer `browser-runtime/src/page_lifecycle.rs` (déclaré dans `browser-runtime/src/lib.rs` ou `main.rs` selon la structure du crate, enregistré dans `parity_contract_tests.rs`) contenant les structures et décisions **100 % pures et testables sans CEF** :

1. **Suivi des réveils en vol (`WakingPages` / `HashMap<i32, WakeIntent>`) :**
   - `WakeIntent { detached: bool, url: String, session_id: String, title: String }` (ou `HashMap<i32, bool>` associé aux métadonnées sauvegardées).
   - `begin_wake(discarded, waking, page_id, detached) -> WakeDecision`:
     - Si `page_id` est déjà dans `waking` : mettre à jour `waking[page_id].detached |= detached` et retourner `WakeDecision::AlreadyWaking` (**aucune nouvelle création Chromium**).
     - Si `page_id` est dans `discarded` : **retirer immédiatement** l'entrée de `discarded` (ou la déplacer dans `waking`) et retourner `WakeDecision::StartCreate { url, session_id, title, detached }`.
     - Sinon : retourner `WakeDecision::NotDiscarded`.
   - `complete_wake(waking, page_id)` appelé dans `on_after_created` (renvoie l'intention `detached` effective, permettant même de détacher immédiatement si `DetachPage` est arrivé pendant le réveil).
   - `fail_wake(waking, discarded, page_id)` : si `create_browser_for_page` échoue ou est rejeté, remet proprement la page dans `discarded` pour éviter toute page perdue.
2. **Sélection du voisin de fermeture & navigation clavier scopée à la session active :**
   - `next_page_in_session_on_close(page_order, page_sessions, closing_page_id) -> Option<i32>` :
     - Cherche en priorité le voisin (précédent puis suivant) dans la **même session** que `closing_page_id`.
     - Si aucun autre onglet n'existe dans cette session, retourne `None` (l'appelant ouvrira alors `DEFAULT_HOME_URL` **dans la même session**, et non pas en basculant vers une autre session).
   - `select_page_in_session(page_order, page_sessions, active_page_id, selection) -> Option<i32>` :
     - Filtre `page_order` sur la session de `active_page_id` avant d'appliquer `crate::native_commands::selected_page(...)` (protège `Ctrl+Tab`, `Ctrl+Shift+Tab`, `Ctrl+1..8`).
3. **Garde de fusion d'URL non vide :**
   - `merge_non_empty_url(existing: &str, candidate: &str) -> String` : ne jamais écraser une URL connue par `""` (ni `"about:blank"` si une vraie URL est déjà connue pendant un réveil).

---

## 3. Étape 2 — Câblage dans `browser-runtime/src/host.rs`

Appliquer les 5 correctifs dans `browser-runtime/src/host.rs` (en appelant `page_lifecycle` pour maintenir `host.rs <= 176 Ko`) :

1. **Réveil sûr (`activate_page` ~l. 1758, `set_page_detached` ~l. 901, `on_after_created` ~l. 3497) :**
   - Utiliser `page_lifecycle::begin_wake` dans `activate_page` et `set_page_detached`.
   - En cas de `WakeDecision::AlreadyWaking`, mettre à jour `active_page_id` (si demandé) sans rappeler `create_browser_for_page`.
   - En cas d'échec de `create_browser_for_page`, appeler `page_lifecycle::fail_wake` et ré-émettre `Event::PageDiscarded`.
   - Dans `on_after_created`, retirer l'entrée de `waking_pages` ; si `detached` a été promu à `true` pendant le réveil (ex. clic `↗` qui envoie `ActivatePage` puis `DetachPage`), appliquer aussitôt le détachement propre sans créer de second navigateur.
2. **Fermeture sûre près d'un dormant (`close_page` ~l. 831, `on_before_close` ~l. 3675 & 3746) :**
   - Dans `close_page`, choisir le voisin via `next_page_in_session_on_close`.
   - Si le voisin choisi est dans `discarded_pages`, appeler **`activate_page(neighbor)`** (ce qui le réveille proprement) au lieu de simplement poser `active_page_id` sur un ID sans `CefBrowser`.
   - Si le voisin est `None` (dernier onglet de la session courante), créer `DEFAULT_HOME_URL` **dans `closed_session`** (et non dans `"default"` si une autre session était active).
   - Dans `on_before_close`, ne créer `DEFAULT_HOME_URL` de secours que si **`page_order` est totalement vide** (et jamais quand des onglets dormants ou en cours de réveil existent encore).
   - **Cas spécial fermeture d'un onglet déjà en veille :** si `close_page(page_id)` vise un onglet présent dans `discarded_pages` (sans `CefBrowser` vivant), le retirer directement de `discarded_pages`, `page_order`, `page_sessions`, `page_metadata`, émettre `Event::PageClosed`, et ne jamais créer de navigateur.
3. **Plafond `MAX_PAGES` (32) basé sur `page_order.len()` :**
   - Remplacer les vérifications `browsers().len() >= MAX_PAGES` par `total_page_count() >= MAX_PAGES` (où `total_page_count()` lit `state.page_order.len()`) aux 5 endroits identifiés (`host.rs:1296`, `2046`, `2061`, `3378`, `3415`).
4. **Métadonnées non destructives (`emit_page_metadata` ~l. 1746) :**
   - Utiliser `merge_non_empty_url` afin qu'un frame provisoirement vide au réveil n'écrase jamais l'URL sauvegardée de la page.
5. **`Ctrl+Tab` / `Ctrl+1..8` scopé à la session active (`select_chrome_page` ~l. 1303) :**
   - Passer par `page_lifecycle::select_page_in_session`.

---

## 4. Étape 3 — Correctifs Desktop Correspondants (`embed.rs` & `flow_browser.rs`)

1. **`src/sites/flow_browser/embed.rs` :**
   - Sur `Event::PageDiscarded` (~l. 1165) : forcer `page.target_id = None;` (un onglet endormi n'a plus de cible CDP vivante).
   - Sur `Event::Page` (~l. 1225) : ne jamais remplacer `page.url` déjà renseignée par une chaîne vide `""`.
2. **`src/sites/flow_browser.rs` (`persist_pages` ~l. 1905–1945 & `apply_snapshot_io_result` ~l. 1646) :**
   - **Ne plus jamais effacer `browser-tabs.json`** quand une page individuelle dépasse la règle ou quand le compte dépasse 32 :
     - Filtrer les pages valides (`saved_page_url` valide, `url.len() <= MAX_PAGE_URL_BYTES`, tronquer à `MAX_PAGES` en conservant impérativement la page active et en ajustant `active_index`), puis sauvegarder ce sous-ensemble sain ; si 0 page valide, ne pas émettre `queue_snapshot_clear()` (conserver le fichier précédent intact).
   - Dans `apply_snapshot_io_result` : si le snapshot contient des pages dont la session a disparu du catalogue (`!catalog.contains(&page.session_id)`), copier d'abord le fichier original en `browser-tabs.orphans-backup.json` (best-effort) et **écarter uniquement les pages orphelines** (au lieu de tout refuser et bloquer les sauvegardes futures) ; si toutes les pages étaient orphelines, retomber sur `BROWSER_HOME_URL` dans `DEFAULT_SESSION_ID`.

---

## 5. Étape 4 — Tests Unitaires Obligatoires & Rebuild Incrémental CEF

### 5.1 Tests unitaires `browser-runtime` (`page_lifecycle.rs` & `host.rs`)
1. `double_wake_same_page_creates_only_one_browser_and_merges_detach_intent`
2. `wake_then_detach_promotes_intent_without_duplicate_creation`
3. `failed_wake_restores_page_into_discarded_map`
4. `closing_active_tab_next_to_sleeping_neighbor_selects_same_session_neighbor_without_home_fallback`
5. `closing_last_tab_in_session_returns_none_to_reopen_home_in_same_session`
6. `ctrl_tab_cycles_only_within_active_session`
7. `merge_non_empty_url_preserves_existing_url_on_blank_frame`

### 5.2 Tests unitaires Desktop (`embed.rs` & `flow_browser.rs`)
1. `page_discarded_clears_stale_target_id_and_preserves_url`
2. `persist_pages_filters_oversized_or_excess_pages_without_clearing_saved_snapshot`
3. `snapshot_load_prunes_orphan_session_pages_while_keeping_valid_sessions`

### 5.3 Portes de Validation Séquentielles Obligatoires (Code 0)
*(Fermer `track-content-desktop.exe` avant de compiler.)*
1. `cargo test --manifest-path native/track-content-desktop/browser-runtime/Cargo.toml` → **100 % PASS**
2. `cargo clippy --manifest-path native/track-content-desktop/browser-runtime/Cargo.toml --all-targets -- -D warnings` → **0 warning**
3. Rebuild incrémental du runtime CEF 154.0.34 : `node native/track-content-desktop/browser-runtime/build.mjs --incremental` (vérifier `runtime.json` protocole `13` + hashes à jour)
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings` → **0 warning**
5. Tests ciblés Desktop : `flow_browser`, `browser_tabs`, `parity_contract_tests`, `no_unprotected_commands` → **100 % PASS**
6. Mettre à jour `parity_contract_tests.rs` pour inclure `browser-runtime/src/page_lifecycle.rs`.
7. Rédiger `native/track-content-desktop/docs/browser-lazy-startup/LOT-P0-REPORT.md` avec tailles exactes des fichiers, sorties de tests `[observé]` et confirmation de tous les fichiers protégés intacts.
