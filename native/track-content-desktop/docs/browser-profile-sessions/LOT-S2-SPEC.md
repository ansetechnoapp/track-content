# LOT-S2-SPEC — Expérience Sessions Façon Sidekick, Maquettes Vérifiées & Veille Mémoire Inter-Sessions

- **Destinataire :** Agent d’implémentation local
- **Date :** 2026-12-26
- **Plan parent :** `native/track-content-desktop/docs/browser-profile-sessions/MASTER-PLAN.md`
- **Prérequis strict :** Lot S1 validé (`LOT-S1-REPORT.md` complet, protocole CEF `13` avec relais `Ctrl+Maj+S` -> `"toggle_sessions"`).
- **Rapport obligatoire en fin de lot :** `native/track-content-desktop/docs/browser-profile-sessions/LOT-S2-REPORT.md`

---

## 0. Règle Design & Fichiers Protégés (`native-ui-ux-motion`)

### Porte Maquette Obligatoire (AVANT toute édition UI Svelte/CSS)
Conformément au skill `native-ui-ux-motion` et au constat de `PROFILE-SESSIONS-EXTENSIONS-LOCAL-CHECK.md` §3 (les anciennes captures `browser-ux-2026-12-26/after/` datent d’avant le Lot C1) :
1. Capturer la **baseline réelle post-S1** dans `design/native-desktop-mockups/browser-sessions-2026-12-27/before/` à `1360×860` et `980×680`, thèmes **Clair** et **Sombre**, en relevant `window.devicePixelRatio`, la taille CSS exacte et le DPI Windows (`96 DPI`).
2. Générer et enregistrer les **maquettes PNG déterministes** dans `design/native-desktop-mockups/browser-sessions-2026-12-27/mockups/` (+ `README.md`) couvrant les 4 états clés en Clair & Sombre :
   - `01-navigation-search` : rail `224 px` avec en-tête de session active, champ `Rechercher un onglet…`, liste d’onglets avec favicons et `+ Nouvel onglet`.
   - `02-sessions-split-bottom` : carte `Sessions` ouverte en **split bas (~45 % du rail)** sous les onglets actifs, affichant pastille colorée, nom, badge chaîne `YT`/`TT` optionnel, compteur d’onglets et actions au survol (`Basculer`, `↗`, `✎`, `🗑`).
   - `03-extensions-drawer` : tiroir `Extensions du profil` (vérification d’intégration harmonieuse avec le pied de rail).
   - `04-rail-compact-48px` : mode replié `48 px` (bouton déplier, onglets, `+`, pastille de session active).
3. **Vérifier chaque maquette contre le code + la baseline** (zéro libellé corrompu, zéro emoji, 100 % couleurs `tokens.css`, gouttière extérieure symétrique `12 px` préservée, boutons visibles ≥ `24×24 px`, aucun débordement sur le viewport CEF) avant de modifier les fichiers Svelte/CSS.

### Fichiers STRICTEMENT PROTÉGÉS
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/browser-runtime/Cargo.toml`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `scripts/bridge-watch.ps1`

---

## 1. Étape 1 — En-tête de Session Active & Recherche d’Onglets (`NavigatorRail.svelte`)

Dans le rail déplié (`224 px`), entre la rangée des 4 accès rapides + bouton Replier/Épingler (`.zen-top-bar`) et la liste scrollable des onglets :

1. **En-tête compact de session active (`.zen-session-header`, hauteur `28 px`) :**
   - Pastille colorée (`--session-color`) + nom de la session active (`sessionSummary.label`, tronqué avec `ellipsis` + `title` complet) + badge compteur discret (`mono`, ex. `3` ou `3/7`).
   - Si la session est reliée à une chaîne dans `workspaceHub` (`cefSessionId === activeSessionId`), afficher un micro-badge discret (`YT` ou `TT`, `title="Chaîne liée : <nom>"`) sans alourdir la ligne.
   - Cliquer sur cet en-tête ouvre/ferme aussi la carte basse `Sessions` (même action que la pastille de pied de rail).
2. **Champ `Rechercher un onglet…` (`.zen-tab-search`, hauteur `28 px`) :**
   - `<input type="search">` compact avec icône loupe et bouton `×` visible dès que la saisie est non vide.
   - Filtre immédiatement `visiblePages` (insensible à la casse) sur `page.title` et `page.url` (domaine + chemin).
   - État vide dédié si aucun onglet ne correspond (`Aucun onglet ne correspond à « … »` + bouton `Effacer`).
   - Touche `Échap` dans le champ vide d’abord la recherche avant de fermer tout tiroir.
   - En mode `48 px` compact, le champ est masqué et le filtre est réinitialisé ou conservé proprement sans bloquer l’accès aux onglets.

---

## 2. Étape 2 — Carte `Sessions` Split Bas (~45 % du Rail, Façon Sidekick)

Faire évoluer `NavigatorRail.svelte` + `NavigatorSessionsDrawer.svelte` + `navigator-workspace.css` afin que l’ouverture de `Sessions` reproduise l’ergonomie fluide de Sidekick **tout en restant strictement dans les `224 px` du rail (0 chevauchement CEF)** :

### 2.1 Disposition & Contrat de Motion (`interface-motion.md`)
- Lorsque `browser.sessionsPanelOpen` est vrai (en vue `tabs` — si l’utilisateur clique `Favoris` ou `Extensions`, ces tiroirs gardent le comportement plein corps habituel et ferment `sessionsPanelOpen`) :
  - **Moitié haute (`flex: 1 1 55%`, `min-height: 120px`) :** les onglets de la session active + `+ Nouvel onglet` restent visibles, scrollables et cliquables.
  - **Moitié basse (`flex: 0 1 45%`, `max-height: 48%`, `min-height: 156px`) :** la carte `Sessions` (`.zen-sessions-split-card`) s’ancre juste au-dessus du pied de rail `.zen-footer-bar`, séparée par `1px solid var(--separator)` et un fond légèrement élevé (`var(--bg-panel)` + `border-radius: var(--radius-sm)`).
- **Contrat de transition :**
  - **Déclencheur :** clic sur la pastille de pied de rail, clic sur l’en-tête de session ou raccourci `Ctrl+Maj+S`.
  - **Propriétés animées :** `opacity` (`0 → 1`) et `transform: translateY(6px) → translateY(0)` uniquement (compositor GPU, **jamais** d’animation sur `width` ni de reflow CEF).
  - **Durée / courbe :** `150 ms var(--ease-smooth)` à l’ouverture, `110 ms ease-in` à la fermeture.
  - **Accessibilité & mouvement réduit :** `@media (prefers-reduced-motion: reduce)` passe la transition à `0 ms` (ouverture/fermeture immédiate).
  - **Interruption & focus :** clics rapides idempotents ; `Échap` ferme la carte et rend le focus au déclencheur de pied de rail ; si `railCollapsed` est vrai lors de `Ctrl+Maj+S`, le rail se déplie et ouvre la carte `Sessions`.

### 2.2 Contenu de chaque ligne de session (`NavigatorSessionsDrawer.svelte`)
- En-tête : `SESSIONS` + bouton `+` (`title="Nouvelle session"`, formulaire inline création) + bouton `×` (`title="Fermer (Échap)"`).
- Ligne `Principal · Tous` conservée en tête (pastille neutre + total des onglets).
- Pour chaque session du catalogue :
  - **Pastille colorée** (`--session-color`, état `pending` pendant la bascule),
  - **Nom de session** (`ellipsis` + `title` complet),
  - **Badge chaîne liée** discret (`YT` / `TT`) si `workspaceHub` lie une chaîne à `session.id`,
  - **Compteur d’onglets** (`mono`, masqué proprement au survol si la place manque afin que les actions restent lisibles à `224 px` avec boutons `≥ 24×24 px`),
  - **Actions au survol / `:focus-within` :**
    1. Clic principal sur la ligne (ou bouton rapide) : **Basculer** immédiatement vers cette session (`browser.selectSession('session', session.id)`),
    2. Bouton **`↗`** (`title="Ouvrir cette session dans une fenêtre détachée"`, `aria-label="Détacher la session {session.name}"`, `disabled={tabsLocked}`) → appelle `browser.detachSession(session.id)` (disponible sur `Personnel` et toutes les sessions custom),
    3. Pour les sessions custom (`session.id !== 'default'`) : `✎` renommer inline + `🗑` supprimer (confirmation 2 clics `Suppr ?`).

---

## 3. Étape 3 — Action Rust `browser.session.detach` & Veille Mémoire Inter-Sessions

### 3.1 Détachement direct d’une session (`↗`)
- Ajouter `BrowserUiCommand::SessionDetach(String)` dans `src/ui_bridge/browser.rs`, la route RPC `"browser.session.detach"` (`{ sessionId }`) dans `src/ui_bridge/handlers/browser_dispatch.rs`, et son traitement dans `src/sites/media_helpers.rs` + `src/sites/flow_browser.rs` :
  - Refuse proprement si `tabs_locked` est actif (capture/import en cours) avec message utilisateur clair.
  - Bascule la session active sur `session_id` (si connue du catalogue).
  - Si la session possède déjà un onglet non détaché (priorité à son dernier onglet actif), appelle `detach_page(page_id)`.
  - Si la session possède déjà un onglet détaché, le réactive/met au premier plan.
  - Si la session n’a aucun onglet ouvert, crée un nouvel onglet dans `session_id` et le détache dans sa fenêtre autonome (idéal pour 2FA / Passkeys / multi-écrans).

### 3.2 Veille mémoire intelligente lors des changements de session (`tab_suspender.rs` + `flow_browser.rs`)
Reproduire l’économie RAM vue à `00:39–00:42` dans la vidéo sans jamais casser une capture, un téléchargement ou une fenêtre détachée :
- Ajouter dans `src/sites/tab_suspender.rs` un paramètre/helper déterministe `select_other_session_pages_to_discard(...)` (délai de grâce par défaut `30 s`, surchargeable par variable d’environnement `TRACK_CONTENT_SESSION_SLEEP_SECS`, `0` = désactivé) :
  - Lorsqu’une session dédiée `active_session_id` est active (hors vue globale `Principal · Tous`), les onglets appartenant aux **autres** sessions qui ne sont ni actifs, ni détachés, ni protégés (`protected_ids` : capture/picker/téléchargement/vérification humaine) et inactifs depuis ≥ `30 s` sont mis en veille (`discard_page`) pour libérer les processus renderer CEF.
  - Les onglets restent intégralement listés dans leur session avec l’icône `☾` ; dès que l’utilisateur rebascule sur cette session et clique un onglet, il se réveille instantanément.
- Ajouter ≥ 4 tests unitaires dans `src/sites/tab_suspender.rs` (veille inter-sessions après délai de grâce, protection des onglets détachés/capture, neutralité en vue `Principal · Tous`, désactivation à `0`).

---

## 4. Étape 4 — Raccourci Clavier `Ctrl+Maj+S` Scopé au Navigateur (`App.svelte`)

- Câbler `Ctrl+Maj+S` côté WebView2 (`resources/ui-v2/src/App.svelte`) **strictement conditionné à `app.isBrowser`** (aucune interférence avec `Ctrl+Shift+S` de `montage_timeline` sous `TIMELINE_SHORTCUT_GUARD`).
- Brancher la réception de l’événement `"toggle_sessions"` relayé par `browser-runtime/src/keyboard_relay.rs` (livré en S1) sur le même handler :
  - Si `!app.isBrowser` → ignorer.
  - Si `browser.snapshot?.railCollapsed` → déplier le rail et ouvrir la carte `Sessions`.
  - Sinon → basculer `browser.sessionsPanelOpen` (et revenir sur `railTab = 'tabs'` si `bookmarks` ou `extensions` était ouvert).
- Afficher le raccourci `Ctrl+Maj+S` dans le `title` de la pastille de session du pied de rail.

---

## 5. Étape 5 — Double Revue Obligatoire & Porte Qualité 6/6

Consigner l’ensemble des preuves dans `native/track-content-desktop/docs/browser-profile-sessions/LOT-S2-REPORT.md` :

1. **Passe 1 — Audit de code :**
   - Vérification du diff Svelte 5, CSS (`100 % tokens.css`, `@media (prefers-reduced-motion: reduce)`), et Rust (`browser_dispatch.rs`, `flow_browser.rs`, `tab_suspender.rs`).
   - Vérification de l’absence de régression sur `Ctrl+Shift+S` dans `montage_timeline` et sur le garde-fou AZERTY/AltGr.
   - Vérification des tailles de fichiers (`0` Rust > `200 Ko`, `0` UI v2 > `45 Ko`) et de la synchro `resources/ui-v2/dist/index.html`.
2. **Passe 2 — Revue visuelle réelle dans WebView2 + CEF (`design/native-desktop-mockups/browser-sessions-2026-12-27/after/`) :**
   - Captures réelles à `1360×860` et `980×680`, thèmes **Clair** et **Sombre** (`96 DPI`, `devicePixelRatio` consigné) pour : Navigation + recherche, Split bas `Sessions` (avec survol / focus), Tiroir `Extensions`, Rail compact `48 px`.
   - Mesures vérifiées : **0 px de débordement**, tous boutons visibles `≥ 24×24 px`, **gouttière extérieure symétrique `12 px` intacte**, **0 flash gris CEF** à l’ouverture/fermeture du split `Sessions` et au changement de session.
   - Test de bout en bout réel : création de session → bascule `Ctrl+Maj+S` → filtrage d’onglet → détachement `↗` → veille inter-sessions + réveil au retour.
3. **Porte finale :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` (0 erreur) & `build`
   - `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` → **PASS (FAIL: 0, WARN: 0)**.
