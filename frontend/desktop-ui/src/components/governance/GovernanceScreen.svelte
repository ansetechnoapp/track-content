<script lang="ts">
  import { untrack } from 'svelte';
  import '../../styles/governance.css';
  import { autopilot, type AutopilotStage } from '../../lib/autopilot.svelte';
  import { activePlanner } from '../../lib/activePlanner.svelte';
  import { assistedGeneration } from '../../lib/assistedGeneration.svelte';
  import { factorySupervisor } from '../../lib/factorySupervisor.svelte';
  import { app } from '../../lib/state.svelte';
  import { visionMissions } from '../../lib/visionMissions.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { workspaceLeases } from '../../lib/workspaceLeases.svelte';
  import GovernanceDecisionInbox from './GovernanceDecisionInbox.svelte';
  import GovernanceRulesPanel from './GovernanceRulesPanel.svelte';
  import GovernanceHistoryPanel from './GovernanceHistoryPanel.svelte';
  import GovernanceFactoryAndMemoryPanel from './GovernanceFactoryAndMemoryPanel.svelte';
  import AssistedGenerationQueuePanel from './AssistedGenerationQueuePanel.svelte';
  import VisionMissionQueuePanel from '../vision/VisionMissionQueuePanel.svelte';

  type GovTab = 'inbox' | 'factory' | 'vision' | 'assisted' | 'rules' | 'history';

  const STAGES: { id: AutopilotStage; num: number; label: string }[] = [
    { id: 'ideation', num: 1, label: 'Idéation' },
    { id: 'script', num: 2, label: 'Script' },
    { id: 'audio', num: 3, label: 'Audio' },
    { id: 'visuals', num: 4, label: 'Visuels' },
    { id: 'assembly', num: 5, label: 'Montage' },
    { id: 'benchmark_audit', num: 6, label: 'Audit' },
    { id: 'delivery', num: 7, label: 'Livraison' },
  ];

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

  const effectiveStageIndex = $derived(
    Math.max(0, STAGES.findIndex((s) => s.id === effectiveStageId)),
  );

  const activeAgentLeasesCount = $derived(
    workspaceLeases.leases.filter((l) => l.ownerKind !== 'human_ui').length,
  );

  const factoryAlertCount = $derived(
    factorySupervisor.indeterminateCount + (factorySupervisor.diskBlocked ? 1 : 0),
  );

  const runActionLabel = $derived.by(() => {
    const st = autopilot.activeRun?.status ?? 'idle';
    if (st === 'running' || st === 'waiting_human') return 'Pause';
    if (st === 'paused') return 'Reprendre';
    return "Lancer l'autopilote";
  });

  $effect(() => {
    const pid = app.activeProject.projectId;
    void workspaceHub.activeChannel?.channelId;
    untrack(() => {
      factorySupervisor.init();
      void autopilot.loadForProject(pid || undefined).catch(() => undefined);
      void activePlanner.loadForContext(pid || undefined).catch(() => undefined);
      void workspaceLeases.refresh().catch(() => undefined);
      void visionMissions.refresh().catch(() => undefined);
      void assistedGeneration.refresh().catch(() => undefined);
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
    void visionMissions.refresh().catch(() => undefined);
    void assistedGeneration.refresh().catch(() => undefined);
    void factorySupervisor.refresh().catch(() => undefined);
  }
</script>

<section class="gov-screen gov-screen-centered" aria-label="Gouvernance et Décisions">
  <header class="gov-header">
    <div>
      <div class="gov-eyebrow">GOUVERNANCE · SUPERVISION AGENT</div>
      <h1 class="gov-title">Gouvernance &amp; Décisions</h1>
      <div class="gov-subtitle">
        Chaîne : <strong>{workspaceHub.activeChannel?.name ?? 'Aucune'}</strong>
        · Projet actif : <strong>{app.activeProject.title || 'Aucun projet'}</strong>
      </div>
    </div>

    <div class="gov-header-actions">
      <div class="gov-scope-switch" role="group" aria-label="Portée des décisions">
        <button
          type="button"
          class="gov-scope-btn"
          class:active={autopilot.scopeMode === 'project'}
          onclick={() => (autopilot.scopeMode = 'project')}
        >
          Projet actif
        </button>
        <button
          type="button"
          class="gov-scope-btn"
          class:active={autopilot.scopeMode === 'channel'}
          onclick={() => (autopilot.scopeMode = 'channel')}
        >
          Toute la chaîne
          {#if autopilot.channelPendingCount > 0}
            <span class="gov-badge warn">{autopilot.channelPendingCount}</span>
          {/if}
        </button>
      </div>

      <button
        type="button"
        class="btn primary sm"
        disabled={workspaceHub.locked || autopilot.busy || !app.activeProject.projectId}
        onclick={() => void toggleAutopilot()}
      >
        {runActionLabel}
      </button>

      <button
        type="button"
        class="btn sm"
        onclick={() => {
          activePlanner.setWorkspaceMode('plan');
          app.openScreen('planner_canvas');
        }}
      >
        Plan Projet
      </button>

      <button type="button" class="btn sm" onclick={refreshAll}>
        Actualiser
      </button>
    </div>
  </header>

  {#if autopilot.scopeMode === 'project' && app.activeProject.projectId}
    <nav class="gov-stage-rail" aria-label="Progression des 7 phases">
      {#each STAGES as stage, idx (stage.id)}
        {#if idx > 0}
          <span class="gov-stage-conn" aria-hidden="true"></span>
        {/if}
        <span
          class="gov-stage-node"
          class:done={idx < effectiveStageIndex}
          class:active={idx === effectiveStageIndex}
        >
          <span class="mono">{stage.num}</span>
          <span>{stage.label}</span>
        </span>
      {/each}
    </nav>
  {/if}

  <div class="gov-tabs" role="tablist" aria-label="Sections Gouvernance">
    <button
      type="button"
      role="tab"
      aria-selected={activeTab === 'inbox'}
      class="gov-tab"
      class:active={activeTab === 'inbox'}
      onclick={() => (activeTab = 'inbox')}
    >
      <span>À trancher</span>
      {#if autopilot.scopedPendingDecisions.length > 0}
        <span class="gov-badge warn">{autopilot.scopedPendingDecisions.length}</span>
      {/if}
    </button>

    <button
      type="button"
      role="tab"
      aria-selected={activeTab === 'factory'}
      class="gov-tab"
      class:active={activeTab === 'factory'}
      onclick={() => (activeTab = 'factory')}
    >
      <span>Usine &amp; Mémoire</span>
      {#if factoryAlertCount > 0}
        <span class="gov-badge warn">{factoryAlertCount}</span>
      {:else if factorySupervisor.runningCount > 0}
        <span class="gov-badge accent">{factorySupervisor.runningCount}</span>
      {/if}
    </button>

    <button
      type="button"
      role="tab"
      aria-selected={activeTab === 'vision'}
      class="gov-tab"
      class:active={activeTab === 'vision'}
      onclick={() => (activeTab = 'vision')}
    >
      <span>File Cloud</span>
      {#if visionMissions.readyChatMissions.length > 0}
        <span class="gov-badge accent">{visionMissions.readyChatMissions.length}</span>
      {/if}
    </button>

    <button
      type="button"
      role="tab"
      aria-selected={activeTab === 'assisted'}
      class="gov-tab"
      class:active={activeTab === 'assisted'}
      onclick={() => (activeTab = 'assisted')}
    >
      <span>Prompts Assistés</span>
      {#if assistedGeneration.summary.pendingCount > 0}
        <span class="gov-badge accent">{assistedGeneration.summary.pendingCount}</span>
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
      <span>Règles &amp; Cadence</span>
      {#if activeAgentLeasesCount > 0}
        <span class="gov-badge accent">
          {activeAgentLeasesCount} {activeAgentLeasesCount <= 1 ? 'actif' : 'actifs'}
        </span>
      {/if}
    </button>

    <button
      type="button"
      role="tab"
      aria-selected={activeTab === 'history'}
      class="gov-tab"
      class:active={activeTab === 'history'}
      onclick={() => (activeTab = 'history')}
    >
      <span>Historique</span>
      <span class="gov-badge">{autopilot.scopedHistoryDecisions.length}</span>
    </button>
  </div>

  {#if autopilot.error}
    <div class="gov-banner error" role="alert">{autopilot.error}</div>
  {/if}
  {#if autopilot.notice}
    <div class="gov-banner notice">{autopilot.notice}</div>
  {/if}

  {#if activeTab === 'inbox'}
    <GovernanceDecisionInbox onOpenRules={() => (activeTab = 'rules')} />
  {:else if activeTab === 'factory'}
    <GovernanceFactoryAndMemoryPanel />
  {:else if activeTab === 'vision'}
    <VisionMissionQueuePanel scope="all" />
  {:else if activeTab === 'assisted'}
    <AssistedGenerationQueuePanel />
  {:else if activeTab === 'rules'}
    <GovernanceRulesPanel />
  {:else}
    <GovernanceHistoryPanel />
  {/if}
</section>

<style>
  .gov-screen-centered {
    max-width: 1120px;
    width: 100%;
    margin: 0 auto;
    font-variant-numeric: tabular-nums;
  }
</style>
