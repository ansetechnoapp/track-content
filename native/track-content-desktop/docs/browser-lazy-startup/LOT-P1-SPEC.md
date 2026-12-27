# LOT-P1-SPEC — Session par Défaut au Boot, « Toutes les sessions », `browser-tabs.json` v3, Favoris `default` & UX du Rail

- **Date :** 2026-12-27
- **Plan parent :** `native/track-content-desktop/docs/browser-lazy-startup/MASTER-PLAN.md`
- **Prérequis bloquant :** **Lot P0 validé (`LOT-P0-REPORT.md` audité).**
- **Protocole CEF :** reste à **`13`** (modifications Desktop Rust + UI v2 uniquement).
- **Rapport obligatoire :** `native/track-content-desktop/docs/browser-lazy-startup/LOT-P1-REPORT.md`

---

## 0. Objectif & Fichiers Protégés

1. Démarrer l'espace Navigateur directement sur la **dernière session spécifique active** (source de vérité unique : `browser-tabs.json`, repli sur `"default"` / *Personnel* — **0 préférence SQLite doublon**).
2. Rétrograder `Principal · Tous` → **« Toutes les sessions »** en bas de la carte `Sessions`, jamais active par défaut et jamais persistée.
3. Passer `browser-tabs.json` en **`schema_version: 3`** avec `title` (≤ 512 octets UTF-8) + `last_in_session: bool`, copie de secours `browser-tabs.v2.json` à la 1ʳᵉ écriture v3, et anti-usure disque (`>= 30 s` si seul le titre change).
4. Unifier la construction des plans d'onglets dans `page_recovery.rs` (éliminant la perte de titres et le piège `saved_page_url("") -> chrome://bookmarks/`).
5. Corriger l'ouverture des favoris natifs (`chrome://bookmarks/` toujours dans `DEFAULT_SESSION_ID`), passer `DEFAULT_SESSION_SLEEP_SECS` de `30 s` à `180 s`, et ajouter les 3 finitions UX (pré-remplissage du rail dès lecture snapshot, spinner « réveil en cours », infobulle `N · M chargé(s)`).

### Fichiers STRICTEMENT PROTÉGÉS (0 octet modifié)
- `native/track-content-desktop/Cargo.toml`, `Cargo.lock`, `browser-runtime/Cargo.toml`
- `native/track-content-desktop/resources/ui-v2/package.json`, `pnpm-lock.yaml`
- `scripts/bridge-watch.ps1`

---

## 1. Étape 1 — Format `browser-tabs.json` v3 (`src/sites/browser_tabs.rs`)

1. Étendre `PageState` :
   ```rust
   #[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
   #[serde(deny_unknown_fields)]
   pub(super) struct PageState {
       pub url: String,
       pub session_id: String,
       #[serde(default, skip_serializing_if = "String::is_empty")]
       pub title: String,
       #[serde(default, skip_serializing_if = "std::ops::Not::not")]
       pub last_in_session: bool,
   }
   ```
2. **Assainissement des titres (`sanitize_title`) :**
   - Retirer les caractères de contrôle (`c.is_control()`), `trim()`, et tronquer à **512 octets** sur une frontière UTF-8 valide (`floor_char_boundary` ou boucle `is_char_boundary`).
   - **Ne jamais refuser** une sauvegarde à cause d'un titre long ou contenant des caractères spéciaux : toujours normaliser silencieusement.
3. **Relever `MAX_SNAPSHOT_BYTES` :** ajouter ~`36 * 1024` octets pour absorber les titres JSON échappés sur 32 pages.
4. **Rétrocompatibilité stricte & sauvegarde de secours v2 :**
   - `load()` lit `schema_version` `1`, `2` (titres vides, `last_in_session = false`) et `3`.
   - `Snapshot::new(...)` écrit `schema_version: 3`.
   - Dans `save()`, si `path` existe déjà et contient `schema_version: 2`, copier une seule fois (si absent) le fichier existant vers `browser-tabs.v2.json` avant le renommage atomique v3.
5. **Déduplication (`deduplicate_home_pages`) :**
   - Si une page d'accueil dupliquée retirée portait `last_in_session = true`, reporter `last_in_session = true` sur la page conservée de cette session (ainsi qu'un titre non vide si la page gardée n'en a pas).
6. **Comparaison structurelle sans titre (`structural_eq`) :**
   - Ajouter `Snapshot::structural_eq(&self, other: &Self) -> bool` comparant `active_index` et `(url, session_id, last_in_session)` sans `title`.
   - Dans `FlowBrowser::persist_pages()`, écrire immédiatement dès que `!structural_eq`, mais si **seul** `title` a changé, espacer l'écriture d'au moins **`30 s`** (`last_title_snapshot_save_at`).

---

## 2. Étape 2 — Constructeur de Plan Commun (`src/sites/flow_browser/page_recovery.rs`)

1. Créer une fonction unique `build_page_states_from_live(pages: &[PageInfo], active_page_id: Option<PageId>, last_page_by_session: &HashMap<String, PageId>) -> (Vec<PageState>, usize)` :
   - **Garde anti-favoris parasite :** ignorer toute page dont `page.url.trim().is_empty()` avant d'appeler `saved_page_url` (corrige le piège `saved_page_url("") -> chrome://bookmarks/`).
   - Préserve `title` (normalisé) et pose `last_in_session = true` sur la page correspondant à `last_page_by_session.get(&page.session_id)` (ou sur la page active si elle appartient à cette session).
2. Migrer les **6 sites d'appel** pour utiliser ce constructeur commun :
   - `persist_pages` (`flow_browser.rs`)
   - `switch_mode` (`flow_browser.rs`)
   - `apply_extensions_restart` (`flow_browser.rs`)
   - `plan_extensions_restart_pages` (`lifecycle.rs`)
   - `preserve_live_pages_for_relaunch` (`capture_actions.rs`)
   - `cached_page_states` (`page_recovery.rs`)
3. Au chargement du snapshot (`apply_snapshot_io_result` + fin de restauration), réhydrater `last_page_by_session` depuis les pages portant `last_in_session == true` afin que la bascule vers une session non encore visitée rouvre bien son **vrai dernier onglet utilisé**.

---

## 3. Étape 3 — Session par Défaut au Boot, Favoris `default` & Veille `180 s`

1. **Fin de `Principal · Tous` par défaut :**
   - `src/sites/media_helpers.rs` : `browser_principal_view: false` dans `Workspace::default()` (~l. 1054) et dans le fallback non-Windows (~l. 1854).
   - `src/ui_bridge/browser.rs` (~l. 82) : `"principalView": false` dans `initial_snapshot()`.
   - `src/sites/media_helpers.rs` (`SessionDelete` ~l. 1988) : laisser `self.browser_principal_view = false` lorsque la session active est supprimée (le moteur bascule déjà sur `DEFAULT_SESSION_ID` / *Personnel*).
2. **`active_session_id()` cohérent dès le démarrage (`src/sites/flow_browser.rs` ~l. 965) :**
   - Ordre de résolution :
     1. `self.pending_activate_session_id.as_deref()`
     2. `self.active_page_id.and_then(|id| self.page_session_id(id))`
     3. `self.startup_pages.get(self.startup_active_index).map(|p| p.session_id.as_str())`
   - Ne pas écrire `pending_activate_session_id` au démarrage (il bloquerait la veille inter-sessions et survivrait à un échec de démarrage).
3. **Favoris natifs sur `DEFAULT_SESSION_ID` (`src/sites/media_helpers.rs` ~l. 1144 & 2014) :**
   - Remplacer l'ouverture via `open("chrome://bookmarks/")` (qui écrasait la page active de la session en cours) par `open_page_in_session("chrome://bookmarks/", "default", false)` (et activer la session `"default"` / basculer hors vue globale) pour que le gestionnaire natif corresponde toujours aux favoris affichés dans le rail (`Default/Bookmarks`).
4. **Veille inter-sessions à `180 s` (`src/sites/tab_suspender.rs:7`) :**
   - Passer `pub const DEFAULT_SESSION_SLEEP_SECS: u64 = 180;` (en mettant à jour les tests unitaires de `tab_suspender.rs` qui vérifient la constante par défaut).
5. **Pré-remplissage du rail au boot (`src/sites/media_helpers.rs` `browser_snapshot`) :**
   - Quand `self.flow_browser.pages()` est encore vide mais que `startup_pages` est déjà chargé depuis `browser-tabs.json`, exposer ces pages dans `browser_snapshot()["pages"]` avec `discarded: true`, des IDs provisoires négatifs non cliquables (`tabsLocked: true` tant que CEF n'est pas prêt) et le vrai `title` / `url` / `sessionId`, pour un rail rempli immédiatement sans attente perçue.

---

## 4. Étape 4 — Ajustements UI v2 (`browser.svelte.ts`, `navigatorActions.svelte.ts`, `NavigatorSessionsDrawer.svelte`, `NavigatorRail.svelte`, `navigator-workspace.css`)

1. **`browser.svelte.ts` :**
   - `deleteSession` (~l. 310) : basculer `this.markPendingSession('default')` au lieu de `'__principal__'` (supprime le point d'attente bloqué 4 s).
   - Ajouter un suivi léger `wakingPageIds = $state<Set<number>>(new Set())` (ou tableau réactif) : alimenté au clic sur un onglet `page.discarded === true`, nettoyé dès que `snapshot.pages` confirme `discarded === false` ou `activePageId === page.id` (avec timeout de sécurité `8 s`).
2. **`navigatorActions.svelte.ts` :**
   - Distinguer explicitement `principalViewActive === true` (« Toutes les sessions ») de `!sid` pendant le boot (« Ouverture… », sans jamais afficher « Principal · Tous » par erreur).
   - Exposer un helper `sessionTabBreakdown(sessionId: string): { total: number; live: number }` pour l'infobulle discrète (`6 · 1 chargé`).
3. **`NavigatorSessionsDrawer.svelte` :**
   - Déplacer la ligne globale **en bas** de `.zen-tabs-scroll` (après un séparateur fin `.zen-drawer-sep`) et la renommer **« Toutes les sessions »** (`title="Afficher temporairement les onglets de toutes les sessions"`).
   - Enrichir le `title` natif de chaque ligne de session avec le décompte `total · live chargé(s)` (sans encombrer la ligne visuelle de `224 px`).
4. **`NavigatorRail.svelte` & `navigator-workspace.css` :**
   - Quand un onglet est dans `wakingPageIds`, remplacer l'icône `☾` par un micro-indicateur d'attente discret `.zen-tab-waking` (respectant `@media (prefers-reduced-motion: reduce)` et 100 % `tokens.css`).
   - **Réveil strict au clic uniquement** (aucun handler `onmouseenter` / hover ne doit jamais déclencher d'activation).

---

## 5. Étape 5 — Tests Unitaires & Portes de Validation Obligatoires (Code 0)

1. Tests `browser_tabs.rs` : lecture v1 & v2, aller-retour v3 (`title` + `last_in_session`), troncature UTF-8 > 512 o sans erreur, création `browser-tabs.v2.json`, report `last_in_session` dans `deduplicate_home_pages`, `structural_eq`.
2. Tests `flow_browser.rs` / `page_recovery.rs` : titre seul modifié ne déclenche pas d'écriture disque avant `30 s`, URL vide ignorée (jamais `chrome://bookmarks/`), `active_session_id()` retourne la session de `startup_pages[startup_active_index]` au boot, `Workspace::default()` démarre avec `browser_principal_view == false`.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` & `build` → **0 erreur**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings` → **0 warning**.
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- sites ui_bridge::parity_contract_tests --test-threads=1` → **100 % PASS**.
6. Rédiger `native/track-content-desktop/docs/browser-lazy-startup/LOT-P1-REPORT.md`.
