<script lang="ts">
  import { untrack } from 'svelte';
  import '../../styles/governance.css';
  import Icon from '../Icon.svelte';
  import { autopilot, type AutopilotStage } from '../../lib/autopilot.svelte';
  import { activePlanner } from '../../lib/activePlanner.svelte';
  import { app } from '../../lib/state.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { workspaceLeases } from '../../lib/workspaceLeases.svelte';
  import GovernanceDecisionInbox from './GovernanceDecisionInbox.svelte';
  import GovernanceRulesPanel from './GovernanceRulesPanel.svelte';
  import GovernanceHistoryPanel from './GovernanceHistoryPanel.svelte';

  type GovTab = 'inbox' | 'rules' | 'history';

  const STAGE_LABELS: Record<AutopilotStage, string> = {
    ideation: '1 · Idéation',
    script: '2 · Script',
    audio: '3 · Audio',
    visuals: '4 · Visuels',
    assembly: '5 · Montage',
    benchmark_audit: '6 · Audit',
    delivery: '7 · Livraison',
  };

  let activeTab = $state<GovTab>('inbox');

  const effectiveStageId = $derived.by<AutopilotStage>(() => {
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

  const runActionLabel = $derived.by(() => {
    const st = autopilot.activeRun?.status ?? 'idle';
    if (st === 'running' || st === 'waiting_human') return 'Pause';
    if (st === 'paused') return 'Reprendre';
    return 'Lancer';
  });

  $effect(() => {
    const pid = app.activeProject.projectId;
    void workspaceHub.activeChannel?.channelId;
    untrack(() => {
      void autopilot.loadForProject(pid || undefined).catch(() => undefined);
      void activePlanner.loadForContext(pid || undefined).catch(() => undefined);
      void workspaceLeases.refresh().catch(() => undefined);
    });
  });

  async function toggleAutopilot(): Promise<void> {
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

  function refreshAll(): void {
    const pid = app.activeProject.projectId;
    void autopilot.loadForProject(pid || undefined).catch(() => undefined);
    void activePlanner.loadForContext(pid || undefined).catch(() => undefined);
    void workspaceLeases.refresh().catch(() => undefined);
  }
</script>

<section class="gov-compact-root" aria-label="Gouvernance compacte">
  <header class="gov-compact-head">
    <div class="gov-compact-row">
      <div class="gov-scope-switch" role="group" aria-label="Portée des décisions">
        <button
          type="button"
          class="gov-scope-btn"
          class:active={autopilot.scopeMode === 'project'}
          onclick={() => (autopilot.scopeMode = 'project')}
        >
          Projet
        </button>
        <button
          type="button"
          class="gov-scope-btn"
          class:active={autopilot.scopeMode === 'channel'}
          onclick={() => (autopilot.scopeMode = 'channel')}
        >
          Chaîne
          {#if autopilot.channelPendingCount > 0}
            <span class="gov-badge warn">{autopilot.channelPendingCount}</span>
          {/if}
        </button>
      </div>

      <span class="gov-compact-phase">{STAGE_LABELS[effectiveStageId]}</span>

      <div class="gov-compact-actions">
        <button
          type="button"
          class="btn xs"
          disabled={workspaceHub.locked || autopilot.busy || !app.activeProject.projectId}
          onclick={() => void toggleAutopilot()}
        >
          {runActionLabel}
        </button>
        <button
          type="button"
          class="btn xs"
          title="Actualiser"
          disabled={autopilot.loading}
          onclick={refreshAll}
        >
          <Icon name="refresh" size={12} />
        </button>
        <button
          type="button"
          class="btn xs"
          title="Ouvrir en plein écran"
          aria-label="Ouvrir en plein écran"
          onclick={() => app.openScreen('governance')}
        >
          ↗
        </button>
      </div>
    </div>

    <div class="gov-compact-tabs" role="tablist" aria-label="Vues gouvernance">
      <button
        type="button"
        role="tab"
        aria-selected={activeTab === 'inbox'}
        class="gov-tab"
        class:active={activeTab === 'inbox'}
        onclick={() => (activeTab = 'inbox')}
      >
        À trancher
        {#if autopilot.scopedPendingDecisions.length > 0}
          <span class="gov-badge warn">{autopilot.scopedPendingDecisions.length}</span>
        {/if}
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={activeTab === 'rules'}
        class="gov-tab"
        class:active={activeTab === 'rules'}
        onclick={() => (activeTab = 'rules')}
      >
        Règles
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={activeTab === 'history'}
        class="gov-tab"
        class:active={activeTab === 'history'}
        onclick={() => (activeTab = 'history')}
      >
        Historique
      </button>
    </div>
  </header>

  <div class="gov-compact-body">
    {#if autopilot.error}
      <div class="gov-banner error" role="alert">{autopilot.error}</div>
    {:else if autopilot.notice}
      <div class="gov-banner notice">{autopilot.notice}</div>
    {/if}

    {#if activeTab === 'inbox'}
      <GovernanceDecisionInbox compact={true} onOpenRules={() => (activeTab = 'rules')} />
    {:else if activeTab === 'rules'}
      <GovernanceRulesPanel compact={true} />
    {:else}
      <GovernanceHistoryPanel compact={true} />
    {/if}
  </div>
</section>
