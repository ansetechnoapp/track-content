
## Revalidation finale

- **Modularité Gate 2** : `videoReviewStore.svelte.ts` ramené à **44 363 octets** (< 45 000 o) après déport vers `videoReviewLive.ts`.
- **Design System GOV1** : `--bg-elevated` et `--radius-capsule` dans `governance.css` et `WorkPanelDecisionQueue.svelte` ; classes `.btn.primary`, `.btn.sm`, `.btn.ghost` dans `components/governance/*.svelte` et `WorkPanelDecisionQueue.svelte` ; `sb-badge-inline warn` dans `Sidebar.svelte`.
- **Synchro GOV1** : `st === 'running' || st === 'waiting_human'` -> `Pause` / `paused`, `effectiveStage` unifié (`activePlanner.activeStep?.phase` si même projet, sinon `pendingDecisions[0]?.stage`, sinon `activeRun?.currentStage`), et suivi de `workspaceHub.activeChannel?.channelId` avec `untrack` dans `GovernanceScreen.svelte`.
- **Vérifications** : `pnpm --dir native/track-content-desktop/resources/ui-v2 check` (0 error, 0 warning), `pnpm --dir native/track-content-desktop/resources/ui-v2 build` (OK), `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` (OK).
