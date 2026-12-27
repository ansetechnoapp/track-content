# Brief d'Architecture Cloud -> Agent Local — Session par Défaut au Démarrage & Chargement Paresseux des Onglets en Veille

- **Date :** 2026-12-27
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `2261c74c` + bundle `tc_v1.207.0_auto_extensions_and_clean_rail.zip` (`SUCCES`, UI v2 + Cargo clippy/test verts)
- **Mode demandé à l'agent local :** **LECTURE SEULE + AVIS CRITIQUE INDÉPENDANT** (aucune modification de code source, aucun build `pnpm`/`cargo`, aucun test exécuté, aucun commit Git — seul fichier à créer : `native/track-content-desktop/docs/architecture-review/BROWSER-LAZY-STARTUP-LOCAL-OPINION.md`).

---

## 0. Objectif de cette consultation

Après le déploiement réussi des Lots S1/S2 et de l'automatisation des extensions (`tc_v1.207.0`), l'utilisateur a testé l'ouverture du Navigateur intégré en vidéo réelle (`2026-12-27 11:46`) et a pointé **le dernier gros défaut d'ergonomie et de performance** :

1. **Démarrage sur `Principal · Tous` au lieu de la dernière session spécifique :**
   - `Principal · Tous` n'est pas une vraie session, mais un filtre agrégateur qui expose en même temps tous les onglets dispersés dans toutes les sessions (`4` dans *Personnel* + `2` dans *Recherche* + `1` dans *Nouvelle session* = 7 onglets mélangés dans la capture, mêlant deux comptes YouTube distincts).
   - L'utilisateur souhaite qu'à l'ouverture de l'espace Navigateur, on retrouve **la dernière session spécifique utilisée avant fermeture** (jamais `Principal · Tous` par défaut).
2. **Chargement simultané de tous les onglets au démarrage :**
   - Aujourd'hui, la restauration ouvre et charge **tous** les onglets sauvegardés de toutes les sessions en même temps (~15 s de chargement sur 7 onglets ; avec 20+ onglets, cela saturerait le démarrage, le CPU et la RAM).
   - L'utilisateur souhaite qu'au démarrage (sur la dernière session spécifique active), **seule la 1re page / la page active soit chargée**, et que **toutes les autres pages restent en veille (`☾`)** jusqu'à ce qu'il clique dessus.

Avant toute implémentation, l'utilisateur demande **ton avis indépendant, franc et ancré dans le code réel** (Desktop Rust + `browser-runtime` CEF + UI v2). Tu as le droit — et le devoir — de **contredire le Cloud**, de signaler les angles morts, ou de proposer une architecture meilleure/plus propre (y compris si une solution côté `browser-runtime` CEF natif est nettement supérieure à une gestion pure Desktop Rust, ou inversement).

---

## 1. État vérifié dans le code source (pré-audit Cloud)

| Fichier | Constat exact vérifié |
| :--- | :--- |
| `native/track-content-desktop/src/sites/media_helpers.rs` | `Workspace::default()` initialise `browser_principal_view: true` (l. 1054). `SessionDelete` remet aussi `browser_principal_view = true` quand la session supprimée était active (l. 1988). `sleep_other_sessions_if_needed(self.browser_principal_view)` (l. 1478) est **désactivé** tant que `browser_principal_view == true`. |
| `native/track-content-desktop/src/sites/rail_preference.rs` | Modèle déjà éprouvé de préférence UI persistée en SQLite (`browser_workspace_rail_collapsed`), chargée au boot via `sites_workspace.restore_rail_preference()` dans `src/ui_v2/mod.rs:248`. |
| `native/track-content-desktop/src/sites/browser_tabs.rs` | `Snapshot` (`schema_version: 2`, `#[serde(deny_unknown_fields)]`) sauvegarde `pages: Vec<PageState>` + `active_index: usize`, où `PageState` ne contient que `{ url, session_id }` (sans `title`). Rétrocompatibilité v1 -> v2 présente dans `load()`. |
| `native/track-content-desktop/src/sites/flow_browser.rs` | `apply_snapshot_io_result` charge `startup_pages` et `startup_active_index` depuis `browser-tabs.json`. `persist_pages()` réécrit `browser-tabs.json` uniquement à partir de `self.pages` (pages vivantes/connues du composant CEF). `last_page_by_session: HashMap<String, PageId>` est uniquement en mémoire (vide au démarrage). |
| `native/track-content-desktop/src/sites/flow_browser/embed.rs` | Lors du 1er `Event::Created`, `Component::poll()` envoie `Command::BeginRestore { active_index, page_count }` suivi d'une boucle `Command::RestorePage { url, session_id, restore_index }` pour les `N - 1` autres pages (l. 1084–1100). |
| `native/track-content-desktop/browser-runtime/src/host.rs` | `Command::RestorePage` (l. 2014) appelle immédiatement `create_browser(url, session_id, Some(*restore_index))` -> crée et charge **tous** les `CefBrowser` simultanément. Par ailleurs, `host.rs` possède déjà un mécanisme natif complet de mise en veille `discard_page(page_id)` (l. 696, `Command::DiscardPage`, `Event::PageDiscarded`, `state.discarded_pages`) qui détruit le `CefBrowser` tout en conservant `page_id`, `page_order`, `page_sessions`, `page_metadata (title, url)` et réveille l'onglet à `activate_page(page_id)`. |
| `native/track-content-desktop/src/sites/flow_browser/page_recovery.rs` | Gère `open_page_in_session`, `kept_page_ids`, `append_waiting_pages`, `cached_page_states`, `reopen_cached_pages` / `reopen_cached_page_in_session` (18,1 Ko, 457 lignes). |
| `native/track-content-desktop/resources/ui-v2/src/lib/navigatorActions.svelte.ts` | `visiblePages` filtre `allPages` sur `activeSessionId` dès que `principalViewActive === false`, et `effectiveSessionKey` bascule sur `'__principal__'` si `principalViewActive || !sid`. |
| `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorSessionsDrawer.svelte` | Propose `Principal · Tous` en 1re ligne + chaque session isolée (switch, `↗` détacher, renommer, supprimer). |

---

## 2. Point de vue & Proposition Cloud (soumis à ta contre-analyse)

Le Cloud valide pleinement l'analyse de l'utilisateur et propose les **5 axes suivants** :

### Axe 1 — Démarrer sur la dernière session spécifique active (fin de `Principal · Tous` par défaut)
- Remplacer `browser_principal_view: true` au boot par `false`.
- Restaurer automatiquement la **dernière session spécifique active** :
  - soit directement déduite de `pages[active_index].session_id` dans `browser-tabs.json` (avec repli sur `"default"` / *Personnel* si absente ou supprimée),
  - soit doublée d'une préférence SQLite (`browser_workspace_last_session_id` sur le modèle de `rail_preference.rs`) pour survivre même si `restore_tabs_enabled` est faux ou si le snapshot est vide.
- Lors d'un `SessionDelete` de la session active, basculer sur `"default"` (*Personnel*) plutôt que sur `Principal · Tous`.
- **Point à arbitrer :** garder `Principal · Tous` comme option manuelle explicite dans la carte **Sessions** (utile pour rechercher un onglet across sessions) OU la supprimer / la transformer en simple option de recherche globale ?

### Axe 2 — Sauvegarder le `title` des onglets dans `browser-tabs.json`
- Ajouter `title` à `PageState` dans `browser_tabs.rs` (avec borne de taille ex. `<= 512` octets et rétrocompatibilité stricte avec les fichiers v1/v2 existants sur disque) pour qu'un onglet restauré en veille (`☾`) affiche immédiatement son vrai titre lisible dans le rail avant même d'être chargé.

### Axe 3 — Démarrage paresseux : 1 seul onglet actif chargé + les `N-1` autres en veille (`☾`)
- Au lancement du Navigateur (et lors des redémarrages CEF pour bascule de mode capture ou synchronisation automatique d'extensions), **seul l'onglet actif de la session courante est chargé dans Chromium**.
- Tous les autres onglets (les autres onglets de la session active **et** tous les onglets des autres sessions) apparaissent immédiatement dans le rail avec le marqueur **`☾` (en veille)** et consomment **0 processus Chromium / 0 réseau**.
- **Arbitrage d'architecture central (Option A vs Option B) :**
  - **Option A — 100 % Desktop Rust (0 changement `browser-runtime`, protocole CEF v13 inchangé) :**
    - `FlowBrowser` ne démarre CEF qu'avec `1` page (l'onglet actif, plus de `BeginRestore` / `RestorePage` en rafale) et conserve les `N-1` autres pages dans une liste locale `dormant_pages` exposée dans `browser_snapshot()` avec `discarded: true` et des IDs virtuels (ex. négatifs) ; au clic (`activate_page`) ou bascule de session (`switch_browser_session`), `FlowBrowser` appelle `open_url_in_session` et remplace l'entrée dormante à sa position d'origine.
    - *Avantage :* livrable en 1 bundle Auto-Bridge sans recompiler `browser-runtime`.
    - *Risques à évaluer :* gestion d'IDs virtuels vs CEF (`PageId`), réordonnancement exact lors du réveil, interaction avec `Ctrl+Tab` / raccourcis natifs Chromium, `kept_page_ids()`, `detach_page`, `tab_suspender` et tests `flow_browser` / `page_recovery`.
  - **Option B — Veille native dans `browser-runtime/src/host.rs` (réutilisation de `state.discarded_pages`) :**
    - `Command::RestorePage` (ou un champ `discarded: bool` + `title: Option<String>`, ou comportement par défaut de `RestorePage` dans `host.rs`) enregistre directement la page restaurée dans `state.page_order`, `state.page_sessions`, `state.page_metadata` et `state.discarded_pages`, puis émet `Event::PageDiscarded` **sans jamais appeler `create_browser(...)`** tant que `activate_page(page_id)` n'est pas déclenché.
    - *Avantage :* 1 seul modèle d'IDs canonique dans CEF (`page_order`, `discarded_pages`, `activate_page`, `close_page`, `detach_page`, `Ctrl+Tab`, `browser_agent_cli`, `persist_pages` marchent nativement sans aucune couche d'IDs virtuels !).
    - *Coût :* nécessite une recompilation incrémentale de `browser-runtime` (~1 min via `build.mjs --incremental`) et éventuellement un passage protocole `13 -> 14` si `Command::RestorePage` change de schéma (ou 0 changement de protocole si `RestorePage` restaure toujours en veille sauf l'onglet actif initial déjà lancé par `config.url` !).

### Axe 4 — Réveil à la demande, fermeture sans réveil & préservation de l'ordre
- **Clic sur un onglet `☾` :** réveille uniquement cet onglet et l'active ; les autres restent en veille.
- **Bascule vers une autre session :** réveille uniquement le dernier onglet actif (ou dernier onglet) de cette session cible, en laissant ses autres onglets en veille.
- **Fermeture (`×`) d'un onglet `☾` :** le supprime directement sans jamais le charger.
- **Suppression de session :** purge ses onglets vivants et en veille.
- **Sauvegarde continue (`browser-tabs.json`) :** sauvegarde tous les onglets (vivants + encore en veille) dans leur ordre exact + `active_index` pour ne jamais perdre les onglets non visités entre deux redémarrages.

### Axe 5 — Cohérence avec `tab_suspender.rs` et la veille inter-sessions
- Maintenant que le Navigateur démarre directement sur une session dédiée (`browser_principal_view == false`), `sleep_other_sessions_if_needed()` devient actif dès le démarrage (protégeant automatiquement la RAM dès qu'on quitte une session pour une autre après 30 s).

---

## 3. Les 7 Questions Précises pour ton Avis Local

Inspecte les fichiers réels (`src/sites/browser_tabs.rs`, `src/sites/flow_browser.rs`, `src/sites/flow_browser/{embed,lifecycle,page_recovery,session_worker}.rs`, `src/sites/media_helpers.rs`, `src/sites/rail_preference.rs`, `src/sites/tab_suspender.rs`, `src/browser_agent_cli.rs`, `browser-runtime/src/{host,protocol,native_commands}.rs`, `resources/ui-v2/src/lib/navigatorActions.svelte.ts`, `NavigatorSessionsDrawer.svelte`, `NavigatorRail.svelte`) en **lecture seule stricte**, puis réponds franchement à ces 7 points :

1. **Verdict global & angles morts :**
   - Es-tu d'accord avec le diagnostic et la proposition ? Quels angles morts, subtilités ou régressions potentielles le Cloud a-t-il ratés ?
2. **Option A (Desktop Rust pur, IDs virtuels) vs Option B (Veille native dans `browser-runtime/src/host.rs`) :**
   - Inspecte concrètement `host.rs` (`discard_page`, `activate_page`, `Command::RestorePage`, `on_after_created`, `config.startup_restore`, `page_order`, `discarded_pages`, `close_page`, `set_page_detached`).
   - Laquelle des deux options est techniquement la plus propre, la moins fragile et la plus durable ?
   - En Option B : remarque qu'au démarrage, `config.url` + `config.session_id` lancent déjà l'onglet 0 — si on place l'onglet **actif** en position d'ouverture (ou si `host.rs` crée les pages `RestorePage` directement en état `discarded` avec un `page_id` synthétique positif unique), peut-on faire l'Option B proprement avec ou sans incrément de protocole `13 -> 14` ? Et quels pièges `host.rs` comporte-t-il (ex. `window_created`, `RestoreComplete`, `last_created_active`, `PageDiscarded` sans `title` tant que `RestorePage` ne transporte pas le titre, `Ctrl+Tab` sur onglets en veille) ?
3. **`Principal · Tous` et persistance de la session par défaut :**
   - Faut-il conserver `Principal · Tous` en option manuelle dans la carte `Sessions`, ou la retirer complètement ?
   - Quelle source de vérité recommandes-tu pour la dernière session active au démarrage (`browser-tabs.json` seul vs SQLite `rail_preference.rs` étendu vs les deux) ? Que faire dans `media_helpers.rs:1988` (suppression de session) et au tout premier démarrage sans snapshot ?
4. **Format `browser-tabs.json` (`title`, `last_page_by_session`, `schema_version`) :**
   - Comment ajouter `title` proprement sans casser les tests existants ni un downgrade éventuel ?
   - Faut-il aussi persister le dernier onglet actif par session (pour éviter de réveiller un autre onglet que celui attendu quand on bascule vers une session non visitée depuis le redémarrage), ou le dernier onglet de la session dans l'ordre suffit-il ?
5. **Interactions sensibles à vérifier dans le code :**
   - Quels impacts concrets sur :
     - les agents IA (`BrowserNavigateInSession`, `BrowserControl`, `targets_in_session` dans `src/browser_agent_cli.rs`, `kept_page_ids`) ;
     - la capture média (`switch_mode`, `resume_picker_after_mode_switch`) ;
     - la synchronisation auto d'extensions (`maybe_auto_restart_extensions_for_session`) ;
     - le démarrage en arrière-plan (`request_background_start`) et `CefIdleReaper` (`sleep_idle_browser`) ;
     - le détachement de fenêtre 2FA (`detach_browser_session`, `detach_page` sur un onglet en veille) ;
     - les favoris natifs (`chrome://bookmarks/` sur `DEFAULT_SESSION_ID`) ?
6. **Meilleures améliorations complémentaires :**
   - Y a-t-il des améliorations UX ou performance simples qui complètent naturellement ce chantier (ex. indicateur visuel de veille dans le rail / nombre d'onglets chargés vs en veille, réveil au survol vs au clic strict, protection de la position d'ordre lors du réveil, protection contre la perte de titre d'un onglet qui n'a jamais été réveillé) ?
7. **Plan d'implémentation recommandé & tableau décisionnel :**
   - Propose le découpage exact recommandé (fichiers à modifier, tailles sous budgets, protocole CEF éventuel, tests unitaires à ajouter/adapter, et verdict tranché par brique : *Feu vert / À ajuster / À reporter / À rejeter*).

---

## 4. Contrat de Rapport de Retour (pour lecture via Auto-Bridge v3)

Écris ton avis dans :
`native/track-content-desktop/docs/architecture-review/BROWSER-LAZY-STARTUP-LOCAL-OPINION.md`

Contraintes de format :
- **Taille cible :** entre **6 Ko et 18 Ko** (dense, concret, zéro remplissage).
- **Preuves factuelles obligatoires :** cite les fichiers, fonctions, structs, champs et lignes exacts vérifiés dans le dépôt (avec marqueurs `[observé]` / `[lu]`).
- **Structure attendue :**
  1. `## 0. Verdict global franc (Accord / Désaccord avec le Cloud)`
  2. `## 1. Option A (Desktop pur) vs Option B (Veille native CEF host.rs) — Arbitrage technique`
  3. `## 2. Session par défaut & avenir de Principal · Tous`
  4. `## 3. Format browser-tabs.json (titres, rétrocompatibilité, ordre)`
  5. `## 4. Audit des interactions sensibles (agents, capture, extensions, 2FA, background/idle)`
  6. `## 5. Meilleures améliorations complémentaires`
  7. `## 6. Plan d'implémentation recommandé & tableau décisionnel`
- **Interdictions strictes :** ne modifie aucun fichier de code source, ne touche à aucun fichier protégé, ne lance aucun `pnpm`/`cargo` build ou test, et ne fais aucun `git commit`.
