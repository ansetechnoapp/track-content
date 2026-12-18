# Plan Directeur — Écran Dédié « Gouvernance & Décisions » (Lot GOV1)

Date : 2026-12-18  
Statut global : **VALIDÉ & CLÔTURÉ (Audit cloud 100 % OK — `Invoke-MaintenanceGate.ps1` `PASS (FAIL: 0, WARN: 0)`, `0` erreur/warning `svelte-check`, `0` fichier protégé modifié dont `state.svelte.ts` intact, 100 % `tokens.css` Clair/Sombre)**  
Vision UX : Sortir complètement la gestion de la gouvernance agent, des décisions humaines, des règles d'autonomie et de l'historique d'audit du tiroir étroit `WorkPanel → Accueil`, pour offrir une **page dédiée plein cadre (`governance`)** calme, structurée, pilotable au clavier et compatible multi-projets à l'échelle de la chaîne active.

---

## 1. Bilan de Clôture

| Lot | Périmètre livré | Spécification | Rapport | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot GOV1** | **Écran canonique `governance` (3 onglets : Boîte Split-View `À trancher` + Inbox Zero, `Règles & Cadence` avec `PlannerReviewPolicyBar` / Autonomie / Directives / Baux, `Historique` complet filtrable), capsule compacte `WorkPanelDecisionQueue.svelte` (`5 508 o`), accès `Titlebar` / `Sidebar` / `Ctrl+K` / `agent_live.rs`, fix `.studio-compact-bar .btn` nowrap** | `LOT-GOV1-SPEC.md` | `LOT-GOV1-REPORT.md` | **Validé & Clôturé** |

### Preuves finales vérifiées (2026-12-18 12:55)
- **Garde-fous & Budgets :** `0` des 11 fichiers protégés touché (`state.svelte.ts` strictement intact), `WorkPanelDecisionQueue.svelte` = `5 508 o` (`< 6 Ko`), `autopilot.svelte.ts` = `13 009 o`, 4 composants `governance/*` + `governance.css` tous sous budget, `0` couleur hex/`rgba()`, 100 % jetons `tokens.css` valides (`--bg-elevated`, `--radius-capsule`) et classes `.btn.primary`/`.btn.sm`/`.btn.ghost` alignées sur `shell.css`.
- **Porte Qualité :** `Invoke-MaintenanceGate.ps1` **PASS (`FAIL: 0, WARN: 0`)**, `parity_contract_tests` 3/3, `browser_viewport_mode_is_strictly_scoped_across_all_screens` 1/1, `autopilot` 11/11, `pnpm check & build` 0 erreur (`102 assets`), binaire debug `track-content-desktop.exe` compilé.
