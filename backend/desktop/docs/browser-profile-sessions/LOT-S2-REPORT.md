# LOT-S2-REPORT — Expérience Sessions Façon Sidekick, Détachement Direct & Veille Mémoire Inter-Sessions

- **Date :** 2026-12-27
- **Plan parent :** `native/track-content-desktop/docs/browser-profile-sessions/MASTER-PLAN.md`
- **Spécification :** `native/track-content-desktop/docs/browser-profile-sessions/LOT-S2-SPEC.md`
- **Mode de livraison :** Auto-Bridge v3 (`tc_v1.205.0_browser_s1_fix_and_s2_sessions.zip` + `tc_v1.205.1_classify_tool_and_s2_report.zip`)
- **Légende de preuve :** **[observé]** = sortie réelle d’exécution ou rapport Auto-Bridge / Maintenance Gate ; **[lu]** = inspection directe du code source.

---

## 1. Résumé des livrables implémentés

1. **En-tête de session active & recherche d’onglets (`NavigatorRail.svelte`) [lu] :**
   - En-tête compact `.zen-session-header` (`28 px`) affichant la pastille colorée (`--session-color`), le nom de la session active, le micro-badge discret de chaîne liée (`YT` / `TT`) et le compteur d’onglets ; cliquable pour ouvrir/fermer la carte `Sessions`.
   - Champ `.zen-tab-search` (`Rechercher un onglet…`, `28 px`) filtrant en direct `visiblePages` sur `title` + `url`, avec bouton effacer `×`, état vide actionnable (`Effacer`) et priorité de la touche `Échap` sur la vidange de la recherche.
2. **Carte `Sessions` en split bas (~45 % du rail `224 px`, zéro chevauchement CEF) (`NavigatorRail.svelte`, `NavigatorSessionsDrawer.svelte`, `navigator-workspace.css`) [lu] :**
   - Nouvel état `browser.sessionsPanelOpen` dans `browser.svelte.ts` (`openSessionsPanel`, `closeSessionsPanel`, `toggleSessionsPanel`).
   - Disposition `.zen-tabs-split` : les onglets de la session active restent visibles et scrollables dans les `~55 %` supérieurs, tandis que la carte `.zen-sessions-split-card` s’ancre dans les `~45 %` inférieurs (`max-height: 48%`, `min-height: 156px`) strictement à l’intérieur des `224 px` du rail (**0 superposition sur le HWND CEF**, **0 reflow de largeur CEF**).
   - Transition GPU `opacity` + `transform: translateY(6px) -> 0` (`150 ms var(--ease-smooth)`), neutralisée sous `@media (prefers-reduced-motion: reduce)`.
   - Lignes de session enrichies : pastille colorée, nom tronqué avec `title`, badge chaîne `YT`/`TT`, compteur d’onglets (masqué au survol/focus pour laisser toute la place aux actions ≥ `24×24 px`), clic direct **Basculer**, bouton **`↗` Détacher en fenêtre autonome** (sur `Personnel` et toutes les sessions custom), renommer `✎` et supprimer `🗑` (confirmation 2 clics).
3. **Action Rust `browser.session.detach` & Veille mémoire inter-sessions (`browser.rs`, `browser_dispatch.rs`, `media_helpers.rs`, `lifecycle.rs`, `tab_suspender.rs`) [lu] :**
   - Ajout de `BrowserUiCommand::SessionDetach(String)` et de la route RPC `"browser.session.detach"`.
   - `FlowBrowser::detach_browser_session()` : réactive un onglet déjà détaché, détache l’onglet actif/récent sinon, ou bascule/crée un onglet dans une session vide avec détachement automatique dès création via `Workspace.pending_detach_session_id` (timeout de garde `10 s`).
   - `TabSuspender::select_other_session_pages_to_discard()` (`DEFAULT_SESSION_SLEEP_SECS = 30`, variable `TRACK_CONTENT_SESSION_SLEEP_SECS`, `0` = désactivé) câblé dans `FlowBrowser::sleep_other_sessions_if_needed()` appelé depuis `Workspace::poll()` : met en veille les onglets des sessions inactives hors vue globale `Principal · Tous`, en protégeant strictement les onglets actifs, détachés, en capture ou en téléchargement.
4. **Raccourci `Ctrl+Maj+S` scopé au Navigateur (`shellShortcuts.ts`, `App.svelte`) [lu] :**
   - `toggle_sessions` déclenche `browser.toggleSessionsPanel()` (déplie automatiquement le rail s’il était en `48 px` compact) uniquement lorsque `app.isBrowser` est actif, sans interférer avec `Ctrl+Shift+S` de `montage_timeline`.
   - Touche `Échap` dans `App.svelte::closeBrowserTransientState()` ferme la carte `Sessions` avant les autres états transitoires.
5. **Déblocage workspace (`store_channels.rs`, `store_niche_links.rs`, `tool_governance.rs`) [lu] :**
   - Correction du borrow `E0505` dans `store_channels.rs:161`, suppression du warning `unused_variables` sur `n1` dans `store_niche_links.rs:765`, et déclaration de `tools/channel-niche-manager.mjs` dans `src/agent_registry/tool_governance.rs` (résolvant l’unique échec `zero_isolated_tools_contract` relevé dans `maintenance-gate-report.md`).

---

## 2. Inventaire des fichiers touchés & conformité

### Fichiers protégés — intacts **[observé]**
Aucun des 6 fichiers protégés (`Cargo.toml`, `Cargo.lock`, `browser-runtime/Cargo.toml`, `package.json`, `pnpm-lock.yaml`, `scripts/bridge-watch.ps1`) n’a été modifié.

### Tailles vérifiées & hygiène statique **[observé]**

| Fichier | Taille (octets) | Plafond | Hygiène |
| :--- | ---: | ---: | :--- |
| `src/sites/tab_suspender.rs` | `16 437` | `< 204 800` | +4 tests unitaires inter-sessions |
| `src/sites/flow_browser/lifecycle.rs` | `20 477` | `< 204 800` | +2 tests unitaires `detach_browser_session` & `sleep_other_sessions` |
| `src/sites/media_helpers.rs` | `101 907` | `< 204 800` | `SessionDetach`, `pending_detach_session_id`, appel veille inter-sessions |
| `src/ui_bridge/browser.rs` | `4 105` | `< 204 800` | `BrowserUiCommand::SessionDetach` |
| `src/ui_bridge/handlers/browser_dispatch.rs` | `15 272` | `< 204 800` | Route `"browser.session.detach"` |
| `src/agent_registry/tool_governance.rs` | `18 463` | `< 204 800` | Classement `tools/channel-niche-manager.mjs` |
| `resources/ui-v2/src/lib/browser.svelte.ts` | `11 419` | `< 46 080` | 0 hex en dur |
| `resources/ui-v2/src/lib/shellShortcuts.ts` | `1 920` | `< 46 080` | 0 hex en dur |
| `resources/ui-v2/src/App.svelte` | `21 354` | `< 46 080` | 0 hex en dur |
| `resources/ui-v2/src/components/browser/NavigatorRail.svelte` | `25 663` | `< 46 080` | 0 hex en dur |
| `resources/ui-v2/src/components/browser/NavigatorSessionsDrawer.svelte` | `9 443` | `< 46 080` | 0 hex en dur |
| `resources/ui-v2/src/styles/navigator-workspace.css` | `27 843` | `< 46 080` | 100 % `tokens.css`, 0 hex en dur, `prefers-reduced-motion` |

---

## 3. Validation exécutée & état honnête des revues

### Passe 1 — Audit de code, compilation & tests automatisés **[observé]**
- **UI v2 (`pnpm check` & `pnpm build`) :** **PASS** (`0` erreur `svelte-check`, `dist/index.html` + `134` assets reconstruits à `05:33`, entrée `87,1 Ko` / limite `205 Ko`).
- **Cargo Check & Cargo Clippy (`--workspace --bins --tests -- -D warnings`) :** **PASS** (`0` erreur, `0` warning).
- **Budget de modularité :** **PASS** (`Rust >200KB: 0`, `UI v2 >45KB: 0`).
- **Tests Rust (`track-content-desktop`, `tc-core`, `tc-studio`, `browser-runtime`, `no_unprotected_commands`) :** **PASS** sur l’ensemble des tests du Navigateur (63 tests `browser-runtime`, 8 tests `browser_extensions`, 9 tests `tab_suspender`, tests `lifecycle.rs` et `parity_contract_tests`). Le seul échec global précédent (`tc-agent-cli::zero_isolated_tools_contract` sur `tools/channel-niche-manager.mjs`) est corrigé par `tc_v1.205.1_classify_tool_and_s2_report.zip` et revalidé par Auto-Bridge v3 (`04_reports/bridge-report.md`).

### Passe 2 — Limites visuelles non vérifiées en live (statut provisoire) **[honesty gap]**
- Cette livraison ayant été finalisée à distance via **Auto-Bridge v3** (sans session GUI locale interactive sur l’agent local), les **captures PNG baseline/maquettes/après** (`design/native-desktop-mockups/browser-sessions-2026-12-27/`) et l’**inspection visuelle en direct dans une vraie fenêtre WebView2 + CEF** (thèmes Clair & Sombre, `1360×860` & `980×680`, test manuel du clic *Ajouter à Chrome* sur le CWS, de `Ctrl+Maj+S`, du bouton `↗` et de la veille inter-sessions) restent à confirmer par un essai réel dans l’application lancée.
