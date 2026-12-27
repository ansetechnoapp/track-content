# Plan Directeur — Démarrage sur la Dernière Session Active & Chargement Paresseux des Onglets en Veille (Lots P0 → P2)

- **Date :** 2026-12-27
- **Décision utilisateur :** Délégation complète à l'arbitrage conjoint Cloud + Local (« je te laisse décider »).
- **Sources consolidées :**
  - Brief Cloud : `native/track-content-desktop/docs/architecture-review/BROWSER-LAZY-STARTUP-CLOUD-BRIEF.md`
  - Avis critique Local : `native/track-content-desktop/docs/architecture-review/BROWSER-LAZY-STARTUP-LOCAL-OPINION.md`
- **Socle de départ vérifié :** `main` @ `2261c74c` + bundle `tc_v1.207.0_auto_extensions_and_clean_rail.zip` (à commiter proprement en Étape 0 de P0).

---

## 1. Décisions d'Architecture Verrouillées (Consensus Cloud + Local)

1. **Option B retenue (Veille native dans `browser-runtime/src/host.rs`, Protocole CEF `13 → 14`) :**
   - **Option A (IDs virtuels côté Desktop pur) définitivement rejetée :** créerait un second système de veille parallèle incompatible avec `Ctrl+Tab`, `page_order`, la fermeture du dernier onglet vivant et le détachement 2FA.
   - **Option B sans changement de protocole définitivement rejetée :** le sens de `config.url` / `config.session_id` change (l'onglet actif `active_index` au lieu de l'index `0`), et `RestorePage` porte désormais `title` et `load: bool`.
   - **Prérequis absolu (Lot P0 avant Lot P2) :** fiabiliser d'abord la veille native existante dans `host.rs` (double réveil / bouton `↗`, fermeture près d'un dormant créant une page Google parasite, plafond 32 onglets comptant les dormants, `Ctrl+Tab` scopé par session, `target_id = None` sur `PageDiscarded`, préservation du fichier de sauvegarde).
2. **Session par défaut au démarrage & avenir de `Principal · Tous` (Lot P1) :**
   - **Source de vérité unique :** `browser-tabs.json` (`pages[active_index].session_id`), avec repli sur `"default"` (*Personnel*) au premier démarrage ou si la session a été supprimée. **Aucune préférence SQLite doublon.**
   - **`Principal · Tous` conservée mais rétrogradée :** renommée **« Toutes les sessions »**, déplacée **en bas** de la carte `Sessions`, **jamais** ouverte par défaut et **jamais** mémorisée.
   - **Suppression de la session active :** bascule sur `"default"` (*Personnel*), plus jamais sur la vue globale (`media_helpers.rs` + `browser.svelte.ts`).
3. **Format `browser-tabs.json` v3 & Constructeur de plan unique (Lot P1) :**
   - Passage à `schema_version: 3` avec `title` (nettoyé et tronqué à 512 octets sur frontière UTF-8) et `last_in_session: bool` par page ; lecture rétrocompatible v1 et v2 ; sauvegarde de secours `browser-tabs.v2.json` créée une seule fois à la première écriture v3 ; écritures disque espacées d'au moins `30 s` lorsque seul un titre change (anti-usure SSD sur titres dynamiques).
   - Constructeur commun unique dans `page_recovery.rs` utilisé par les 6 chemins (`persist_pages`, `switch_mode`, `apply_extensions_restart`, `plan_extensions_restart_pages`, `preserve_live_pages_for_relaunch`, `cached_page_states`) et garde contre `saved_page_url("") -> chrome://bookmarks/`.
4. **Démarrage paresseux réel — 1 seul onglet actif chargé (Lot P2) :**
   - `config.url` et `config.session_id` ouvrent directement l'onglet d'index `active_index` (placé dans `restore_slots[active_index]`).
   - Les autres pages restaurées passent par `Command::RestorePage { url, session_id, restore_index, title, load }` :
     - `load: false` (défaut pour onglets restaurés) : enregistrées directement dans `page_order` + `discarded_pages` sous plage d'IDs haute réservée (`(1 << 30) + restore_index`), avec émission de `Event::PageDiscarded` **avant** `Event::RestoreComplete` — **0 `CefBrowser` créé, 0 trafic réseau**.
     - `load: true` : chargées immédiatement pour toute page explicitement demandée pendant le démarrage (ex. sondes agent `BrowserNavigateInSession` ou ouverture utilisateur dans `waiting_pages`), empêchant tout timeout `SESSION_TARGET_NOT_FOUND`.
5. **Veille inter-sessions & UX du rail (Lots P1 & P2) :**
   - `DEFAULT_SESSION_SLEEP_SECS` porté de **`30 s` → `180 s`** (afin de ne pas couper une génération Google Flow ou un formulaire laissé dans une autre session, la RAM étant déjà protégée par le démarrage paresseux et le plafond de 6 onglets vivants).
   - **Favoris natifs :** `open_native_bookmark_manager` ouvre `chrome://bookmarks/` explicitement dans `DEFAULT_SESSION_ID` (`open_page_in_session`), jamais en écrasant la page active d'une autre session.
   - **UX :** rail pré-rempli dès la lecture de `browser-tabs.json` (non cliquable tant que `tabsLocked`), indicateur visuel « réveil en cours » entre le clic et `Activated`, infobulle discrète par session (`N · M chargé(s)`), et **réveil strict au clic uniquement** (jamais au survol).
6. **Écart protocole existant résorbé en Lot P2 :**
   - Alignement de `native/track-content-desktop/agent-control/core.mjs:100` (encore bloqué sur `12`) ainsi que `protocol.rs`, `embed.rs`, `engine_tests.rs` et `Build-DesktopPackage.ps1` sur le protocole **14**.

---

## 2. Feuille de Route Ordonnée (3 Lots stricts : P0 → P1 → P2)

| Lot | Nom | Spécification | Rapport attendu | Protocole CEF | Risque | Statut |
| :--- | :--- | :--- | :--- | :---: | :---: | :--- |
| **Lot P0** | Hygiène Git `tc_v1.207.0` + Fiabilisation Veille Native CEF (`page_lifecycle.rs`, `host.rs`, `embed.rs`, `flow_browser.rs`) | [`LOT-P0-SPEC.md`](LOT-P0-SPEC.md) | `LOT-P0-REPORT.md` | `13` (inchangé) | Moyen | **Prêt à exécuter** |
| **Lot P1** | Session par Défaut au Boot, « Toutes les sessions », `browser-tabs.json` v3, Favoris `default`, Veille `180 s` & UX Rail | [`LOT-P1-SPEC.md`](LOT-P1-SPEC.md) | `LOT-P1-REPORT.md` | `13` (inchangé) | Moyen | Planifié (après validation P0) |
| **Lot P2** | Démarrage Paresseux Natif (Protocole CEF `14`, `load: bool`, `StartupPage`, Rebuild CEF 154 & Essai Réel 7 Onglets / 3 Sessions) | [`LOT-P2-SPEC.md`](LOT-P2-SPEC.md) | `LOT-P2-REPORT.md` | **`13 → 14`** | Élevé | Planifié (après validation P1) |

---

## 3. Garde-fous Invariants (Tous Lots)

- **Fichiers strictement protégés (0 octet modifié) :**
  - `native/track-content-desktop/Cargo.toml`
  - `native/track-content-desktop/Cargo.lock`
  - `native/track-content-desktop/browser-runtime/Cargo.toml`
  - `native/track-content-desktop/resources/ui-v2/package.json`
  - `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
  - `scripts/bridge-watch.ps1`
- **Budgets de modularité stricts :**
  - **0 fichier Rust > `204 800` octets (`200 Ko`)** — en particulier `browser-runtime/src/host.rs` (`170,4 Ko`) ne doit pas grossir : toute logique pure de cycle de vie / réveil / sélection / fermeture est extraite dans `browser-runtime/src/page_lifecycle.rs`.
  - **0 fichier UI v2 > `46 080` octets (`45 Ko`)**.
- **Hygiène statique & UI :** 0 `#[allow(dead_code)]`, 0 `std::process::Command::new` non encapsulé, 100 % variables `tokens.css` (thèmes Clair & Sombre, 0 couleur hex/rgba en dur), `resources/ui-v2/dist/` synchronisé via `pnpm build`.
- **Note PowerShell :** `Build-DesktopPackage.ps1` reste en ASCII pur (0 octet `> 127`).
