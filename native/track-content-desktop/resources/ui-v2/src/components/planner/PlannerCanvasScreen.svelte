<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../Icon.svelte';
  import PlannerCanvasStage from './PlannerCanvasStage.svelte';
  import PlannerNicheForgeView from './PlannerNicheForgeView.svelte';
  import PlannerNodeInspector from './PlannerNodeInspector.svelte';
  import { PHASE_ORDER, phaseMeta } from './plannerCanvasLayout';
  import { activePlanner, NICHE_CORE_ID } from '../../lib/activePlanner.svelte';
  import { app } from '../../lib/state.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import '../../styles/planner-canvas.css';

  const plan = $derived(activePlanner.plan);
  const isForge = $derived(activePlanner.workspaceMode === 'forge');
  const showInspector = $derived(!isForge && activePlanner.selectedNodeId !== null);
  const channel = $derived(workspaceHub.activeChannel);
  const forgeCreatorCount = $derived(activePlanner.forgeSummary?.creatorCount ?? 0);
  const planStatusLabel = $derived(
    plan?.status === 'waiting_human'
      ? 'Avis humain'
      : plan?.status === 'completed'
        ? 'Terminé'
        : plan?.status === 'paused'
          ? 'En pause'
          : plan
            ? 'En cours'
            : 'Aucun plan',
  );
  const groupedSteps = $derived(
    PHASE_ORDER.map((phase) => ({
      phase,
      meta: phaseMeta(phase),
      steps: activePlanner.steps
        .filter((step) => step.phase === phase)
        .sort((left, right) => left.orderIndex - right.orderIndex),
    })).filter((group) => group.steps.length > 0),
  );

  function statusGlyph(status: string): string {
    if (status === 'done') return '✓';
    if (status === 'skipped') return '✓';
    if (status === 'active') return '◉';
    if (status === 'waiting_human') return '◆';
    if (status === 'blocked') return '✕';
    return '○';
  }

  function statusTone(status: string): string {
    if (status === 'done' || status === 'skipped') return 'done';
    if (status === 'active') return 'active';
    if (status === 'waiting_human') return 'waiting';
    if (status === 'blocked') return 'blocked';
    return 'pending';
  }

  function selectStep(stepId: string): void {
    activePlanner.selectNode(stepId);
  }

  function copyInitCommand(): void {
    app.copyText(activePlanner.initCommandHint(), 'Commande d’init copiée.');
  }

  function refresh(): void {
    void activePlanner.loadForContext(app.activeProject.projectId || undefined, { quiet: false });
    void activePlanner.loadForgeDetails().catch(() => undefined);
  }

  $effect(() => {
    const projectId = app.activeProject.projectId;
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    void projectId;
    void channelId;
    untrack(() => {
      void activePlanner
        .loadForContext(projectId || undefined, { quiet: true })
        .catch(() => undefined);
      if (activePlanner.workspaceMode === 'forge') {
        void activePlanner.loadForgeDetails(channelId);
      }
    });
  });
</script>

<section class="pc-screen">
  <header class="pc-hud-top">
    <div class="pc-pill-niche">
      <span
        class="pc-niche-dot"
        style="--pc-channel-accent:{channel?.accentColor || 'var(--accent)'};"
      ></span>
      <span class="pc-niche-name">{channel?.name || 'Aucune niche active'}</span>
      <span class="pc-chip">{activePlanner.creators.length} chaîne(s)</span>
    </div>

    <div class="pc-segmented" role="group" aria-label="Mode de travail">
      <button
        type="button"
        class:active={!isForge}
        onclick={() => activePlanner.setWorkspaceMode('plan')}>Plan Vidéo</button
      >
      <button
        type="button"
        class:active={isForge}
        onclick={() => activePlanner.setWorkspaceMode('forge')}>Forge de Niche</button
      >
    </div>

    {#if isForge}
      <div class="pc-pill-progress">
        <span
          class="pc-chip"
          class:ok={forgeCreatorCount >= 2}
          class:warn={forgeCreatorCount < 2}
        >
          {forgeCreatorCount >= 2
            ? 'Prêt synthèse multi-créateurs'
            : `${forgeCreatorCount}/2 chaînes min.`}
        </span>
        <span class="pc-chip">
          {activePlanner.forgeSkills.length} skill(s) · gabarit {activePlanner.template
            ? 'v' + activePlanner.template.version
            : 'à compiler'}
        </span>
      </div>
    {:else}
      <div class="pc-pill-progress">
        <span class="pc-progress-text">
          {activePlanner.completedCount} / {activePlanner.totalCount} · {activePlanner.progressPct} %
        </span>
        <span class="pc-chip" class:warn={plan?.status === 'waiting_human'}>{planStatusLabel}</span>
      </div>

      <button
        type="button"
        class="pc-pill-action"
        onclick={() => activePlanner.selectNode(NICHE_CORE_ID)}
      >
        <Icon name="sparkles" size={11} /> Style &amp; Skills
      </button>

      {#if activePlanner.waitingHumanCount > 0}
        <span class="pc-chip warn">
          {activePlanner.waitingHumanCount} avis
        </span>
      {/if}

      <div class="pc-segmented" role="group" aria-label="Mode d’affichage">
        <button
          type="button"
          class:active={activePlanner.viewMode === 'canvas'}
          onclick={() => (activePlanner.viewMode = 'canvas')}>Toile</button
        >
        <button
          type="button"
          class:active={activePlanner.viewMode === 'list'}
          onclick={() => (activePlanner.viewMode = 'list')}>Liste</button
        >
      </div>
    {/if}

    <button
      type="button"
      class="pc-hud-refresh"
      title="Actualiser le plan et la niche"
      onclick={refresh}
    >
      <Icon name="refresh" size={13} />
    </button>
  </header>

  {#if plan && !isForge}
    <div class="pc-progress-rail" aria-hidden="true">
      <div class="pc-progress-rail-fill" style="width:{activePlanner.progressPct}%"></div>
    </div>
  {/if}

  <div class="pc-body">
    {#if isForge}
      <PlannerNicheForgeView />
    {:else if activePlanner.viewMode === 'canvas'}
      <PlannerCanvasStage inspectorOpen={showInspector} />
    {:else}
      <div class="pc-list">
        {#if groupedSteps.length === 0}
          <p class="pc-empty-note">Aucune étape dans le plan actif.</p>
        {:else}
          {#each groupedSteps as group (group.phase)}
            <section class="pc-list-section">
              <h3 class="pc-list-head">
                <Icon name={group.meta.icon} size={12} />
                <span>{group.meta.label}</span>
                <span class="pc-chip">{group.steps.length}</span>
              </h3>
              {#each group.steps as step (step.stepId)}
                <button
                  type="button"
                  class="pc-list-row tone-{statusTone(step.status)}"
                  class:selected={activePlanner.selectedNodeId === step.stepId}
                  onclick={() => selectStep(step.stepId)}
                >
                  <span class="pc-list-glyph">{statusGlyph(step.status)}</span>
                  <span class="pc-list-num">{String(step.orderIndex).padStart(2, '0')}</span>
                  <span class="pc-list-title">{step.title}</span>
                  {#if step.skillSlug}
                    <span class="pc-chip">{step.skillSlug}</span>
                  {/if}
                  <span class="pc-chip">
                    {step.lastCheckResults.filter((result) => result.passed).length}/{Math.max(
                      step.autoChecks.length,
                      step.lastCheckResults.length,
                    )}
                  </span>
                </button>
              {/each}
            </section>
          {/each}
        {/if}
      </div>
    {/if}

    {#if !plan && !isForge && activePlanner.viewMode === 'canvas'}
      <div class="pc-empty-card">
        <span class="pc-empty-eyebrow"><Icon name="node" size={12} /> Plan géré automatiquement par l’agent</span>
        <h2 class="pc-empty-title">Aucun plan actif sur ce projet</h2>
        <p class="pc-empty-text">
          L’agent instancie le plan à partir du Gabarit de la niche, puis avance étape par étape.
          {app.activeProject.title ? `Projet actif : ${app.activeProject.title}.` : ''}
        </p>
        <button type="button" class="pc-btn primary" onclick={copyInitCommand}>
          <Icon name="copy" size={12} /> Copier la commande d’init
        </button>
        <div class="pc-command">{activePlanner.initCommandHint()}</div>
      </div>
    {/if}

    {#if showInspector}
      <PlannerNodeInspector onclose={() => activePlanner.selectNode(null)} />
    {/if}
  </div>
</section>
