# Brief d'Architecture Cloud -> Agent Local — Audit & Plan d'Idéalisation du Navigateur CEF Intégré

- **Date :** 2026-12-30
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `a0c07816` (`1 897` fichiers suivis, `dirtyCount: 8` sur des fichiers hors navigateur — ne pas y toucher)
- **Mode demandé à l'agent local :** **LECTURE SEULE STRICTE + AVIS CRITIQUE INDÉPENDANT** (aucune modification de code source, aucun build Cargo/pnpm, aucun commit Git — seul fichier à créer : `backend/desktop/docs/architecture-review/CEF-BROWSER-INTEGRATION-LOCAL-OPINION.md`).

---

## 0. Contexte & Règle de franchise absolue

L'utilisateur a comparé **Dev Browser** vs **CEF embarqué** pour Track Content Desktop :
1. Sur l'existant, la décision est tranchée : **garder CEF 154 natif** et écarter Dev Browser.
2. L'utilisateur a demandé un audit sans filtre de l'intégration CEF actuelle dans le code source, puis a confirmé vouloir atteindre un **navigateur parfaitement intégré** en corrigeant tous les vrais défauts — **mais veut d'abord ton avis critique indépendant** sur l'analyse Cloud avant d'ouvrir le moindre chantier.

**Ton rôle :** inspecter directement les fichiers réels du dépôt et **confirmer, nuancer ou contredire** chaque reproche et chaque lot proposé par le Cloud avec preuves exactes (`fichier:ligne`, tailles, mesures, comportements réels). N'hésite surtout pas à démonter un point Cloud s'il est déjà résolu, exagéré, risqué ou mal priorisé.

---

## 1. Synthèse de l'analyse Cloud soumise à ton examen critique

### A. Ce que le Cloud considère déjà solide (à verrouiller en zéro régression)
- **0 Mo / 0 processus CEF au repos** (`backend/desktop/src/ui_v2/cef_idle_reaper.rs`, 11,3 Ko) + démarrage paresseux à 1 onglet actif + mise en veille des onglets inactifs (`backend/desktop/src/sites/tab_suspender.rs`, 16,6 Ko).
- **Isolation multi-sessions par chaîne** (`backend/desktop/browser-runtime/src/session_contexts.rs`, 11,8 Ko, `RuntimeStyle::CHROME`, fenêtre détachée `↗` pour 2FA/Passkeys stricts).
- **Isolation du binaire** `browser-runtime/` (crash isolé + build Cargo principal non ralenti par le SDK CEF).
- **Câblage métier Studio** (`picker.js`, `native_downloads.rs`, `media_import.rs`, `human_verification.rs`).

### B. Les 6 reproches formulés par le Cloud (à vérifier / contester dans le code)

1. **Poids démesuré & 2 « God files » proches du plafond 200 Ko :**
   - Total navigateur > 1,6 Mo hors tests (`browser-runtime/` ~366 Ko, `src/sites/` + `src/browser_*` + `src/ui_v2/cef_*` ~1,1 Mo, `agent-control/` ~130 Ko, UI navigateur ~100 Ko).
   - `backend/desktop/browser-runtime/src/host.rs` = **180 941 o** (~181 Ko).
   - `backend/desktop/src/sites/flow_browser.rs` = **168 086 o** (~168 Ko), entouré de satellites lourds : `src/sites/media_helpers.rs` (102,8 Ko), `src/sites/flow_browser/media_import.rs` (88,7 Ko), `src/sites/flow_browser/embed.rs` (88,5 Ko), `src/sites/flow_browser/controller.rs` (65,3 Ko), `src/sites/flow_browser/native_downloads.rs` (61,1 Ko).

2. **Double couche de pilotage Agent (Rust CLI vs scripts Node `.mjs`) :**
   - Côté Rust : `backend/desktop/src/browser_agent_cli.rs` (60,6 Ko), `src/browser_cdp.rs` (4,8 Ko), `src/sites/flow_browser/cdp.rs` (6,1 Ko).
   - Côté Node : `backend/desktop/agent-control/browser-ensure.mjs` (22,5 Ko), `flow-page.mjs` (27,4 Ko), `broll-commands.mjs` (16,4 Ko) et une dizaine de modules `flow-*.mjs` / `broll-*.mjs`.
   - Hypothèse Cloud : double plomberie à synchroniser ; il faudrait rapatrier toute la plomberie générique (`ensure` / CDP / routage) dans `browser_agent_cli.rs` et ne laisser côté scripts légers que les sélecteurs DOM propres aux sites tiers.

3. **Taxe Win32 / boucle hôte & relais clavier manuel :**
   - `backend/desktop/src/ui_v2/mod.rs` utilise déjà un throttle `HOST_SNAPSHOT_SYNC_INTERVAL = 250 ms` (vérifié à `mod.rs:26,630-648`, soit 4 Hz au lieu de 60 Hz), mais reconstruit encore périodiquement `sites_workspace.browser_snapshot()` tant que le viewport est actif au lieu d'un pur *dirty flag* événementiel ; par ailleurs vérifier la cadence réelle de la boucle hôte `tao` quand CEF est visible.
   - Relais clavier manuel dans `backend/desktop/browser-runtime/src/keyboard_relay.rs` (10,7 Ko) <-> `frontend/desktop-ui/src/App.svelte` / `src/lib/shellShortcuts.ts` : risque de désynchronisation à chaque nouveau raccourci global.
   - Vérifier la robustesse réelle de `cef_compositor.rs` (31,1 Ko), `host_cef_slot.rs` (14,1 Ko), `browser_occlusion.rs` (4,0 Ko), `native_viewport.rs` (21,2 Ko), `native_window_guard.rs` (30,7 Ko) sur les overlays/drag/redimensionnement.

4. **Coût & limites structurelles des extensions partagées :**
   - Près de 70 Ko (`src/sites/browser_extensions.rs` 52,0 Ko, `browser_extension_updates.rs` 12,5 Ko, `browser_extension_state.rs` 5,9 Ko) autour de `--load-extension`.
   - Limite Chromium : le code est partagé mais chaque session isolée garde son propre `chrome.storage` (ex. Bitwarden déconnecté entre sessions) et la propagation impose un redémarrage du runtime.
   - Position Cloud : assumer la limite, la rendre claire en UI, et ne plus empiler de contournements fragiles.

5. **Frottements terrain & build :**
   - Message d'erreur parasite encore présent dans `browser-runtime/src/host.rs:3718` (`"Index de restauration CEF dupliqué ou inattendu; cette page est refusée."`) et traité côté hôte dans `src/sites/flow_browser/embed.rs:65,2004` + `lifecycle.rs:716-717` (vérifier si le filtre `embed.rs:65` le masque déjà partout ou s'il fuit encore).
   - Verrous LevelDB du profil CEF dans `04_reports/live/latest-errors.md` : `scripts/bridge-watch.ps1:985,1069` tente `[System.IO.File]::OpenRead(...)` sur des `.log` internes Chromium verrouillés (`cef-browser/profile/Default/.../000003.log`) sans exclusion `cef-browser`.
   - Fragilité `MAX_PATH` sous Windows lors de la recompilation C++ de `cef-dll-sys` dans `browser-runtime/build.mjs` (12,5 Ko).

6. **Dérive de périmètre « navigateur généraliste » & vestiges de nommage :**
   - `src/sites/bookmarks.rs` (53,0 Ko) et `src/migration/browser_import.rs` (66,5 Ko) : ~120 Ko à geler pour éviter toute inflation hors production vidéo.
   - Nommage historique `src/sites/flow_browser/` alors que le moteur est multi-sites, et traces résiduelles d'HyperFrames encore visibles dans `src/ui_v2/cef_compositor.rs:6,259,827,850` et `src/ui_v2/host_cef_slot.rs:2` (vérifier si c'est purement cosmétique ou s'il reste de la logique morte).

---

## 2. Plan en 3 lots proposé par le Cloud (soumis à ton arbitrage)

- **Lot 1 — Réactivité & Hygiène terrain :** dirty-flag pur dans `src/ui_v2/mod.rs` (et vérification cadence boucle hôte), contrat unifié de raccourcis `keyboard_relay.rs` <-> UI v2, règlement propre du message `"Index de restauration CEF dupliqué ou inattendu"`, filtre des `.log` LevelDB `cef-browser` dans `scripts/bridge-watch.ps1`, garde-fou `MAX_PATH` dans `browser-runtime/build.mjs`, nettoyage des traces mortes HyperFrames dans `ui_v2/cef_*`.
- **Lot 2 — Dé-monolithisation propre :** découpage de `browser-runtime/src/host.rs` (181 Ko -> < 110 Ko) et `src/sites/flow_browser.rs` (168 Ko -> < 100 Ko) + allègement ciblé des satellites si réellement pertinent.
- **Lot 3 — Unification Agent :** rapatriement de la plomberie générique (`browser-ensure.mjs` / CDP) dans `src/browser_agent_cli.rs` en ne gardant en `.mjs` que les sélecteurs DOM tiers (Flow / B-roll), plus gel explicite du périmètre « navigateur généraliste ».

---

## 3. Les 6 questions précises pour ton avis local

Inspecte le code source réel en **lecture seule stricte** et rédige ton avis dans `backend/desktop/docs/architecture-review/CEF-BROWSER-INTEGRATION-LOCAL-OPINION.md` en répondant point par point :

1. **Verdict global & contradictions factuelles :**
   - Parmi les 6 reproches du Cloud, lesquels sont **vraiment fondés et critiques**, lesquels sont **déjà partiellement/entièrement résolus** (ex. `embed.rs:65`, `HOST_SNAPSHOT_SYNC_INTERVAL`, `shellShortcuts.ts`), et quels **vrais défauts CEF** présents dans le code le Cloud a-t-il manqués ?

2. **Réactivité réelle (`src/ui_v2/mod.rs`, `cef_compositor.rs`, `host_cef_slot.rs`, `keyboard_relay.rs`) :**
   - Passer de `HOST_SNAPSHOT_SYNC_INTERVAL = 250 ms` à un pur *dirty flag* apporte-t-il un gain réel mesurable, ou la boucle hôte `tao` a-t-elle un autre vrai goulot d'étranglement quand le Navigateur est ouvert (ex. `request_repaint`, polling IPC, `SetWindowRgn`, `browser_favicons()`) ?
   - Comment évaluer la propreté actuelle de `cef_compositor.rs` + `host_cef_slot.rs` (y reste-t-il de la logique HyperFrames morte ou juste des commentaires ?) et l'alignement réel de `keyboard_relay.rs` avec `shellShortcuts.ts` / `App.svelte` ?

3. **Dé-monolithisation (`host.rs` 181 Ko & `flow_browser.rs` 168 Ko) — vrai besoin ou sur-ingénierie ?**
   - Quelles sont les coutures naturelles de découpage dans `browser-runtime/src/host.rs` et `src/sites/flow_browser.rs` (et faut-il toucher ou non aux satellites `embed.rs`, `media_helpers.rs`, `media_import.rs`) ?
   - Y a-t-il un intérêt réel à renommer `flow_browser`, ou le rapport risque/bénéfice est-il négatif ?

4. **Double couche Agent (`browser_agent_cli.rs` vs `agent-control/*.mjs`) :**
   - Quelle est la répartition exacte aujourd'hui entre `browser_agent_cli.rs` et `agent-control/browser-ensure.mjs` / `flow-*.mjs` / `broll-*.mjs` ?
   - Le Lot 3 proposé par le Cloud est-il vraiment rentable, ou certains scripts `.mjs` remplissent-ils déjà un rôle propre qu'il vaut mieux conserver tel quel ?

5. **Hygiène terrain (`host.rs:3718`, `scripts/bridge-watch.ps1`, `browser-runtime/build.mjs`) & extensions :**
   - Vérifie exactement pourquoi `host.rs:3718` émet `"Index de restauration CEF dupliqué ou inattendu"` et ce que fait déjà `embed.rs:65` — quelle est la correction racine la plus propre ?
   - Vérifie `scripts/bridge-watch.ps1:985,1069` pour le verrou LevelDB `cef-browser/profile/.../*.log` et `browser-runtime/build.mjs` pour `MAX_PATH` (un mécanisme existe-t-il déjà ?).
   - Partages-tu la position Cloud sur les extensions partagées (`browser_extensions.rs`) et le gel de `bookmarks.rs` / `browser_import.rs` ?

6. **Tableau décisionnel final & plan recommandé :**
   - Termine par un tableau tranché (`Feu vert` / `À ajuster` / `À reporter` / `À rejeter`) pour chaque action des Lots 1, 2 et 3, ainsi que ton ordre de priorité réel (taille S/M/L, risques de régression, et ce qu'il ne faut surtout PAS toucher).

---

## 4. Format attendu pour `CEF-BROWSER-INTEGRATION-LOCAL-OPINION.md`

- Marqueurs de preuve explicites (`[lu]` avec `fichier:ligne`, `[déduit]`, `[non vérifié]`).
- Sections alignées sur les 6 questions ci-dessus + le tableau décisionnel final.
- **Interdictions strictes :** 0 fichier source modifié (en particulier ne pas toucher aux 8 fichiers déjà modifiés dans `git status`), 0 build Cargo/pnpm/CEF, 0 commit Git.
