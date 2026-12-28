<script lang="ts">
  import { autopilot, type AutopilotStage } from '../lib/autopilot.svelte';
  import { activePlanner } from '../lib/activePlanner.svelte';
  import { app } from '../lib/state.svelte';
  import { workspaceHub } from '../lib/workspaceHub.svelte';

  const STAGE_LABELS: Record<AutopilotStage, string> = {
    ideation: 'Idéation',
    script: 'Script',
    audio: 'Audio',
    visuals: 'Visuels',
    assembly: 'Montage',
    benchmark_audit: 'Audit',
    delivery: 'Livraison',
  };

  const effectiveStage = $derived.by<AutopilotStage>(() => {
    if (
      activePlanner.plan?.projectId === app.activeProject.projectId &&
      activePlanner.activeStep?.phase
    ) {
      return activePlanner.activeStep.phase as AutopilotStage;
    }
    return (
      autopilot.pendingDecisions[0]?.stage ??
      autopilot.activeRun?.currentStage ??
      'ideation'
    );
  });

  const runStatusLabel = $derived.by(() => {
    const st = autopilot.activeRun?.status ?? 'idle';
    if (st === 'running') return 'Autopilote actif';
    if (st === 'waiting_human' || autopilot.pendingCount > 0) return 'En attente de votre avis';
    if (st === 'paused') return 'En pause';
    if (st === 'completed') return 'Terminé';
    if (st === 'failed') return 'En échec';
    return 'Autopilote prêt';
  });

  const runTone = $derived.by(() => {
    const st = autopilot.activeRun?.status ?? 'idle';
    if (autopilot.pendingCount > 0 || st === 'waiting_human') return 'warn';
    if (st === 'running') return 'accent';
    if (st === 'completed') return 'ok';
    return 'neutral';
  });

  const toggleLabel = $derived.by(() => {
    const st = autopilot.activeRun?.status ?? 'idle';
    if (st === 'running' || st === 'waiting_human') return 'Pause';
    if (st === 'paused') return 'Reprendre';
    return 'Lancer';
  });

  const extraChannelCount = $derived(
    Math.max(0, autopilot.channelPendingCount - autopilot.pendingCount),
  );

  const visible = $derived.by(() => {
    const st = autopilot.activeRun?.status ?? 'idle';
    return (
      autopilot.pendingCount > 0 ||
      extraChannelCount > 0 ||
      st === 'running' ||
      st === 'waiting_human' ||
      st === 'paused' ||
      st === 'failed'
    );
  });

  async function toggleRun(): Promise<void> {
    const pid = app.activeProject.projectId;
    if (!pid || workspaceHub.locked || autopilot.busy) return;
    const st = autopilot.activeRun?.status ?? 'idle';
    if (st === 'running' || st === 'waiting_human') {
      await autopilot.setRunStatus(pid, 'paused');
    } else if (st === 'paused') {
      await autopilot.setRunStatus(pid, 'running');
    } else {
      await autopilot.startRun(pid);
    }
  }

  function openPlan(): void {
    activePlanner.setWorkspaceMode('plan');
    app.openScreen('planner_canvas');
  }
</script>

{#if visible}
  <section class="wp-gov-capsule" aria-label="Statut Gouvernance et Décisions">
    <div class="wp-gov-top">
      <div class="wp-gov-meta">
        <span class="wp-gov-eyebrow">GOUVERNANCE · DÉCISIONS ◆</span>
        <span class="wp-gov-pill tone-{runTone}">{runStatusLabel}</span>
        <span class="wp-gov-phase">{STAGE_LABELS[effectiveStage]}</span>
      </div>
      <div class="wp-gov-counts">
        <span class="wp-gov-count" class:is-warn={autopilot.pendingCount > 0}>
          {autopilot.pendingCount > 0
            ? `${autopilot.pendingCount} à trancher`
            : '0 en attente'}
        </span>
        {#if extraChannelCount > 0}
          <span class="wp-gov-extra">+{extraChannelCount} chaîne</span>
        {/if}
      </div>
    </div>

    <div class="wp-gov-actions">
      <button
        type="button"
        class="btn primary sm"
        onclick={() => app.openWorkPanelTab('governance')}
      >
        Ouvrir ici
      </button>
      <button
        type="button"
        class="btn sm"
        title="Ouvrir en plein écran"
        aria-label="Ouvrir Gouvernance en plein écran"
        onclick={() => app.openScreen('governance')}
      >
        ↗
      </button>
      <button
        type="button"
        class="btn sm"
        disabled={workspaceHub.locked || autopilot.busy || !app.activeProject.projectId}
        onclick={() => void toggleRun()}
      >
        {toggleLabel}
      </button>
      <button type="button" class="btn ghost sm" onclick={openPlan}>
        Plan Projet
      </button>
    </div>
  </section>
{/if}

<style>
  .wp-gov-capsule { display: flex; flex-direction: column; gap: 8px; padding: 10px 12px; border-radius: var(--radius-panel); background: var(--bg-surface); border: 1px solid var(--border); }
  .wp-gov-top, .wp-gov-meta, .wp-gov-counts, .wp-gov-actions { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .wp-gov-top { justify-content: space-between; }
  .wp-gov-eyebrow { font-size: 10px; font-weight: 700; letter-spacing: 0.06em; color: var(--text-muted); }
  .wp-gov-pill, .wp-gov-count { font-size: 11px; font-weight: 600; padding: 2px 7px; border-radius: var(--radius-pill); background: var(--bg-elevated); color: var(--text-secondary); }
  .wp-gov-pill.tone-warn, .wp-gov-count.is-warn { background: var(--warning-soft); color: var(--warning); font-weight: 700; }
  .wp-gov-pill.tone-accent { background: var(--accent-soft); color: var(--accent); }
  .wp-gov-pill.tone-ok { background: var(--success-soft); color: var(--success); }
  .wp-gov-phase, .wp-gov-extra { font-size: 11px; color: var(--text-muted); }
</style>
