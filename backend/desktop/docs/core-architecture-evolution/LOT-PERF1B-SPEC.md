# LOT-PERF1B-SPEC — CEF Multi-Comptes Google Ultra-Sobre façon Sidekick / Zen (100 % Code-Only)

**Plan parent :** `native/track-content-desktop/docs/core-architecture-evolution/MASTER-PLAN.md`  
**Ordre :** Lot 2 / 5 (exécuté en **100 % Code-Only** directement après `LOT-PERF1A-SPEC.md`, suivi immédiatement par `LOT-PERF2-SPEC.md`).

---

## 0. RÈGLE ABSOLUE : 100 % CODE-ONLY — ZÉRO COMMANDE LONGUE

- **INTERDICTION STRICTE** d'exécuter `cargo` (`check`, `clippy`, `test`, `build`, `run`), `pnpm` (`check`, `build`), `node --test`, `Capture-PerfBaseline.ps1` ou `Invoke-MaintenanceGate.ps1` pendant ce lot.
- Écris, modifie et supprime **100 % du code** demandé dans cette spécification (Rust, Svelte/TS, schémas JSON, scripts PowerShell ASCII pur, tests unitaires inclus), puis **arrête-toi immédiatement** avec uniquement la liste des fichiers touchés et leurs tailles en octets.
- **Aucune vérification ne sera lancée avant la fin complète de l'écriture de TOUS les lots (`PERF-1A` → `PERF-4`).** La passe globale de build / `clippy` / `pnpm` / tests et corrections progressives est regroupée exclusivement dans `FINAL-VERIFICATION-CHECKLIST.md`.

### Objectif d'architecture
Garder **CEF 154 Chrome Runtime** exclusivement pour le **Navigateur multi-comptes Google** (OAuth, 2FA, Passkeys, Google Flow, sessions isolées par `session_id`), tout en appliquant les techniques qui font la sobriété de **Sidekick** et **Zen** :
1. **Suspension automatique des onglets inactifs (`DiscardPage`)** : libère le renderer Chromium des onglets non actifs depuis `N` secondes tout en conservant titre, URL, session Google et cookies sur disque ; un simple clic recharge l'onglet à l'identique.
2. **Détachement en fenêtre autonome possédée (`DetachPage` / `ReattachPage`)** : permet de sortir temporairement un onglet Google dans une vraie fenêtre Chrome Runtime native lors d'une authentification 2FA / Passkey stricte, puis de le ré-ancrer.
3. **Plafond strict de processus renderer & cycle éphémère des jobs agent** : zéro processus CEF orphelin après un job Google Flow ou recherche B-roll.

### Fichiers protégés dans PERF-1B
- `src/storage.rs`, `src/editing_studio/voice_studio/*`, `resources/ui-v2/src/components/studio/audio/*`, `scripts/bridge-watch.ps1`.
- Aucune nouvelle crate dans `Cargo.toml` / `browser-runtime/Cargo.toml`.

---

## Étape 1 — Montée Protocole IPC `PROTOCOL_VERSION = 10` (`browser-runtime/src/protocol.rs`)

1. Passer `pub const PROTOCOL_VERSION: u32 = 10;`.
2. Ajouter 3 commandes dans `enum Command` :
   - `DiscardPage { page_id: PageId }` *(ferme le renderer CEF de l'onglet tout en conservant son slot `session_id` + dernière URL en mémoire/snapshot)*
   - `DetachPage { page_id: PageId }` *(ouvre ou détache la page dans une fenêtre CEF native top-level possédée par le parent Desktop pour 2FA/Passkeys)*
   - `ReattachPage { page_id: PageId }` *(ré-intègre une page détachée dans le slot enfant principal)*
3. Ajouter 3 événements dans `enum Event` :
   - `PageDiscarded { page_id: PageId, session_id: String, url: String, title: String }`
   - `PageDetached { page_id: PageId, session_id: String, detached: bool }`
4. Ajouter un champ optionnel rétro-compatible `#[serde(default)] pub max_active_renderers: Option<usize>` dans `struct Config` (défaut `6` côté runtime si absent).
5. Mettre à jour le test `bounds_carries_a_revision_and_presentation_ack_is_versioned` (`assert_eq!(PROTOCOL_VERSION, 10)`) et ajouter 2 tests unitaires de sérialisation/désérialisation (`discard_and_detach_commands_roundtrip`, `legacy_config_defaults_max_active_renderers`).

---

## Étape 2 — Implémentation dans `browser-runtime/` (`host.rs`, `session_contexts.rs`, `native_chrome.rs`)

1. **Plafond renderer Chromium au démarrage (`browser-runtime/src/host.rs`) :**
   - Dans `on_before_command_line_processing`, ajouter `--renderer-process-limit=<N>` (valeur `config.max_active_renderers.unwrap_or(6).clamp(2, 16)`) et `--enable-features=BackForwardCache,IntensiveWakeUpThrottling` (sans jamais désactiver le sandbox ni la compatibilité Google OAuth).
2. **Gestion `Command::DiscardPage { page_id }` (`browser-runtime/src/host.rs`) :**
   - Refuser silencieusement si `page_id` est l'onglet actif courant ou si un téléchargement / picker / script agent est en cours sur cette page.
   - Enregistrer l'état `DiscardedPage { session_id, url, title }` dans la table locale du host, fermer proprement le `cef::Browser` correspondant (sans émettre `PageClosed` destructif vers Desktop), et émettre `Event::PageDiscarded { page_id, session_id, url, title }`.
   - Lorsque `Command::ActivatePage { page_id }` arrive sur un `page_id` présent dans `DiscardedPage` : recréer immédiatement le `cef::Browser` dans le `RequestContext` de son `session_id` (mêmes cookies Google !), naviguer sur `url`, et émettre `Event::Created` + `Event::Activated`.
3. **Gestion `Command::DetachPage` / `ReattachPage` (`browser-runtime/src/host.rs` + `native_window_guard.rs`) :**
   - Sur `DetachPage { page_id }` : créer une fenêtre CEF native top-level (`WS_OVERLAPPEDWINDOW`, non enfant du `HostCefSlot`, donc 100 % compatible Passkeys/WebAuthn/2FA Windows) partageant le même `RequestContext` (`session_id`) et la même URL, enregistrer le HWND dans `native_window_guard.rs` pour fermeture garantie à la sortie, et émettre `Event::PageDetached { page_id, session_id, detached: true }`.
   - Sur `ReattachPage { page_id }` (ou fermeture manuelle de la fenêtre détachée) : restaurer l'URL dans le slot principal et émettre `Event::PageDetached { page_id, session_id, detached: false }`.

---

## Étape 3 — Ordonnanceur de Suspension & Cycle Éphémère Agent côté Desktop (`src/sites/`)

1. **Nouveau module pur `src/sites/tab_suspender.rs` (< 12 Ko) :**
   - Constante `DEFAULT_TAB_DISCARD_IDLE_SECS = 300` (5 min), configurable via `TRACK_CONTENT_TAB_DISCARD_IDLE_SEC` (`0` = désactivé, sinon `30..=3600`).
   - Struct `TabSuspender` suivant `last_active_at: HashMap<PageId, Instant>` et `discarded: HashSet<PageId>`.
   - Méthode pure `select_pages_to_discard(&mut self, now, active_page_id, pages, protected_ids) -> Vec<PageId>` : sélectionne tout onglet non actif, non déjà suspendu et non protégé (ni en téléchargement, ni en cours de contrôle agent/CDP) dont l'inactivité dépasse le seuil (ou au-delà de `max_live_tabs = 6`, LRU).
   - **4 tests unitaires hors-ligne** dans `tab_suspender.rs` : respect du délai, jamais l'onglet actif, jamais un onglet protégé par job agent, éviction LRU au-delà du plafond.
2. **Intégration dans `src/sites/flow_browser.rs` + `lifecycle.rs` + `embed.rs` :**
   - Brancher `TabSuspender` dans le `poll` périodique de `FlowBrowser` pour envoyer `Command::DiscardPage`.
   - Stocker `discarded: bool` et `detached: bool` sur `PageInfo` et les exposer dans `browser_snapshot()`.
   - Sur `browser.page.activate` d'un onglet `discarded == true` : réveil transparent (envoi `ActivatePage`, remise à jour de `last_active_at`).
   - **Cycle éphémère des jobs agent (`src/sites/flow_browser/lifecycle.rs`) :** lorsqu'une session `controlled == true` (Flow / B-roll automatisé) termine sa tâche et n'a plus de bail actif ni de picker/import en cours, réduire son délai de mise en veille CEF à **15 s** (au lieu de 180 s) via un hook `idle_timeout_override()` consulté par `CefIdleReaper` dans `src/ui_v2/mod.rs`.
   - Mettre à jour `embed.rs` pour aligner la vérification d'identité `PROTOCOL_VERSION = 10` entre Desktop et `browser-runtime`.

---

## Étape 4 — Parité RPC / CLI / SSOT & Boutons UI v2 (`NavigatorWorkspace.svelte`)

1. **RPC (`src/ui_bridge/browser.rs` + `handlers/browser_dispatch.rs`) :**
   - Ajouter `BrowserUiCommand::PageDiscard(i32)`, `BrowserUiCommand::PageDetach(i32)`, `BrowserUiCommand::PageReattach(i32)`.
   - Exposer les 3 méthodes RPC : `browser.page.discard`, `browser.page.detach`, `browser.page.reattach`.
2. **CLI & SSOT :**
   - Exposer les équivalents CLI dans `src/agent_cli.rs` / `src/agent_cli/desktop.rs` (ou sous-module browser) et les enregistrer dans `src/agent_registry/catalog_cli.rs` (mapping 1:1 avec `browser.page.*`, 0 exception `ALLOWED_UNMAPPED_RPCS`).
   - Enregistrer `src/sites/tab_suspender.rs` dans `src/ui_bridge/parity_contract_tests.rs`.
3. **UI v2 (`resources/ui-v2/src/lib/browser.svelte.ts` + `NavigatorWorkspace.svelte` < 33 Ko, 100 % `tokens.css`) :**
   - Sur chaque onglet du rail : afficher un indicateur discret `Veille` (opacité réduite + icône lune/pause) si `page.discarded === true`, et une action contextuelle **Mettre en veille** (`browser.page.discard`).
   - Dans la barre d'outils du navigateur : ajouter un bouton compact **`Détacher`** / **`Ré-ancrer`** (info-bulle : *« Ouvrir dans une fenêtre autonome pour connexion Google 2FA / Passkeys »*) appelant `browser.page.detach` / `browser.page.reattach`.
