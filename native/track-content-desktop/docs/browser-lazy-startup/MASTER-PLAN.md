# Plan Directeur — Démarrage sur la Dernière Session Active & Chargement Paresseux des Onglets en Veille (Lots P0 → P2)

- **Date :** 2026-12-27
- **Statut global :** **CLOS — VALIDÉ (Lots P0, P1 & P2 livrés, protocole CEF 14 reconstruit, 6/6 portes `Invoke-MaintenanceGate.ps1` PASS, 6/6 scénarios live 7 onglets / 3 sessions PASS).**
- **Décision utilisateur :** Délégation complète à l'arbitrage conjoint Cloud + Local (« je te laisse décider »), suivie de la règle d'accès agents explicite : **accès libre des agents à toutes les fonctionnalités et données du logiciel, protection réservée uniquement aux clés API et secrets d'authentification.**
- **Sources consolidées :**
  - Brief Cloud : `native/track-content-desktop/docs/architecture-review/BROWSER-LAZY-STARTUP-CLOUD-BRIEF.md`
  - Avis critique Local : `native/track-content-desktop/docs/architecture-review/BROWSER-LAZY-STARTUP-LOCAL-OPINION.md`
  - Rapport final de revue & essai réel : [`LOT-P0-P2-REVIEW-REPORT.md`](LOT-P0-P2-REVIEW-REPORT.md)

---

## 1. Décisions d'Architecture Verrouillées & Appliquées (Consensus Cloud + Local)

1. **Option B retenue (Veille native dans `browser-runtime/src/host.rs`, Protocole CEF `13 → 14`) :**
   - **Option A (IDs virtuels côté Desktop pur) définitivement rejetée :** créerait un second système de veille parallèle incompatible avec `Ctrl+Tab`, `page_order`, la fermeture du dernier onglet vivant et le détachement 2FA.
   - **Prérequis absolu (Lot P0 avant Lot P2) :** fiabilisation de la veille native dans `page_lifecycle.rs` + `host.rs` (`waking_pages` anti-doublon + `↗`, fermeture près d'un dormant sans page Google parasite, plafond 32 onglets sur `page_order.len()`, `Ctrl+Tab` scopé par session, `target_id = None` sur `PageDiscarded`, préservation du fichier de sauvegarde).
2. **Session par défaut au démarrage & avenir de `Principal · Tous` (Lot P1) :**
   - **Source de vérité unique :** `browser-tabs.json` (`pages[active_index].session_id`), avec repli sur `"default"` (*Personnel*) au premier démarrage ou si la session a été supprimée (**aucune préférence SQLite doublon**).
   - **`Principal · Tous` conservée mais rétrogradée :** renommée **« Toutes les sessions »**, déplacée **en bas** de la carte `Sessions`, **jamais** ouverte par défaut et **jamais** mémorisée.
   - **Suppression de la session active :** bascule sur `"default"` (*Personnel*), plus jamais sur la vue globale (`media_helpers.rs` + `browser.svelte.ts`).
3. **Format `browser-tabs.json` v3 & Constructeur de plan unique (Lot P1) :**
   - Passage à `schema_version: 3` avec `title` (≤ 512 octets UTF-8) et `last_in_session: bool` par page ; lecture rétrocompatible v1 et v2 ; sauvegarde de secours `browser-tabs.v2.json` créée une seule fois à la première écriture v3 ; écritures disque espacées d'au moins `30 s` lorsque seul un titre change (`structural_eq`).
   - Constructeur commun unique `build_page_states_from_live` dans `page_recovery.rs` utilisé par tous les chemins de sauvegarde/redémarrage.
4. **Démarrage paresseux réel — 1 seul onglet actif chargé (Lot P2) :**
   - `config.url` et `config.session_id` ouvrent directement l'onglet d'index `active_index` (placé dans `restore_slots[active_index]`).
   - Les autres pages restaurées passent par `Command::RestorePage { url, session_id, restore_index, title, load }` (`load: false` en veille `☾` sous plage haute `(1 << 30) + restore_index`, `Event::PageDiscarded` émis **avant** `Event::RestoreComplete` ; `load: true` pour les pages explicitement demandées pendant le démarrage).
5. **Veille inter-sessions, Favoris, UX du rail & Clôture finale (`tc_v1.211.0`) :**
   - `DEFAULT_SESSION_SLEEP_SECS` porté de **`30 s` → `180 s`**.
   - **Favoris natifs :** `open_native_bookmark_manager` ouvre `chrome://bookmarks/` explicitement dans `"default"`.
   - **UX :** rail pré-rempli dès la lecture de `browser-tabs.json` (`tabsLocked`), spinner `.zen-tab-waking` au réveil, infobulle discrète par session (`N · M chargé(s)`), réveil strict au clic uniquement.
   - **Durcissement de clôture (`tc_v1.211.0`) :**
     - `plan_extensions_restart_pages` filtre par catalogue et borne strictement à `MAX_PAGES` (32) avant tout ajout ;
     - `maybe_auto_restart_extensions_for_session` reporte le redémarrage automatique d'extensions lorsqu'un onglet vivant est actif sur YouTube Studio, TikTok Studio ou Google Flow ;
     - `embed.rs` distingue les rejets internes silencieux (`Silent`) des vrais refus exploitables remontés en avis discret non bloquant (`Notice`).
6. **Écarts protocole résorbés :**
   - `agent-control/core.mjs` lit désormais dynamiquement `PROTOCOL_VERSION` depuis `protocol.rs` ; `protocol.rs`, `embed.rs`, `engine_tests.rs`, `Build-DesktopPackage.ps1` et `Build-AgentUpdate.mjs` sont tous alignés sur **`14`**.

---

## 2. Feuille de Route Exécutée (Lots P0 → P2)

| Lot | Nom | Spécification | Rapport de validation | Protocole CEF | Risque | Statut |
| :--- | :--- | :--- | :--- | :---: | :---: | :--- |
| **Lot P0** | Fiabilisation Veille Native CEF (`page_lifecycle.rs`, `host.rs`, `embed.rs`, `flow_browser.rs`) | [`LOT-P0-SPEC.md`](LOT-P0-SPEC.md) | [`LOT-P0-P2-REVIEW-REPORT.md`](LOT-P0-P2-REVIEW-REPORT.md) | `13` → `14` | Moyen | **Clos (validé)** |
| **Lot P1** | Session par Défaut au Boot, « Toutes les sessions », `browser-tabs.json` v3, Favoris `default`, Veille `180 s` & UX Rail | [`LOT-P1-SPEC.md`](LOT-P1-SPEC.md) | [`LOT-P0-P2-REVIEW-REPORT.md`](LOT-P0-P2-REVIEW-REPORT.md) | `13` → `14` | Moyen | **Clos (validé)** |
| **Lot P2** | Démarrage Paresseux Natif (Protocole CEF `14`, `load: bool`, `StartupPage`, Rebuild CEF 154 & Essai Réel 7 Onglets / 3 Sessions) + Finitions `tc_v1.211.0` | [`LOT-P2-SPEC.md`](LOT-P2-SPEC.md) | [`LOT-P0-P2-REVIEW-REPORT.md`](LOT-P0-P2-REVIEW-REPORT.md) | **`14`** | Élevé | **Clos (validé)** |

---

## 3. Garde-fous Invariants (Vérifiés 100 % Conformes)

- **Fichiers strictement protégés (0 octet modifié) :**
  - `native/track-content-desktop/Cargo.toml`
  - `native/track-content-desktop/Cargo.lock`
  - `native/track-content-desktop/browser-runtime/Cargo.toml`
  - `native/track-content-desktop/resources/ui-v2/package.json`
  - `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
  - `scripts/bridge-watch.ps1`
- **Budgets de modularité stricts :** 0 fichier Rust > `204 800` octets (`200 Ko`), 0 fichier UI v2 > `46 080` octets (`45 Ko`).
- **Hygiène statique & UI :** 0 `#[allow(dead_code)]`, 0 `std::process::Command::new` non encapsulé, 100 % variables `tokens.css`, `Build-DesktopPackage.ps1` en ASCII pur (0 octet `> 127`).
