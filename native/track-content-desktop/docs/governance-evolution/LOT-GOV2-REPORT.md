# Rapport LOT-GOV2 — Onglet compagnon compact Gouvernance

## Résumé des modifications
- **Enregistrement WorkPanel `'governance'` (`Gouvernance`)** : `catalog.ts` (`WORK_PANEL_TABS`, juste après `'home'`), `WorkPanel.svelte` (`PANEL_TOOL_CARDS` + `AsyncView` sur `WorkPanelGovernanceView.svelte`), `PopoverHost.svelte` (pastille `pendingCount` dans `work-panel-add`) et `Sidebar.svelte` (`COPILOT_TOOLS` avec pastille `pendingCount`).
- **Nouvelle vue compacte** : `components/governance/WorkPanelGovernanceView.svelte` (**5 931 octets** < 8 Ko) avec en-tête 2 lignes (switch `Projet | Chaîne`, phase active, `Pause/Reprendre`, `Actualiser`, bouton `↗` plein écran vers `app.openScreen('governance')`, 3 sous-onglets `À trancher / Règles / Historique`).
- **Mode compact sur les panneaux** : prop `compact = false` sur `GovernanceDecisionInbox.svelte`, `GovernanceRulesPanel.svelte`, `GovernanceHistoryPanel.svelte` + règles `.gov-compact*` dans `styles/governance.css` (100 % `tokens.css`, layout 1 colonne, mini barre `1/N` avec `‹ ›` + sélecteur rapide trié bloquantes d'abord, désactivation du raccourci global `<svelte:window onkeydown>` en mode compact).
- **Routage Studio** : `WorkPanelDecisionQueue.svelte` (`Ouvrir ici` -> `app.openWorkPanelTab('governance')`, bouton icône `↗` -> `app.openScreen('governance')`), `Titlebar.svelte` (`.tb-governance-pill` -> `app.openWorkPanelTab('governance')`) et `CopilotFloatingPill.svelte` (`pendingDecisions > 0` -> `app.openWorkPanelTab('governance')`).

## Vérification & Fichiers protégés
- `pnpm --dir native/track-content-desktop/resources/ui-v2 check` : **0 erreur**.
- `Invoke-MaintenanceGate.ps1` : **6/6 PASS** (FAIL: 0, WARN: 0).
- **11 fichiers protégés intacts** (`git diff --name-only` vide sur `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`).

## Revalidation post-audit
- `Ctrl/Cmd+Enter` autorisé dans `.gov-compact-inbox` (sans raccourci global `<svelte:window>`).
- `.gov-compact` appliqué sur `.gov-inbox-zero` + grille 1 colonne sur `.gov-compact-root .gov-zero-grid`, `.gov-compact-root .gov-options-grid` et `.gov-rules-grid.gov-compact .gov-seg-row`.
- Bannières `autopilot.error` / `autopilot.notice` affichées dans `WorkPanelGovernanceView.svelte`.
- Jetons CSS alignés sur `tokens.css` (`--text-primary`, `--text-muted`).
