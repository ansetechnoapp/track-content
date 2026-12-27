# Plan Directeur — Track Content Desktop : Forge de Niche Multi-Créateurs, Skills par Niche & Planificateur Actif sur Toile Futuriste

Date de clôture : 2026-12-12  
Statut global : **CLÔTURÉ — 4/4 LOTS VALIDÉS (Lots F1, F2, F3 & F4 · Porte Qualité Complète `Invoke-MaintenanceGate.ps1` 6/6 PASS `FAIL: 0, WARN: 0` · 1 442 tests unitaires + 7 tests intégration PASS · 0 warning Clippy · 0 erreur UI v2)**  
Socle de départ : Plan Directeur Multi-Chaînes & Autopilote clôturé (`docs/channel-autopilot-evolution/MASTER-PLAN.md`, Lots N1–N4 validés, `tc_v1.80.0`, `git HEAD 69c1e77f`, base SQLite assainie, UI v2 Svelte 5 + hôte `tao`).

---

## 1. Thèse Produit Réalisée : Déplacer l'Intelligence du Modèle IA vers le Logiciel

L'objectif central de cette évolution est atteint et prouvé de bout en bout par tests automatisés : **même un petit agent IA rapide et peu intelligent peut produire une vidéo structurée de niveau professionnel simplement en bouclant sur les rails du logiciel**.

Le logiciel porte désormais les deux piliers complémentaires qui suppriment toute improvisation stratégique ou artistique :

1. **La Forge de Niche (`src/niche_forge/` + `PlannerNicheForgeView.svelte`) — Cerveau Rare & Synthèse Multi-Créateurs (Lots F1 & F4 VALIDÉS) :**
   - L'utilisateur colle uniquement un **groupe de liens de chaînes YouTube** dans la zone express (zéro formulaire).
   - L'agent étudie en profondeur les vidéos étalons et patterns de *plusieurs* YouTubeurs différents (`study-pack`) pour former un **Style Personnalisé propre à la niche** (règle anti-clone `multi_creator_required`), le compile en **Niche Skills exécutables** (règles courtes + paramètres + commandes autorisées + 10 `autoChecks` typés) et en un **Gabarit de Plan de 18 étapes** synchronisé avec `ChannelDna`.
2. **Le Planificateur Actif (`src/active_planner/` + `SidebarActivePlanTracker.svelte` + `PlannerCanvasScreen.svelte`) — Rails d'Exécution & Toile Futuriste Zéro-Formulaire (Lots F2, F3 & F4 VALIDÉS) :**
   - **L'utilisateur ne crée jamais le plan et ne remplit jamais de formulaires de tâches** (verrouillé mécaniquement par test CI `0 <form>`). Seul l'agent gère la liste étape par étape via `active-planner next` (Colis de Mission borné `<= 6 000` octets / `< 1 500` tokens) et `active-planner complete` (10 vérificateurs déterministes Rust sur la vraie `Composition` SQLite, le disque et `AutopilotStore`, avec escalade automatique vers une décision humaine au 3e échec).
   - Un **Traceur permanent dans la Sidebar** (`SidebarActivePlanTracker.svelte`) affiche en temps réel le niveau exact où en est la création dans les tiroirs `Studio` et `Agents`.
   - L'**Écran dédié « Toile de Planification Futuriste »** (`planner_canvas`, pan/zoom 60 fps, grille de micro-points, constellation de niche, flux Bézier énergétiques, caméra `Suivre l'agent` débrayable, cartes médias riches à réaction humaine 1-clic, inspecteur latéral verre dépoli avec saut direct vers le Studio, bascules `[ Plan Vidéo | Forge de Niche ]` et `[ Toile | Liste ]`, 100 % `tokens.css` Sombre & Clair) rend tout le pilotage lisible en 3 secondes.

---

## 2. Boucle Complète de Production Validée

```text
BOUCLE 1 — FORGE DE NICHE (Lots F1 & F4 VALIDÉS)
[Zone express : liens YouTube] ──► Groupe de chaînes (creators_radar)
                                         │
                                         ▼ (étude croisée multi-créateurs)
                           [Style Personnalisé de Niche]
                                         │
                         ┌───────────────┴───────────────┐
                         ▼                               ▼
               [Niche Skill Pack]             [Gabarit de Plan 18 étapes]
                         └───────────────┬───────────────┘
                                         ▼ (injecté automatiquement par Rust)
BOUCLE 2 — PLANIFICATEUR ACTIF SUR RAILS (Lots F2, F3 & F4 VALIDÉS)
[Projet Vidéo] ──► Liste instanciée ──► Petit Agent : active-planner next (<= 6 Ko / < 1 500 tokens)
                                                 │
                                                 ▼ (exécute les commandes du Skill)
                                           active-planner complete (10 auto_checks Rust bloquants)
                                                 │
                                                 ▼ (WebSocket temps réel)
                           [Sidebar Traceur exact]  +  [Toile Futuriste Zéro-Formulaire]
```

---

## 3. Bilan Final des 4 Lots (`F1 → F4` — 4/4 Validés)

| Lot | Nom | Livrables & Preuves de validation | Statut |
| :--- | :--- | :--- | :--- |
| **Lot F1** | **Forge de Niche : Groupes de Chaînes, Synthèse Multi-Créateurs & Niche Skill Packs (Rust + CLI + RPC)** | `src/niche_forge/{mod,store,store_skills,compiler,tests}.rs` (< 26 Ko/fichier, 3 tables SQLite auto-initialisées, 0 octet dans `storage.rs`), import express résilient `import-batch`, `study-pack` multi-créateurs, règle anti-clone `multi_creator_required`, Niche Skills bornés + 10 `autoChecks` typés, compilateur déterministe 18 étapes, `sync-dna` vers `ChannelDna`, 12 CLI ↔ 12 RPC ↔ 12 SSOT + 4 schémas JSON v1, **11/11 tests `niche_forge`, 81 tests ciblés PASS, 0 warning Clippy**. | **Validé (2026-12-12)** |
| **Lot F2** | **Moteur Planificateur Actif & Vérificateur Rust pour Petits Agents** | 2 micro-finitions F1 + `src/active_planner/{mod,store,store_ops,mission,plan_init,verifier,verifier/composition,tests}.rs` (tous < 29 Ko, 3 tables SQLite auto-initialisées), Colis de Mission borné `<= 6 000` octets, **10 vérificateurs déterministes Rust** sur la vraie `Composition` SQLite, le disque et `AutopilotStore`, escalade auto après 3 échecs vers `AutopilotStore`, resynchro auto à la résolution humaine, 10 CLI ↔ 10 RPC ↔ 10 SSOT + 4 schémas JSON v1, **14/14 tests `active_planner`, 80 tests ciblés PASS**. | **Validé (2026-12-12)** |
| **Lot F3** | **Traceur Permanent Sidebar + Écran Dédié « Toile de Planification Futuriste » (UI v2, Zéro Formulaire)** | 3 correctifs RPC/lecture F2 (`17/17` tests `active_planner`), `activePlanner.svelte.ts`, `SidebarActivePlanTracker.svelte` monté dans `Sidebar.svelte`, écran plein cadre `planner_canvas` (`plannerCanvasLayout.ts`, `PlannerStepCard.svelte`, `PlannerNodeInspector.svelte`, `PlannerCanvasStage.svelte`, `PlannerCanvasScreen.svelte`, `planner-canvas.css`), routage `App.svelte` / `catalog.ts` / `activityBar.ts` / `Ctrl+K` / `agent_live.rs` / `shellPushHandlers.ts`, 0 `<form>`, 0 couleur hex en dur, **76 tests ciblés PASS**. | **Validé (2026-12-12)** |
| **Lot F4** | **Mode Visuel « Forge de Niche » dans la Toile, Benchmark Petit Agent & Clôture Qualité (6/6 PASS)** | 3 finitions visuelles F3 (zéro collision HUD/mini-carte/inspecteur, focus Sidebar/mini-carte + `hasInitialFit`, inspecteur fermé par défaut + fusion `autoChecks`/`lastCheckResults`), mode **`[ Plan Vidéo \| Forge de Niche ]`** (`PlannerNicheForgeView.svelte` 12,3 Ko + `planner-niche-forge.css` 7,3 Ko + toast `warning` tokenisé), suite E2E `benchmark_e2e_tests.rs` (boucle Petit Agent 18/18 étapes sur vraie `Composition` + 4 gates humains + récupération escalade + garde CI zéro-formulaire/`tokens.css`/tailles → **20/20 `active_planner` PASS**, **13/13 `niche_forge` PASS**), occlusion CEF `planner_canvas` verrouillée (`ui_v2` 33/33 PASS), `parity_contract_tests` 3/3 PASS, et **Porte Qualité complète `Invoke-MaintenanceGate.ps1 -Jobs 2` (sans `-SkipTests`) : 6/6 PASS (`FAIL: 0, WARN: 0` · 1 442 tests unitaires + 7 tests intégration PASS · 0 warning Clippy · 0 erreur `svelte-check` · 93 assets `dist/` reconstruits)**. | **Validé & Clôturé (2026-12-12)** |

---

## 4. Garde-fous Techniques & Qualité Vérifiés en Clôture

1. **Zéro nouvelle dépendance :** `Cargo.toml` (3 346 o), `Cargo.lock` (116 939 o), `package.json` (466 o) et `pnpm-lock.yaml` (29 399 o) strictement intacts.
2. **Fichiers protégés strictement intacts :** `src/storage.rs` (203 436 o), `studio.svelte.ts` (44 995 o), `state.svelte.ts` (31 917 o), `StudioPreviewStage.svelte` (44 176 o), `scripts/bridge-watch.ps1` (105 801 o).
3. **100 % API-First / Agent-First :** 22 nouvelles commandes CLI (`12 niche-forge *` + `10 active-planner *`) ↔ 22 RPC 1:1 ↔ 22 entrées SSOT (`agent_registry` 23/23 PASS, **0 exception ajoutée** à `ALLOWED_UNMAPPED_RPCS`) + 8 schémas JSON Draft 2020-12 stricts.
4. **Budget de modularité & Zéro-Formulaire verrouillés par CI :** **0 fichier Rust > 200 Ko**, **0 fichier UI v2 > 45 Ko**, **0 `<form>`**, **0 couleur hex codée en dur** sur toute la Toile et la Forge (100 % `tokens.css` Sombre & Clair), **0 `#[allow(dead_code)]`**, **0 warning Clippy**, **6/6 PASS** sur `Invoke-MaintenanceGate.ps1`.
