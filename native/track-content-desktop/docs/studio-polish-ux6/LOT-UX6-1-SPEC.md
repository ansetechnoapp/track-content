# LOT-UX6-1-SPEC — Navigateur CEF façon Zen, Sessions CRUD & Zéro Flash

- **Plan parent :** `native/track-content-desktop/docs/studio-polish-ux6/MASTER-PLAN.md`
- **Mode d'exécution :** **100 % CODE-ONLY — NE LANCE NI `cargo`, NI `pnpm`, NI `Invoke-MaintenanceGate.ps1` à la fin de ce lot.** Enchaîne directement sur `LOT-UX6-2-SPEC.md`.

---

## 0. Problèmes constatés sur la vidéo & objectifs du lot

1. **Flash gris & clignotement à l'ouverture de `SESSION` :** `browser.svelte.ts::overlayOccluding` inclut `sessionMenuOpen`, `openPageMenuId` et `nameEditorOpen`, ce qui masque tout le HWND CEF dès qu'on interagit avec le rail gauche.
2. **Sessions incomplètes et peu fiables :** pas de suppression ni renommage dans l'UI (clic droit ouvre le menu natif Chromium `Back / Print / Inspect`), création autorisant `"Nouvelle session"` par défaut sans bascule immédiate sur la session créée (`test2`), bascule lente/ignorée avec désynchronisation nom-page et mismatch `session.json` (protocole 9 vs 10).
3. **Bouton `Favoris` cassé :** appelle `resetPhaseTimer()` + `browser.nav { action: 'open_bookmarks' }`, fige sur `Préparation...` puis revient sur Google sans rien ouvrir.
4. **Démarrage bruité :** double sidebar furtive (Track Content + Navigateur) pendant ~6 s et 5 onglets `Google` dupliqués.
5. **Ergonomie & direction visuelle façon Zen pensée montage vidéo :** trop de barres empilées et 5 boutons blancs sans hiérarchie (`Détacher`, `Sélectionner les médias`, `Importer les médias`, `Favoris`, `Revenir à l'écran précédent`).

---

## 1. Inventaire exact des fichiers

### Nouveaux fichiers à créer (respect du budget < 45 Ko)
1. `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorRail.svelte` *(rail latéral façon Zen : mode étendu 224 px et mode icônes compact 48 px, Essentiels, onglets 1 ligne, onglet Favoris intégré, sélecteur sessions 1-clic codé par couleur avec CRUD inline)*
2. `native/track-content-desktop/resources/ui-v2/src/styles/navigator-workspace.css` *(styles dédiés 100 % `tokens.css`, clair & sombre, zéro couleur hex en dur)*

### Fichiers existants à modifier
1. `native/track-content-desktop/src/sites/browser_sessions.rs` *(ajouter `Catalog::delete(&mut self, id: &str)` + tests unitaires)*
2. `native/track-content-desktop/src/ui_bridge/browser.rs` *(ajouter `BrowserUiCommand::SessionDelete(String)` + champ `bookmarks.items` dans `initial_snapshot()`)*
3. `native/track-content-desktop/src/ui_bridge/handlers/browser_dispatch.rs` *(router `"browser.session.delete"` ; rejeter un nom vide dans `"browser.session.create"` au lieu de forcer `"Nouvelle session"`)*
4. `native/track-content-desktop/src/sites.rs` & sous-modules `src/sites/flow_browser/` *(exécuter `SessionDelete`, activer immédiatement la session nouvellement créée sur `SessionCreate`, dédupliquer les onglets `Google` vides au restore, lire les favoris en lecture seule pour `snapshot.bookmarks.items`, et migrer proprement un `session.json` obsolète `protocol_version < PROTOCOL_VERSION` vers `PROTOCOL_VERSION` au démarrage/reconnexion)*
5. `native/track-content-desktop/src/ui_v2/mod.rs` *(router `BrowserUiCommand::SessionDelete` vers `sites` si le dispatch passe par `ui_v2/mod.rs`)*
6. `native/track-content-desktop/src/agent_registry/tests.rs` ou `src/agent_registry/` *(couvrir `"browser.session.delete"` conformément au contrat `agent_full_coverage_contract`)*
7. `native/track-content-desktop/resources/ui-v2/src/lib/types.ts` *(ajouter `items?: Array<{ id: string; title: string; url: string; folder?: string }>` sur `BrowserSnapshot['bookmarks']`)*
8. `native/track-content-desktop/resources/ui-v2/src/lib/browser.svelte.ts` *(retirer `sessionMenuOpen`, `openPageMenuId`, `nameEditorOpen` de `overlayOccluding` ; ajouter `railTab`, `pendingSessionId`, `createSession`, `renameSession`, `deleteSession`, `openUrlInActiveSession`)*
9. `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` *(alléger sous 22 Ko en montant `<NavigatorRail />` + nouvelle barre Studio-Web 1 ligne en 2 états)*
10. `native/track-content-desktop/resources/ui-v2/src/lib/state/shellActions.ts` ou `src/App.svelte` *(replier immédiatement la sidebar Track Content dès que `app.screen === 'browser'` pour supprimer la double sidebar furtive)*

*(NE PAS modifier `Cargo.toml`, `browser-runtime/**` ni `scripts/bridge-watch.ps1`.)*

---

## 2. Spécification Backend Rust (Sessions, Favoris, Protocole & Restore)

### 2.1 `Catalog::delete` (`src/sites/browser_sessions.rs`)
- Ajouter :
  ```rust
  pub fn delete(&mut self, id: &str) -> Result<(), String> {
      if id == DEFAULT_SESSION_ID {
          return Err("La session principale par défaut ne peut pas être supprimée.".into());
      }
      let before = self.sessions.len();
      self.sessions.retain(|session| session.id != id);
      if self.sessions.len() == before {
          return Err("Session navigateur inconnue.".into());
      }
      Ok(())
  }
  ```
- Ajouter 2 tests unitaires dans `browser_sessions.rs` (ou `sites/tests.rs`) :
  - suppression d'une session personnalisée réussit et `catalog.validate()` reste `Ok(())`,
  - suppression de `DEFAULT_SESSION_ID` échoue proprement.

### 2.2 Activation immédiate sur `SessionCreate` & Nettoyage sur `SessionDelete` (`src/sites.rs` / `flow_browser`)
- **`SessionCreate(name)` :**
  1. Valider et trim le nom via `Catalog::create(&name)` (si vide/invalide, exposer l'erreur dans `footerErrors` sans créer de session `"Nouvelle session"`).
  2. Sauvegarder via `save_if_current`.
  3. **Bascule immédiate :** définir `principal_view = false`, `active_session_id = Some(created.id.clone())`, enregistrer le contexte session auprès de CEF et ouvrir/activer un onglet propre dans cette session (sans rester coincé sur l'ancienne session).
  4. Pousser immédiatement `browser.state.updated`.
- **`SessionDelete(session_id)` :**
  1. Valider et supprimer via `Catalog::delete(&session_id)` + `save_if_current`.
  2. Fermer les pages ouvertes appartenant à `session_id`.
  3. Si `active_session_id.as_deref() == Some(session_id.as_str())`, basculer sur `principal` (`principal_view = true`, `active_session_id = Some(DEFAULT_SESSION_ID.to_owned())`).
  4. Pousser immédiatement `browser.state.updated`.
- **`SessionRename(session_id, name)` :** vérifier que le handler existant persiste via `save_if_current` et pousse `browser.state.updated`.

### 2.3 Déduplication au démarrage & alignement `session.json` protocole 10
- Lors du restore d'onglets au démarrage (`browser_tabs.rs` / `flow_browser`), dédupliquer les onglets d'accueil vierges identiques (`https://www.google.com/` ou `about:blank`) dans une même session afin de ne jamais restaurer 5 onglets `Google` identiques (garder au plus 1 onglet d'accueil par session).
- Dans la gestion de `session.json` (`src/sites/flow_browser/embed.rs` / `profile_recovery.rs` / `src/browser_cdp.rs`) : lorsqu'un `session.json` persistant d'une ancienne exécution porte un `protocol_version != PROTOCOL_VERSION` et qu'aucun processus CEF vivant ne possède ce PID, le purger/réécrire proprement avec l'identité courante (`PROTOCOL_VERSION = 10`) au lieu de maintenir `runtime_protocol_mismatch` ou de faire tourner `Préparation de la vue du navigateur...` en boucle.

### 2.4 Lecture non-bloquante des favoris pour l'onglet rail (`snapshot.bookmarks.items`)
- Lire en lecture seule le fichier Chromium `Bookmarks` (JSON) du profil actif (avec fallback sûr `[]` si absent/verrouillé, plafond 128 entrées) et exposer les entrées `{ id, title, url, folder }` dans `snapshot.bookmarks.items`.
- Conserver `browser.nav { action: 'navigate', url }` pour ouvrir un favori dans l'onglet actif (ou créer un onglet si aucun) sans jamais passer par `open_bookmarks` qui masque CEF.

---

## 3. Spécification UI v2 (Rail façon Zen + Barre Studio-Web 2 états + Zéro Flash)

### 3.1 Fin définitive du flash gris (`src/lib/browser.svelte.ts`)
- Modifier `get overlayOccluding()` :
  ```ts
  get overlayOccluding(): boolean {
    return this.dockOverlayOpen || this.mediaGalleryModal !== null;
  }
  ```
  *(Retrait strict de `this.sessionMenuOpen`, `this.openPageMenuId !== null`, `this.nameEditorOpen` — tous ces contrôles vivent désormais strictement à l'intérieur du rail gauche sans jamais empiéter sur `.browser-viewport-slot`.)*
- Ajouter dans `BrowserStore` :
  - `railTab = $state<'tabs' | 'bookmarks'>('tabs');`
  - `pendingSessionId = $state<string | null>(null);` (mis à jour de façon optimiste au clic sur une session, remis à `null` dès que `snapshot.activeSessionId` confirme la bascule ou au bout de 4 s)
  - `createSession(name: string)`, `renameSession(sessionId: string, name: string)`, `deleteSession(sessionId: string)`, `openUrl(url: string)` (qui ouvre dans un nouvel onglet ou navigue dans la session active).

### 3.2 Rail latéral façon Zen (`NavigatorRail.svelte` + `navigator-workspace.css`)
- **Blocage menu natif Chromium :** `oncontextmenu={(e) => e.preventDefault()}` sur `<aside class="navigator-rail">`.
- **Deux largeurs fluides :**
  - Étendu : `224px` (`!browser.snapshot?.railCollapsed`).
  - **Compact icônes (`48px`)** quand `railCollapsed === true` (au lieu de faire disparaître tout le rail dans un mini bouton `›` : on garde les 4 icônes Essentiels, les initiales/favicons d'onglets, les pastilles de sessions colorées et le bouton `›` d'expansion).
- **Structure du rail de haut en bas (sans grosse carte titre redondante `Navigateur · Web et sessions`) :**
  1. **Accès rapides (Essentiels — grille 4 tuiles compactes)** :
     - `Flow` (`https://flow.google.com/`), `Wikimedia` (`https://commons.wikimedia.org/`), `Pixabay` (`https://pixabay.com/fr/`), `YouTube` (`https://www.youtube.com/`).
     - Clic : ouvre l'URL dans la session active (ou focus l'onglet existant sur le même domaine).
  2. **Contrôle segmenté `Onglets (NN)` | `Favoris`** :
     - **Onglet `Onglets` :** liste d'onglets sur **1 seule ligne** (`32px`, pastille initiale/domaine + titre court, indicateur discret `☾` si `page.discarded`). Les boutons `…` et `×` apparaissent **au survol** (ou si le menu inline est ouvert). Cliquer sur `…` déplie un **tiroir accordéon inline sous la ligne de l'onglet** (strictement dans les 224 px du rail !) proposant :
       - `Mettre en veille` (si non actif & non discarded),
       - `Détacher (fenêtre 2FA)` / `Ré-ancrer` (`browser.detachPage` / `reattachPage`),
       - `Ouvrir dans <Session>` pour chaque session.
     - **Onglet `Favoris` :** affiche directement `browser.snapshot?.bookmarks.items` (filtre rapide + clic ouvre l'URL dans la session active), avec bouton `Actualiser` si vide/erreur — **zéro masquage CEF**.
  3. **Pied de rail ancré — Sessions 1-clic façon Zen (`SESSIONS` + bouton `+`) :**
     - Liste compacte toujours visible (ou repliable inline dans le rail, jamais en dropdown flottant au-dessus de CEF) :
       - `Principal · Tous` (pastille neutre),
       - Chaque session (`Personnel`, `Recherche B-roll`, …) avec sa **pastille colorée déterministe** dérivée des tokens CSS (`--accent`, `--success`, `--warning`, `--purple`, etc.).
       - Au survol de toute session non-`default` : boutons compacts `✎` (passe la ligne en `<input>` de renommage inline + `Entrée`/`✓`/`×`) et `🗑` (confirmation inline 2-clics `Suppr ?` puis `browser.deleteSession(session.id)`).
       - Clic sur `+` : affiche une ligne de création inline (`placeholder="Nom de session…"`, bouton `Créer` désactivé si `trim().length === 0`, touche `Entrée` valide et bascule immédiatement sur la session).

### 3.3 Barre Studio-Web minimaliste 1 ligne en 2 états (`NavigatorWorkspace.svelte`)
- Hauteur compacte `38px`, **suppression des doublons** (`PROJET CIBLE` déjà dans Titlebar, `Revenir à l'écran précédent` déjà dans `Tabstrip`, bouton `Favoris` déplacé dans le rail).
- **Zone gauche :** pilule discrète `Médias` (avec badge compteur du projet actif s'il est chargé) ouvrant `browser.mediaGalleryModal` (ou sélecteur projet si aucun projet actif).
- **Zone droite — 2 états contextuels clairs :**
  - **État 1 (Navigation normale — `!picking && selectedCount === 0 && !pendingImport`) :**
    - Si `activePage?.detached` : bouton accentué `Ré-ancrer`.
    - Sinon si `activePage?.url` contient un domaine d'authentification (`accounts.google.com`, `/signin`, `/login`, `/oauth`) : bouton discret `Détacher (2FA)`.
    - Action principale unique : **`Capturer des médias`** (`browser.media.toggle_picker`).
  - **État 2 (Capture active ou médias sélectionnés — `picking || selectedCount > 0 || pendingImport`) :**
    - Pilule cyan active `Capture · {selectedCount} sélectionné(s)`.
    - Bouton primaire accentué **`Importer ({selectedCount})`** (ou `Reprendre l'import` si `pendingImport`) — **invisible quand `selectedCount === 0 && !pendingImport`**.
    - Bouton compact `×` pour quitter/mettre en pause le mode capture.
- Conserver les bannières transitoires `downloadRetryAvailable`, `pendingImport` et `importReport` en format fin (1 ligne) avec lien `Ouvrir dans Visuels` (`app.openStudioView('script_visuals')`).

### 3.4 Zéro double sidebar au démarrage
- Dans `shellActions.ts` / `App.svelte` : lors de l'appel `openScreen('browser')`, fermer immédiatement `sidebarOpen` / `sidebarHoverOpen` de façon synchrone avant le rendu de `NavigatorWorkspace`, afin que la sidebar Track Content ne reste jamais collée 6 secondes à côté du rail Navigateur.

---

## 4. Clôture Code-Only du Lot 1
Ne lance aucune commande `cargo` ou `pnpm`. Vérifie mentalement les imports, types TypeScript, tokens CSS et tailles de fichiers, puis passe immédiatement à `LOT-UX6-2-SPEC.md`.
