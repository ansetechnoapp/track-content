# Plan Directeur — Refonte Complète du Navigateur Intégré (Lots B0 → B4)

- **Date :** 2026-12-26
- **Décision utilisateur :** **Option 1 validée** (ordre strict `B0 → B1 → B2 → B3`, puis `B4` optionnel après prototype).
- **Sources consolidées :**
  - Brief Cloud : `native/track-content-desktop/docs/architecture-review/BROWSER-UX-CLOUD-BRIEF.md`
  - Avis critique Local : `native/track-content-desktop/docs/architecture-review/BROWSER-UX-LOCAL-OPINION.md`
- **Socle de départ :** `main` @ `9a5763b2` + retrait conditionnel du `Tabstrip` sur l'écran Navigateur (`Tabstrip.svelte` `{#if !hidden}` avec `app.isStudio || app.isBrowser`, déjà compilé dans `resources/ui-v2/dist/`).

---

## 1. Principes d'Architecture Verrouillés (Accord Cloud + Local)

1. **Plomberie fonctionnelle avant mise en avant visuelle (Lot B1 avant Lot B2) :**
   - On ne promeut dans `Titlebar` aucune commande cassée ou factice.
   - `Capturer des médias`, `Importer (N)` (+ `Vérifier` / `Dossier` / `Libérer` / `RetryFailures`) et `Médias N` sont rebranchés, testés et sans silence (`_ => {}` et `let _ =` supprimés) avant d'être déplacés dans la barre de titre.
2. **Maquette vérifiée obligatoire avant toute écriture UI (Lot B0) :**
   - Respect strict du skill `native-ui-ux-motion` : captures réelles baseline (`1360×860` et `980×680`, thèmes Clair & Sombre), maquettes générées et revues contre le code + les captures avant de toucher l'UI du Lot B2.
3. **Ergonomie cible inspirée des références (Lot B2) :**
   - **Barre de titre (`40 px`) :** suppression de `navigator-toolbar` (`38 px`, soit **+70 px** gagnés au total avec le retrait du `Tabstrip`), centre `.tb-center` ramené à `96 px` sur l'écran Navigateur (`~558 px` libres à `1360 px`, `~404 px` à `980 px`), composant partagé unique `NavigatorActions.svelte` (variantes `titlebar` et `dock`) + store dérivé `navigatorActions.svelte.ts`. En capture sous `1020 px`, pilule compactée à `● N`. Mode `dock` dans `WorkPanel` conserve sa barre de `38 px`.
   - **Rail gauche (`224 px` / `48 px`) :**
     - Suppression de `transition: width 160ms` (zéro rafale de reflows CEF) + déduplication `syncViewport` à 1 envoi par frame si changement réel.
     - Persistance SQLite de l'état replié du rail.
     - Haut du rail : 4 raccourcis compacts (`28–30 px`, SVG existants) + bouton **Replier / Déplier** en haut à droite.
     - Corps : liste d'onglets `32 px` (`×` au survol et focus clavier) + bouton **`+ Nouvel onglet`** juste après le dernier onglet.
     - Pied de rail sur 1 ligne : `● Principal · Tous (3) ▴` (ou `Recherche · 2 sur 7` quand une session filtre) + **Favoris** + voyant discret en cas d'erreur catalogue (`Réessayer le catalogue`). Au clic, bascule du corps du rail (strictement dans les `224 px`) via `NavigatorSessionsDrawer.svelte` (`railTab = 'sessions' | 'bookmarks' | 'tabs'`, retour par sélection ou `Échap`).
     - Mode compact `48 px` : déplier en haut, onglets avec clic milieu pour fermer, `+`, puis 1 seule pastille de session active en bas.
   - **6 correctifs UX Win32/CEF intégrés dès le Lot B2 :**
     1. Libellés visibles sur les nouvelles actions `Titlebar` + `title` natif sur les icônes (les infobulles `tooltip.ts` à `y = 40 px` étant coupées par CEF).
     2. Toasts ancrés sur le rail quand `app.isBrowser` est actif (au lieu du bas droite masqué par CEF).
     3. Ajout du menu contextuel dans `externalOverlayActive`.
     4. Ouverture de la Sidebar globale au **clic uniquement** sur l'écran Navigateur (fin du survol accidentel qui masque la page web).
     5. Affichage `Session · X sur Y` en cas de filtrage actif.
     6. Alerte d'erreur catalogue visible sur le pied de rail.
4. **Protocole CEF v11 unifié (Lot B3) :**
   - Regrouper dans une seule montée `PROTOCOL_VERSION = 10 -> 11` :
     - **Favicons natifs CEF** (`browser-runtime/src/favicons.rs`, `on_favicon_urlchange` + `download_image` avec `is_favicon = 1` sans cookies, bornés à `32×32` PNG <= 5,7 Ko base64, clé `faviconKey` dans le snapshot + récupération 1 fois par `browser.favicon.get`, initiale colorée en repli).
     - **Raccourcis clavier unifiés** (`Ctrl+T` unifié avec `+` sur page vide focalisée dans l'adresse, `Ctrl+W` via `IDC_CLOSE_TAB` -> `ClosePage`, verrou de capture respecté par le runtime CEF, câblage côté `App.svelte` quand le focus est dans WebView2).
5. **Superposition partielle Win32 optionnelle (Lot B4) :**
   - Prototype dédié sur `Bounds.occlusion` (`src/ui_bridge/browser.rs`, `mod.rs`, `host_cef_slot.rs`, `cef_compositor.rs`) avant toute décision de rail ouvrant au survol au-dessus de CEF.

---

## 2. Feuille de Route des Lots

| Lot | Nom | Spécification | Rapport | Risque | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Lot B0** | Hygiène Git (`Tabstrip`), Captures Baseline & Maquettes Navigateur | `LOT-B0-SPEC.md` | [`ALL-B-LOTS-LOCAL-REPORT.md`](ALL-B-LOTS-LOCAL-REPORT.md) | Faible | **Validé — Audit Cloud OK** |
| **Lot B1** | Rebranchement Rust Capture / Import / Médias (0 silence) | `LOT-B1-SPEC.md` | [`ALL-B-LOTS-LOCAL-REPORT.md`](ALL-B-LOTS-LOCAL-REPORT.md) | Moyen | **Validé — Audit Cloud OK** |
| **Lot B2** | Nouvelle Interface Navigateur (`Titlebar` + Rail `224/48 px` + 6 correctifs UX) | `LOT-B2-SPEC.md` | [`ALL-B-LOTS-LOCAL-REPORT.md`](ALL-B-LOTS-LOCAL-REPORT.md) | Moyen | **Validé — Audit Cloud OK** |
| **Lot B3** | Protocole CEF v11 : Favicons natifs + `Ctrl+T` / `Ctrl+W` protégés | `LOT-B3-SPEC.md` | [`ALL-B-LOTS-LOCAL-REPORT.md`](ALL-B-LOTS-LOCAL-REPORT.md) | Élevé | **Validé — Audit Cloud OK** |
| **Lot B4** | Prototype Occlusion Partielle Win32 (`Bounds.occlusion`) | `LOT-B4-SPEC.md` | [`ALL-B-LOTS-LOCAL-REPORT.md`](ALL-B-LOTS-LOCAL-REPORT.md) | Élevé | **Validé — Audit Cloud OK** |

---

## 3. Garde-fous Invariants (Tous Lots)

- **Fichiers protégés (ne jamais modifier sans autorisation explicite) :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `scripts/bridge-watch.ps1`.
- **Budgets de modularité stricts :** 0 fichier Rust > `204 800` octets (`200 Ko`), 0 fichier UI v2 > `46 080` octets (`45 Ko`), règles `Titlebar` écrites dans `shell-overhaul.css` (`shell.css` étant proche du plafond).
- **Hygiène statique :** 0 `#[allow(dead_code)]`, 0 `std::process::Command::new` non encapsulé, 100 % variables `tokens.css` (thèmes Clair & Sombre, zéro couleur hexadécimale UI en dur), `resources/ui-v2/dist/` toujours synchronisé via `pnpm build`.
- **Revue obligatoire en fin de lot code :** audit de code + revue visuelle réelle dans WebView2 + `Invoke-MaintenanceGate.ps1` à `PASS (FAIL: 0, WARN: 0)`.
