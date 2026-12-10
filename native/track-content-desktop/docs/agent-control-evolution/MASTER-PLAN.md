# Plan Directeur — Track Content Desktop : Indexation, Recherche, Suggestions & Pilotage Agent 100 % Scriptable

Date : 2026-12-10  
Statut global : **CLÔTURÉ — 4/4 LOTS VALIDÉS (Lots C1, C2, C3 & C4 · Porte Qualité 6/6 PASS `FAIL: 0, WARN: 0`)**  
Socle de départ : Plan Directeur Agent-First & UI v2 clôturé (`docs/agent-first-evolution/MASTER-PLAN.md`, 6/6 lots + Hotfix H1 `tc_v1.55.1`, Porte Qualité 6/6 PASS)  
Objectif produit : **Permettre à n'importe quel agent IA de découvrir, lire, comprendre et piloter par script 100 % du logiciel Track Content Desktop** (écrans, panneaux, boutons, timeline, montage, motion/vector, audio/TTS, révision design/frame/vidéo, dossiers, médias, navigateur, Drive et réglages), sans aucune zone d'ombre ni manipulation à l'aveugle dans l'interface graphique.

---

## 1. Les 3 Piliers Non Négociables (100 % Atteints)

1. **Tout voir sans deviner :** chaque état utile de la fenêtre UI v2, de la composition, des ateliers Studio, du navigateur CEF, des scripts, de Drive et des frontières d'approbation humaine est lisible en JSON structuré (`desktop status`, `desktop inspect`, `settings show`, `agent index`, `agent search`, `agent suggest`, `agent capabilities`, `agent schema`, `agent shortcuts`, `editing-studio ... show`), avec la liste explicite des actions immédiatement exécutables et des actions bloquées (+ leur motif).
2. **Tout actionner de manière fiable et sûre :** chaque bouton ou flux métier du logiciel possède son équivalent CLI ou live (`desktop command`) documenté dans un registre unique, avec schéma JSON strict, préconditions vérifiées avant exécution, verrou optimiste (`expected_revision`), support `--dry-run` sur les mutations critiques et accusé réel (zéro *fire-and-forget* silencieux, zéro effet caché ou partiel).
3. **Maîtrise totale sans intervention manuelle :** un agent peut exécuter un workflow complet de bout en bout uniquement par scripts, rechercher et filtrer instantanément les commandes/scripts/skills adaptés, recevoir des suggestions basées sur l'état courant et son historique d'actions (avec garde anti-boucle), et savoir exactement ce qui est autorisé, ce qui est refusé et pourquoi.

---

## 2. Diagnostic Technique Réel — 5/5 Écarts Fermés (2026-12-10)

| # | Constat initial dans le code source | Résolution vérifiée | Lot |
| :--- | :--- | :--- | :--- |
| **1** | **Découverte éclatée en 5 silos** (`agent_cli.rs`, `agent_runtime/contract.rs`, `tool_catalog.rs`, `schemas/`, `ui_bridge/handlers*.rs`, `resources/editing-studio/`). | Registre SSOT unique `src/agent_registry/` (**305+ entrées**), recherche FR/EN filtrée, historique SQLite `agent_action_history` et suggestions anti-boucle. | **Lot C1 (Validé)** |
| **2** | **`build_live_state_snapshot()` (`src/ui_v2/agent_live.rs`) et `desktop inspect` presque aveugles :** `studio.composition_id` nul, états WebView2 absents, `RenderController` bloquant et 4 préconditions codées à `true`. | `src/ui_bridge/inspect.rs` (< 30 Ko), cache O(1) `RenderController`, synchro `desktop.ui_state.sync`, `desktop inspect --depth summary|full`, 9 préconditions évaluées en temps réel et `settings show`. | **Lot C2 (Validé)** |
| **3** | **16/33 commandes live non câblées** dans `agent_live.rs` + protocole d'acquittement UI v2 absent. | **33/33 `wired_live` (`unwired_live: 0`)**, `UiDecision::Deferred` + `agent.live.ack` + `agentControlHandler.ts` (< 12 Ko). | **Lot C3 (Validé)** |
| **4** | **Bugs silencieux Navigateur, OSR, parité CLI Motion/Audio/Projets/Settings & tests de façade.** | 4 correctifs `sites::Workspace`, OSR `CanvasRenderer*` durci via `offscreen_renderer_contract::validate_offscreen_renderer_url_for_project`, parité CLI (`projects archive/unarchive`, `settings update`, 9 ops `motion`, 5 ops `audio` + `track_depths`), purge complète `egui`. | **Lot C3 + Étape 0 C4 (Validés)** |
| **5** | **Preuve CI 100 % couverture, stabilisation test parallèle `TRACK_CONTENT_PROJECT_ROOT`, recherche/suggestions SSOT dans UI v2 & synchro docs/gate.** | Tests CI bloquants (`agent_full_coverage_contract`, `agent_registry_integrity_and_zero_egui_leak`), garde RAII `ProjectRootEnvGuard` (`project_root.rs` + `script_visuals.rs`), `CommandPaletteModal.svelte` (`Ctrl+K`) & `AgentRegistrySuggestionsBar.svelte` alignés sur le contrat JSON réel, docs synchronisées et `Invoke-MaintenanceGate.ps1` **6/6 PASS**. | **Lot C4 (Validé)** |

---

## 3. Bilan Final des 4 Lots (4/4 Validés)

| Lot | Nom | Périmètre & Preuves de validation | Statut |
| :--- | :--- | :--- | :--- |
| **Lot C1** | **Registre SSOT Unifié, Recherche Filtrée & Suggestions par Historique** | `src/agent_registry/` (11 sous-modules < 27 Ko), table SQLite `agent_action_history`, `agent index` / `search` / `suggest` / `history` + anti-boucle, RPC UI v2 `agent.registry.*`, 3 schémas JSON v1 stricts, `registry_cross_references_resolve`, 1 300 tests PASS, 0 warning Clippy. | **Validé (Audit cloud final OK — 2026-12-09)** |
| **Lot C2** | **Observabilité Exhaustive (« Tout voir sans deviner »)** | `src/ui_bridge/inspect.rs` (< 30 Ko) + `inspect_heartbeat.rs` + `inspect_tests.rs`, cache O(1) `RenderController`, `SilenceJobManager::latest_summary_for_project`, synchro UI v2 → Rust `desktop.ui_state.sync`, `desktop inspect --depth summary|full` (live + headless, 25 skills réels, 10 domaines), évaluation réelle des 9 préconditions + `available_actions[]` / `blocked_actions[]` / `human_gates[]`, `settings show`, **1 309 tests PASS, 0 warning Clippy, 0 erreur UI v2**. | **Validé (Audit cloud final OK — 2026-12-09)** |
| **Lot C3** | **Parité 100 % Actionnable & Fiabilité Live (« Tout actionner »)** | 33/33 `wired_live` (`unwired_live: 0`), acquittement réel UI v2 (`UiDecision::Deferred` + `agent.live.ack` + `agentControlHandler.ts` < 12 Ko), 4 correctifs Navigateur (`sites::Workspace`), OSR `CanvasRenderer*` persistant, vrais handlers Studio (`agent_live_studio.rs`), parité CLI (`projects archive/unarchive`, `settings update`, 9 ops `motion_studio.rs`, 5 ops `audio_ops.rs`), purge complète `egui` / `wants_keyboard_input`, **1 318 tests PASS, 0 warning Clippy, 0 erreur UI v2**. | **Validé (Audit cloud final OK — 2026-12-09)** |
| **Lot C4** | **Preuve CI 100 % Couverture, Synchro Doc, Stabilisation Env & Recherche dans UI v2** | Étape 0 (validation stricte URL OSR via `offscreen_renderer_contract` + `track_depths` sur `camera-25d`), tests CI bloquants `agent_full_coverage_contract` & `agent_registry_integrity_and_zero_egui_leak`, garde RAII partagé `ProjectRootEnvGuard` dans `project_root.rs` + migration `script_visuals.rs`, `CommandPaletteModal.svelte` (`Ctrl+K`) et `AgentRegistrySuggestionsBar.svelte` (`AgentScriptsScreen.svelte`) alignés sur le contrat JSON réel de `agent.registry.search` / `suggest`, synchro `docs/agent-first/coverage-matrix.md`, `INDEX.md` & `maintenance-roadmap.md`, **1 325 tests binaires + 7 tests `no_unprotected_commands` PASS, 0 warning Clippy, 0 erreur UI v2, `Invoke-MaintenanceGate.ps1` 6/6 PASS (`FAIL: 0, WARN: 0`)**. | **Validé (Audit cloud final OK — 2026-12-10)** |

---

## 4. Frontières d'Autorité Humaine (Intégralement Préservées)

Aucune commande de ces lots ne contourne les frontières de sécurité métier établies dans le logiciel :
- Approbation finale de planche Design et résolution de commentaires de revue humaine (`studio.design.approve_board`, `studio.design.resolve_comment`).
- Écriture réelle dans un brouillon CapCut externe (`capcut.caption-conversion-apply` / `SetWriteConfirmed`).
- Exécution de scripts classés `write` / `render` sans reçu d'approbation Desktop.
- Rédaction/sauvegarde des notes personnelles `users.md` (`dossier.save_users`).
- Purges destructives disque sans `--confirm` / préconditions propres.

---

## 5. Règles d'Ingénierie & Garde-fous Vérifiés à la Clôture

1. **Fichiers protégés intacts :** `Cargo.toml` (3 346 o), `Cargo.lock`, `studio.svelte.ts` (44 995 o), `state.svelte.ts` (31 917 o).
2. **Modularité stricte :** **0 fichier Rust > 200 Ko**, **0 fichier UI v2 > 45 Ko**, `src/agent_cli.rs` = 67 098 o (< 69 632 o), `src/ui_bridge/inspect.rs` = 29 159 o (< 30 720 o), `src/ui_v2/agent_live.rs` = 29 425 o (< 35 840 o), `agentControlHandler.ts` = 12 203 o (< 12 288 o), `CommandPaletteModal.svelte` < 24 576 o, `AgentRegistrySuggestionsBar.svelte` < 8 192 o.
3. **Zéro code mort :** 0 `#[allow(dead_code)]` ajouté, 0 warning `cargo clippy --all-targets -- -D warnings`.
4. **Porte Qualité Unifiée (`Invoke-MaintenanceGate.ps1 -Jobs 2`) :** **6/6 PASS (`FAIL: 0, WARN: 0`)** — 1 325 tests unitaires + 7 tests `no_unprotected_commands` + `dist/index.html` régénéré.
